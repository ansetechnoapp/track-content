use super::{MAX_REQUEST_BYTES, MAX_SUBMISSION_BYTES, print_json};
use crate::editing_studio::{
    CorrectionBatch, CorrectionResult, DesignPlanRequest, DesignPresentRequest, DesignStore,
    PresentRequest, SCHEMA_VERSION, StudioStore, hash_file, inspect_media, present_media,
};
use serde::Deserialize;
use serde_json::json;
use std::{fs, path::Path};

mod timeline;
pub use timeline::{
    create as timeline_create, edit as timeline_edit, list as timeline_list, show as timeline_show,
};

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
    "editing-studio timeline create <request.json>",
    "editing-studio timeline edit <request.json>",
];

pub fn catalog() -> serde_json::Value {
    json!({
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
            "source_mapping": "source_in_us + (timeline_time_us - start_us)",
            "video_overlap": "rejected",
            "actions": [
                {"action":"split","fields":["clip_id","at_us"]},
                {"action":"trim","fields":["clip_id","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"set_bounds","fields":["clip_id","start_us","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"move","fields":["clip_id","start_us"]},
                {"action":"delete","fields":["clip_id","ripple"],"ripple_default":false},
                {"action":"keep_range","fields":["clip_id","source_in_us","duration_us"],"applies_to":["video","audio"]}
            ],
            "create_request": {"project_id":"...","name":"Montage principal","source_path":"C:/media/source.mp4"},
            "edit_request": {"project_id":"...","composition_id":"...","expected_revision":1,"operations":[{"action":"split","clip_id":"...","at_us":1000000}]}
        },
        "commands": COMMANDS,
        "json_schema_version": SCHEMA_VERSION,
    })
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
    let metadata = fs::metadata(Path::new(path)).map_err(|error| {
        format!(
            "Impossible de lire la requête {} : {error}",
            Path::new(path).display()
        )
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "Le fichier JSON dépasse la limite de {max_bytes} octets."
        ));
    }
    let bytes =
        fs::read(path).map_err(|error| format!("Impossible de lire la requête JSON : {error}"))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("La requête JSON est invalide : {error}"))
}
