use super::{MAX_REQUEST_BYTES, MAX_SUBMISSION_BYTES, print_json};
use crate::editing_studio::{
    CorrectionBatch, CorrectionResult, DesignPlanRequest, DesignPresentRequest, DesignStore,
    PresentRequest, SCHEMA_VERSION, StudioStore, hash_file, inspect_media, present_media,
};
use serde::Deserialize;
use serde_json::json;
use std::{fs, io::Read, path::Path, time::Duration};

mod creative_proposals;
mod quiz;
mod script_visuals;
mod template;
mod text_audio;
mod timeline;
pub use creative_proposals::{
    apply as text_audio_apply_proposal, discard as text_audio_discard_proposal,
    propose as text_audio_propose, retain as text_audio_retain_proposal,
    show as text_audio_proposal_show,
};
pub use quiz::apply as quiz_apply;
pub use script_visuals::import as script_visuals_import;
pub use script_visuals::transfer_all as script_visuals_transfer_all;
pub use template::{apply as template_apply, list as template_list};
pub use text_audio::{
    capabilities as text_audio_capabilities, check as text_audio_check, edit as text_audio_edit,
    preview as text_audio_preview, review as text_audio_review, show as text_audio_show,
    show_paged as text_audio_show_paged,
};
pub use timeline::{
    create as timeline_create, cut_candidates as timeline_cut_candidates, edit as timeline_edit,
    insert_media as timeline_insert_media, list as timeline_list, show as timeline_show,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreviewStartPollAction {
    Completed,
    Rejected,
    CancelOnce,
    Wait,
    Indeterminate,
}

fn preview_start_poll_action(
    result: &serde_json::Value,
    elapsed: Duration,
    cancel_attempted: bool,
    timeout: Duration,
) -> PreviewStartPollAction {
    match result["status"].as_str() {
        Some("completed") => return PreviewStartPollAction::Completed,
        Some("failed" | "cancelled") => return PreviewStartPollAction::Rejected,
        _ => {}
    }

    if result["effect_verification_required"] == true
        || result["result_state"] == "effect_indeterminate"
        || elapsed >= timeout.saturating_add(Duration::from_secs(10))
    {
        PreviewStartPollAction::Indeterminate
    } else if !cancel_attempted && elapsed >= timeout.saturating_sub(Duration::from_secs(5)) {
        PreviewStartPollAction::CancelOnce
    } else {
        PreviewStartPollAction::Wait
    }
}

fn preview_report_matches_request(
    report: &serde_json::Value,
    run_id: &str,
    project_id: &str,
    composition_id: &str,
    revision: u64,
    start_us: i64,
    end_us: i64,
) -> bool {
    report["status"] == "completed"
        && report["runId"].as_str() == Some(run_id)
        && report["projectId"].as_str() == Some(project_id)
        && report["compositionId"].as_str() == Some(composition_id)
        && report["compositionRevision"].as_u64() == Some(revision)
        && report["requestedRange"]["startUs"].as_i64() == Some(start_us)
        && report["requestedRange"]["endUs"].as_i64() == Some(end_us)
}

pub const COMMANDS: &[&str] = &[
    "editing-studio renders <project-id> <offset> <limit>",
    "editing-studio versions <project-id> <render-id> <offset> <limit>",
    "editing-studio frames <project-id> <version-id> <offset> <limit>",
    "editing-studio present <request.json>",
    "editing-studio comments <project-id> <version-id> <offset> <limit>",
    "editing-studio corrections list <project-id> <offset> <limit>",
    "editing-studio corrections show <project-id> <batch-id>",
    "editing-studio corrections next <project-id> --claim <agent-id>",
    "editing-studio corrections renew <project-id> <batch-id> <agent-id>",
    "editing-studio corrections release <project-id> <batch-id> <agent-id>",
    "editing-studio corrections submit <result.json>",
    "editing-studio design board <project-id>",
    "editing-studio design require-approved <project-id>",
    "editing-studio design plan <request.json>",
    "editing-studio design present <request.json>",
    "editing-studio design comments <project-id> <revision-id> <offset> <limit>",
    "editing-studio design events <project-id> <after-event-id> [wait-ms]",
    "editing-studio design corrections next <project-id> --claim <agent-id>",
    "editing-studio design corrections acknowledge <project-id> <claim-id> <agent-id>",
    "editing-studio design corrections renew <project-id> <claim-id> <agent-id>",
    "editing-studio design corrections release <project-id> <claim-id> <agent-id>",
    "editing-studio timeline list <project-id>",
    "editing-studio timeline show <project-id> <composition-id>",
    "editing-studio timeline cut-candidates <request.json>",
    "editing-studio timeline create <request.json>",
    "editing-studio timeline edit <request.json>",
    "editing-studio timeline insert-media <request.json>",
    "editing-studio quiz apply <request.json>",
    "editing-studio text-audio capabilities",
    "editing-studio text-audio show <project-id> <composition-id> [offset limit [script-offset script-limit]]",
    "editing-studio text-audio edit <request.json>",
    "editing-studio text-audio check <project-id> <composition-id>",
    "editing-studio text-audio preview <request.json>",
    "editing-studio text-audio review <request.json>",
    "editing-studio text-audio propose <request.json>",
    "editing-studio text-audio proposal show <set-id>",
    "editing-studio text-audio apply-proposal <set-id> <proposal-id>",
    "editing-studio text-audio retain-proposal <set-id> <proposal-id>",
    "editing-studio text-audio discard-proposal <set-id>",
    "editing-studio script-visuals import <request.json>",
    "editing-studio script-visuals transfer-all <project-id> --track-id <id> [--composition-id <id>] [--confirm]",
];

pub fn catalog() -> Result<serde_json::Value, String> {
    Ok(json!({
        "id": "editing-studio",
        "title": "Studio de montage",
        "status": "available",
        "project_scope": "explicit_project_id_required",
        "review_policy": "Each design scene requires exactly 12 distinct images sequenced 1 through 12; revisions of one frame do not count. Agents may propose corrections; only the user can approve the board or resolve comments.",
        "required_design_frames_per_scene": 12,
        "design_frame_sequence": "1..=12",
        "claim_lease_minutes": 15,
        "timeline": {
            "time_unit": "microseconds",
            "source_mapping": "video: source_in_us + round((timeline_time_us - start_us) * playback_rate); audio: source_in_us + (timeline_time_us - start_us)",
            "video_playback_rate": {"minimum": 0.25, "maximum": 4.0, "default": 1.0, "changes_timeline_duration": true, "preserves_source_in_and_out": true, "embedded_audio_follows_video_rate": true, "separate_audio_clips_follow_video_rate": false},
            "video_overlap": "same_track_rejected_cross_track_allowed",
            "cut_candidates": {"command":"editing-studio timeline cut-candidates <request.json>","read_only":true,"scope":"one video clip from a native composition","signals":["FFmpeg visual scene-change candidates"],"candidate_limit":200,"requires_expected_revision":true,"example_clip_ids":"optional clips from the same video asset","does_not_infer_semantic_boundaries":true},
            "cut_candidates_request": {"project_id":"project-id","composition_id":"composition-id","expected_revision":1,"clip_id":"remaining-video-clip-id","example_clip_ids":["first-segment-id","second-segment-id"]},
            "preview_video_layers": "single_active_video_clip",
            "track_order": "array_order_top_to_bottom; larger_index_is_higher_z_order",
            "animation_frame_unit": "zero_based_frame_offset_from_clip_start",
            "animation_curve": "cubic_bezier_x1_y1_x2_y2",
            "animation_curve_handle_ranges": {"x": [0, 1], "y": [-8, 8]},
            "actions": [
                {"action":"split","fields":["clip_id","at_us"],"requires_expected_asset_hash_for_video":true},
                {"action":"trim","fields":["clip_id","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"set_bounds","fields":["clip_id","start_us","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"move","fields":["clip_id","start_us"]},
                {"action":"delete","fields":["clip_id","ripple"],"ripple_default":false},
                {"action":"keep_range","fields":["clip_id","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"set_playback_rate","fields":["clip_id","playback_rate"],"applies_to":["video"],"range":[0.25,4.0],"preserves_source_in_and_out":true},
                {"action":"set_aspect_ratio","fields":["aspect_ratio"],"values":["16:9","9:16"],"changes":["composition_canvas","preview","final_render"],"preserves_timeline_and_clip_keyframes":true},
                {"action":"set_fit_mode","fields":["clip_id","fit_mode"],"values":["contain","cover"],"applies_to":["video"],"preserves_source_aspect_ratio":true},
                {"action":"add_track","fields":["track_id","name"]},
                {"action":"rename_track","fields":["track_id","name"]},
                {"action":"move_track","fields":["track_id","index"],"index_base":0},
                {"action":"delete_track","fields":["track_id"],"empty_track_only":true},
                {"action":"set_clip_track","fields":["clip_id","track_id"]},
                {"action":"set_keyframe","fields":["clip_id","property","frame","value","interpolation"],"upsert_key":"clip_id+property+frame"},
                {"action":"remove_keyframe","fields":["clip_id","property","frame"]}
            ],
                "quiz": {
                    "command": "editing-studio quiz apply <request.json>",
                    "actions": ["add", "update", "delete", "unpack"],
                    "revision_checked": true,
                    "portrait_only": true,
                    "duration_seconds": {"minimum": crate::quiz_video::MIN_DURATION_SECONDS, "maximum": crate::quiz_video::MAX_DURATION_SECONDS, "out_of_range": "clamped"},
                    "guide": "native/track-content-desktop/docs/agent-first/quiz-studio-commands.md"
                },
            "animation_properties": {
                "visual": ["position_x","position_y","scale_x","scale_y","rotation_degrees","opacity"],
                "interpolation": ["hold","linear","cubic_bezier"]
            },
            "insert_media_request": {"project_id":"...","composition_id":"...","expected_revision":1,"expected_media_revision":1,"media_id":"desktop-asset:...","track_id":"track-1","start_us":0,"source_in_us":0,"duration_us":3000000,"playback_rate":1.0,"fit_mode":"cover","audio_kind":"effect","gain":0.8},
            "create_request": {"project_id":"...","name":"Montage principal","source_path":"C:/media/source.mp4","aspect_ratio":"9:16","fit_mode":"cover"},
            "video_split_edit_request": {"project_id":"...","composition_id":"...","expected_revision":1,"expected_asset_hashes":{"video-asset-id":"sha256-from-timeline-show"},"operations":[{"action":"split","clip_id":"remaining-video-clip-id","at_us":5000000}]},
            "edit_request": {"project_id":"...","composition_id":"...","expected_revision":1,"operations":[{"action":"set_keyframe","clip_id":"...","property":"opacity","frame":0,"value":0,"interpolation":{"kind":"cubic_bezier","x1":0.25,"y1":0.1,"x2":0.25,"y2":1}}]}
        },
        "text_audio": {
            "schema_version": crate::editing_studio::TEXT_AUDIO_SCHEMA_VERSION,
            "timing_unit": "microseconds",
            "recipes": ["fade", "slide", "group_reveal", "word_reveal", "word_emphasis", "frame_reveal"],
            "review_states": ["to_prepare", "in_progress", "needs_review", "reviewed"],
            "commands": text_audio::COMMANDS,
            "operation_catalogue": text_audio::catalogue(),
            "creative_proposals": creative_proposals::capabilities()?,
        },
        "script_visuals": script_visuals::capabilities(),
        "library_routing": [
            {"library":"Catalogue médias du projet","use":"Choisir les vidéos, images et sons à placer dans Timeline.","commands":["media list <project-id>","media search <project-id> <query>","editing-studio timeline insert-media <request.json>"]},
            {"library":"Rendus","use":"Lire et comparer les versions déjà exportées; ce n’est pas le bac des médias à insérer.","commands":["editing-studio renders <project-id> <offset> <limit>","editing-studio versions <project-id> <render-id> <offset> <limit>"]},
            {"library":"Texte & audio","use":"Consulter les six recettes puis les appliquer ou les vérifier sur une composition via editing-studio text-audio.","commands":["editing-studio text-audio capabilities","editing-studio text-audio show <project-id> <composition-id>","editing-studio text-audio edit <request.json>","editing-studio text-audio check <project-id> <composition-id>"]},
            {"library":"Motion","use":"Consulter ses catalogues de modèles séparés; ne pas présenter un modèle comme un média Timeline sans vérifier sa voie d’intégration.","commands":["motion catalog","motion templates catalog"]}
        ],
        "commands": COMMANDS,
        "json_schema_version": SCHEMA_VERSION,
    }))
}

pub fn renders(project_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "renders": store.list_renders(project_id, offset, limit)?,
    }))
}

pub fn versions(
    project_id: &str,
    render_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "render_id": render_id,
        "versions": store.versions_for_project(project_id, render_id, offset, limit)?,
    }))
}

