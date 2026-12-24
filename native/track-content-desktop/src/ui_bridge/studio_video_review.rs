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
use crate::editing_studio::targeted_edits::TargetedEditRequest;
use crate::editing_studio::{
    CommentDraft, FrameIndex, FramePoint, StudioStore, Version, import_request_cancellable,
    inspect_media_cancellable, save_frame_proof,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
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
    std::fs::copy(&version.storage_path, &target).map_err(|error| {
        (
            "video_review.export",
            format!("La copie de la version a échoué : {error}"),
        )
    })?;
    let copied = crate::editing_studio::hash_file(&target).map_err(store_error("video_review.export"))?;
    if !copied.eq_ignore_ascii_case(&version.sha256) {
        let _ = std::fs::remove_file(&target);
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
        "studio.video_review.version.export_copy" => handle_version_export_copy(project_id, params),
        "studio.video_review.share_instant" => handle_share_instant(project_id, params),
        _ => return None,
    };
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::sanitize_file_name;

    #[test]
    fn export_file_names_strip_reserved_characters() {
        assert_eq!(sanitize_file_name("Rendu: final/v2"), "Rendu- final-v2");
        assert_eq!(sanitize_file_name("Clip *1*"), "Clip -1-");
    }
}
