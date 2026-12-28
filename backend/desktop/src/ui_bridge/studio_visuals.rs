//! Vue 6 — Atelier « Visuels du script » (`script_visuals`).
//!
//! Le pont UI v2 expose l'état et les mutations canoniques. La persistance,
//! les validations métier, les révisions et les reçus restent dans
//! `editing_studio::script_visuals*`.

use crate::editing_studio::{
    ScriptVisualDocument, ScriptVisualEdit, StudioStore, apply_script_visual_edits_for_composition,
    cancel_script_visual_transfer_operation, derive_visual_passages, evaluate_script_visuals,
    reconcile_script_visual_transfer_operation, resume_script_visual_transfer_operation,
    snap_script_visual_time_to_frame, transfer_script_visual_placement,
    undo_script_visual_transfer, ScriptVisualTransferRequest,
    ScriptVisualCandidate, ScriptVisualOrigin, ScriptVisualRecommendationRole,
    VisualCandidateKind, hash_file,
};
use image::GenericImageView;
use serde_json::{Value, json};

fn required_str<'a>(
    params: &'a Value,
    key: &str,
) -> Result<&'a str, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or((
            "invalid_params",
            format!("Le paramètre `{key}` est requis."),
        ))
}

fn load_or_create_document(
    store: &mut StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<ScriptVisualDocument, (&'static str, String)> {
    if let Some(document) = store
        .load_script_visual_document_for_composition(project_id, composition_id)
        .map_err(|error| ("document_load_failed", error))?
    {
        return Ok(document);
    }

    let document = ScriptVisualDocument::new_for_composition(project_id, composition_id);
    store
        .save_script_visual_document(&document)
        .map_err(|error| ("document_save_failed", error))
}

fn composition_param(params: &Value) -> Option<&str> {
    params
        .get("compositionId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

pub fn handle_visuals_state(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let composition_id = composition_param(params);
    let document = load_or_create_document(&mut store, project_id, composition_id)?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    let active_composition = composition_id
        .and_then(|id| compositions.iter().find(|item| item.composition_id == id))
        .or_else(|| compositions.first());
    let receipts = store
        .list_script_visual_transfer_receipts(project_id, &document.document_id)
        .map_err(|error| ("receipts_load_failed", error))?;
    let check = evaluate_script_visuals(
        &document,
        active_composition,
        &receipts,
        params
            .get("scopeActId")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty()),
        params
            .get("strict")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    );

    let mut document_value =
        serde_json::to_value(&document).map_err(|error| ("serialization_failed", error.to_string()))?;
    let mut passages_derived = false;
    let derived_passages_count = if document.passages.is_empty()
        && let Some(comp) = active_composition
    {
        let derived = derive_visual_passages(comp);
        if !derived.is_empty() {
            document_value["passages"] = serde_json::to_value(&derived)
                .map_err(|error| ("serialization_failed", error.to_string()))?;
            passages_derived = true;
        }
        derived.len()
    } else {
        document.passages.len()
    };
    let timeline_visual_clips: Vec<Value> = if let Some(comp) = active_composition {
        let mut items: Vec<(i64, Value)> = Vec::new();
        for clip in &comp.image_clips {
            let asset = comp.assets.iter().find(|a| a.asset_id == clip.asset_id);
            let track_name = comp
                .tracks
                .iter()
                .find(|t| t.track_id == clip.track_id)
                .map(|t| t.name.as_str())
                .unwrap_or("Visuels");
            items.push((
                clip.start_us,
                json!({
                    "clipId": clip.clip_id,
                    "assetId": clip.asset_id,
                    "trackId": clip.track_id,
                    "trackName": track_name,
                    "name": asset.map(|a| a.name.as_str()).unwrap_or(&clip.clip_id),
                    "localPath": asset.map(|a| a.path.as_str()).unwrap_or(""),
                    "kind": "image",
                    "startUs": clip.start_us,
                    "durationUs": clip.duration_us,
                }),
            ));
        }
        for clip in &comp.video_clips {
            let asset = comp.assets.iter().find(|a| a.asset_id == clip.asset_id);
            let track_name = comp
                .tracks
                .iter()
                .find(|t| t.track_id == clip.track_id)
                .map(|t| t.name.as_str())
                .unwrap_or("Vidéo");
            items.push((
                clip.start_us,
                json!({
                    "clipId": clip.clip_id,
                    "assetId": clip.asset_id,
                    "trackId": clip.track_id,
                    "trackName": track_name,
                    "name": asset.map(|a| a.name.as_str()).unwrap_or(&clip.clip_id),
                    "localPath": asset.map(|a| a.path.as_str()).unwrap_or(""),
                    "kind": "video",
                    "startUs": clip.start_us,
                    "durationUs": clip.duration_us,
                }),
            ));
        }
        items.sort_by_key(|(start_us, _)| *start_us);
        items.into_iter().map(|(_, value)| value).collect()
    } else {
        Vec::new()
    };
    let timeline_visual_count = timeline_visual_clips.len();
    let to_illustrate_count = if passages_derived {
        derived_passages_count
    } else {
        document
            .passages
            .iter()
            .filter(|passage| {
                !document
                    .placements
                    .iter()
                    .any(|placement| placement.passage_ids.contains(&passage.passage_id))
            })
            .count()
    };
    if let Some(candidates) = document_value
        .get_mut("candidates")
        .and_then(Value::as_array_mut)
    {
        for (index, candidate) in candidates.iter_mut().enumerate() {
            if let Some(object) = candidate.as_object_mut() {
                let title = object
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Candidat")
                    .to_owned();
                object.insert("label".to_owned(), json!(title));
                object.insert(
                    "rationale".to_owned(),
                    object
                        .get("rationale")
                        .cloned()
                        .unwrap_or(Value::String(String::new())),
                );
                object.insert(
                    "sourceUrl".to_owned(),
                    object.get("source_url").cloned().unwrap_or(Value::String(String::new())),
                );
                object.insert(
                    "localPath".to_owned(),
                    object.get("media_path").cloned().unwrap_or(Value::String(String::new())),
                );
                object.insert(
                    "rightsDeclared".to_owned(),
                    json!(document.candidates[index].rights_declared()),
                );
                object.insert(
                    "mediaIsFingerprintable".to_owned(),
                    json!(document.candidates[index].media_is_fingerprintable()),
                );
                object.insert(
                    "mediaDurationUs".to_owned(),
                    json!(document.candidates[index].media_duration_us),
                );
            }
        }
    }
    Ok(json!({
        "document": document_value,
        "compositions": compositions,
        "activeCompositionId": active_composition.map(|item| item.composition_id.clone()),
        "transferReceipts": receipts,
        "check": check,
        "candidateCount": document.candidates.len(),
        "placementCount": document.placements.len(),
        "toIllustrateCount": to_illustrate_count,
        "passagesDerived": passages_derived,
        "timelineVisualClips": timeline_visual_clips,
        "timelineVisualCount": timeline_visual_count,
    }))
}

/// Matérialise explicitement dans `ScriptVisualDocument` les passages dérivés
/// depuis la timeline (`effective_passages`) et sauvegarde en base.
pub fn handle_visuals_sync_from_script(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let composition_id = composition_param(params);
    let mut document = load_or_create_document(&mut store, project_id, composition_id)?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    let active_composition = composition_id
        .and_then(|id| compositions.iter().find(|item| item.composition_id == id))
        .or_else(|| compositions.first())
        .ok_or((
            "composition_not_found",
            "Aucune composition active pour synchroniser les passages.".to_owned(),
        ))?;
    let derived = derive_visual_passages(active_composition);
    let synced_count = derived.len();
    if synced_count > 0 {
        document.passages = derived;
        store
            .save_script_visual_document(&document)
            .map_err(|error| ("document_save_failed", error))?;
    }
    let mut state = handle_visuals_state(project_id, params)?;
    if let Some(obj) = state.as_object_mut() {
        obj.insert("syncedCount".to_owned(), json!(synced_count));
    }
    Ok(state)
}

pub fn handle_visuals_apply(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let document_id = required_str(params, "documentId")?;
    let expected_revision = params
        .get("expectedRevision")
        .and_then(Value::as_u64)
        .ok_or((
            "invalid_params",
            "La révision attendue du document Visuels est requise.".to_owned(),
        ))?;
    let raw_operations = params.get("operations").ok_or((
        "invalid_params",
        "Le lot d’opérations Visuels est requis.".to_owned(),
    ))?;
    let operations: Vec<ScriptVisualEdit> =
        serde_json::from_value(raw_operations.clone()).map_err(|error| {
            (
                "invalid_params",
                format!("Opérations Visuels invalides : {error}"),
            )
        })?;

    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let document = store
        .load_script_visual_document_by_id(project_id, document_id)
        .map_err(|error| ("document_load_failed", error))?
        .ok_or((
            "document_not_found",
            "Document Visuels introuvable.".to_owned(),
        ))?;
    if document.revision != expected_revision {
        return Err((
            "external_revision_conflict",
            "Une révision externe est disponible; le brouillon local est conservé.".to_owned(),
        ));
    }

    let composition_id = composition_param(params).or(document.composition_id.as_deref());
    let saved = apply_script_visual_edits_for_composition(
        &mut store,
        project_id,
        composition_id,
        expected_revision,
        &operations,
    )
    .map_err(|error| ("visual_edit_failed", error))?;

    let document_value =
        serde_json::to_value(&saved).map_err(|error| ("serialization_failed", error.to_string()))?;
    Ok(json!({ "document": document_value }))
}

pub fn handle_visuals_check(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let composition_id = composition_param(params);
    let document = load_or_create_document(&mut store, project_id, composition_id)?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    let active_composition = composition_id
        .and_then(|id| compositions.iter().find(|item| item.composition_id == id))
        .or_else(|| compositions.first());
    let receipts = store
        .list_script_visual_transfer_receipts(project_id, &document.document_id)
        .map_err(|error| ("receipts_load_failed", error))?;
    serde_json::to_value(evaluate_script_visuals(
        &document,
        active_composition,
        &receipts,
        params
            .get("scopeActId")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty()),
        params
            .get("strict")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    ))
    .map_err(|error| ("serialization_failed", error.to_string()))
}

fn build_transfer_request(
    store: &StudioStore,
    project_id: &str,
    document: &ScriptVisualDocument,
    params: &Value,
    placement_id: &str,
) -> Result<ScriptVisualTransferRequest, (&'static str, String)> {
    let placement = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == placement_id)
        .ok_or(("placement_not_found", "Placement Visuels introuvable.".to_owned()))?;
    let candidate = document
        .candidate(&placement.candidate_id)
        .ok_or(("candidate_not_found", "Candidat lié introuvable.".to_owned()))?;
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or(document.composition_id.as_deref())
        .ok_or(("composition_not_found", "Aucune chronologie cible n’est sélectionnée.".to_owned()))?;
    let composition = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?
        .into_iter()
        .find(|item| item.composition_id == composition_id)
        .ok_or(("composition_not_found", "Chronologie cible introuvable.".to_owned()))?;
    let track_id = required_str(params, "trackId")?.to_owned();
    let snapped_start = snap_script_visual_time_to_frame(
        placement.start_us,
        composition.fps_num,
        composition.fps_den,
    );
    let snapped_end = snap_script_visual_time_to_frame(
        placement.end_us,
        composition.fps_num,
        composition.fps_den,
    );
    if snapped_start == i64::MAX || snapped_end == i64::MAX {
        return Err(("invalid_timing", "Le minutage ne peut pas être calé sur une frame.".to_owned()));
    }
    Ok(ScriptVisualTransferRequest {
        project_id: project_id.to_owned(),
        document_id: document.document_id.clone(),
        document_revision: document.revision,
        placement_id: placement.placement_id.clone(),
        candidate_id: candidate.candidate_id.clone(),
        source_sha256: candidate.media_sha256.clone(),
        placement_start_us: placement.start_us,
        placement_end_us: placement.end_us,
        source_in_us: placement.source_in_us,
        target_start_us: snapped_start,
        target_end_us: snapped_end,
        target_source_in_us: placement.source_in_us,
        timing_basis: placement.timing_basis,
        composition_id: composition.composition_id,
        composition_revision: composition.revision,
        track_id,
    })
}

