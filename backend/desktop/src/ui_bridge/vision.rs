//! Handlers RPC dédiés au moteur de visionnage vidéo Cloud (`vision.*`),
//! en parité 1:1 avec `agent_cli/vision.rs` et `catalog_cli_vision.rs`.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::vision_missions::batch_queue::{
    open_mission_attachments_folder, plan_ready_chat_batches, reserve_and_build_next_chat_batch,
};
use crate::vision_missions::contract::{
    MissionKind, MissionState, MissionVideoRef, SourceKind, TargetKind,
};
use crate::vision_missions::facts::extract_composition_facts;
use crate::vision_missions::inbox_watcher::{
    InboxPollReport, check_vision_inbox_now, ingest_dropped_file,
};
use crate::vision_missions::niche_cache::compute_niche_freshness;
use crate::vision_missions::outbox::{
    OutboxPushRequest, outbox_status, purge_all_outbox_binaries, purge_project_outbox_binaries,
    push_mission_to_outbox,
};
use crate::vision_missions::policy::{
    VisionPolicyPatch, resolve_effective_policy, update_policy_scope,
};
use crate::vision_missions::preview::{
    VISION_CONTROL_BAR_HEIGHT_PX, VISION_PREVIEW_SHORT_SIDE_PX,
    render_vision_preview_for_composition, render_vision_preview_with_resolution,
    render_vision_preview_with_resolution_observed,
};
use crate::vision_missions::runner::{
    apply_accepted_report, run_mission_with_api, run_mission_with_api_observed,
};
use crate::vision_missions::store::{EnsureMissionRequest, VisionMissionStore};
use crate::vision_missions::{default_reports_dir, ensure_workspace_unlocked, sha256_hex};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

pub fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("vision.") {
        return None;
    }
    let mut store = match VisionMissionStore::open() {
        Ok(s) => s,
        Err(err) => return Some(Err((err.code, err.message))),
    };

    let result = match method {
        "vision.list" => handle_list(&mut store, params),
        "vision.ensure" => handle_ensure(&mut store, params, context, events),
        "vision.show" => handle_show(&store, params),
        "vision.run" => handle_run(&mut store, params, context, events),
        "vision.copy_batch" => handle_copy_batch(&mut store, params, events),
        "vision.release" => handle_release(&mut store, params, events),
        "vision.attach_mp4" => handle_attach_mp4(&mut store, params, events),
        "vision.pick_attach_mp4" => handle_pick_attach_mp4(&mut store, params, events),
        "vision.open_attachments" => handle_open_attachments(&store, params),
        "vision.import" => handle_import(&mut store, params, events),
        "vision.drop_report" => handle_drop_report(&mut store, params, events),
        "vision.apply" => handle_apply(&mut store, params, events),
        "vision.poll_inbox" => handle_poll_inbox(&mut store, params, events),
        "vision.policy.get" => handle_policy_get(&store, params),
        "vision.policy.set" => handle_policy_set(&mut store, params, events),
        "vision.cache_status" => handle_cache_status(&store, params),
        "vision.audit_project" => handle_audit_project(&mut store, params, context, events),
        "vision.audit_niche" => handle_audit_niche(&mut store, params, context, events),
        "vision.outbox.push" => handle_outbox_push(&mut store, params, context, events),
        "vision.outbox.status" => handle_outbox_status(&store, params),
        "vision.outbox.purge" => handle_outbox_purge(&mut store, params, context, events),
        _ => Err(("unknown_method", format!("Méthode vision inconnue : {method}"))),
    };
    Some(result)
}

fn handle_list(store: &mut VisionMissionStore, params: &Value) -> RpcResult {
    let _ = store.expire_stale_reservations(crate::vision_missions::now_ms());
    let state = params
        .get("state")
        .and_then(Value::as_str)
        .and_then(MissionState::parse);
    let project_id = params.get("projectId").and_then(Value::as_str);
    let channel_id = params.get("channelId").and_then(Value::as_str);
    let missions = store
        .list_missions(state, project_id, channel_id)
        .map_err(vision_err)?;
    let ready: Vec<_> = missions
        .iter()
        .filter(|m| m.state == MissionState::ReadyChat)
        .cloned()
        .collect();
    let ready_batches = plan_ready_chat_batches(&ready);
    let policy = resolve_effective_policy(&store.database, project_id, None).map_err(vision_err)?;
    let drive_connected = is_drive_connected(&store.database);
    Ok(json!({
        "missions": missions,
        "readyBatches": ready_batches,
        "policy": policy,
        "driveConnected": drive_connected,
    }))
}

fn handle_ensure(
    store: &mut VisionMissionStore,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let payload = params.get("request").unwrap_or(params);
    let mut req: EnsureMissionRequest = serde_json::from_value(payload.clone())
        .map_err(|e| ("invalid_params", format!("Requête vision.ensure invalide : {e}")))?;
    if req.account_id.trim().is_empty() {
        req.account_id = active_account_id();
    }
    if req.project_id.trim().is_empty() && req.target_kind == TargetKind::Project {
        let (pid, fid) = context.active_project_and_folder();
        req.project_id = pid;
        if req.project_folder_id.trim().is_empty() {
            req.project_folder_id = fid;
        }
    }
    let run_api = params
        .get("runApi")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let mission = store.ensure_mission(req).map_err(vision_err)?;
    emit_queue_changed(events, &mission.mission_id);
    if run_api && mission.state == MissionState::Queued {
        return start_api_run(store, &mission.mission_id, context, events);
    }
    to_json(mission)
}

