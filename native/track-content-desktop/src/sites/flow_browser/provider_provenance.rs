//! Scellage automatique de provenance commerciale lors des imports/téléchargements CEF.

use serde_json::{Value, json};

use crate::editing_studio::ai_video_pool::{
    OriginKind, build_provenance_from_url, load_builtin_registry,
    provenance_store::upsert_provenance,
};
use crate::storage::Database;

/// Classe la page source d'un téléchargement CEF, scelle `MediaProvenanceV1` en SQLite
/// par `sha256` et retourne un résumé JSON léger à fusionner dans les métadonnées d'artefact.
pub(crate) fn seal_browser_import_provenance(
    project_id: &str,
    source_page_url: &str,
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
    Some(json!({
        "providerId": provenance.provider_id,
        "commercialStatus": provenance.commercial_status,
        "watermarkStatus": provenance.watermark_status,
        "hasEmbeddedAiAudio": provenance.has_embedded_ai_audio,
        "needsEndcardTrimMs": provenance.needs_endcard_trim_ms,
    }))
}