pub fn handle_visuals_transfer(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let document_id = required_str(params, "documentId")?;
    let placement_id = required_str(params, "placementId")?;
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let document = store
        .load_script_visual_document_by_id(project_id, document_id)
        .map_err(|error| ("document_load_failed", error))?
        .ok_or(("document_not_found", "Document Visuels introuvable.".to_owned()))?;
    let request = build_transfer_request(&store, project_id, &document, params, placement_id)?;
    let receipt = transfer_script_visual_placement(&request)
        .map_err(|error| ("transfer_failed", error))?;
    serde_json::to_value(receipt).map_err(|error| ("serialization_failed", error.to_string()))
}

pub fn handle_visuals_batch_transfer(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let confirmed = params
        .get("confirmedBounds")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !confirmed {
        return Err(("transfer_confirmation_required", "Confirme les bornes avant le transfert global.".to_owned()));
    }
    let document_id = required_str(params, "documentId")?;
    let placement_ids = params
        .get("placementIds")
        .and_then(Value::as_array)
        .ok_or(("invalid_params", "La liste des placements est requise.".to_owned()))?;
    let mut completed = 0usize;
    let mut failures = Vec::new();
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let document = store
        .load_script_visual_document_by_id(project_id, document_id)
        .map_err(|error| ("document_load_failed", error))?
        .ok_or(("document_not_found", "Document Visuels introuvable.".to_owned()))?;
    for raw_id in placement_ids {
        let Some(placement_id) = raw_id.as_str() else {
            failures.push(json!({"placementId": null, "error": "Identifiant invalide."}));
            continue;
        };
        match build_transfer_request(&store, project_id, &document, params, placement_id)
            .and_then(|request| {
                transfer_script_visual_placement(&request)
                    .map_err(|error| ("transfer_failed", error))
            })
        {
            Ok(_) => completed += 1,
            Err((_, error)) => failures.push(json!({"placementId": placement_id, "error": error})),
        }
    }
    Ok(json!({
        "completed": completed,
        "total": placement_ids.len(),
        "failures": failures,
    }))
}