pub fn frames(project_id: &str, version_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    store.comments(project_id, version_id, 0, 1)?;
    let version = store.version(version_id)?;
    let media_path = Path::new(&version.storage_path);
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de cette version a changé; son index précis est refusé.".into());
    }
    let (info, index) = inspect_media(media_path)?;
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de cette version a changé pendant l’indexation exacte.".into());
    }
    if info.frame_count != version.frame_count
        || info.time_base_num != version.time_base_num
        || info.time_base_den != version.time_base_den
    {
        return Err("L’index du fichier ne correspond plus aux métadonnées de la version.".into());
    }
    let start =
        usize::try_from(offset).map_err(|_| "offset trop grand pour cet index d’images.")?;
    let end = start.saturating_add(limit as usize).min(index.points.len());
    let frames = index.points.get(start..end).unwrap_or_default();
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "version_id": version_id,
        "offset": offset,
        "limit": limit,
        "total": index.points.len(),
        "next_offset": (end < index.points.len()).then_some(end),
        "frames": frames,
    }))
}

pub fn present(request_path: &str) -> Result<(), String> {
    let request: PresentRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.origin != "agent" {
        return Err("editing-studio present exige origin: agent.".into());
    }
    let mut store = StudioStore::open()?;
    let version = present_media(&mut store, &request, "agent")?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "presented": true,
        "project_id": request.project_id,
        "render_id": version.render_id,
        "version": version,
    }))
}

