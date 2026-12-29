//! Scellage automatique de provenance commerciale lors des imports/téléchargements CEF
//! + clôture automatique FIFO d'un job armé dans `assisted_generation.db` (Lot C).

use serde_json::{Value, json};

use crate::assisted_generation::store::AssistedGenerationStore;
use crate::editing_studio::ai_video_pool::{
    OriginKind, build_provenance_from_url, load_builtin_registry,
    provenance_store::upsert_provenance,
};
use crate::storage::Database;

/// Résout un éventuel job armé (FIFO par `(page_id, allowed_hosts)`) pour router un
/// téléchargement CEF directement vers le projet cible du job armé (jamais le mauvais projet).
pub(crate) fn match_armed_assisted_project(
    page_id: Option<i32>,
    source_page_url: &str,
) -> Option<(String, String)> {
    let store = AssistedGenerationStore::open().ok()?;
    let job = store
        .match_armed_job_for_download(page_id, source_page_url)
        .ok()??;
    Some((job.job_id, job.project_id))
}

/// Classe la page source d'un téléchargement CEF, scelle `MediaProvenanceV1` en SQLite
/// par `sha256`, clôture un éventuel job armé correspondant (en persistant le vrai chemin
/// local livré) et retourne un résumé JSON léger.
pub(crate) fn seal_browser_import_provenance(
    project_id: &str,
    source_page_url: &str,
    final_media_path: &str,
    media_kind: &str,
    sha256: &str,
    model_hint: Option<&str>,
) -> Option<Value> {
    let origin_kind = match media_kind {
        "video" => OriginKind::AiVideo,
        "image" => OriginKind::AiImage,
        _ => return None,
    };
    let registry = load_builtin_registry().ok()?;
    let provenance = build_provenance_from_url(
        &registry,
        source_page_url,
        origin_kind,
        model_hint,
        None,
    )?;
    if let Ok(db) = Database::open() {
        let _ = upsert_provenance(&db.connection, sha256, project_id, &provenance);
    }
    if let Ok(mut assisted_store) = AssistedGenerationStore::open()
        && let Ok(Some(job)) =
            assisted_store.match_armed_job_for_project_delivery(project_id, source_page_url)
        && assisted_store
            .mark_delivered_in_place(&job.job_id, final_media_path, sha256, "cef_armed_download")
            .is_ok()
    {
        crate::events::cli_notify::notify_event(
            "assisted.queue.changed",
            json!({
                "reason": "cef_armed_download",
                "jobId": job.job_id,
                "projectId": project_id,
            }),
        );
    }
    Some(json!({
        "providerId": provenance.provider_id,
        "commercialStatus": provenance.commercial_status,
        "watermarkStatus": provenance.watermark_status,
        "hasEmbeddedAiAudio": provenance.has_embedded_ai_audio,
        "needsEndcardTrimMs": provenance.needs_endcard_trim_ms,
    }))
}