pub fn handle_visuals_transfer_reconcile(
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let operation_id = required_str(params, "operationId")?;
    let reconciliation = reconcile_script_visual_transfer_operation(operation_id)
        .map_err(|error| ("transfer_reconcile_failed", error))?;
    serde_json::to_value(reconciliation)
        .map_err(|error| ("serialization_failed", error.to_string()))
}

pub fn handle_visuals_transfer_resume(
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let operation_id = required_str(params, "operationId")?;
    let receipt = resume_script_visual_transfer_operation(operation_id)
        .map_err(|error| ("transfer_resume_failed", error))?;
    serde_json::to_value(receipt).map_err(|error| ("serialization_failed", error.to_string()))
}

pub fn handle_visuals_transfer_cancel(
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let operation_id = required_str(params, "operationId")?;
    let operation = cancel_script_visual_transfer_operation(operation_id)
        .map_err(|error| ("transfer_cancel_failed", error))?;
    serde_json::to_value(operation).map_err(|error| ("serialization_failed", error.to_string()))
}

pub fn handle_visuals_transfer_undo(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let document_id = required_str(params, "documentId")?;
    let placement_id = required_str(params, "placementId")?;
    let receipt = undo_script_visual_transfer(project_id, document_id, placement_id)
        .map_err(|error| ("transfer_undo_failed", error))?;
    serde_json::to_value(receipt).map_err(|error| ("serialization_failed", error.to_string()))
}