pub fn comments(
    project_id: &str,
    version_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "version_id": version_id,
        "comments": store.comments(project_id, version_id, offset, limit)?,
    }))
}

pub fn list_batches(project_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "correction_batches": store.list_batches(project_id, offset, limit)?,
    }))
}

pub fn show_batch(project_id: &str, batch_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    let batch = store.batch(batch_id)?;
    require_project(&batch, project_id)?;
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

pub fn claim_next(project_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    let correction_batch = store.claim_next(project_id, agent_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "claimed": correction_batch.is_some(),
        "correction_batch": correction_batch,
    }))
}

pub fn renew(project_id: &str, batch_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    let batch = store.renew_claim(project_id, batch_id, agent_id)?;
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

pub fn release(project_id: &str, batch_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    let batch = store.release_claim(project_id, batch_id, agent_id)?;
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorrectionSubmission {
    schema_version: u32,
    project_id: String,
    batch_id: String,
    agent_id: String,
    version_id: String,
    results: Vec<CorrectionResult>,
}

pub fn submit(request_path: &str) -> Result<(), String> {
    let submission: CorrectionSubmission = read_json(request_path, MAX_SUBMISSION_BYTES)?;
    if submission.schema_version != SCHEMA_VERSION {
        return Err("schema_version doit être égal à 1.".into());
    }
    if submission.results.is_empty() {
        return Err("La remise doit contenir au moins un résultat de correction.".into());
    }
    let mut store = StudioStore::open()?;
    let version = store.version(&submission.version_id)?;
    let media_path = Path::new(&version.storage_path);
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de la nouvelle version a changé depuis sa présentation.".into());
    }
    let (info, verification_index) = inspect_media(media_path)?;
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de correction a changé pendant sa vérification.".into());
    }
    if info.frame_count != version.frame_count
        || info.width != version.width
        || info.height != version.height
        || info.time_base_num != version.time_base_num
        || info.time_base_den != version.time_base_den
    {
        return Err(
            "Les métadonnées du média ne correspondent plus à la version enregistrée.".into(),
        );
    }
    let batch = store.submit_correction(
        &submission.project_id,
        &submission.batch_id,
        &submission.agent_id,
        &submission.version_id,
        &submission.results,
        &verification_index,
    )?;
    print_json(
        &json!({ "schema_version": SCHEMA_VERSION, "submitted": true, "correction_batch": batch }),
    )
}

