//! Pont RPC UI v2 pour Voice Studio 0 € (`studio.audio.voice.*`).

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::editing_studio::voice_studio::{
    self, GEMINI_STUDIO_VOICES, STYLE_PRESETS, VoiceError,
    edge_runner,
    gemini_client::{self, GeminiVoiceDesignRequest},
    keyring_store,
    pipeline::{self, VoiceGenerateRequest},
    store::{VoiceProfileRecord, VoiceStudioStore, now_ms, voice_studio_media_root},
};
use serde_json::{Value, json};

type RpcResult = Result<Value, (&'static str, String)>;

fn map_err(err: VoiceError) -> (&'static str, String) {
    (err.code, err.message)
}

pub fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    let res = match method {
        "studio.audio.voice.status" => handle_status(),
        "studio.audio.voice.api_key.save" => handle_api_key_save(params),
        "studio.audio.voice.api_key.delete" => handle_api_key_delete(),
        "studio.audio.voice.catalog" => handle_catalog(params),
        "studio.audio.voice.design" => handle_design(params),
        "studio.audio.voice.profile.set_default" => handle_profile_set_default(params),
        "studio.audio.voice.profile.delete" => handle_profile_delete(params),
        "studio.audio.voice.generate" => handle_generate(pid, params, context, events),
        "studio.audio.voice.session.resume" => handle_session_resume(params, context, events),
        "studio.audio.voice.insert_candidate" => handle_insert_candidate(pid, params, events),
        _ => return None,
    };
    Some(res)
}

pub fn handle_status() -> RpcResult {
    let mut summary = voice_studio::status_summary_json();
    let mut recent_sessions = Vec::new();
    if let Ok(store) = VoiceStudioStore::open()
        && let Ok(mut sessions) = store.list_recent_sessions(8)
    {
        for session in &mut sessions {
            if session.status == "completed"
                && pipeline::ensure_session_preview_in_media_root(session)
            {
                let _ = store.upsert_session(session);
            }
        }
        recent_sessions = sessions;
    }
    summary["recentSessions"] = json!(recent_sessions);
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

fn handle_generate(
    pid: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mut req: VoiceGenerateRequest = serde_json::from_value(params.clone())
        .map_err(|e| ("invalid_params", format!("Requête génération invalide : {e}")))?;
    if req.project_id.as_deref().unwrap_or("").is_empty() && !pid.is_empty() {
        req.project_id = Some(pid.to_owned());
    }
    if req.user_authorization.is_none() {
        req.user_authorization = Some("demande-explicite".to_owned());
    }

    let prepared = pipeline::prepare_generation_session(&req).map_err(map_err)?;
    let session_id = prepared.session_id.clone();
    let total_chunks = prepared.total_chunks.max(1);
    let event_hub = context.hub.clone();

    events.push(PushEvent::new(
        "studio.audio.voice.progress",
        json!({
            "sessionId": session_id,
            "current": 0,
            "total": total_chunks,
            "stage": "started"
        }),
    ));

    let thread_session_id = session_id.clone();
    std::thread::spawn(move || {
        let res = pipeline::run_prepared_session(&thread_session_id, |current, total, stage| {
            if let Some(hub) = event_hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "studio.audio.voice.progress",
                    json!({
                        "sessionId": thread_session_id,
                        "current": current,
                        "total": total,
                        "stage": stage
                    }),
                ));
            }
        });
        if let Some(hub) = event_hub.as_ref() {
            match res {
                Ok(result) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": true,
                            "sessionId": result.session_id,
                            "result": result
                        }),
                    ));
                }
                Err(err) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": false,
                            "sessionId": thread_session_id,
                            "error": { "code": err.code, "message": err.message }
                        }),
                    ));
                }
            }
        }
    });

    Ok(json!({
        "accepted": true,
        "sessionId": session_id,
        "totalChunks": total_chunks,
    }))
}

fn handle_session_resume(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let session_id = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ sessionId requis.".to_owned()))?
        .to_owned();
    let prepared = pipeline::prepare_resume_session(&session_id).map_err(map_err)?;
    let total_chunks = prepared.total_chunks.max(1);
    let event_hub = context.hub.clone();

    events.push(PushEvent::new(
        "studio.audio.voice.progress",
        json!({
            "sessionId": session_id,
            "current": prepared.completed_chunks,
            "total": total_chunks,
            "stage": "resuming"
        }),
    ));

    let thread_session_id = session_id.clone();
    std::thread::spawn(move || {
        let res = pipeline::run_prepared_session(&thread_session_id, |current, total, stage| {
            if let Some(hub) = event_hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "studio.audio.voice.progress",
                    json!({
                        "sessionId": thread_session_id,
                        "current": current,
                        "total": total,
                        "stage": stage
                    }),
                ));
            }
        });
        if let Some(hub) = event_hub.as_ref() {
            match res {
                Ok(result) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": true,
                            "sessionId": result.session_id,
                            "result": result
                        }),
                    ));
                }
                Err(err) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": false,
                            "sessionId": thread_session_id,
                            "error": { "code": err.code, "message": err.message }
                        }),
                    ));
                }
            }
        }
    });

    Ok(json!({
        "accepted": true,
        "sessionId": session_id,
        "totalChunks": total_chunks,
        "completedChunks": prepared.completed_chunks,
    }))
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
    events.push(PushEvent::new(
        "composition.changed",
        json!({ "projectId": project_id, "compositionId": res["compositionId"] }),
    ));
    Ok(res)
}