pub fn handle_visuals_pick_local_media(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = composition_param(params);
    let dialog = rfd::FileDialog::new()
        .set_title("Importer un média comme candidat Visuels")
        .add_filter("Médias", &["jpg", "jpeg", "png", "webp", "svg", "mp4", "mov", "mkv", "webm"]);
    let path = dialog.pick_file().ok_or((
        "import_cancelled",
        "Import local annulé.".to_owned(),
    ))?;
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(
        extension.as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "svg" | "mp4" | "mov" | "mkv" | "webm"
    ) {
        return Err(("unsupported_media", "Format média Visuels non pris en charge.".to_owned()));
    }
    let media_sha256 = hash_file(&path).map_err(|error| ("media_hash_failed", error))?;
    let kind = if matches!(extension.as_str(), "mp4" | "mov" | "mkv" | "webm") {
        VisualCandidateKind::Video
    } else {
        VisualCandidateKind::Image
    };
    let title = path
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("Média local")
        .to_owned();
    let (width, height) = if matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
        image::open(&path)
            .map(|image| {
                let size = image.dimensions();
                (size.0, size.1)
            })
            .unwrap_or((0, 0))
    } else {
        (0, 0)
    };
    let candidate = ScriptVisualCandidate {
        candidate_id: uuid::Uuid::new_v4().to_string(),
        kind,
        title,
        description: String::new(),
        rationale: None,
        origin: ScriptVisualOrigin::UserSubmitted,
        recommendation_role: ScriptVisualRecommendationRole::Unspecified,
        display_duration_us: None,
        query: String::new(),
        source_url: String::new(),
        provider: "Fichier local".to_owned(),
        creator: String::new(),
        license: String::new(),
        credit: String::new(),
        declared_use: String::new(),
        media_path: path.to_string_lossy().into_owned(),
        media_sha256,
        media_duration_us: 0,
        media_width: width,
        media_height: height,
        media_fps_num: 0,
        media_fps_den: 1,
        passage_ids: params
            .get("passageIds")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
        source_skill: String::new(),
        perceptual_hash: String::new(),
        ai_generated: false,
        is_working_card: false,
        linked_clip_id: None,
    };

    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let mut document = load_or_create_document(&mut store, project_id, composition_id)?;
    document.candidates.push(candidate.clone());
    let saved = store
        .save_script_visual_document(&document)
        .map_err(|error| ("document_save_failed", error))?;
    let mut value = serde_json::to_value(saved)
        .map_err(|error| ("serialization_failed", error.to_string()))?;
    if let Some(candidates) = value.get_mut("candidates").and_then(Value::as_array_mut)
        && let Some(last) = candidates.last_mut()
        && let Some(object) = last.as_object_mut()
    {
        object.insert("label".to_owned(), json!(candidate.title));
    }
    Ok(json!({ "candidate": candidate, "document": value }))
}

