//! Passerelle RPC de la Vue 10 « Lecteur vidéo » (`EditingStudioView::VideoReview`).
//!
//! Migration 1:1 de `editing_studio_render_ui.rs` (`reader_ui`, `review_panel_ui`,
//! `comment_card`, `correction_review_card`, `batch_confirmation_window`,
//! `import_confirmation_window`, `info_window`, `edit_history_window`) et de
//! `render_list_ui` vers l’UI v2. Le stockage canonique reste `StudioStore`
//! (rendus, versions, commentaires, brouillons, preuves FFmpeg, lots) : aucune
//! table ni aucun cache parallèle n’est créé ici.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::editing_studio::motion_craft::{
    ensure_dirty_live_scenes_baked_with_progress, find_dirty_live_scene_clip_ids,
};
use crate::editing_studio::native_export::{
    AudioMode, CANCELLED, NativeRenderRequest, execute_native_unified_render, preview_size,
    transcode_lightweight_mp4,
};
use crate::editing_studio::targeted_edits::TargetedEditRequest;
use crate::editing_studio::{
    CommentDraft, Composition, FrameIndex, FramePoint, StudioStore, Version,
    import_request_cancellable, inspect_media_cancellable, save_frame_proof,
};
use crate::workspace_leases::scoped::ScopedZoneLease;
use crate::workspace_leases::{LeaseAcquireRequest, LeaseOwnerKind, LeaseScopeKind};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type RpcResult = Result<Value, (&'static str, String)>;

const FIRST_FRAME_PROOF: &str = "frame-0000000000.png";
const IMPORT_FILTERS: [&str; 4] = ["mp4", "mov", "mkv", "webm"];

fn invalid(message: impl Into<String>) -> (&'static str, String) {
    ("invalid_params", message.into())
}

fn required_str(params: &Value, key: &str) -> Result<String, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("Paramètre requis manquant : {key}.")))
}

fn optional_str(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn required_u64(params: &Value, key: &str) -> Result<u64, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid(format!("Paramètre requis manquant : {key}.")))
}

fn open_store() -> Result<StudioStore, String> {
    StudioStore::open()
}

fn store_error(code: &'static str) -> impl Fn(String) -> (&'static str, String) {
    move |error| (code, error)
}