fn handle_show(store: &VisionMissionStore, params: &Value) -> RpcResult {
    let mission_id = req_str(params, &["missionId", "mission_id"])?;
    let video_ref = params.get("videoRef").and_then(Value::as_str);
    let section = params
        .get("section")
        .and_then(Value::as_str)
        .unwrap_or("summary");
    let from_ms = params.get("fromMs").and_then(Value::as_i64);
    let to_ms = params.get("toMs").and_then(Value::as_i64);
    store
        .show_section(&mission_id, video_ref, section, from_ms, to_ms)
        .map_err(vision_err)
}

fn handle_run(
    store: &mut VisionMissionStore,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mission_id = req_str(params, &["missionId", "mission_id"])?;
    start_api_run(store, &mission_id, context, events)
}

/// Plusieurs vidéos lues passe après passe prennent des minutes : le travail continue en
/// arrière-plan et l'écran suit l'avancement par événements.
fn start_api_run(
    store: &mut VisionMissionStore,
    mission_id: &str,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let Some(hub) = context.hub.as_ref().map(Arc::clone) else {
        let out = run_mission_with_api(store, mission_id, default_reports_dir().as_deref())
            .map_err(vision_err)?;
        emit_queue_changed(events, mission_id);
        return to_json(out);
    };
    let mission = store
        .get_mission(mission_id)
        .map_err(vision_err)?
        .ok_or_else(|| ("not_found", format!("Mission `{mission_id}` inconnue.")))?;
    let id = mission_id.to_owned();
    std::thread::Builder::new()
        .name("vision-api-run".to_owned())
        .spawn(move || {
            let changed = |message: Option<&str>| {
                hub.broadcast(&PushEvent::new(
                    "vision.queue.changed",
                    json!({ "missionId": id, "message": message }),
                ));
            };
            let result = VisionMissionStore::open().and_then(|mut store| {
                run_mission_with_api_observed(
                    &mut store,
                    &id,
                    default_reports_dir().as_deref(),
                    &mut || changed(None),
                )
            });
            match result {
                Ok(out) => {
                    changed(Some(&out.message));
                    if is_report_ready(out.mission.state) && out.passes_received > 0 {
                        hub.broadcast(&report_ready_event(&id));
                    }
                }
                Err(error) => changed(Some(&error.message)),
            }
        })
        .map_err(|e| ("io_error", format!("Lancement du visionnage impossible : {e}")))?;
    emit_queue_changed(events, mission_id);
    Ok(json!({
        "started": true,
        "mission": mission,
        "message": "Visionnage lancé en arrière-plan : la file se met à jour toute seule.",
    }))
}

fn is_report_ready(state: MissionState) -> bool {
    matches!(
        state,
        MissionState::Accepted | MissionState::WaitingHuman | MissionState::Applied
    )
}

fn report_ready_event(mission_id: &str) -> PushEvent {
    PushEvent::new("vision.report_ready", json!({ "missionId": mission_id }))
}

/// Prévient l'écran de chaque mission touchée, y compris celles qui restent incomplètes.
pub(super) fn inbox_events(report: &InboxPollReport) -> Vec<PushEvent> {
    let changed = report
        .updated_mission_ids
        .iter()
        .map(|id| PushEvent::new("vision.queue.changed", json!({ "missionId": id })));
    let ready = report.accepted_mission_ids.iter().map(|id| report_ready_event(id));
    changed.chain(ready).collect()
}