pub fn handle_visuals_import_url(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let raw_url = required_str(params, "url")?;
    let parsed = url::Url::parse(raw_url).map_err(|_| {
        (
            "invalid_url",
            "URL de référence Visuels invalide.".to_owned(),
        )
    })?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(("invalid_url", "Seules les URL HTTP(S) sont acceptées.".to_owned()));
    }
    let title = parsed
        .host_str()
        .map(str::to_owned)
        .unwrap_or_else(|| "Référence web".to_owned());
    let candidate = ScriptVisualCandidate {
        candidate_id: uuid::Uuid::new_v4().to_string(),
        kind: VisualCandidateKind::Reference,
        title,
        description: "Référence web fournie par l’utilisateur; aucune acquisition locale effectuée.".to_owned(),
        rationale: None,
        origin: ScriptVisualOrigin::UserSubmitted,
        recommendation_role: ScriptVisualRecommendationRole::Unspecified,
        display_duration_us: None,
        query: String::new(),
        source_url: parsed.to_string(),
        provider: "Référence utilisateur".to_owned(),
        creator: String::new(),
        license: String::new(),
        credit: String::new(),
        declared_use: String::new(),
        media_path: String::new(),
        media_sha256: String::new(),
        media_duration_us: 0,
        media_width: 0,
        media_height: 0,
        media_fps_num: 0,
        media_fps_den: 1,
        passage_ids: params
            .get("passageIds")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
        source_skill: String::new(),
        perceptual_hash: String::new(),
        ai_generated: false,
        is_working_card: false,
        linked_clip_id: None,
    };
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let mut document = load_or_create_document(
        &mut store,
        project_id,
        composition_param(params),
    )?;
    document.candidates.push(candidate.clone());
    let saved = store
        .save_script_visual_document(&document)
        .map_err(|error| ("document_save_failed", error))?;
    let document_value = serde_json::to_value(saved)
        .map_err(|error| ("serialization_failed", error.to_string()))?;
    Ok(json!({ "candidate": candidate, "document": document_value }))
}