/// Vérifie que la version relève bien du projet déclaré avant toute lecture ou
/// écriture (mêmes garanties que `StudioStore::comments`/`ensure_version_project`).
fn version_in_project(
    store: &StudioStore,
    project_id: &str,
    version_id: &str,
) -> Result<Version, String> {
    let version = store.version(version_id)?;
    let owner: Option<String> = store
        .database_ref()
        .connection
        .query_row(
            "SELECT project_id FROM studio_renders WHERE render_id=?1",
            [&version.render_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Impossible de vérifier le rendu : {e}"))?;
    if owner.as_deref() != Some(project_id) {
        return Err("Cette version n’appartient pas au projet déclaré.".into());
    }
    Ok(version)
}

/// Index d’images décodé par FFmpeg pour une version donnée, mémorisé par
/// `version_id + sha256` : l’index est immuable tant que le fichier ne change pas
/// (`save_frame_proof` revérifie le SHA-256 avant chaque extraction).
#[derive(Clone)]
enum CachedIndex {
    Loading,
    Ready(Arc<FrameIndex>),
    Failed(String),
}

fn frame_index_cache() -> &'static Mutex<HashMap<String, CachedIndex>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedIndex>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn index_key(version: &Version) -> String {
    format!("{}:{}", version.version_id, version.sha256)
}

fn cached_index(version: &Version) -> Option<CachedIndex> {
    frame_index_cache()
        .lock()
        .ok()
        .and_then(|cache| cache.get(&index_key(version)).cloned())
}

fn remember_index(version: &Version, state: CachedIndex) {
    if let Ok(mut cache) = frame_index_cache().lock() {
        if cache.len() >= 4 {
            cache.clear();
        }
        cache.insert(index_key(version), state);
    }
}

/// Décode l’index en bloquant l’appelant : réservé aux actions déjà autorisées
/// par une indexation prête (preuve exacte, partage d’instant).
fn frame_index_for(version: &Version) -> Result<Arc<FrameIndex>, String> {
    if let Some(CachedIndex::Ready(index)) = cached_index(version) {
        return Ok(index);
    }
    let cancelled = AtomicBool::new(false);
    let (_, index) = inspect_media_cancellable(Path::new(&version.storage_path), &cancelled)?;
    let index = Arc::new(index);
    remember_index(version, CachedIndex::Ready(Arc::clone(&index)));
    Ok(index)
}

fn frame_index_json(version: &Version, index: &FrameIndex) -> Value {
    json!({
        "fpsNum": version.fps_num,
        "fpsDen": version.fps_den,
        "timeBaseNum": version.time_base_num,
        "timeBaseDen": version.time_base_den,
        "durationUs": version.duration_us,
        "frameCount": index.points.len(),
        "timestampsUs": timestamps_of(index),
    })
}

/// Indexation en tâche de fond : `egui` décode dans un worker en affichant
/// « Indexation des images… ». Le décodage complet dépasse le délai RPC du
/// pont, la réponse arrive donc par `studio.video_review.frame_index_ready`.
fn start_frame_index(
    project_id: &str,
    version: &Version,
    hub: Option<Arc<super::ws::EventHub>>,
) {
    remember_index(version, CachedIndex::Loading);
    let version = version.clone();
    let version_for_thread = version.clone();
    let project_id = project_id.to_owned();
    if let Err(error) = std::thread::Builder::new()
        .name("ui-v2-video-review-index".to_owned())
        .spawn(move || {
            let cancelled = AtomicBool::new(false);
            let result = inspect_media_cancellable(Path::new(&version_for_thread.storage_path), &cancelled)
                .map(|(_, index)| Arc::new(index));
            let payload = match &result {
                Ok(index) => {
                    remember_index(&version_for_thread, CachedIndex::Ready(Arc::clone(index)));
                    json!({
                        "projectId": project_id,
                        "versionId": version_for_thread.version_id,
                        "ok": true,
                        "frameIndex": frame_index_json(&version_for_thread, index),
                    })
                }
                Err(error) => {
                    remember_index(&version_for_thread, CachedIndex::Failed(error.clone()));
                    json!({
                        "projectId": project_id,
                        "versionId": version_for_thread.version_id,
                        "ok": false,
                        "error": error,
                    })
                }
            };
            if let Some(hub) = hub {
                hub.broadcast(&PushEvent::new(
                    "studio.video_review.frame_index_ready",
                    payload,
                ));
            }
        })
    {
        remember_index(&version, CachedIndex::Failed(format!(
            "Impossible de lancer l’indexation des images : {error}"
        )));
    }
}

pub fn handle_frame_index(
    project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    let version_id = required_str(params, "versionId")?;
    let store = open_store().map_err(store_error("video_review.frame_index"))?;
    let version = version_in_project(&store, project_id, &version_id)
        .map_err(store_error("video_review.frame_index"))?;
    match cached_index(&version) {
        Some(CachedIndex::Ready(index)) => Ok(json!({
            "ready": true,
            "frameIndex": frame_index_json(&version, index.as_ref()),
        })),
        Some(CachedIndex::Failed(error)) => Ok(json!({ "ready": false, "error": error })),
        Some(CachedIndex::Loading) => Ok(json!({ "ready": false, "pending": true })),
        None => {
            start_frame_index(project_id, &version, context.hub.clone());
            Ok(json!({ "ready": false, "pending": true }))
        }
    }
}

fn first_frame_proof_path(version: &Version) -> Option<String> {
    let directory = PathBuf::from(&version.storage_path).parent()?.join("proofs");
    let path = directory.join(FIRST_FRAME_PROOF);
    path.is_file().then(|| path.display().to_string())
}

fn timestamps_of(index: &FrameIndex) -> Vec<i64> {
    index
        .points
        .iter()
        .map(|point| point.timestamp_us)
        .collect()
}

pub fn handle_state(project_id: &str, params: &Value) -> RpcResult {
    let store = open_store().map_err(store_error("video_review.state"))?;
    let renders = store
        .list_renders(project_id, 0, 100)
        .map_err(store_error("video_review.state"))?;

    let render_id = optional_str(params, "renderId")
        .filter(|id| renders.iter().any(|render| &render.render_id == id))
        .or_else(|| renders.first().map(|render| render.render_id.clone()))
        .unwrap_or_default();

    let versions = if render_id.is_empty() {
        Vec::new()
    } else {
        store
            .versions_for_project(project_id, &render_id, 0, 100)
            .map_err(store_error("video_review.state"))?
    };

    let version = optional_str(params, "versionId")
        .and_then(|id| versions.iter().find(|version| version.version_id == id).cloned())
        .or_else(|| versions.first().cloned());

    let (comments, draft) = match version.as_ref() {
        Some(version) => (
            store
                .comments(project_id, &version.version_id, 0, 250)
                .map_err(store_error("video_review.state"))?,
            store
                .draft(project_id, &version.version_id)
                .map_err(store_error("video_review.state"))?,
        ),
        None => (Vec::new(), None),
    };

    let mut frame_index = Value::Null;
    let mut frame_index_error = Value::Null;
    let mut frame_index_pending = false;
    if let Some(version) = version.as_ref() {
        match cached_index(version) {
            Some(CachedIndex::Ready(index)) => {
                frame_index = frame_index_json(version, index.as_ref());
            }
            Some(CachedIndex::Failed(error)) => frame_index_error = json!(error),
            _ => frame_index_pending = true,
        }
    }

    let thumbnails = renders
        .iter()
        .filter_map(|render| {
            let version = render.latest_version.as_ref()?;
            let path = first_frame_proof_path(version)?;
            Some((version.version_id.clone(), json!(path)))
        })
        .collect::<serde_json::Map<_, _>>();

    Ok(json!({
        "renders": renders,
        "renderId": render_id,
        "versions": versions,
        "versionId": version.as_ref().map(|version| version.version_id.clone()).unwrap_or_default(),
        "comments": comments,
        "draft": draft,
        "frameIndex": frame_index,
        "frameIndexError": frame_index_error,
        "frameIndexPending": frame_index_pending,
        "storagePath": version.as_ref().map(|version| version.storage_path.clone()),
        "thumbnails": thumbnails,
    }))
}

pub fn handle_render_thumbnail(project_id: &str, params: &Value) -> RpcResult {
    let version_id = required_str(params, "versionId")?;
    let store = open_store().map_err(store_error("video_review.thumbnail"))?;
    let version = version_in_project(&store, project_id, &version_id)
        .map_err(store_error("video_review.thumbnail"))?;
    let point = FramePoint {
        frame_index: 0,
        pts: 0,
        timestamp_us: 0,
    };
    let (path, sha256) =
        save_frame_proof(&store, &version, point).map_err(store_error("video_review.thumbnail"))?;
    Ok(json!({
        "versionId": version.version_id,
        "path": path.display().to_string(),
        "sha256": sha256,
    }))
}

pub fn handle_request_proof(project_id: &str, params: &Value) -> RpcResult {
    let version_id = required_str(params, "versionId")?;
    let frame_index = required_u64(params, "frameIndex")?;
    let store = open_store().map_err(store_error("video_review.proof"))?;
    let version =
        version_in_project(&store, project_id, &version_id).map_err(store_error("video_review.proof"))?;
    let index = frame_index_for(&version).map_err(store_error("video_review.proof"))?;
    let point = index.point(frame_index).ok_or((
        "video_review.proof",
        "Cette image ne figure pas dans l’index décodé.".to_owned(),
    ))?;
    let (path, sha256) =
        save_frame_proof(&store, &version, point).map_err(store_error("video_review.proof"))?;
    Ok(json!({
        "proofPath": path.display().to_string(),
        "proofSha256": sha256,
        "frameIndex": point.frame_index,
        "pts": point.pts,
        "timeBaseNum": version.time_base_num,
        "timeBaseDen": version.time_base_den,
        "timestampUs": point.timestamp_us,
    }))
}

/// Reconstruit `CommentDraft` depuis la preuve exacte renvoyée par
/// `studio.video_review.request_proof` : le timecode et la base de temps sont
/// ceux de la version canonique, jamais ceux du client.
fn draft_from_params(project_id: &str, params: &Value) -> Result<CommentDraft, String> {
    let version_id = required_str(params, "versionId").map_err(|(_, message)| message)?;
    let proof = params
        .get("proof")
        .ok_or("La preuve exacte de l’image est requise avant d’enregistrer.")?;
    let frame_index = proof
        .get("frameIndex")
        .and_then(Value::as_u64)
        .ok_or("La preuve exacte ne déclare pas son index d’image.")?;
    let pts = proof
        .get("pts")
        .and_then(Value::as_i64)
        .ok_or("La preuve exacte ne déclare pas son PTS.")?;
    let timestamp_us = proof
        .get("timestampUs")
        .and_then(Value::as_i64)
        .ok_or("La preuve exacte ne déclare pas son horodatage.")?;
    let proof_path = proof
        .get("proofPath")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    let proof_sha256 = proof
        .get("proofSha256")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_lowercase();
    if proof_path.is_empty() || !Path::new(&proof_path).is_file() {
        return Err("L’image de référence exacte est introuvable sur le disque.".into());
    }
    if proof_sha256.len() != 64 || !proof_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("L’empreinte SHA-256 de la preuve est invalide.".into());
    }
    let body = params
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let store = open_store()?;
    let version = version_in_project(&store, project_id, &version_id)?;
    Ok(CommentDraft {
        project_id: project_id.to_owned(),
        version_id: version.version_id,
        frame_index,
        pts,
        time_base_num: version.time_base_num,
        time_base_den: version.time_base_den,
        timestamp_us,
        proof_path,
        proof_sha256,
        body,
        updated_at_ms: 0,
    })
}

pub fn handle_save_draft(project_id: &str, params: &Value) -> RpcResult {
    let draft = draft_from_params(project_id, params).map_err(|error| ("invalid_draft", error))?;
    let store = open_store().map_err(store_error("video_review.draft"))?;
    store
        .save_draft(&draft)
        .map_err(store_error("video_review.draft"))?;
    Ok(json!({ "saved": true, "draft": draft }))
}

pub fn handle_draft_discard(project_id: &str, params: &Value) -> RpcResult {
    let version_id = required_str(params, "versionId")?;
    let store = open_store().map_err(store_error("video_review.draft.discard"))?;
    version_in_project(&store, project_id, &version_id)
        .map_err(store_error("video_review.draft.discard"))?;
    store
        .delete_draft(project_id, &version_id)
        .map_err(store_error("video_review.draft.discard"))?;
    Ok(json!({ "discarded": true, "versionId": version_id }))
}