fn handle_copy_batch(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let explicit: Option<Vec<String>> = params
        .get("missionIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty());
    let batch =
        reserve_and_build_next_chat_batch(store, explicit.as_deref()).map_err(vision_err)?;
    for id in &batch.mission_ids {
        emit_queue_changed(events, id);
    }
    to_json(batch)
}

fn handle_release(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mission_id = req_str(params, &["missionId", "mission_id"])?;
    let return_to_api = params
        .get("returnToApi")
        .or_else(|| params.get("return_to_api"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let released = store
        .release_chat_reservation(&mission_id, return_to_api)
        .map_err(vision_err)?;
    emit_queue_changed(events, &mission_id);
    Ok(json!({
        "missionId": mission_id,
        "released": released,
        "returnToApi": return_to_api,
    }))
}

fn handle_attach_mp4(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let source_url = req_str(params, &["sourceUrl", "source_url"])?;
    let local_path = req_str(params, &["localPath", "local_path"])?;
    let duration_ms = params
        .get("durationMs")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let bytes = std::fs::read(&local_path)
        .map_err(|e| ("io_error", format!("MP4 introuvable ({local_path}) : {e}")))?;
    let sha = sha256_hex(&bytes);
    let (asset, promoted) = store
        .attach_asset(&source_url, &local_path, duration_ms, &sha)
        .map_err(vision_err)?;
    emit_queue_changed(events, &asset.asset_id);
    Ok(json!({ "asset": asset, "promotedMissions": promoted }))
}

fn handle_pick_attach_mp4(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let source_url = req_str(params, &["sourceUrl", "source_url"])?;
    let selected = rfd::FileDialog::new()
        .set_title("Associer un MP4 local à la référence")
        .add_filter("Vidéos MP4 / MOV / WEBM", &["mp4", "mov", "mkv", "webm", "m4v"])
        .pick_file()
        .ok_or(("cancelled", "Sélection annulée.".to_owned()))?;
    let path_str = selected.to_string_lossy().into_owned();
    let bytes = std::fs::read(&selected)
        .map_err(|e| ("io_error", format!("Lecture MP4 impossible : {e}")))?;
    let sha = sha256_hex(&bytes);
    let (asset, promoted) = store
        .attach_asset(&source_url, &path_str, 0, &sha)
        .map_err(vision_err)?;
    emit_queue_changed(events, &asset.asset_id);
    Ok(json!({ "asset": asset, "promotedMissions": promoted }))
}

fn handle_open_attachments(store: &VisionMissionStore, params: &Value) -> RpcResult {
    let mission_id = req_str(params, &["missionId", "mission_id"])?;
    let mission = store
        .get_mission(&mission_id)
        .map_err(vision_err)?
        .ok_or_else(|| ("not_found", format!("Mission `{mission_id}` inconnue.")))?;
    let opened = open_mission_attachments_folder(&mission).map_err(vision_err)?;
    Ok(json!({ "folder": opened }))
}

fn handle_import(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let raw_json = req_str(params, &["rawJson", "raw_json", "json"])?;
    let out = store
        .ingest_report_part(&raw_json, default_reports_dir().as_deref())
        .map_err(vision_err)?;
    emit_queue_changed(events, &out.mission.mission_id);
    if out.mission.state == MissionState::Accepted {
        events.push(report_ready_event(&out.mission.mission_id));
    }
    to_json(out)
}

/// Dépôt de secours (affiché uniquement lorsque Google Drive est déconnecté) :
/// accepte un `.json` ou `.zip` déposé sur la ligne.
fn handle_drop_report(
    store: &mut VisionMissionStore,
    _params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let selected = rfd::FileDialog::new()
        .set_title("Déposer un rapport Vision (.json ou .zip)")
        .add_filter("Rapports Vision", &["json", "zip"])
        .pick_file()
        .ok_or(("cancelled", "Sélection annulée.".to_owned()))?;
    let file_name = selected
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("report.json")
        .to_owned();
    let bytes = std::fs::read(&selected)
        .map_err(|e| ("io_error", format!("Lecture fichier impossible : {e}")))?;
    let report = ingest_dropped_file(store, &file_name, &bytes, default_reports_dir().as_deref())
        .map_err(vision_err)?;
    events.extend(inbox_events(&report));
    to_json(report)
}

/// Clic « Appliquer » : c'est l'accord de l'utilisateur, donc `manual_approval = true`.
fn handle_apply(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mission_id = req_str(params, &["missionId", "mission_id"])?;
    ensure_workspace_unlocked().map_err(vision_err)?;
    let out = apply_accepted_report(store, &mission_id, true).map_err(vision_err)?;
    emit_queue_changed(events, &out.mission_id);
    to_json(out)
}

fn handle_poll_inbox(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let force = params
        .get("force")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let report = check_vision_inbox_now(store, default_reports_dir().as_deref(), force)
        .map_err(vision_err)?;
    events.extend(inbox_events(&report));
    to_json(report)
}

fn handle_policy_get(store: &VisionMissionStore, params: &Value) -> RpcResult {
    let project_id = params.get("projectId").and_then(Value::as_str);
    let mission_id = params.get("missionId").and_then(Value::as_str);
    let policy =
        resolve_effective_policy(&store.database, project_id, mission_id).map_err(vision_err)?;
    to_json(policy)
}

fn handle_policy_set(
    store: &mut VisionMissionStore,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let scope = params
        .get("scope")
        .and_then(Value::as_str)
        .unwrap_or("global");
    let scope_id = params
        .get("scopeId")
        .or_else(|| params.get("projectId"))
        .or_else(|| params.get("missionId"))
        .and_then(Value::as_str);
    let patch_val = params.get("patch").unwrap_or(params);
    let patch: VisionPolicyPatch = serde_json::from_value(patch_val.clone())
        .map_err(|e| ("invalid_params", format!("Patch vision_policy_v1 invalide : {e}")))?;
    ensure_workspace_unlocked().map_err(vision_err)?;
    let eff = update_policy_scope(&mut store.database, scope, scope_id, &patch)
        .map_err(vision_err)?;
    events.push(PushEvent::new("vision.queue.changed", json!({ "policy": eff })));
    to_json(eff)
}

fn handle_cache_status(store: &VisionMissionStore, params: &Value) -> RpcResult {
    let channel_id = params
        .get("channelId")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(active_channel_id)
        .ok_or_else(|| ("invalid_params", "channelId requis.".to_owned()))?;
    let status = compute_niche_freshness(&store.database, &channel_id).map_err(vision_err)?;
    to_json(status)
}

fn handle_audit_project(
    store: &mut VisionMissionStore,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let (active_pid, active_fid) = context.active_project_and_folder();
    let project_id = params
        .get("projectId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&active_pid)
        .to_owned();
    if project_id.is_empty() {
        return Err(("no_active_project", "Sélectionne d'abord un projet actif.".to_owned()));
    }
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let kind_raw = params
        .get("missionKind")
        .and_then(Value::as_str)
        .unwrap_or("final_ab_audit");
    let mission_kind = MissionKind::parse(kind_raw).unwrap_or(MissionKind::FinalAbAudit);
    let range_us = if mission_kind == MissionKind::Hook30sGate {
        Some((0_i64, 30_000_000_i64))
    } else {
        None
    };

    let channel_id = active_channel_id().unwrap_or_else(|| "default".to_owned());
    let account_id = active_account_id();
    let stem = if mission_kind == MissionKind::Hook30sGate {
        "hook_30s"
    } else {
        "full_preview"
    };
    let preview_dir = crate::desktop_data::root()
        .map_err(|e| ("io_error", e))?
        .join("vision-previews")
        .join(&project_id);
    let preview_hint = format!("{project_id}_{stem}");
    let preview = render_vision_preview_for_composition(
        &preview_hint,
        &project_id,
        composition_id,
        range_us,
        &preview_dir,
        stem,
    )
    .map_err(|e| ("preview_render_error", e))?;

    let studio = crate::editing_studio::StudioStore::open().map_err(|e| ("studio_error", e))?;
    let comp = studio
        .list_compositions(&project_id)
        .map_err(|e| ("studio_error", e))?
        .into_iter()
        .find(|c| composition_id.is_none_or(|id| c.composition_id == id))
        .ok_or_else(|| ("not_found", "Composition active introuvable.".to_owned()))?;
    let mut facts = extract_composition_facts(
        &preview_hint,
        &format!("rev{}", comp.revision),
        &comp,
        range_us.map(|(s, e)| (s / 1_000, e / 1_000)),
    );
    facts.control_codes = preview.control_codes.clone();

    let req = EnsureMissionRequest {
        account_id,
        channel_id,
        project_id: project_id.clone(),
        project_folder_id: active_fid,
        target_kind: TargetKind::Project,
        mission_kind,
        title: if mission_kind == MissionKind::Hook30sGate {
            format!("Audit Hook 0–30 s · {}", comp.name)
        } else {
            format!("Audit Vidéo Complet A/B · {}", comp.name)
        },
        source_fingerprint: preview.sha256.clone(),
        videos: vec![MissionVideoRef {
            video_ref: stem.to_owned(),
            source_kind: SourceKind::CompositionPreview,
            label: format!("{} ({}s · 360p)", comp.name, preview.duration_ms / 1_000),
            creator_id: None,
            creator_title: None,
            url: None,
            local_path: Some(preview.mp4_path.clone()),
            duration_ms: preview.duration_ms,
            is_our_video: true,
            // La bande de contrôle ne compte pas : un montage carré n'est pas vertical.
            is_vertical_short: preview.height - VISION_CONTROL_BAR_HEIGHT_PX > preview.width,
        }],
        facts: Some(facts),
    };
    let mission = store.ensure_mission(req).map_err(vision_err)?;
    emit_queue_changed(events, &mission.mission_id);
    start_api_run(store, &mission.mission_id, context, events)
}

fn handle_audit_niche(
    store: &mut VisionMissionStore,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let channel_id = params
        .get("channelId")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(active_channel_id)
        .ok_or_else(|| ("invalid_params", "channelId requis.".to_owned()))?;
    let radar = crate::creators_radar::store::CreatorsRadarStore::open()
        .map_err(|e| (e.code, e.message))?;
    let prefer_faceless =
        crate::creators_radar::resolve_prefer_faceless_for_channel(Some(&channel_id));
    let pack = crate::creators_radar::select_niche_reference_pack_with_options(
        &radar,
        &channel_id,
        3,
        90,
        240,
        prefer_faceless,
    )
    .map_err(|e| (e.code, e.message))?;
    if pack.videos.is_empty() {
        return Err((
            "no_references",
            "Aucune vidéo de référence récente trouvée dans le Hub Créateurs pour cette niche."
                .to_owned(),
        ));
    }
    let videos: Vec<MissionVideoRef> = pack
        .videos
        .iter()
        .map(|v| MissionVideoRef {
            video_ref: format!("yt_{}", v.youtube_video_id),
            source_kind: SourceKind::YoutubePublic,
            label: format!("{} — {}", v.creator_title, v.title),
            creator_id: v.creator_id.clone(),
            creator_title: Some(v.creator_title.clone()),
            url: Some(v.video_url.clone()),
            local_path: None,
            duration_ms: i64::from(v.duration_sec) * 1_000,
            is_our_video: false,
            is_vertical_short: false,
        })
        .collect();
    let fp = videos
        .iter()
        .map(|v| v.video_ref.as_str())
        .collect::<Vec<_>>()
        .join("+");
    let mission = store
        .ensure_mission(EnsureMissionRequest {
            account_id: active_account_id(),
            channel_id: channel_id.clone(),
            project_id: String::new(),
            project_folder_id: String::new(),
            target_kind: TargetKind::Niche,
            mission_kind: MissionKind::NicheInspiration,
            title: format!("Inspiration Niche · {} ({} réf.)", pack.channel_name, videos.len()),
            source_fingerprint: fp,
            videos,
            facts: None,
        })
        .map_err(vision_err)?;
    emit_queue_changed(events, &mission.mission_id);
    start_api_run(store, &mission.mission_id, context, events)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OutboxJobSnapshot {
    job_id: String,
    project_id: String,
    composition_id: Option<String>,
    composition_name: String,
    resolution: u32,
    running: bool,
    stage: String,
    progress: f32,
    message: String,
    project_slot: Option<String>,
    total_binary_bytes: Option<u64>,
    deduplicated: bool,
    evicted_projects: Vec<String>,
    error: Option<String>,
}

#[derive(Default)]
struct OutboxJobRuntime {
    current: Option<OutboxJobSnapshot>,
    cancel: Option<Arc<AtomicBool>>,
}

static OUTBOX_JOB_RUNTIME: OnceLock<Mutex<OutboxJobRuntime>> = OnceLock::new();

fn outbox_job_runtime() -> &'static Mutex<OutboxJobRuntime> {
    OUTBOX_JOB_RUNTIME.get_or_init(|| Mutex::new(OutboxJobRuntime::default()))
}

fn current_outbox_job_snapshot() -> Option<OutboxJobSnapshot> {
    outbox_job_runtime()
        .lock()
        .ok()
        .and_then(|guard| guard.current.clone())
}

fn store_outbox_job_snapshot(snapshot: &OutboxJobSnapshot, clear_cancel: bool) {
    if let Ok(mut guard) = outbox_job_runtime().lock() {
        guard.current = Some(snapshot.clone());
        if clear_cancel {
            guard.cancel = None;
        }
    }
}

fn cancel_requested(params: &Value) -> bool {
    params
        .get("cancel")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn cancel_active_outbox_job() -> Option<OutboxJobSnapshot> {
    let mut guard = outbox_job_runtime().lock().ok()?;
    if let Some(flag) = guard.cancel.as_ref() {
        flag.store(true, Ordering::SeqCst);
    }
    if let Some(cur) = guard.current.as_mut()
        && cur.running
    {
        cur.running = false;
        cur.stage = "cancelled".to_owned();
        cur.progress = 0.0;
        cur.message = format!("Envoi Cloud annulé pour « {} ».", cur.composition_name);
        cur.error = None;
        let snap = cur.clone();
        guard.cancel = None;
        return Some(snap);
    }
    None
}

fn resolve_outbox_composition_name(project_id: &str, composition_id: Option<&str>) -> String {
    if project_id.is_empty() {
        return "Chronologie active".to_owned();
    }
    crate::editing_studio::StudioStore::open()
        .ok()
        .and_then(|studio| studio.list_compositions(project_id).ok())
        .and_then(|comps| {
            comps
                .into_iter()
                .find(|c| composition_id.is_none_or(|id| c.composition_id == id))
        })
        .map(|c| c.name)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Chronologie active".to_owned())
}

fn handle_outbox_push(
    store: &mut VisionMissionStore,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let (active_pid, active_fid) = context.active_project_and_folder();
    let explicit_mission_id = params
        .get("missionId")
        .or_else(|| params.get("mission_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let project_id = params
        .get("projectId")
        .or_else(|| params.get("project_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&active_pid)
        .to_owned();
    let composition_id = params
        .get("compositionId")
        .or_else(|| params.get("composition_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let resolution = params
        .get("resolution")
        .and_then(Value::as_u64)
        .map(|v| v as u32)
        .unwrap_or(VISION_PREVIEW_SHORT_SIDE_PX);
    let include_storyboard = params
        .get("includeStoryboard")
        .or_else(|| params.get("include_storyboard"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let force = params.get("force").and_then(Value::as_bool).unwrap_or(false);
    let storyboard_zip_path = params
        .get("storyboardZipPath")
        .or_else(|| params.get("storyboard_zip_path"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let kind_raw = params
        .get("missionKind")
        .and_then(Value::as_str)
        .unwrap_or("final_ab_audit")
        .to_owned();

    if explicit_mission_id.is_none() && project_id.is_empty() {
        return Err((
            "no_active_project",
            "Sélectionne d'abord un projet actif ou fournis missionId.".to_owned(),
        ));
    }

    // Mode bureau avec pont temps réel : exécution en arrière-plan pour ne jamais bloquer le pont RPC.
    if let Some(hub) = context.hub.as_ref().map(Arc::clone) {
        let composition_name =
            resolve_outbox_composition_name(&project_id, composition_id.as_deref());
        let cancel = Arc::new(AtomicBool::new(false));
        let initial_job = OutboxJobSnapshot {
            job_id: format!("outbox_{}", crate::vision_missions::now_ms()),
            project_id: project_id.clone(),
            composition_id: composition_id.clone(),
            composition_name: composition_name.clone(),
            resolution,
            running: true,
            stage: "queued".to_owned(),
            progress: 0.02,
            message: format!("Préparation de « {composition_name} » ({resolution}p)…"),
            project_slot: None,
            total_binary_bytes: None,
            deduplicated: false,
            evicted_projects: Vec::new(),
            error: None,
        };

        {
            let mut guard = outbox_job_runtime()
                .lock()
                .map_err(|_| ("internal_error", "Verrou job outbox indisponible.".to_owned()))?;
            if let Some(cur) = guard.current.as_ref()
                && cur.running
            {
                let pct = (cur.progress * 100.0).round() as u32;
                return Err((
                    "busy",
                    format!(
                        "Un envoi Cloud est déjà en cours pour « {} » ({pct} %).",
                        cur.composition_name
                    ),
                ));
            }
            guard.current = Some(initial_job.clone());
            guard.cancel = Some(Arc::clone(&cancel));
        }

        events.push(PushEvent::new(
            "vision.queue.changed",
            json!({ "outboxJob": initial_job }),
        ));

        let job_for_thread = initial_job.clone();
        std::thread::Builder::new()
            .name("vision-outbox-push".to_owned())
            .spawn(move || {
                let mut job = job_for_thread;
                let emit = |j: &OutboxJobSnapshot, mission_id: Option<&str>, clear_cancel: bool| {
                    store_outbox_job_snapshot(j, clear_cancel);
                    hub.broadcast(&PushEvent::new(
                        "vision.queue.changed",
                        json!({
                            "missionId": mission_id,
                            "outboxJob": j,
                        }),
                    ));
                };

                let run = (|| -> Result<(String, crate::vision_missions::outbox::OutboxPushReceipt), String> {
                    let mut bg_store = VisionMissionStore::open().map_err(|e| e.message)?;
                    let mission_id = if let Some(mid) = explicit_mission_id {
                        mid
                    } else {
                        let mission_kind =
                            MissionKind::parse(&kind_raw).unwrap_or(MissionKind::FinalAbAudit);
                        let range_us = if mission_kind == MissionKind::Hook30sGate {
                            Some((0_i64, 30_000_000_i64))
                        } else {
                            None
                        };
                        let stem = if mission_kind == MissionKind::Hook30sGate {
                            "hook_30s"
                        } else {
                            "full_preview"
                        };
                        let preview_dir = crate::desktop_data::root()?
                            .join("vision-previews")
                            .join(&project_id);
                        let preview_hint = format!("{project_id}_{stem}");
                        let preview = render_vision_preview_with_resolution_observed(
                            &preview_hint,
                            &project_id,
                            composition_id.as_deref(),
                            range_us,
                            &preview_dir,
                            stem,
                            resolution,
                            &cancel,
                            &mut |stage, progress, message| {
                                job.stage = stage.to_owned();
                                job.progress = progress;
                                job.message = message.to_owned();
                                emit(&job, None, false);
                            },
                        )?;

                        if cancel.load(Ordering::SeqCst) {
                            return Err("Export Cloud annulé par l'utilisateur.".to_owned());
                        }

                        job.stage = "packaging".to_owned();
                        job.progress = 0.80;
                        job.message =
                            "Préparation de la mission et du pack (storyboard + INSTRUCTIONS.md)…".to_owned();
                        emit(&job, None, false);

                        let studio = crate::editing_studio::StudioStore::open()?;
                        let comp = studio
                            .list_compositions(&project_id)?
                            .into_iter()
                            .find(|c| composition_id.as_deref().is_none_or(|id| c.composition_id == id))
                            .ok_or_else(|| "Composition active introuvable.".to_owned())?;
                        let mut facts = extract_composition_facts(
                            &preview_hint,
                            &format!("rev{}", comp.revision),
                            &comp,
                            range_us.map(|(s, e)| (s / 1_000, e / 1_000)),
                        );
                        facts.control_codes = preview.control_codes.clone();

                        let req = EnsureMissionRequest {
                            account_id: active_account_id(),
                            channel_id: active_channel_id().unwrap_or_else(|| "default".to_owned()),
                            project_id: project_id.clone(),
                            project_folder_id: active_fid,
                            target_kind: TargetKind::Project,
                            mission_kind,
                            title: if mission_kind == MissionKind::Hook30sGate {
                                format!("Audit Hook 0–30 s · {}", comp.name)
                            } else {
                                format!("Audit Vidéo Complet A/B · {}", comp.name)
                            },
                            source_fingerprint: preview.sha256.clone(),
                            videos: vec![MissionVideoRef {
                                video_ref: stem.to_owned(),
                                source_kind: SourceKind::CompositionPreview,
                                label: format!(
                                    "{} ({}s · {}p)",
                                    comp.name,
                                    preview.duration_ms / 1_000,
                                    resolution
                                ),
                                creator_id: None,
                                creator_title: None,
                                url: None,
                                local_path: Some(preview.mp4_path.clone()),
                                duration_ms: preview.duration_ms,
                                is_our_video: true,
                                is_vertical_short: preview.height - VISION_CONTROL_BAR_HEIGHT_PX
                                    > preview.width,
                            }],
                            facts: Some(facts),
                        };
                        let mission = bg_store.ensure_mission(req).map_err(|e| e.message)?;
                        mission.mission_id
                    };

                    if cancel.load(Ordering::SeqCst) {
                        return Err("Export Cloud annulé par l'utilisateur.".to_owned());
                    }

                    job.stage = "uploading".to_owned();
                    job.progress = 0.88;
                    job.message = "Envoi vers Google Drive (_vision_outbox/)…".to_owned();
                    emit(&job, Some(&mission_id), false);

                    let receipt = push_mission_to_outbox(
                        &mut bg_store,
                        &OutboxPushRequest {
                            mission_id: Some(mission_id.clone()),
                            project_id: if project_id.is_empty() {
                                None
                            } else {
                                Some(project_id)
                            },
                            composition_id,
                            resolution,
                            include_storyboard,
                            force,
                            storyboard_zip_path,
                        },
                    )
                    .map_err(|e| e.message)?;
                    Ok((mission_id, receipt))
                })();

                match run {
                    Ok((mission_id, receipt)) => {
                        let mb = (receipt.total_binary_bytes as f64) / (1024.0 * 1024.0);
                        job.running = false;
                        job.stage = "done".to_owned();
                        job.progress = 1.0;
                        job.project_slot = Some(receipt.project_slot.clone());
                        job.total_binary_bytes = Some(receipt.total_binary_bytes);
                        job.deduplicated = receipt.deduplicated;
                        job.evicted_projects = receipt.evicted_projects.clone();
                        job.error = None;
                        job.message = if receipt.deduplicated {
                            format!(
                                "Pack Cloud déjà à jour dans _vision_outbox/{}/ ({}p · {:.1} Mo).",
                                receipt.project_slot, receipt.resolution, mb
                            )
                        } else {
                            format!(
                                "Pack Cloud prêt dans _vision_outbox/{}/ ({}p · {:.1} Mo).",
                                receipt.project_slot, receipt.resolution, mb
                            )
                        };
                        emit(&job, Some(&mission_id), true);
                    }
                    Err(err) => {
                        job.running = false;
                        if cancel.load(Ordering::SeqCst) {
                            job.stage = "cancelled".to_owned();
                            job.progress = 0.0;
                            job.error = None;
                            job.message =
                                format!("Envoi Cloud annulé pour « {} ».", job.composition_name);
                        } else {
                            job.stage = "error".to_owned();
                            job.error = Some(err.clone());
                            job.message = err;
                        }
                        emit(&job, None, true);
                    }
                }
            })
            .map_err(|e| {
                store_outbox_job_snapshot(
                    &OutboxJobSnapshot {
                        running: false,
                        stage: "error".to_owned(),
                        error: Some(format!("Lancement arrière-plan impossible : {e}")),
                        ..initial_job.clone()
                    },
                    true,
                );
                ("io_error", format!("Lancement envoi Cloud impossible : {e}"))
            })?;

        return Ok(json!({
            "started": true,
            "job": initial_job,
            "message": format!("Envoi Cloud lancé en arrière-plan pour « {composition_name} » ({resolution}p)."),
        }));
    }

    // Mode synchrone (tests sans hub temps réel).
    let mission_id = if let Some(mid) = explicit_mission_id {
        mid
    } else {
        let mission_kind = MissionKind::parse(&kind_raw).unwrap_or(MissionKind::FinalAbAudit);
        let range_us = if mission_kind == MissionKind::Hook30sGate {
            Some((0_i64, 30_000_000_i64))
        } else {
            None
        };
        let stem = if mission_kind == MissionKind::Hook30sGate {
            "hook_30s"
        } else {
            "full_preview"
        };
        let preview_dir = crate::desktop_data::root()
            .map_err(|e| ("io_error", e))?
            .join("vision-previews")
            .join(&project_id);
        let preview_hint = format!("{project_id}_{stem}");
        let preview = render_vision_preview_with_resolution(
            &preview_hint,
            &project_id,
            composition_id.as_deref(),
            range_us,
            &preview_dir,
            stem,
            resolution,
        )
        .map_err(|e| ("preview_render_error", e))?;

        let studio =
            crate::editing_studio::StudioStore::open().map_err(|e| ("studio_error", e))?;
        let comp = studio
            .list_compositions(&project_id)
            .map_err(|e| ("studio_error", e))?
            .into_iter()
            .find(|c| composition_id.as_deref().is_none_or(|id| c.composition_id == id))
            .ok_or_else(|| ("not_found", "Composition active introuvable.".to_owned()))?;
        let mut facts = extract_composition_facts(
            &preview_hint,
            &format!("rev{}", comp.revision),
            &comp,
            range_us.map(|(s, e)| (s / 1_000, e / 1_000)),
        );
        facts.control_codes = preview.control_codes.clone();

        let req = EnsureMissionRequest {
            account_id: active_account_id(),
            channel_id: active_channel_id().unwrap_or_else(|| "default".to_owned()),
            project_id: project_id.clone(),
            project_folder_id: active_fid,
            target_kind: TargetKind::Project,
            mission_kind,
            title: if mission_kind == MissionKind::Hook30sGate {
                format!("Audit Hook 0–30 s · {}", comp.name)
            } else {
                format!("Audit Vidéo Complet A/B · {}", comp.name)
            },
            source_fingerprint: preview.sha256.clone(),
            videos: vec![MissionVideoRef {
                video_ref: stem.to_owned(),
                source_kind: SourceKind::CompositionPreview,
                label: format!("{} ({}s · {}p)", comp.name, preview.duration_ms / 1_000, resolution),
                creator_id: None,
                creator_title: None,
                url: None,
                local_path: Some(preview.mp4_path.clone()),
                duration_ms: preview.duration_ms,
                is_our_video: true,
                is_vertical_short: preview.height - VISION_CONTROL_BAR_HEIGHT_PX > preview.width,
            }],
            facts: Some(facts),
        };
        let mission = store.ensure_mission(req).map_err(vision_err)?;
        mission.mission_id
    };

    let receipt = push_mission_to_outbox(
        store,
        &OutboxPushRequest {
            mission_id: Some(mission_id.clone()),
            project_id: if project_id.is_empty() { None } else { Some(project_id) },
            composition_id,
            resolution,
            include_storyboard,
            force,
            storyboard_zip_path,
        },
    )
    .map_err(vision_err)?;
    emit_queue_changed(events, &mission_id);
    to_json(receipt)
}

fn handle_outbox_status(store: &VisionMissionStore, params: &Value) -> RpcResult {
    let project_id = params
        .get("projectId")
        .or_else(|| params.get("project_id"))
        .and_then(Value::as_str);
    let report = outbox_status(store, project_id).map_err(vision_err)?;
    let mut val = serde_json::to_value(report)
        .map_err(|e| ("serialization_error", format!("Sérialisation statut outbox impossible : {e}")))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("activeJob".to_owned(), json!(current_outbox_job_snapshot()));
    }
    Ok(val)
}

fn handle_outbox_purge(
    store: &mut VisionMissionStore,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    if cancel_requested(params) {
        let cancelled = cancel_active_outbox_job();
        if let Some(snap) = cancelled.as_ref() {
            events.push(PushEvent::new(
                "vision.queue.changed",
                json!({ "outboxJob": snap }),
            ));
        }
        return Ok(json!({
            "cancelled": cancelled.is_some(),
            "purgedProjects": [],
            "freedBytes": 0,
        }));
    }
    let all = params.get("all").and_then(Value::as_bool).unwrap_or(false);
    let report = if all {
        purge_all_outbox_binaries(store).map_err(vision_err)?
    } else {
        let (active_pid, _) = context.active_project_and_folder();
        let project_id = params
            .get("projectId")
            .or_else(|| params.get("project_id"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&active_pid);
        if project_id.is_empty() {
            return Err((
                "invalid_params",
                "projectId requis (ou all: true pour purger tout _vision_outbox).".to_owned(),
            ));
        }
        purge_project_outbox_binaries(store, project_id).map_err(vision_err)?
    };
    events.push(PushEvent::new("vision.queue.changed", json!({ "outboxPurged": report.purged_projects })));
    to_json(report)
}

fn is_drive_connected(db: &crate::storage::Database) -> bool {
    crate::google_drive::load_config(db)
        .ok()
        .map(|cfg| {
            let det = crate::google_drive::detect_environment(&cfg);
            det.api_v3_token_present || det.configured_root_accessible
        })
        .unwrap_or(false)
}

fn active_account_id() -> String {
    crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_account.account_id)
        .unwrap_or_else(|| "default".to_owned())
}

fn active_channel_id() -> Option<String> {
    crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_channel.channel_id)
}

fn emit_queue_changed(events: &mut Vec<PushEvent>, mission_id: &str) {
    events.push(PushEvent::new(
        "vision.queue.changed",
        json!({ "missionId": mission_id }),
    ));
}

fn req_str(params: &Value, keys: &[&str]) -> Result<String, RpcError> {
    for key in keys {
        if let Some(s) = params.get(*key).and_then(Value::as_str)
            && !s.trim().is_empty()
        {
            return Ok(s.trim().to_owned());
        }
    }
    Err(("invalid_params", format!("Paramètre requis : {}.", keys[0])))
}

fn to_json<T: Serialize>(value: T) -> RpcResult {
    serde_json::to_value(value)
        .map_err(|e| ("serialization_error", format!("Réponse vision invalide : {e}")))
}

fn vision_err(err: crate::vision_missions::VisionError) -> RpcError {
    (err.code, err.message)
}