pub fn design_board(project_id: &str) -> Result<(), String> {
    let store = DesignStore::open()?;
    let board = store.board(project_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"board":board}))
}

pub fn design_require_approved(project_id: &str) -> Result<(), String> {
    let store = DesignStore::open()?;
    let approval = store.require_current_approval(project_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"approval":approval}))
}

pub fn design_plan(request_path: &str) -> Result<(), String> {
    let request: DesignPlanRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = DesignStore::open()?;
    let receipt = store.plan_scenes(&request)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"plan":receipt}))
}

pub fn design_present(request_path: &str) -> Result<(), String> {
    let request: DesignPresentRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.origin != "agent" {
        return Err("editing-studio design present exige origin: agent; les imports humains passent par le Studio.".into());
    }
    let mut store = DesignStore::open()?;
    let receipt = store.present(&request)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"receipt":receipt}))
}

pub fn design_comments(
    project_id: &str,
    revision_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = DesignStore::open()?;
    let comments = store.comments(project_id, revision_id, offset, limit)?;
    print_json(
        &json!({"schema_version":SCHEMA_VERSION,"project_id":project_id,"revision_id":revision_id,"comments":comments}),
    )
}

pub fn design_events(project_id: &str, cursor: &str, wait_ms: &str) -> Result<(), String> {
    let cursor = cursor
        .parse::<i64>()
        .map_err(|_| "after_event_id doit être un entier positif.".to_owned())?;
    let wait_ms = wait_ms
        .parse::<u32>()
        .map_err(|_| "wait_ms doit être compris entre 0 et 30000.".to_owned())?;
    let store = DesignStore::open()?;
    let page = store.events(project_id, cursor, wait_ms)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"events":page}))
}