pub fn handle_save_comment(project_id: &str, params: &Value) -> RpcResult {
    let draft = draft_from_params(project_id, params).map_err(|error| ("invalid_comment", error))?;
    if draft.body.trim().is_empty() {
        return Err((
            "invalid_comment",
            "Le commentaire doit contenir du texte.".to_owned(),
        ));
    }
    let mut meta_opt: Option<crate::editing_studio::review_live::CommentReviewMeta> = params
        .get("meta")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map_err(|e| ("invalid_comment", format!("Métadonnées de revue invalides : {e}")))?;

    let mut store = open_store().map_err(store_error("video_review.comment"))?;
    let mut comment = store
        .create_comment(&draft)
        .map_err(store_error("video_review.comment"))?;

    if let Some(meta) = meta_opt.as_mut() {
        let has_shapes = meta
            .annotation
            .as_ref()
            .is_some_and(|a| !a.shapes.is_empty());
        if has_shapes
            && std::path::Path::new(&draft.proof_path).exists()
            && let Some(ann) = meta.annotation.as_ref()
        {
            let annotated_path = crate::editing_studio::review_live::render_annotated_proof_png(
                std::path::Path::new(&draft.proof_path),
                ann,
            )
            .map_err(store_error("video_review.comment"))?;
            meta.annotated_proof_path = Some(annotated_path.to_string_lossy().into_owned());
        }
        crate::editing_studio::review_live::upsert_comment_meta(
            &store.database_ref().connection,
            &comment.comment_id,
            meta,
        )
        .map_err(store_error("video_review.comment"))?;
        comment = store
            .comments_for_comment(project_id, &comment.comment_id)
            .map_err(store_error("video_review.comment"))?;
    }

    let comments = store
        .comments(project_id, &draft.version_id, 0, 250)
        .map_err(store_error("video_review.comment"))?;
    Ok(json!({ "comment": comment, "comments": comments }))
}

pub fn handle_live_state(project_id: &str, params: &Value) -> RpcResult {
    let store = open_store().map_err(store_error("video_review.live_state"))?;
    let comps = store
        .list_compositions(project_id)
        .map_err(store_error("video_review.live_state"))?;
    let requested_id = params.get("compositionId").and_then(Value::as_str);
    let comp = if let Some(cid) = requested_id {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or(("video_review.live_state", format!("Composition introuvable : {cid}")))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or(("video_review.live_state", "Aucune composition dans ce projet.".to_owned()))?
    };

    let version = crate::editing_studio::review_live::ensure_live_composition_version(
        &store,
        project_id,
        &comp.composition_id,
    )
    .map_err(store_error("video_review.live_state"))?;
    let comments = store
        .comments(project_id, &version.version_id, 0, 250)
        .map_err(store_error("video_review.live_state"))?;
    let draft = store
        .draft(project_id, &version.version_id)
        .map_err(store_error("video_review.live_state"))?;
    let is_audio_only = crate::editing_studio::review_live::is_composition_audio_only(&comp);

    Ok(json!({
        "ok": true,
        "version": version,
        "comments": comments,
        "draft": draft,
        "isAudioOnly": is_audio_only,
        "compositionId": comp.composition_id,
        "compositionName": comp.name,
        "compositionRevision": comp.revision,
        "durationUs": comp.duration_us(),
        "fpsNum": comp.fps_num,
        "fpsDen": comp.fps_den,
    }))
}

pub fn handle_request_live_proof(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let timestamp_us = params
        .get("timestampUs")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let end_timestamp_us = params.get("endTimestampUs").and_then(Value::as_i64);
    let transcript_excerpt = params.get("transcriptExcerpt").and_then(Value::as_str);

    let store = open_store().map_err(store_error("video_review.live_proof"))?;
    let proofs_dir = store.desktop_root_path().join("review-proofs").join(project_id);
    let proof = crate::editing_studio::review_live::prepare_live_composition_proof(
        &store,
        project_id,
        &composition_id,
        timestamp_us,
        end_timestamp_us,
        transcript_excerpt,
        &proofs_dir,
    )
    .map_err(store_error("video_review.live_proof"))?;

    Ok(json!({
        "versionId": proof.version_id,
        "sourceKind": proof.source_kind,
        "proof": {
            "versionId": proof.version_id,
            "frameIndex": proof.frame_index,
            "pts": proof.pts,
            "timeBaseNum": proof.time_base_num,
            "timeBaseDen": proof.time_base_den,
            "timestampUs": proof.timestamp_us,
            "proofPath": proof.proof_path,
            "proofSha256": proof.proof_sha256,
        }
    }))
}

fn version_comments(project_id: &str, version_id: &str) -> RpcResult {
    let store = open_store().map_err(store_error("video_review.comment"))?;
    let comments = store
        .comments(project_id, version_id, 0, 250)
        .map_err(store_error("video_review.comment"))?;
    Ok(json!({ "comments": comments }))
}

pub fn handle_comment_edit(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let revision = required_u64(params, "revision")?;
    let body = params
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut store = open_store().map_err(store_error("video_review.comment.edit"))?;
    let comment = store
        .comments_for_comment(project_id, &comment_id)
        .map_err(store_error("video_review.comment.edit"))?;
    store
        .edit_comment(project_id, &comment_id, revision, &body)
        .map_err(store_error("video_review.comment.edit"))?;
    let mut result = version_comments(project_id, &comment.version_id)?;
    if let Some(object) = result.as_object_mut() {
        object.insert("commentId".into(), json!(comment_id));
    }
    Ok(result)
}

pub fn handle_comment_set_batch_selected(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let selected = params
        .get("selected")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let store = open_store().map_err(store_error("video_review.comment.select"))?;
    let comment = store
        .comments_for_comment(project_id, &comment_id)
        .map_err(store_error("video_review.comment.select"))?;
    store
        .toggle_comment_selection(project_id, &comment_id, selected)
        .map_err(store_error("video_review.comment.select"))?;
    version_comments(project_id, &comment.version_id)
}

fn comment_status_mutation(
    project_id: &str,
    params: &Value,
    code: &'static str,
    mutate: impl Fn(&mut StudioStore, &str, u64) -> Result<(), String>,
) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let revision = required_u64(params, "revision")?;
    let mut store = open_store().map_err(store_error(code))?;
    let comment = store
        .comments_for_comment(project_id, &comment_id)
        .map_err(store_error(code))?;
    mutate(&mut store, &comment_id, revision).map_err(store_error(code))?;
    let version_id = optional_str(params, "versionId").unwrap_or(comment.version_id);
    version_comments(project_id, &version_id)
}

pub fn handle_comment_resolve(project_id: &str, params: &Value) -> RpcResult {
    comment_status_mutation(
        project_id,
        params,
        "video_review.comment.resolve",
        |store, comment_id, revision| store.resolve_comment(project_id, comment_id, revision),
    )
}

pub fn handle_comment_reopen(project_id: &str, params: &Value) -> RpcResult {
    comment_status_mutation(
        project_id,
        params,
        "video_review.comment.reopen",
        |store, comment_id, revision| store.reopen_comment(project_id, comment_id, revision),
    )
}

pub fn handle_comment_withdraw(project_id: &str, params: &Value) -> RpcResult {
    comment_status_mutation(
        project_id,
        params,
        "video_review.comment.withdraw",
        |store, comment_id, revision| store.withdraw_comment(project_id, comment_id, revision),
    )
}

