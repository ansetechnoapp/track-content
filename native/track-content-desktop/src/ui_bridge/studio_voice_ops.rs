//! Opérations RPC pures (sans `BridgeContext`) pour Voice Studio 0 € (`studio.audio.voice.*`).

use crate::editing_studio::voice_studio::{
    self, GEMINI_STUDIO_VOICES, STYLE_PRESETS, VoiceError, VoicePlanRequest, VoiceProvider,
    edge_runner,
    gemini_client::{self, GeminiVoiceDesignRequest},
    governance_sync,
    keyring_store,
    pipeline::{self, VoiceBatchInsertRequest},
    queue, retention,
    store::{
        CHANNEL_VOICE_MAX_PRIMARY, ChannelVoicePresetInput, ROLE_PRIMARY, SessionListFilter, VoiceProfileRecord, VoiceSessionRecord, VoiceStudioStore, now_ms,
        voice_studio_media_root,
    },
};
use serde_json::{Value, json};
use tc_core::events::PushEvent;

pub type RpcResult = Result<Value, (&'static str, String)>;

pub fn map_err(err: VoiceError) -> (&'static str, String) {
    (err.code, err.message)
}

fn session_output_file_exists(session: &VoiceSessionRecord) -> bool {
    session.output_wav_path.as_deref().is_some_and(|raw| {
        let trimmed = raw.trim();
        !trimmed.is_empty()
            && crate::project_media_paths::resolve_existing_media_path(trimmed).is_file()
    })
}

fn session_to_json(session: VoiceSessionRecord) -> Value {
    let output_file_exists = session_output_file_exists(&session);
    let source_text = serde_json::from_str::<Vec<Value>>(&session.chunks_json)
        .ok()
        .map(|chunks| {
            chunks
                .iter()
                .filter_map(|c| c.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n\n")
        })
        .filter(|s| !s.trim().is_empty());
    let options = serde_json::from_str::<pipeline::VoiceSessionOptions>(&session.options_json)
        .unwrap_or_default();
    let mode_str = match options.mode {
        voice_studio::VoiceMode::Solo => "solo",
        voice_studio::VoiceMode::Duo => "duo",
    };
    let effective_display_label = match options.mode {
        voice_studio::VoiceMode::Duo => {
            let stored = session.display_label.as_deref().map(str::trim).unwrap_or("");
            if stored.is_empty() || stored == session.voice_id.trim() {
                voice_studio::format_voice_display_label(
                    options.mode,
                    &session.voice_id,
                    options.secondary_voice_id.as_deref(),
                )
            } else {
                stored.to_owned()
            }
        }
        voice_studio::VoiceMode::Solo => session
            .display_label
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| session.voice_id.clone()),
    };
    let mut val = json!(session);
    if let Some(obj) = val.as_object_mut() {
        obj.insert("outputFileExists".to_owned(), json!(output_file_exists));
        obj.insert("sourceText".to_owned(), json!(source_text));
        obj.insert("mode".to_owned(), json!(mode_str));
        obj.insert(
            "secondaryVoiceId".to_owned(),
            json!(options.secondary_voice_id),
        );
        obj.insert("displayLabel".to_owned(), json!(effective_display_label));
        obj.insert("masteringProfile".to_owned(), json!(options.mastering_profile.as_str()));
    }
    val
}

pub fn handle_status() -> RpcResult {
    voice_studio::recover_orphaned_sessions_once();
    let account_id = voice_studio::active_account_id();
    let mut summary = voice_studio::status_summary_json();
    let mut recent_sessions: Vec<Value> = Vec::new();
    let mut recent_batches = Vec::new();
    let mut storage_stats = Value::Null;
    let mut retention_policy = Value::Null;
    if let Ok(store) = VoiceStudioStore::open() {
        if let Ok(policy) = store.get_retention_policy(&account_id) {
            if policy.mode == "auto" {
                let _ = retention::maybe_run_auto_cleanup(&store, &account_id);
            }
            retention_policy = match store.get_retention_policy(&account_id) {
                Ok(refreshed) => json!(refreshed),
                Err(_) => json!(policy),
            };
        }
        if let Ok(mut sessions) = store.list_recent_sessions(30) {
            for session in &mut sessions {
                if session.status == "completed"
                    && pipeline::ensure_session_preview_in_media_root(session)
                {
                    let _ = store.upsert_session(session);
                }
            }
            recent_sessions = sessions.into_iter().map(session_to_json).collect();
        }
        if let Ok(batches) = store.list_recent_batches(10) {
            recent_batches = batches;
        }
        if let Ok(stats) = retention::storage_stats(&store) {
            storage_stats = json!(stats);
        }
    }
    summary["recentSessions"] = json!(recent_sessions);
    summary["recentBatches"] = json!(recent_batches);
    summary["storageStats"] = storage_stats;
    summary["retentionPolicy"] = retention_policy;
    Ok(summary)
}

fn ensure_active_account_unlocked() -> Result<(), (&'static str, String)> {
    if let Ok(hub) = crate::workspace_hub::store::WorkspaceHubStore::open()
        && let Ok(summary) = hub.bootstrap_summary()
        && summary.locked
        && summary.active_account.has_pin
    {
        return Err((
            "account_locked",
            "Le compte actif est verrouillé par PIN. Déverrouille-le avant de modifier la clé API."
                .to_owned(),
        ));
    }
    Ok(())
}

pub fn handle_api_key_save(params: &Value) -> RpcResult {
    ensure_active_account_unlocked()?;
    let key = params
        .get("apiKey")
        .or_else(|| params.get("key"))
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ apiKey requis.".to_owned()))?;
    let account_id = voice_studio::active_account_id();
    let status = keyring_store::save_gemini_api_key(&account_id, key).map_err(map_err)?;
    Ok(json!({ "ok": true, "status": status }))
}

pub fn handle_api_key_delete() -> RpcResult {
    ensure_active_account_unlocked()?;
    let account_id = voice_studio::active_account_id();
    keyring_store::delete_gemini_api_key(&account_id).map_err(map_err)?;
    Ok(json!({ "ok": true }))
}

pub fn handle_catalog(params: &Value) -> RpcResult {
    let provider = params
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or("all");
    let refresh = params
        .get("refresh")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let account_id = voice_studio::active_account_id();
    let edge_voices = if provider == "all" || provider == "edge_tts" {
        edge_runner::list_allowed_edge_voices()
    } else {
        Vec::new()
    };

    let custom_profiles = VoiceStudioStore::open()
        .and_then(|s| s.list_profiles(&account_id))
        .unwrap_or_default();

    let mut extended_library: Option<Value> = None;
    if (provider == "all" || provider == "gemini")
        && let Ok(store) = VoiceStudioStore::open()
    {
        if !refresh
            && let Ok(Some(cached)) = store.get_library_cache("gemini_voices")
        {
            extended_library = serde_json::from_str(&cached).ok();
        }
        if extended_library.is_none()
            && refresh
            && let Some((api_key, _)) = keyring_store::resolve_gemini_api_key(&account_id)
            && let Ok(payload) = gemini_client::list_extended_voices(&api_key)
        {
            let _ = store.set_library_cache("gemini_voices", &payload.to_string());
            extended_library = Some(payload);
        }
    }

    let style_presets: Vec<Value> = STYLE_PRESETS
        .iter()
        .map(|(label, prompt)| json!({ "label": label, "prompt": prompt }))
        .collect();

    Ok(json!({
        "edgeVoices": edge_voices,
        "geminiStudioVoices": GEMINI_STUDIO_VOICES,
        "customProfiles": custom_profiles,
        "extendedLibrary": extended_library,
        "stylePresets": style_presets,
    }))
}

pub fn handle_design(params: &Value) -> RpcResult {
    let mode = params
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("prompted")
        .to_owned();
    if mode == "replicated" {
        return Err(map_err(VoiceError::deferred_tier1()));
    }
    let prompt = params
        .get("prompt")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ prompt requis.".to_owned()))?
        .to_owned();
    let sample_text = params
        .get("sampleText")
        .and_then(Value::as_str)
        .unwrap_or("Bonjour, ceci est un aperçu de ma nouvelle voix.")
        .to_owned();
    let base_voice = params
        .get("baseVoice")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let display_name = params
        .get("displayName")
        .and_then(Value::as_str)
        .unwrap_or("Voix personnalisée")
        .to_owned();
    let language_code = params
        .get("languageCode")
        .and_then(Value::as_str)
        .unwrap_or("fr-FR")
        .to_owned();
    let channel_id = params
        .get("channelId")
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    let default_style = params
        .get("defaultStyle")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let set_as_default = params
        .get("setAsDefault")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let account_id = voice_studio::active_account_id();
    let (api_key, _) = keyring_store::resolve_gemini_api_key(&account_id)
        .ok_or_else(|| map_err(VoiceError::missing_key()))?;

    let req = GeminiVoiceDesignRequest {
        mode: mode.clone(),
        prompt: prompt.clone(),
        base_voice: base_voice.clone(),
        sample_text,
        store: true,
        display_name: Some(display_name.clone()),
        language_code: Some(language_code),
    };
    let resp = gemini_client::design_or_remix_voice(&api_key, &req).map_err(map_err)?;

    let sample_dir = voice_studio_media_root().join("voice-samples");
    let _ = std::fs::create_dir_all(&sample_dir);
    let sample_path = if !resp.wav_bytes.is_empty() {
        let p = sample_dir.join(format!("{}.wav", resp.voice_id));
        let _ = std::fs::write(&p, &resp.wav_bytes);
        Some(p.to_string_lossy().to_string())
    } else {
        None
    };

    let now = now_ms();
    let profile = VoiceProfileRecord {
        profile_id: format!("vp_{}", uuid::Uuid::new_v4().simple()),
        account_id,
        channel_id,
        provider: "gemini".to_owned(),
        voice_id: resp.voice_id.clone(),
        display_name,
        mode,
        base_voice,
        design_prompt: Some(prompt),
        default_style,
        sample_path: sample_path.clone(),
        is_channel_default: set_as_default,
        created_at_ms: now,
        updated_at_ms: now,
    };
    let store = VoiceStudioStore::open().map_err(map_err)?;
    store.upsert_profile(&profile).map_err(map_err)?;

    Ok(json!({
        "ok": true,
        "profile": profile,
        "samplePath": sample_path,
    }))
}

pub fn handle_profile_set_default(params: &Value) -> RpcResult {
    let profile_id = params
        .get("profileId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ profileId requis.".to_owned()))?;
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    store
        .set_default_profile(&account_id, profile_id)
        .map_err(map_err)?;
    Ok(json!({ "ok": true, "profileId": profile_id }))
}