pub fn design_claim_next(project_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.claim_next(project_id, agent_id)?;
    print_json(
        &json!({"schema_version":SCHEMA_VERSION,"project_id":project_id,"claimed":claim.is_some(),"correction":claim}),
    )
}

pub fn design_acknowledge(project_id: &str, claim_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.acknowledge_claim(project_id, claim_id, agent_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"correction":claim}))
}

pub fn design_renew(project_id: &str, claim_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.renew_claim(project_id, claim_id, agent_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"correction":claim}))
}

pub fn design_release(project_id: &str, claim_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.release_claim(project_id, claim_id, agent_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"correction":claim}))
}

fn require_project(batch: &CorrectionBatch, project_id: &str) -> Result<(), String> {
    if batch.project_id == project_id {
        Ok(())
    } else {
        Err("La demande de correction n’appartient pas au projet déclaré.".into())
    }
}

fn page(offset: &str, limit: &str) -> Result<(u32, u32), String> {
    let offset = offset
        .parse::<u32>()
        .map_err(|_| "offset doit être un entier compris entre 0 et 2³²−1.".to_owned())?;
    let limit = limit
        .parse::<u32>()
        .map_err(|_| "limit doit être un entier compris entre 1 et 100.".to_owned())?;
    if limit == 0 {
        return Err("limit doit être supérieur à zéro.".into());
    }
    Ok((offset, limit.min(100)))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &str, max_bytes: u64) -> Result<T, String> {
    let path = Path::new(path);
    let mut input = fs::File::open(path)
        .map_err(|error| format!("Impossible de lire la requête {} : {error}", path.display()))?;
    let metadata = input.metadata().map_err(|error| {
        format!("Impossible de lire les métadonnées de la requête JSON : {error}")
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "Le fichier JSON dépasse la limite de {max_bytes} octets."
        ));
    }
    let bytes = read_bounded(&mut input, max_bytes)
        .map_err(|error| format!("Impossible de lire la requête JSON : {error}"))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("La requête JSON est invalide : {error}"))
}

fn read_bounded(reader: &mut impl Read, max_bytes: u64) -> Result<Vec<u8>, String> {
    let capacity = usize::try_from(max_bytes.min(1024 * 1024)).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(capacity);
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Échec de lecture : {error}"))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(format!("Le flux dépasse la limite de {max_bytes} octets."));
    }
    Ok(bytes)
}

#[cfg(test)]
mod script_visual_bounded_json_tests {
    use super::read_bounded;
    use std::io::Cursor;

    #[test]
    fn bounded_reader_rejects_growth_past_configured_limit() {
        let mut reader = Cursor::new(b"12345678");
        let error = read_bounded(&mut reader, 7).unwrap_err();

        assert!(error.contains("dépasse la limite de 7 octets"));
        assert_eq!(reader.position(), 8);
    }

    #[test]
    fn bounded_reader_accepts_exact_limit() {
        let mut reader = Cursor::new(b"1234567");

        assert_eq!(read_bounded(&mut reader, 7).unwrap(), b"1234567");
    }
}