pub fn handle_comment_history(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let store = open_store().map_err(store_error("video_review.comment.history"))?;
    let revisions = store
        .comment_revisions(project_id, &comment_id)
        .map_err(store_error("video_review.comment.history"))?;
    let rows = revisions
        .into_iter()
        .map(|(revision, body, created_at_ms)| {
            json!({
                "revision": revision,
                "body": body,
                "createdAtMs": created_at_ms,
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({ "commentId": comment_id, "revisions": rows }))
}

pub fn handle_batch_create(project_id: &str, params: &Value) -> RpcResult {
    let base_version_id = required_str(params, "baseVersionId")?;
    let comment_ids = params
        .get("commentIds")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if comment_ids.is_empty() {
        return Err((
            "invalid_batch",
            "Sélectionnez au moins une remarque à corriger avant de créer la demande.".to_owned(),
        ));
    }
    let general_instruction = params
        .get("generalInstruction")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut store = open_store().map_err(store_error("video_review.batch"))?;
    version_in_project(&store, project_id, &base_version_id)
        .map_err(store_error("video_review.batch"))?;
    for comment_id in &comment_ids {
        store
            .toggle_comment_selection(project_id, comment_id, true)
            .map_err(store_error("video_review.batch"))?;
    }
    let batch = store
        .create_batch(
            project_id,
            &base_version_id,
            &uuid::Uuid::new_v4().to_string(),
            &general_instruction,
        )
        .map_err(store_error("video_review.batch"))?;
    let comments = store
        .comments(project_id, &base_version_id, 0, 250)
        .map_err(store_error("video_review.batch"))?;
    Ok(json!({ "batch": batch, "comments": comments }))
}

pub fn handle_correction_review(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let store = open_store().map_err(store_error("video_review.correction"))?;
    let comment = store
        .comments_for_comment(project_id, &comment_id)
        .map_err(store_error("video_review.correction"))?;
    let correction = comment.correction.clone().ok_or((
        "video_review.correction",
        "Aucune correction n’est encore attachée à cette remarque.".to_owned(),
    ))?;
    let render_id = store
        .version(&comment.version_id)
        .map_err(store_error("video_review.correction"))?
        .render_id;
    let target = store
        .versions_for_project(project_id, &render_id, 0, 100)
        .map_err(store_error("video_review.correction"))?
        .into_iter()
        .find(|version| version.correction_batch_id.as_deref() == Some(correction.batch_id.as_str()));
    let Some(target) = target else {
        return Err((
            "video_review.correction",
            "La version corrigée liée à cette demande n’est pas encore disponible.".to_owned(),
        ));
    };
    Ok(json!({
        "sourceVersionId": comment.version_id,
        "sourceComment": comment,
        "targetVersionId": target.version_id,
        "verificationTimeUs": correction.verification_time_us.unwrap_or(0),
        "explanation": correction.explanation,
        "resultStatus": correction.result_status,
        "batchId": correction.batch_id,
    }))
}

pub fn handle_import_pick_file(_project_id: &str, _params: &Value) -> RpcResult {
    let picked = rfd::FileDialog::new()
        .set_title("Ajouter un rendu au Studio")
        .add_filter("Rendus vidéo", &IMPORT_FILTERS)
        .pick_file();
    match picked {
        Some(path) => Ok(json!({
            "cancelled": false,
            "path": path.display().to_string(),
            "fileName": path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("rendu.mp4"),
        })),
        None => Ok(json!({ "cancelled": true })),
    }
}

fn import_cancel_flag() -> &'static Mutex<Option<Arc<AtomicBool>>> {
    static FLAG: OnceLock<Mutex<Option<Arc<AtomicBool>>>> = OnceLock::new();
    FLAG.get_or_init(|| Mutex::new(None))
}

pub fn handle_import_start(
    project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    let path = required_str(params, "path")?;
    if !Path::new(&path).is_file() {
        return Err((
            "invalid_import",
            "Le fichier choisi n’existe plus sur le disque.".to_owned(),
        ));
    }
    let target_new = params
        .get("targetNew")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let render_id = optional_str(params, "renderId");
    let render_name = optional_str(params, "renderName");
    let expected_previous_version_id = optional_str(params, "expectedPreviousVersionId");
    if !target_new && render_id.is_none() {
        return Err((
            "invalid_import",
            "Choisissez le rendu qui reçoit cette nouvelle version.".to_owned(),
        ));
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    if let Ok(mut flag) = import_cancel_flag().lock() {
        *flag = Some(Arc::clone(&cancelled));
    }
    let hub = context.hub.clone();
    let project_id = project_id.to_owned();
    let event_project_id = project_id.clone();
    std::thread::Builder::new()
        .name("ui-v2-video-review-import".to_owned())
        .spawn(move || {
            let result = import_request_cancellable(
                project_id,
                if target_new { None } else { render_id },
                if target_new { render_name } else { None },
                expected_previous_version_id,
                PathBuf::from(path),
                &cancelled,
            );
            if let Ok(mut flag) = import_cancel_flag().lock() {
                *flag = None;
            }
            if let Some(hub) = hub {
                hub.broadcast(&PushEvent::new(
                    "studio.video_review.import_finished",
                    match &result {
                        Ok(version) => json!({
                            "projectId": event_project_id,
                            "ok": true,
                            "version": version,
                        }),
                        Err(error) => json!({
                            "projectId": event_project_id,
                            "ok": false,
                            "error": error,
                        }),
                    },
                ));
            }
        })
        .map_err(|error| {
            (
                "import_start_failed",
                format!("Impossible de démarrer l’inspection du MP4 : {error}"),
            )
        })?;
    Ok(json!({ "started": true }))
}

pub fn handle_import_cancel(_project_id: &str, _params: &Value) -> RpcResult {
    let requested = import_cancel_flag()
        .lock()
        .ok()
        .and_then(|flag| flag.clone())
        .is_some_and(|flag| {
            flag.store(true, Ordering::Release);
            true
        });
    Ok(json!({
        "cancelled": requested,
        "message": if requested {
            "Annulation de l’inspection en cours…"
        } else {
            "Aucune inspection en cours."
        },
    }))
}

pub fn handle_version_export_copy(project_id: &str, params: &Value) -> RpcResult {
    let version_id = required_str(params, "versionId")?;
    let store = open_store().map_err(store_error("video_review.export"))?;
    let version =
        version_in_project(&store, project_id, &version_id).map_err(store_error("video_review.export"))?;
    if !Path::new(&version.storage_path).is_file() {
        return Err((
            "video_review.export",
            "Le fichier de cette version n’est plus disponible.".to_owned(),
        ));
    }
    let render_name = store
        .list_renders(project_id, 0, 100)
        .map_err(store_error("video_review.export"))?
        .into_iter()
        .find(|render| render.render_id == version.render_id)
        .map(|render| render.name)
        .unwrap_or_else(|| "rendu".to_owned());
    let file_name = format!("{render_name} v{}.mp4", version.version_number);
    let Some(target) = rfd::FileDialog::new()
        .set_title("Enregistrer une copie de la version")
        .set_file_name(sanitize_file_name(&file_name))
        .add_filter("Vidéo MP4", &["mp4"])
        .save_file()
    else {
        return Ok(json!({ "cancelled": true }));
    };
    fs::copy(&version.storage_path, &target).map_err(|error| {
        (
            "video_review.export",
            format!("La copie de la version a échoué : {error}"),
        )
    })?;
    let copied = crate::editing_studio::hash_file(&target).map_err(store_error("video_review.export"))?;
    if !copied.eq_ignore_ascii_case(&version.sha256) {
        let _ = fs::remove_file(&target);
        return Err((
            "video_review.export",
            "La copie ne correspond pas au SHA-256 de la version présentée.".to_owned(),
        ));
    }
    Ok(json!({
        "cancelled": false,
        "path": target.display().to_string(),
        "sha256": copied,
    }))
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_control()
                || matches!(character, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '-'
            } else {
                character
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Partage rapide basse résolution (240p ou 360p au choix) pour revue rapide
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct QuickShareState {
    project_id: String,
    run_id: String,
    running: bool,
    resolution: u32,
    progress: f32,
    message: String,
    output_path: Option<String>,
    size_bytes: Option<u64>,
    error: Option<String>,
    cancel_flag: Option<Arc<AtomicBool>>,
}

impl QuickShareState {
    fn to_json_for_project(&self, project_id: &str) -> Value {
        let other_busy = self.running
            && !self.project_id.is_empty()
            && !project_id.is_empty()
            && self.project_id != project_id;
        if other_busy {
            return json!({
                "projectId": project_id,
                "activeProjectId": self.project_id,
                "busyOtherProject": true,
                "runId": "",
                "running": false,
                "resolution": 0,
                "progress": 0.0,
                "message": "",
                "outputPath": Value::Null,
                "sizeBytes": Value::Null,
                "error": Value::Null,
            });
        }
        if !self.project_id.is_empty() && !project_id.is_empty() && self.project_id != project_id {
            return json!({
                "projectId": project_id,
                "activeProjectId": Value::Null,
                "busyOtherProject": false,
                "runId": "",
                "running": false,
                "resolution": 0,
                "progress": 0.0,
                "message": "",
                "outputPath": Value::Null,
                "sizeBytes": Value::Null,
                "error": Value::Null,
            });
        }
        json!({
            "projectId": self.project_id,
            "activeProjectId": if self.running { json!(self.project_id) } else { Value::Null },
            "busyOtherProject": false,
            "runId": self.run_id,
            "running": self.running,
            "resolution": self.resolution,
            "progress": self.progress,
            "message": self.message,
            "outputPath": self.output_path,
            "sizeBytes": self.size_bytes,
            "error": self.error,
        })
    }
}

fn quick_share_state() -> &'static Mutex<QuickShareState> {
    static STATE: OnceLock<Mutex<QuickShareState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(QuickShareState::default()))
}

fn parse_quick_share_resolution(raw_value: Option<&Value>) -> Result<u32, (&'static str, String)> {
    let raw = match raw_value {
        None | Some(Value::Null) => return Ok(360),
        Some(Value::Number(num)) => num.as_u64(),
        Some(Value::String(text)) => text
            .trim()
            .trim_end_matches(['p', 'P'])
            .parse::<u64>()
            .ok(),
        _ => None,
    };
    match raw {
        Some(240) => Ok(240),
        Some(360) => Ok(360),
        _ => Err(invalid(
            "Résolution de partage rapide invalide : choisissez 240p ou 360p.",
        )),
    }
}

fn parse_quick_share_source_mode(raw: Option<String>) -> Result<&'static str, (&'static str, String)> {
    match raw.as_deref() {
        None | Some("live") => Ok("live"),
        Some("render") => Ok("render"),
        Some(other) => Err(invalid(format!(
            "Mode source invalide : '{other}' (attendu 'live' ou 'render')."
        ))),
    }
}

/// Validation stricte d'un segment de chemin identifiant un projet ou une composition,
/// alignée sur `composition::safe_path_component` (`[A-Za-z0-9_-]{1,120}`).
fn safe_path_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

fn quick_share_default_file_name(stem: &str, resolution: u32) -> String {
    let cleaned = sanitize_file_name(stem);
    let trimmed = cleaned.trim().trim_matches('.');
    let base = if trimmed.is_empty() { "video" } else { trimmed };
    format!("{base}_partage_{resolution}p.mp4")
}

fn ensure_mp4_extension(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
    {
        path
    } else {
        let mut os = path.into_os_string();
        os.push(".mp4");
        PathBuf::from(os)
    }
}

fn unique_temp_mp4_sibling(dest: &Path, run_id: &str) -> PathBuf {
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("partage.mp4");
    parent.join(format!(".{name}.{run_id}.tmp.mp4"))
}

struct TempMp4Guard {
    path: PathBuf,
    armed: bool,
}

impl TempMp4Guard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempMp4Guard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

enum QuickShareSource {
    LiveComposition {
        composition: Box<Composition>,
        composition_root: PathBuf,
        out_w: u32,
        out_h: u32,
    },
    RenderedFile {
        source_path: PathBuf,
        out_w: u32,
        out_h: u32,
    },
}

fn broadcast_quick_share_progress(
    hub: &Option<Arc<super::ws::EventHub>>,
    project_id: &str,
    run_id: &str,
    resolution: u32,
    progress: f32,
    message: &str,
    output_path: &Path,
) {
    let clamped = progress.clamp(0.0, 0.99);
    if let Ok(mut guard) = quick_share_state().lock()
        && guard.run_id == run_id
    {
        guard.progress = clamped;
        guard.message = message.to_owned();
    }
    if let Some(event_hub) = hub {
        event_hub.broadcast(&PushEvent::new(
            "studio.video_review.quick_share_progress",
            json!({
                "projectId": project_id,
                "runId": run_id,
                "running": true,
                "resolution": resolution,
                "progress": clamped,
                "message": message,
                "outputPath": output_path.to_string_lossy(),
            }),
        ));
    }
}

pub fn handle_quick_share_start(
    project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    if project_id.trim().is_empty() {
        return Err(("no_active_project", "Sélectionnez d’abord un projet actif.".to_owned()));
    }
    // Lecture directe dans `handle_quick_share_start` pour la détection statique `rpc-catalog.mjs`.
    let resolution = parse_quick_share_resolution(params.get("resolution"))?;
    let source_mode = parse_quick_share_source_mode(optional_str(params, "sourceMode"))?;
    let explicit_output = optional_str(params, "outputPath");

    if context.render_controller.is_running() {
        return Err((
            "quick_share_busy",
            "Un export ou un rendu est déjà en cours dans le Studio. Attendez sa fin avant de lancer le partage rapide."
                .to_owned(),
        ));
    }

    if let Ok(guard) = quick_share_state().lock()
        && guard.running
    {
        return Err((
            "quick_share_busy",
            "Un partage rapide est déjà en cours. Attendez sa fin ou annulez-le.".to_owned(),
        ));
    }

    let store = open_store().map_err(store_error("video_review.quick_share"))?;
    let (source, default_stem, out_w, out_h, lease_resource_id) = if source_mode == "render" {
        let version_id = required_str(params, "versionId")?;
        let version = version_in_project(&store, project_id, &version_id)
            .map_err(store_error("video_review.quick_share"))?;
        let src_path = PathBuf::from(&version.storage_path);
        if !src_path.is_file() {
            return Err((
                "video_review.quick_share",
                "Le fichier vidéo de cette version n’est plus disponible.".to_owned(),
            ));
        }
        if version.width < 2 || version.height < 2 {
            return Err((
                "video_review.quick_share",
                "Cette version ne contient pas de flux vidéo redimensionnable.".to_owned(),
            ));
        }
        let render_name = store
            .list_renders(project_id, 0, 100)
            .map_err(store_error("video_review.quick_share"))?
            .into_iter()
            .find(|render| render.render_id == version.render_id)
            .map(|render| render.name)
            .unwrap_or_else(|| "rendu".to_owned());
        let (w, h) = preview_size(version.width, version.height, resolution)
            .map_err(store_error("video_review.quick_share"))?;
        (
            QuickShareSource::RenderedFile {
                source_path: src_path,
                out_w: w,
                out_h: h,
            },
            format!("{render_name}_v{}", version.version_number),
            w,
            h,
            version.version_id,
        )
    } else {
        let comps = store
            .list_compositions(project_id)
            .map_err(store_error("video_review.quick_share"))?;
        let requested_cid = optional_str(params, "compositionId");
        let comp = if let Some(cid) = requested_cid {
            comps
                .into_iter()
                .find(|c| c.composition_id == cid)
                .ok_or((
                    "video_review.quick_share",
                    format!("Composition introuvable : {cid}"),
                ))?
        } else {
            comps.into_iter().next().ok_or((
                "video_review.quick_share",
                "Aucune composition disponible dans ce projet.".to_owned(),
            ))?
        };
        let has_visuals = !comp.video_clips.is_empty()
            || !comp.image_clips.is_empty()
            || !comp.text_clips.is_empty()
            || !comp.graphic_clips.is_empty()
            || !comp.quiz_clips.is_empty()
            || !comp.image_sequencers.is_empty();
        if !has_visuals {
            return Err((
                "video_review.quick_share",
                "Ajoutez au moins un visuel ou un titre avant de lancer un partage rapide vidéo."
                    .to_owned(),
            ));
        }
        comp.validate()
            .map_err(store_error("video_review.quick_share"))?;
        let (w, h) = preview_size(comp.width.max(2), comp.height.max(2), resolution)
            .map_err(store_error("video_review.quick_share"))?;
        let desktop = crate::desktop_data::root()
            .map_err(store_error("video_review.quick_share"))?;
        let safe_pid =
            safe_path_component(project_id).map_err(store_error("video_review.quick_share"))?;
        let safe_cid = safe_path_component(&comp.composition_id)
            .map_err(store_error("video_review.quick_share"))?;
        let composition_root = desktop
            .join("editing-studio")
            .join(safe_pid)
            .join("compositions")
            .join(safe_cid);
        let stem = comp.name.clone();
        let resource_id = comp.composition_id.clone();
        (
            QuickShareSource::LiveComposition {
                composition: Box::new(comp),
                composition_root,
                out_w: w,
                out_h: h,
            },
            stem,
            w,
            h,
            resource_id,
        )
    };

    let suggested = quick_share_default_file_name(&default_stem, resolution);
    let dest_path = if let Some(explicit) = explicit_output {
        ensure_mp4_extension(PathBuf::from(explicit))
    } else {
        let Some(chosen) = rfd::FileDialog::new()
            .set_title(format!("Enregistrer le partage rapide ({resolution}p)"))
            .set_file_name(&suggested)
            .add_filter("Vidéo MP4", &["mp4"])
            .save_file()
        else {
            return Ok(json!({ "ok": true, "cancelled": true }));
        };
        ensure_mp4_extension(chosen)
    };

    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| {
            (
                "video_review.quick_share",
                format!("Création du dossier de destination impossible : {e}"),
            )
        })?;
    }

    // Revérifie `render_controller` après le retour du dialogue OS et acquiert un bail `Render`.
    if context.render_controller.is_running() {
        return Err((
            "quick_share_busy",
            "Un export ou un rendu a démarré pendant le choix du fichier.".to_owned(),
        ));
    }
    let lease_request = LeaseAcquireRequest {
        account_id: None,
        project_id: project_id.to_owned(),
        scope_kind: Some(LeaseScopeKind::Render),
        resource_id: Some(lease_resource_id),
        owner_kind: Some(LeaseOwnerKind::BackgroundJob),
        owner_id: "quick_share_worker".to_owned(),
        owner_label: "Partage rapide".to_owned(),
        owner_pid: None,
        mode: None,
        task_summary: format!("Partage rapide {resolution}p"),
        ttl_ms: None,
        progress_current: Some(0),
        progress_total: Some(100),
    };
    let active_lease = ScopedZoneLease::acquire(lease_request, context.hub.clone(), false)
        .map_err(|error| ("quick_share_busy", error.message))?;

    let run_id = format!("qs_{}", uuid::Uuid::new_v4().simple());
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let initial_msg = format!("Préparation du partage rapide {resolution}p ({out_w}×{out_h})…");
    {
        let mut guard = quick_share_state()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.running {
            return Err((
                "quick_share_busy",
                "Un partage rapide est déjà en cours.".to_owned(),
            ));
        }
        *guard = QuickShareState {
            project_id: project_id.to_owned(),
            run_id: run_id.clone(),
            running: true,
            resolution,
            progress: 0.03,
            message: initial_msg.clone(),
            output_path: Some(dest_path.to_string_lossy().into_owned()),
            size_bytes: None,
            error: None,
            cancel_flag: Some(Arc::clone(&cancel_flag)),
        };
    }

    let hub = context.hub.clone();
    let worker_project_id = project_id.to_owned();
    let worker_run_id = run_id.clone();
    let worker_dest = dest_path.clone();

    std::thread::Builder::new()
        .name("ui-v2-video-review-quick-share".to_owned())
        .spawn(move || {
            let mut active_lease = active_lease;
            let started = Instant::now();
            let mut temp_guard =
                TempMp4Guard::new(unique_temp_mp4_sibling(&worker_dest, &worker_run_id));
            broadcast_quick_share_progress(
                &hub,
                &worker_project_id,
                &worker_run_id,
                resolution,
                0.05,
                &initial_msg,
                &worker_dest,
            );

            let exec_result: Result<(), String> = match source {
                QuickShareSource::RenderedFile {
                    source_path,
                    out_w,
                    out_h,
                } => {
                    let mut on_progress = |pct: f32, msg: &str| {
                        let pct_u32 = (pct.clamp(0.0, 1.0) * 100.0).round() as u32;
                        if active_lease.heartbeat_if_due(4_000, Some(pct_u32), Some(100), Some(msg))
                        {
                            cancel_flag.store(true, Ordering::Release);
                        }
                        broadcast_quick_share_progress(
                            &hub,
                            &worker_project_id,
                            &worker_run_id,
                            resolution,
                            pct,
                            msg,
                            &worker_dest,
                        );
                    };
                    transcode_lightweight_mp4(
                        &source_path,
                        temp_guard.path(),
                        out_w,
                        out_h,
                        resolution,
                        &cancel_flag,
                        &mut on_progress,
                    )
                }
                QuickShareSource::LiveComposition {
                    mut composition,
                    composition_root,
                    out_w,
                    out_h,
                } => {
                    let _ = fs::create_dir_all(&composition_root);
                    let mut baked_any = false;
                    let bake_res: Result<(), String> = (|| {
                        let dirty =
                            find_dirty_live_scene_clip_ids(&worker_project_id, &composition, None)?;
                        if dirty.is_empty() {
                            return Ok(());
                        }
                        baked_any = true;
                        let mut bake_store = StudioStore::open()?;
                        let summary = ensure_dirty_live_scenes_baked_with_progress(
                            &mut bake_store,
                            &worker_project_id,
                            &mut composition,
                            None,
                            Some(&cancel_flag),
                            |progress| {
                                let frac = progress.index.saturating_sub(1) as f32
                                    / progress.total.max(1) as f32;
                                let pct = 0.05 + frac * 0.30;
                                let msg = format!(
                                    "Cuisson LiveScene {}/{} · {}…",
                                    progress.index, progress.total, progress.component
                                );
                                let pct_u32 = (pct * 100.0).round() as u32;
                                if active_lease.heartbeat_if_due(
                                    4_000,
                                    Some(pct_u32),
                                    Some(100),
                                    Some(msg.as_str()),
                                ) {
                                    cancel_flag.store(true, Ordering::Release);
                                }
                                broadcast_quick_share_progress(
                                    &hub,
                                    &worker_project_id,
                                    &worker_run_id,
                                    resolution,
                                    pct,
                                    &msg,
                                    &worker_dest,
                                );
                            },
                        )?;
                        if !summary.baked_clip_ids.is_empty()
                            && let Some(event_hub) = &hub
                        {
                            event_hub.broadcast(&PushEvent::new(
                                "studio.composition.updated",
                                json!({
                                    "projectId": worker_project_id,
                                    "composition": &composition,
                                }),
                            ));
                        }
                        if summary.cancelled || cancel_flag.load(Ordering::Acquire) {
                            return Err(CANCELLED.to_owned());
                        }
                        Ok(())
                    })();

                    match bake_res {
                        Err(err) => Err(err),
                        Ok(()) => {
                            let render_start = if baked_any { 0.35_f32 } else { 0.06_f32 };
                            let request = NativeRenderRequest {
                                composition: &composition,
                                range_us: None,
                                output: temp_guard.path(),
                                composition_root: &composition_root,
                                output_size: Some((out_w, out_h)),
                                audio: AudioMode::Direct,
                            };
                            let mut last_pct = render_start;
                            let mut last_emit = Instant::now() - Duration::from_secs(1);
                            execute_native_unified_render(&request, &cancel_flag, &mut |step| {
                                if let Some(step) = step {
                                    let mut reached_end = false;
                                    if let Some(done) = step.done {
                                        if done >= 0.99 {
                                            reached_end = true;
                                        }
                                        last_pct = (render_start
                                            + done.clamp(0.0, 1.0) * (0.96 - render_start))
                                            .min(0.96);
                                    }
                                    let pct_u32 = (last_pct * 100.0).round() as u32;
                                    if active_lease.heartbeat_if_due(
                                        4_000,
                                        Some(pct_u32),
                                        Some(100),
                                        Some(step.message.as_str()),
                                    ) {
                                        cancel_flag.store(true, Ordering::Release);
                                    }
                                    if reached_end || last_emit.elapsed() >= Duration::from_millis(250)
                                    {
                                        last_emit = Instant::now();
                                        broadcast_quick_share_progress(
                                            &hub,
                                            &worker_project_id,
                                            &worker_run_id,
                                            resolution,
                                            last_pct,
                                            &step.message,
                                            &worker_dest,
                                        );
                                    }
                                }
                                Ok(())
                            })
                            .map(|_| ())
                        }
                    }
                }
            };

            let final_result: Result<u64, (bool, String)> = match exec_result {
                Ok(()) => {
                    if cancel_flag.load(Ordering::Acquire) {
                        Err((true, "Partage rapide annulé.".to_owned()))
                    } else {
                        if worker_dest.exists() {
                            let _ = fs::remove_file(&worker_dest);
                        }
                        match fs::rename(temp_guard.path(), &worker_dest) {
                            Ok(()) => {
                                temp_guard.disarm();
                                fs::metadata(&worker_dest)
                                    .map(|meta| meta.len())
                                    .map_err(|e| {
                                        (
                                            false,
                                            format!(
                                                "Vérification du fichier exporté impossible : {e}"
                                            ),
                                        )
                                    })
                            }
                            Err(error) => Err((
                                false,
                                format!("Enregistrement final du MP4 impossible : {error}"),
                            )),
                        }
                    }
                }
                Err(error) => {
                    let was_cancelled =
                        cancel_flag.load(Ordering::Acquire) || error == CANCELLED;
                    Err((
                        was_cancelled,
                        if was_cancelled {
                            "Partage rapide annulé.".to_owned()
                        } else {
                            error
                        },
                    ))
                }
            };

            drop(active_lease);

            let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let payload = match final_result {
                Ok(size_bytes) => {
                    if let Ok(mut guard) = quick_share_state().lock()
                        && guard.run_id == worker_run_id
                    {
                        guard.running = false;
                        guard.progress = 1.0;
                        guard.message = format!("Partage {resolution}p prêt.");
                        guard.size_bytes = Some(size_bytes);
                        guard.error = None;
                        guard.cancel_flag = None;
                    }
                    json!({
                        "projectId": worker_project_id,
                        "runId": worker_run_id,
                        "running": false,
                        "ok": true,
                        "cancelled": false,
                        "resolution": resolution,
                        "width": out_w,
                        "height": out_h,
                        "outputPath": worker_dest.to_string_lossy(),
                        "sizeBytes": size_bytes,
                        "durationMs": duration_ms,
                    })
                }
                Err((was_cancelled, message)) => {
                    if let Ok(mut guard) = quick_share_state().lock()
                        && guard.run_id == worker_run_id
                    {
                        guard.running = false;
                        guard.progress = 0.0;
                        guard.message = message.clone();
                        guard.error = if was_cancelled { None } else { Some(message.clone()) };
                        guard.cancel_flag = None;
                    }
                    json!({
                        "projectId": worker_project_id,
                        "runId": worker_run_id,
                        "running": false,
                        "ok": false,
                        "cancelled": was_cancelled,
                        "resolution": resolution,
                        "width": out_w,
                        "height": out_h,
                        "outputPath": worker_dest.to_string_lossy(),
                        "durationMs": duration_ms,
                        "error": if was_cancelled { Value::Null } else { json!(message) },
                    })
                }
            };
            if let Some(event_hub) = hub {
                event_hub.broadcast(&PushEvent::new(
                    "studio.video_review.quick_share_finished",
                    payload,
                ));
            }
        })
        .map_err(|error| {
            if let Ok(mut guard) = quick_share_state().lock() {
                guard.running = false;
                guard.cancel_flag = None;
            }
            (
                "quick_share_start_failed",
                format!("Impossible de démarrer le partage rapide : {error}"),
            )
        })?;

    Ok(json!({
        "ok": true,
        "started": true,
        "cancelled": false,
        "runId": run_id,
        "resolution": resolution,
        "width": out_w,
        "height": out_h,
        "outputPath": dest_path.to_string_lossy(),
    }))
}