pub fn handle_profile_delete(params: &Value) -> RpcResult {
    let profile_id = params
        .get("profileId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ profileId requis.".to_owned()))?;
    let delete_remote = params
        .get("deleteRemote")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    if let Some(removed) = store
        .delete_profile(&account_id, profile_id)
        .map_err(map_err)?
        && delete_remote
        && removed.voice_id.starts_with("voice_")
        && let Some((api_key, _)) = keyring_store::resolve_gemini_api_key(&account_id)
    {
        let _ = gemini_client::delete_remote_voice(&api_key, &removed.voice_id);
    }
    Ok(json!({ "ok": true, "profileId": profile_id }))
}

pub fn handle_plan(params: &Value) -> RpcResult {
    let req: VoicePlanRequest = serde_json::from_value(params.clone())
        .map_err(|e| ("invalid_params", format!("Requête plan invalide : {e}")))?;
    let plan = voice_studio::estimate_generation_plan(&req).map_err(map_err)?;
    Ok(json!({ "ok": true, "plan": plan }))
}

pub fn handle_cancel(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let target = params
        .get("targetId")
        .or_else(|| params.get("sessionId"))
        .or_else(|| params.get("batchId"))
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ targetId requis.".to_owned()))?;
    let cancelled = queue::cancel_target(target);
    if !cancelled {
        return Err((
            "target_not_found",
            format!("Aucune prise ni lot vocal trouvé pour : {target}"),
        ));
    }
    events.push(PushEvent::new(
        "studio.audio.voice.sessions.changed",
        json!({ "cancelled": target }),
    ));
    Ok(json!({ "ok": true, "cancelled": true, "targetId": target }))
}