pub fn handle_quick_share_cancel(project_id: &str, _params: &Value) -> RpcResult {
    let requested = quick_share_state()
        .lock()
        .ok()
        .and_then(|guard| {
            let same_project =
                project_id.trim().is_empty() || guard.project_id == project_id.trim();
            if guard.running && same_project {
                guard.cancel_flag.clone()
            } else {
                None
            }
        })
        .is_some_and(|flag| {
            flag.store(true, Ordering::Release);
            true
        });
    Ok(json!({
        "ok": true,
        "cancelled": requested,
        "message": if requested {
            "Annulation du partage rapide en cours…"
        } else {
            "Aucun partage rapide en cours pour ce projet."
        },
    }))
}

pub fn handle_quick_share_status(project_id: &str, _params: &Value) -> RpcResult {
    let guard = quick_share_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Ok(guard.to_json_for_project(project_id.trim()))
}

pub fn handle_share_instant(project_id: &str, params: &Value) -> RpcResult {
    let version_id = required_str(params, "versionId")?;
    let frame_index = required_u64(params, "frameIndex")?;
    let project_title = optional_str(params, "projectTitle").unwrap_or_else(|| "Montage".to_owned());
    let store = open_store().map_err(store_error("video_review.share"))?;
    let version =
        version_in_project(&store, project_id, &version_id).map_err(store_error("video_review.share"))?;
    let render_id = optional_str(params, "renderId").unwrap_or_else(|| version.render_id.clone());
    let index = frame_index_for(&version).map_err(store_error("video_review.share"))?;
    let frame = index.point(frame_index).ok_or((
        "video_review.share",
        "Le timecode exact de cette image n’est pas disponible.".to_owned(),
    ))?;
    let receipt = crate::services::context_share::share_review_instant_sync(
        &project_title,
        project_id,
        &render_id,
        &version,
        frame,
    )
    .map_err(store_error("video_review.share"))?;
    Ok(json!({
        "folder": receipt.folder.display().to_string(),
        "manifestPath": receipt.manifest_path.display().to_string(),
        "summaryPath": receipt.summary_path.display().to_string(),
        "clipboardText": receipt.clipboard_text,
        "targetLabel": receipt.target_label,
    }))
}

/// Bouton « ✦ Retoucher » de l'aperçu : met la demande dans la file lue par les agents.
pub fn handle_submit_targeted(
    project_id: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mut payload = params.clone();
    if let Some(fields) = payload.as_object_mut() {
        fields
            .entry("projectId")
            .or_insert_with(|| json!(project_id));
    }
    let request: TargetedEditRequest = serde_json::from_value(payload)
        .map_err(|error| ("invalid_params", format!("Retouche ciblée invalide : {error}")))?;
    let receipt = StudioStore::open()
        .and_then(|mut store| store.submit_targeted_edit(&request))
        .map_err(|error| ("targeted_edit_error", error))?;
    events.push(PushEvent::new(
        "studio.corrections.updated",
        json!({ "projectId": request.project_id, "pendingCount": receipt.pending_count }),
    ));
    Ok(json!(receipt))
}

/// Point d’entrée unique des méthodes `studio.video_review.*` (`handlers::dispatch`).
pub fn dispatch(
    method: &str,
    project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> Option<RpcResult> {
    let result = match method {
        "studio.video_review.state" => handle_state(project_id, params),
        "studio.video_review.live_state" => handle_live_state(project_id, params),
        "studio.video_review.request_live_proof" => handle_request_live_proof(project_id, params),
        "studio.video_review.frame_index" => handle_frame_index(project_id, params, context),
        "studio.video_review.render_thumbnail" => handle_render_thumbnail(project_id, params),
        "studio.video_review.request_proof" => handle_request_proof(project_id, params),
        "studio.video_review.save_draft" => handle_save_draft(project_id, params),
        "studio.video_review.draft.discard" => handle_draft_discard(project_id, params),
        "studio.video_review.save_comment" => handle_save_comment(project_id, params),
        "studio.video_review.comment.edit" => handle_comment_edit(project_id, params),
        "studio.video_review.comment.set_batch_selected" => {
            handle_comment_set_batch_selected(project_id, params)
        }
        "studio.video_review.comment.resolve" => handle_comment_resolve(project_id, params),
        "studio.video_review.comment.reopen" => handle_comment_reopen(project_id, params),
        "studio.video_review.comment.withdraw" => handle_comment_withdraw(project_id, params),
        "studio.video_review.comment.history" => handle_comment_history(project_id, params),
        "studio.video_review.batch.create" => handle_batch_create(project_id, params),
        "studio.video_review.correction_review" => handle_correction_review(project_id, params),
        "studio.video_review.import.pick_file" => handle_import_pick_file(project_id, params),
        "studio.video_review.import.start" => handle_import_start(project_id, params, context),
        "studio.video_review.import.cancel" => handle_import_cancel(project_id, params),
        "studio.video_review.quick_share.start" => {
            handle_quick_share_start(project_id, params, context)
        }
        "studio.video_review.quick_share.cancel" => handle_quick_share_cancel(project_id, params),
        "studio.video_review.quick_share.status" => handle_quick_share_status(project_id, params),
        "studio.video_review.version.export_copy" => handle_version_export_copy(project_id, params),
        "studio.video_review.share_instant" => handle_share_instant(project_id, params),
        _ => return None,
    };
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::{
        ensure_mp4_extension, parse_quick_share_resolution, parse_quick_share_source_mode,
        quick_share_default_file_name, safe_path_component, sanitize_file_name,
    };
    use crate::editing_studio::native_export::preview_size;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn export_file_names_strip_reserved_characters() {
        assert_eq!(sanitize_file_name("Rendu: final/v2"), "Rendu- final-v2");
        assert_eq!(sanitize_file_name("Clip *1*"), "Clip -1-");
    }

    #[test]
    fn quick_share_resolution_and_source_mode_are_strictly_validated() {
        assert_eq!(parse_quick_share_resolution(None).unwrap(), 360);
        assert_eq!(parse_quick_share_resolution(Some(&json!(240))).unwrap(), 240);
        assert_eq!(parse_quick_share_resolution(Some(&json!("360p"))).unwrap(), 360);
        assert!(parse_quick_share_resolution(Some(&json!(720))).is_err());
        assert!(parse_quick_share_resolution(Some(&json!(1080))).is_err());

        assert_eq!(parse_quick_share_source_mode(None).unwrap(), "live");
        assert_eq!(parse_quick_share_source_mode(Some("live".into())).unwrap(), "live");
        assert_eq!(parse_quick_share_source_mode(Some("render".into())).unwrap(), "render");
        assert!(parse_quick_share_source_mode(Some("rendr".into())).is_err());
    }

    #[test]
    fn quick_share_safe_path_component_rejects_traversal() {
        assert_eq!(safe_path_component("00000020").unwrap(), "00000020");
        assert_eq!(safe_path_component("comp_main-1").unwrap(), "comp_main-1");
        assert!(safe_path_component("..").is_err());
        assert!(safe_path_component("../escape").is_err());
        assert!(safe_path_component("").is_err());
    }

    #[test]
    fn quick_share_dimensions_and_filenames_are_well_formed() {
        assert_eq!(preview_size(1920, 1080, 240).unwrap(), (426, 240));
        assert_eq!(preview_size(1920, 1080, 360).unwrap(), (640, 360));
        assert_eq!(preview_size(1080, 1920, 360).unwrap(), (360, 640));
        assert_eq!(
            quick_share_default_file_name("EP01: Bench/Lab", 240),
            "EP01- Bench-Lab_partage_240p.mp4"
        );
        assert_eq!(
            ensure_mp4_extension(PathBuf::from("C:/tmp/revue")),
            PathBuf::from("C:/tmp/revue.mp4")
        );
        assert_eq!(
            ensure_mp4_extension(PathBuf::from("C:/tmp/revue.MP4")),
            PathBuf::from("C:/tmp/revue.MP4")
        );
    }
}