pub fn handle_sessions_list(params: &Value) -> RpcResult {
    let text = |key: &str| {
        params
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let flag = |key: &str| params.get(key).and_then(Value::as_bool).unwrap_or(false);
    let filter = SessionListFilter {
        project_id: text("projectId"),
        provider: text("provider"),
        batch_id: text("batchId"),
        pinned_only: flag("pinned"),
        uninserted_only: flag("uninserted"),
        search: text("search"),
        limit: params.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize,
        sort: text("sort"),
        review_status: text("reviewStatus"),
    };
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let sessions = store.list_sessions_filtered(&filter).map_err(map_err)?;
    let count = sessions.len();
    let sessions_json: Vec<Value> = sessions.into_iter().map(session_to_json).collect();
    Ok(json!({ "ok": true, "count": count, "sessions": sessions_json }))
}

pub fn handle_sessions_pin(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let session_id = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ sessionId requis.".to_owned()))?;
    let pinned = match params.get("pinned").and_then(Value::as_bool) {
        Some(value) => value,
        None => !params.get("unpin").and_then(Value::as_bool).unwrap_or(false),
    };
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let session = store.set_session_pinned(session_id, pinned).map_err(map_err)?;
    events.push(PushEvent::new(
        "studio.audio.voice.sessions.changed",
        json!({ "sessionId": session.session_id, "pinned": session.pinned }),
    ));
    Ok(json!({ "ok": true, "session": session }))
}

pub fn handle_sessions_review(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let session_id = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ sessionId requis.".to_owned()))?;
    let status = params
        .get("reviewStatus")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ reviewStatus requis.".to_owned()))?;
    let note = params.get("reviewNote").and_then(Value::as_str);
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let session = store
        .set_session_review(session_id, status, note)
        .map_err(map_err)?;
    events.push(PushEvent::new(
        governance_sync::SESSIONS_CHANGED_EVENT,
        governance_sync::session_event_payload(&session),
    ));
    if let Some(summary) = governance_sync::sync_review_to_decisions(&session, note) {
        events.push(PushEvent::new("autopilot.updated", summary));
    }
    Ok(json!({ "ok": true, "session": session_to_json(session) }))
}

const ROSTER_CHANGED_EVENT: &str = "studio.audio.voice.roster.changed";

fn resolve_channel_id(requested: Option<&str>) -> Result<String, (&'static str, String)> {
    requested
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .or_else(voice_studio::active_channel_id)
        .ok_or((
            "workspace_unavailable",
            "Aucune niche active : précise channelId.".to_owned(),
        ))
}

/// Casting complet d'une niche, forme commune à toutes les réponses `niche_voices.*`.
fn roster_json(
    store: &VoiceStudioStore,
    account_id: &str,
    channel_id: &str,
) -> RpcResult {
    let (primary, fallback): (Vec<_>, Vec<_>) = store
        .list_channel_presets(account_id, channel_id)
        .map_err(map_err)?
        .into_iter()
        .partition(|preset| preset.role == ROLE_PRIMARY);
    Ok(json!({
        "ok": true,
        "channelId": channel_id,
        "channelVoicePrimary": primary,
        "channelVoiceFallback": fallback.into_iter().next(),
        "channelVoiceMaxPrimary": CHANNEL_VOICE_MAX_PRIMARY,
    }))
}

fn push_roster_event(events: &mut Vec<PushEvent>, channel_id: &str) {
    events.push(PushEvent::new(
        ROSTER_CHANGED_EVENT,
        json!({ "channelId": channel_id }),
    ));
}

pub fn handle_niche_voices_list(params: &Value) -> RpcResult {
    let channel_id = resolve_channel_id(params.get("channelId").and_then(Value::as_str))?;
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    roster_json(&store, &account_id, &channel_id)
}

pub fn handle_niche_voices_save(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let account_id = voice_studio::active_account_id();
    let channel_id = resolve_channel_id(params.get("channelId").and_then(Value::as_str))?;
    let text = |key: &str| params.get(key).and_then(Value::as_str);
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let preset = match text("fromSessionId").filter(|id| !id.trim().is_empty()) {
        Some(session_id) => store.save_channel_preset_from_session(
            &account_id,
            &channel_id,
            session_id,
            params
                .get("makeDefault")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            text("replacePresetId"),
            text("label"),
            text("notes"),
        ),
        None => {
            let mut input: ChannelVoicePresetInput = serde_json::from_value(params.clone())
                .map_err(|e| ("invalid_params", format!("Voix de niche invalide : {e}")))?;
            input.account_id = account_id.clone();
            input.channel_id = channel_id.clone();
            store.save_channel_preset(&input)
        }
    }
    .map_err(map_err)?;
    push_roster_event(events, &channel_id);
    let mut res = roster_json(&store, &account_id, &channel_id)?;
    res["preset"] = json!(preset);
    Ok(res)
}

pub fn handle_niche_voices_set_rank(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let preset_id = params
        .get("presetId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ presetId requis.".to_owned()))?;
    let rank = params
        .get("rank")
        .and_then(Value::as_u64)
        .and_then(|rank| u32::try_from(rank).ok())
        .ok_or(("invalid_params", "Champ rank (1 à 5) requis.".to_owned()))?;
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let preset = store
        .set_preset_rank(&account_id, preset_id, rank)
        .map_err(map_err)?;
    push_roster_event(events, &preset.channel_id);
    let mut res = roster_json(&store, &account_id, &preset.channel_id)?;
    res["preset"] = json!(preset);
    Ok(res)
}

pub fn handle_niche_voices_delete(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let preset_id = params
        .get("presetId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ presetId requis.".to_owned()))?;
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let removed = store
        .delete_channel_preset(&account_id, preset_id)
        .map_err(map_err)?;
    push_roster_event(events, &removed.channel_id);
    let mut res = roster_json(&store, &account_id, &removed.channel_id)?;
    res["deletedPresetId"] = json!(removed.preset_id);
    Ok(res)
}

/// La timeline UI attend la composition complète : `composition.changed` seul ne la rafraîchit pas.
fn push_composition_events(events: &mut Vec<PushEvent>, project_id: &str, composition_id: &Value) {
    events.push(PushEvent::new(
        "composition.changed",
        json!({ "projectId": project_id, "compositionId": composition_id }),
    ));
    if let Some(id) = composition_id.as_str()
        && let Ok(store) = crate::editing_studio::StudioStore::open()
        && let Ok(list) = store.list_compositions(project_id)
        && let Some(composition) = list.into_iter().find(|c| c.composition_id == id)
    {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": composition }),
        ));
    }
}

pub fn handle_sessions_delete(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let ids: Vec<String> = params
        .get("sessionIds")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let res = retention::delete_sessions_now(&store, &ids).map_err(map_err)?;
    events.push(PushEvent::new(
        "studio.audio.voice.sessions.changed",
        json!({ "deleted": res["deletedSessionIds"] }),
    ));
    Ok(res)
}

pub fn handle_insert_candidates_batch(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mut req: VoiceBatchInsertRequest = serde_json::from_value(params.clone())
        .map_err(|e| ("invalid_params", format!("Requête insertion invalide : {e}")))?;
    if req.project_id.trim().is_empty() && !pid.is_empty() {
        req.project_id = pid.to_owned();
    }
    let res = pipeline::insert_candidates_batch(&req).map_err(map_err)?;
    push_composition_events(events, &req.project_id, &res["compositionId"]);
    Ok(res)
}

pub fn handle_preview_sample(params: &Value) -> RpcResult {
    let provider = VoiceProvider::parse(
        params
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or("gemini"),
    )
    .map_err(map_err)?;
    let voice_id = params
        .get("voiceId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ voiceId requis.".to_owned()))?;
    let model = params.get("model").and_then(Value::as_str);
    let preview = pipeline::preview_voice_sample(provider, voice_id, model).map_err(map_err)?;
    Ok(json!({ "ok": true, "preview": preview }))
}

pub fn handle_retention_get() -> RpcResult {
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let policy = store.get_retention_policy(&account_id).map_err(map_err)?;
    let stats = retention::storage_stats(&store).map_err(map_err)?;
    Ok(json!({ "ok": true, "policy": policy, "stats": stats }))
}

pub fn handle_retention_set(params: &Value) -> RpcResult {
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let mut policy = store.get_retention_policy(&account_id).map_err(map_err)?;
    if let Some(mode) = params.get("mode").and_then(Value::as_str) {
        if mode != "manual" && mode != "auto" {
            return Err((
                "invalid_params",
                "Le mode doit être manual ou auto.".to_owned(),
            ));
        }
        policy.mode = mode.to_owned();
    }
    if let Some(days) = params.get("retentionDays").and_then(Value::as_u64) {
        policy.retention_days = days as u32;
    }
    if let Some(max) = params.get("maxTakesPerProject").and_then(Value::as_u64) {
        policy.max_takes_per_project = max as u32;
    }
    if let Some(value) = params.get("protectPinned").and_then(Value::as_bool) {
        policy.protect_pinned = value;
    }
    if let Some(value) = params.get("protectInserted").and_then(Value::as_bool) {
        policy.protect_inserted = value;
    }
    policy.account_id = account_id;
    policy.updated_at_ms = now_ms();
    let policy = policy.normalized();
    store.upsert_retention_policy(&policy).map_err(map_err)?;
    Ok(json!({ "ok": true, "policy": policy }))
}

pub fn handle_retention_cleanup(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let apply = params.get("apply").and_then(Value::as_bool).unwrap_or(false);
    let account_id = voice_studio::active_account_id();
    let store = VoiceStudioStore::open().map_err(map_err)?;
    let policy = store.get_retention_policy(&account_id).map_err(map_err)?;
    let report = retention::run_cleanup(&store, &policy, !apply).map_err(map_err)?;
    if apply {
        events.push(PushEvent::new(
            "studio.audio.voice.sessions.changed",
            json!({ "deleted": report.deleted_session_ids }),
        ));
    }
    Ok(json!({ "ok": true, "report": report }))
}

pub fn handle_insert_candidate(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let project_id = params
        .get("projectId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(pid);
    let composition_id = params.get("compositionId").and_then(Value::as_str);
    let session_id = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ sessionId requis.".to_owned()))?;
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0);

    let res = pipeline::insert_candidate_clip(project_id, composition_id, session_id, start_us)
        .map_err(map_err)?;
    push_composition_events(events, project_id, &res["compositionId"]);
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(path: Option<String>) -> VoiceSessionRecord {
        VoiceSessionRecord {
            session_id: "vs_test".to_owned(),
            project_id: "proj_test".to_owned(),
            composition_id: "comp_test".to_owned(),
            provider: "edge_tts".to_owned(),
            model: "edge".to_owned(),
            voice_id: "fr-FR-RemyMultilingualNeural".to_owned(),
            style: None,
            status: "completed".to_owned(),
            total_chunks: 1,
            completed_chunks: 1,
            chunks_json: r#"[{"text":"Bonjour"}]"#.to_owned(),
            options_json: "{}".to_owned(),
            output_wav_path: path,
            duration_sec: Some(1.0),
            measured_lufs: Some(-14.0),
            true_peak_db: Some(-1.5),
            last_error: None,
            created_at_ms: 0,
            updated_at_ms: 0,
            batch_id: None,
            purpose: "audition".to_owned(),
            pinned: false,
            inserted_count: 0,
            fingerprint: None,
            display_label: None,
            review_status: "inbox".to_owned(),
            review_note: String::new(),
        }
    }

    #[test]
    fn session_to_json_reports_real_output_file_existence() {
        let dir =
            std::env::temp_dir().join(format!("tc_voice_exists_{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let existing = dir.join("final_voice.wav");
        std::fs::write(&existing, b"RIFF").unwrap();
        let missing = dir.join("missing.wav");

        let ok_json = session_to_json(sample_record(Some(existing.to_string_lossy().into_owned())));
        assert_eq!(ok_json["outputFileExists"], json!(true));
        assert_eq!(ok_json["sourceText"], json!("Bonjour"));

        let missing_json =
            session_to_json(sample_record(Some(missing.to_string_lossy().into_owned())));
        assert_eq!(missing_json["outputFileExists"], json!(false));

        let empty_json = session_to_json(sample_record(None));
        assert_eq!(empty_json["outputFileExists"], json!(false));

        let mut duo = sample_record(Some(existing.to_string_lossy().into_owned()));
        duo.voice_id = "Charon".to_owned();
        duo.display_label = Some("Charon".to_owned());
        duo.options_json = r#"{"mode":"duo","secondaryVoiceId":"Puck","pacingMs":4000,"trimSilencesMs":0,"normalizeLufs":true}"#.to_owned();
        let duo_json = session_to_json(duo);
        assert_eq!(duo_json["mode"], json!("duo"));
        assert_eq!(duo_json["secondaryVoiceId"], json!("Puck"));
        assert_eq!(duo_json["displayLabel"], json!("Charon / Puck"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
