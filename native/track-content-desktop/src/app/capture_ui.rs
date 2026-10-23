//! Capture reports, source selection, and capture previews.

use super::{
    ArtifactRecord, Command, Database, Digest, OperationRecord, PathBuf, Screen, TrackContentApp,
    Value, egui, json, parse_run_timestamp_ms,
};
use std::{
    fs::{self, File},
    io::{Cursor, Read},
    path::Path,
    sync::mpsc::{self, TryRecvError},
    time::Duration,
};

const CAPTURE_REPORT_BYTES_LIMIT: u64 = 8 * 1024 * 1024;
const CAPTURE_PREVIEW_BYTES_LIMIT: u64 = 32 * 1024 * 1024;
const CAPTURE_PREVIEW_PIXELS_LIMIT: u64 = 24_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
struct CaptureWorkerContext {
    generation: u64,
    active_project_id: String,
    run_id: String,
    run_project_id: String,
}

pub(super) struct CaptureReportWorkerMessage {
    context: CaptureWorkerContext,
    result: Result<CaptureReportLoaded, String>,
}

struct CaptureReportLoaded {
    report: Value,
    report_path: PathBuf,
    registration: Result<CaptureRegistration, String>,
}

enum CaptureRegistration {
    Stored {
        project_id: String,
        lists: Option<(Vec<OperationRecord>, Vec<ArtifactRecord>)>,
        notice: String,
    },
    NotLinked {
        notice: String,
    },
}

pub(super) struct CapturePreviewWorkerMessage {
    context: CaptureWorkerContext,
    sheet_index: usize,
    report_path: PathBuf,
    result: Result<CapturePreviewPixels, String>,
}

#[derive(Debug)]
struct CapturePreviewPixels {
    size: [usize; 2],
    rgba: Vec<u8>,
}

pub(super) struct CaptureRevealWorkerMessage {
    context: CaptureWorkerContext,
    result: Result<(), String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CaptionConversionWorkerContext {
    generation: u64,
    active_project_id: String,
    run_id: String,
    run_project_id: String,
    script_id: String,
    draft_id: String,
}

pub(super) struct CaptionConversionWorkerMessage {
    context: CaptionConversionWorkerContext,
    output: CaptionConversionWorkerOutput,
}

struct CaptionConversionWorkerOutput {
    result: Option<Value>,
    report_path: Option<PathBuf>,
    backup_path: Option<PathBuf>,
    result_error: Option<String>,
    notice: Option<String>,
    project_id: Option<String>,
    lists: Option<(Vec<OperationRecord>, Vec<ArtifactRecord>)>,
}

#[derive(Clone)]
struct CaptionConversionProjectLink {
    project_id: String,
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
}

fn capture_worker_context_matches(
    expected: &CaptureWorkerContext,
    current: &CaptureWorkerContext,
) -> bool {
    expected == current
}

fn caption_conversion_context_matches(
    expected: &CaptionConversionWorkerContext,
    current: &CaptionConversionWorkerContext,
) -> bool {
    expected == current
}

fn project_lists_belong_to_active_project(active_project_id: &str, project_id: &str) -> bool {
    active_project_id == project_id
}

fn capture_artifacts_root() -> Result<PathBuf, String> {
    let data_root = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les captures Desktop ne peuvent pas être ouvertes.".to_owned()
        })?;
    Ok(data_root
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("captures"))
}

fn capture_output_from_run(run: &Value) -> Result<Value, String> {
    let logs = run
        .get("logs")
        .and_then(Value::as_array)
        .ok_or_else(|| "Le run terminé ne contient aucun journal de sortie.".to_owned())?;
    let mut last_json_error = None;
    for entry in logs {
        if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
            continue;
        }
        let Some(message) = entry.get("message").and_then(Value::as_str) else {
            continue;
        };
        let trimmed = message.trim_start();
        if !trimmed.starts_with('{') && !trimmed.starts_with('[') {
            continue;
        }
        match serde_json::from_str::<Value>(message) {
            Ok(parsed)
                if parsed.get("format").and_then(Value::as_str)
                    == Some("track-content-contact-sheets-output") =>
            {
                return Ok(parsed);
            }
            Ok(_) => {}
            Err(error) => last_json_error = Some(error),
        }
    }
    Err(match last_json_error {
        Some(error) => format!(
            "Aucun reçu de planches consultable n’a été trouvé; une ligne JSON du journal est illisible : {error}"
        ),
        None => "L’exécution est terminée, mais elle n’a pas enregistré de reçu de planches consultable."
            .to_owned(),
    })
}

fn load_capture_report_at(
    captures_root: &Path,
    report_path: &Path,
    expected_fingerprint: Option<&Value>,
) -> Result<(Value, PathBuf, Vec<u8>), String> {
    if !report_path.is_absolute() {
        return Err("Le rapport annoncé n’est pas un chemin absolu.".to_owned());
    }
    let report_file = fs::symlink_metadata(report_path)
        .map_err(|error| format!("Métadonnées du rapport indisponibles : {error}"))?;
    if !report_file.is_file() || report_file.file_type().is_symlink() {
        return Err("Le rapport n’est pas un fichier JSON ordinaire.".to_owned());
    }
    let root = fs::canonicalize(captures_root)
        .map_err(|error| format!("Dossier des captures inaccessible : {error}"))?;
    let canonical_report = fs::canonicalize(report_path)
        .map_err(|error| format!("Rapport de captures introuvable : {error}"))?;
    if !canonical_report.starts_with(&root) {
        return Err("Le rapport se trouve hors de la bibliothèque de captures Desktop.".to_owned());
    }
    let mut file = File::open(&canonical_report)
        .map_err(|error| format!("Ouverture du rapport impossible : {error}"))?;
    let opened_metadata = file
        .metadata()
        .map_err(|error| format!("Métadonnées du rapport indisponibles : {error}"))?;
    if !opened_metadata.is_file() || opened_metadata.len() > CAPTURE_REPORT_BYTES_LIMIT {
        return Err("Le rapport n’est pas un fichier ordinaire de moins de 8 Mio.".to_owned());
    }
    let mut report_bytes = Vec::with_capacity(opened_metadata.len() as usize);
    file.take(CAPTURE_REPORT_BYTES_LIMIT + 1)
        .read_to_end(&mut report_bytes)
        .map_err(|error| format!("Lecture du rapport impossible : {error}"))?;
    if report_bytes.len() as u64 > CAPTURE_REPORT_BYTES_LIMIT {
        return Err("Le rapport dépasse la limite de lecture de 8 Mio.".to_owned());
    }
    let report: Value = serde_json::from_slice(&report_bytes)
        .map_err(|error| format!("Le JSON du rapport de captures est illisible : {error}"))?;
    if report.get("format").and_then(Value::as_str) != Some("track-content-contact-sheets") {
        return Err("Le rapport de captures n’a pas le format attendu.".to_owned());
    }
    if report.get("sourceFingerprint") != expected_fingerprint {
        return Err("L’empreinte du rapport ne correspond pas au reçu de sortie.".to_owned());
    }
    let report_directory = canonical_report
        .parent()
        .ok_or_else(|| "Le rapport n’a pas de dossier parent.".to_owned())?;
    let sheets = report
        .get("sheets")
        .and_then(Value::as_array)
        .ok_or_else(|| "Le rapport ne contient aucune liste de planches.".to_owned())?;
    for sheet in sheets {
        let sheet_text = sheet
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| "Une planche n’a pas de chemin de fichier.".to_owned())?;
        let sheet_path = PathBuf::from(sheet_text);
        if !sheet_path.is_absolute() {
            return Err("Une planche est annoncée avec un chemin non absolu.".to_owned());
        }
        let entry = fs::symlink_metadata(&sheet_path).map_err(|error| {
            format!("Métadonnées d’une image de capture indisponibles : {error}")
        })?;
        if !entry.is_file() || entry.file_type().is_symlink() {
            return Err("Une image de capture n’est pas un fichier local ordinaire.".to_owned());
        }
        let canonical_sheet = fs::canonicalize(&sheet_path)
            .map_err(|error| format!("Image de capture introuvable : {error}"))?;
        if !canonical_sheet.starts_with(&root)
            || canonical_sheet.parent() != Some(report_directory)
            || !canonical_sheet
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("jpg"))
        {
            return Err("Une image annoncée sort du dossier du rapport.".to_owned());
        }
    }
    Ok((report, canonical_report, report_bytes))
}

fn decode_capture_preview_bytes(bytes: &[u8]) -> Result<CapturePreviewPixels, String> {
    if bytes.len() as u64 > CAPTURE_PREVIEW_BYTES_LIMIT {
        return Err("La planche dépasse la limite de lecture de 32 Mio.".to_owned());
    }
    let dimensions = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format de la planche illisible : {error}"))?
        .into_dimensions()
        .map_err(|error| format!("Dimensions de la planche illisibles : {error}"))?;
    let pixel_count = u64::from(dimensions.0).saturating_mul(u64::from(dimensions.1));
    if dimensions.0 == 0 || dimensions.1 == 0 || pixel_count > CAPTURE_PREVIEW_PIXELS_LIMIT {
        return Err(
            "La taille de l’image dépasse la limite de prévisualisation de 24 mégapixels."
                .to_owned(),
        );
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format de la planche illisible : {error}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(24_000_000);
    limits.max_image_height = Some(24_000_000);
    limits.max_alloc = Some(CAPTURE_PREVIEW_PIXELS_LIMIT.saturating_mul(4) + 32 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader
        .decode()
        .map_err(|error| format!("Décodage de la planche impossible : {error}"))?
        .to_rgba8();
    Ok(CapturePreviewPixels {
        size: [rgba.width() as usize, rgba.height() as usize],
        rgba: rgba.into_raw(),
    })
}

fn read_capture_preview(path: &Path, report_path: &Path) -> Result<CapturePreviewPixels, String> {
    let report_directory = report_path
        .parent()
        .ok_or_else(|| "Le rapport n’a pas de dossier parent.".to_owned())?;
    let entry = fs::symlink_metadata(path)
        .map_err(|error| format!("Métadonnées de la planche indisponibles : {error}"))?;
    if !entry.is_file() || entry.file_type().is_symlink() {
        return Err("La planche n’est pas un fichier local ordinaire.".to_owned());
    }
    let canonical_path = fs::canonicalize(path)
        .map_err(|error| format!("Lecture de la planche impossible : {error}"))?;
    if canonical_path.parent() != Some(report_directory)
        || !canonical_path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("jpg"))
    {
        return Err("La planche se trouve hors du dossier du rapport.".to_owned());
    }
    let mut file = File::open(&canonical_path)
        .map_err(|error| format!("Lecture de la planche impossible : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Métadonnées de la planche indisponibles : {error}"))?;
    if !metadata.is_file() || metadata.len() > CAPTURE_PREVIEW_BYTES_LIMIT {
        return Err("La planche n’est pas un fichier ordinaire de moins de 32 Mio.".to_owned());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(CAPTURE_PREVIEW_BYTES_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Lecture de la planche impossible : {error}"))?;
    decode_capture_preview_bytes(&bytes)
}

fn register_capture_result(
    report: &Value,
    report_path: &Path,
    report_bytes: &[u8],
    run: &Value,
    draft_id: Option<String>,
    active_project_id: &str,
) -> Result<CaptureRegistration, String> {
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if project_id.is_empty() || project_id == "desktop-global" {
        return Ok(CaptureRegistration::NotLinked {
            notice: "Les fichiers sont enregistrés dans la bibliothèque locale; aucun projectId natif actif ne permet de lier le rapport au projet.".to_owned(),
        });
    }
    let cache_key = report_path
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .filter(|name| name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| {
            "Le dossier du rapport ne porte pas une empreinte valide; l’artefact projet n’a pas été enregistré.".to_owned()
        })?;
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .ok_or_else(|| {
            "L’horodatage de création du run est illisible; opération et artefact non enregistrés."
                .to_owned()
        })?;
    let completed_at_ms = run
        .get("completedAt")
        .and_then(parse_run_timestamp_ms)
        .ok_or_else(|| {
            "L’horodatage de fin du run est illisible; opération et artefact non enregistrés."
                .to_owned()
        })?;
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let duration_ms = started_at_ms
        .and_then(|started| completed_at_ms.checked_sub(started))
        .filter(|duration| *duration >= 0);
    let sha256 = format!("{:x}", sha2::Sha256::digest(report_bytes));
    let scoped_artifact_key = format!(
        "{:x}",
        sha2::Sha256::digest(format!("{project_id}:{cache_key}").as_bytes())
    );
    let settings = report.get("settings").cloned().unwrap_or_else(|| json!({}));
    let sheets = report
        .get("sheets")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let artifact_id = format!("captures-{scoped_artifact_key}");
    let source_name = report
        .get("source")
        .and_then(|source| source.get("name"))
        .cloned()
        .unwrap_or(Value::Null);
    let operation_id = format!(
        "captures-{}",
        run.get("runId")
            .and_then(Value::as_str)
            .unwrap_or(&cache_key[..16])
    );
    let operation = OperationRecord {
        operation_id,
        project_id: project_id.to_owned(),
        draft_id,
        tool_id: "captures".to_owned(),
        status: "completed".to_owned(),
        settings: settings.clone(),
        inputs: json!({
            "sourceFingerprint": report.get("sourceFingerprint"),
            "sourceName": source_name,
        }),
        outputs: json!({
            "artifactId": artifact_id,
            "reportPath": report_path.display().to_string(),
            "sheetPaths": sheets.iter().filter_map(|sheet| sheet.get("path").and_then(Value::as_str)).collect::<Vec<_>>(),
            "captureCount": report.get("captureCount"),
            "sheetCount": report.get("sheetCount"),
            "cacheHit": report.get("cacheHit"),
        }),
        error: None,
        created_at_ms,
        started_at_ms,
        completed_at_ms: Some(completed_at_ms),
        duration_ms,
    };
    let metadata = json!({
        "sourceFingerprint": report.get("sourceFingerprint"),
        "source": report.get("source"),
        "settings": settings,
        "captureCount": report.get("captureCount"),
        "sheetCount": report.get("sheetCount"),
        "cacheKey": cache_key,
        "sheetPaths": sheets.iter().filter_map(|sheet| sheet.get("path").and_then(Value::as_str)).collect::<Vec<_>>(),
    });
    let artifact = ArtifactRecord {
        artifact_id,
        project_id: project_id.to_owned(),
        tool_id: "captures".to_owned(),
        kind: "report".to_owned(),
        name: format!("captures-{}.json", &cache_key[..12]),
        mime_type: "application/json".to_owned(),
        storage_ref: report_path.display().to_string(),
        sha256,
        prompt: report
            .get("aiPrompt")
            .and_then(Value::as_str)
            .map(str::to_owned),
        metadata,
        created_at_ms,
        updated_at_ms: completed_at_ms,
    };
    let lists = Database::open()
        .and_then(|mut database| {
            database.save_operation_and_artifact(&operation, &artifact)?;
            if project_lists_belong_to_active_project(active_project_id, project_id) {
                Ok(Some((
                    database.list_operations(project_id)?,
                    database.list_artifacts(project_id)?,
                )))
            } else {
                Ok(None)
            }
        })
        .map_err(|error| {
            format!(
                "Fichiers conservés sur disque, mais l’enregistrement atomique de l’opération et du rapport dans SQLite a échoué : {error}"
            )
        })?;
    Ok(CaptureRegistration::Stored {
        project_id: project_id.to_owned(),
        lists,
        notice: format!(
            "Opération {} et rapport enregistrés dans SQLite pour le projectId du run.",
            operation.operation_id
        ),
    })
}

fn caption_conversion_receipt_from_run(run: &Value, script_id: &str) -> Result<Value, String> {
    let expected_format = if script_id == "capcut.caption-conversion-preflight" {
        "track-content-desktop-capcut-caption-preflight"
    } else {
        "track-content-desktop-capcut-caption-conversion"
    };
    let logs = run
        .get("logs")
        .and_then(Value::as_array)
        .ok_or_else(|| "Le run terminé ne contient aucun journal de sortie.".to_owned())?;
    let mut malformed_json = None;
    for entry in logs {
        if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
            continue;
        }
        let Some(message) = entry.get("message").and_then(Value::as_str) else {
            continue;
        };
        match serde_json::from_str::<Value>(message) {
            Ok(value) if value.get("format").and_then(Value::as_str) == Some(expected_format) => {
                return Ok(value);
            }
            Ok(_) => {}
            Err(error) => malformed_json = Some(error),
        }
    }
    Err(match malformed_json {
        Some(error) => format!(
            "Aucun reçu natif CapCut n’a été trouvé; une ligne JSON du journal est illisible : {error}"
        ),
        None => {
            "Le run est terminé, mais son résultat CapCut ne contient pas le reçu natif attendu."
                .to_owned()
        }
    })
}

fn caption_conversion_receipt_draft_id<'a>(result: &'a Value, script_id: &str) -> Option<&'a str> {
    if script_id == "capcut.caption-conversion-preflight" {
        result.pointer("/result/draftId").and_then(Value::as_str)
    } else {
        result
            .pointer("/target/draftId")
            .and_then(Value::as_str)
            .or_else(|| result.get("draftId").and_then(Value::as_str))
    }
}

fn validate_caption_conversion_link(
    run: &Value,
    result: &Value,
    script_id: &str,
    project_link: Option<&CaptionConversionProjectLink>,
) -> Result<(), String> {
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty() && *value != "desktop-global")
        .ok_or_else(|| "Le run de conversion ne porte pas de projectId natif.".to_owned())?;
    let requested_draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "Le run de conversion ne porte pas le draftId demandé.".to_owned())?;
    let receipt_draft_id = caption_conversion_receipt_draft_id(result, script_id)
        .ok_or_else(|| "Le reçu CapCut ne porte pas son draftId cible.".to_owned())?;
    if receipt_draft_id != requested_draft_id {
        return Err("Le draftId du reçu ne correspond pas aux entrées du run.".to_owned());
    }
    if result
        .get("draftId")
        .and_then(Value::as_str)
        .is_some_and(|draft_id| draft_id != requested_draft_id)
    {
        return Err("Le draftId racine du reçu ne correspond pas aux entrées du run.".to_owned());
    }
    if result
        .get("projectId")
        .and_then(Value::as_str)
        .is_some_and(|receipt_project_id| receipt_project_id != project_id)
    {
        return Err("Le projectId du reçu ne correspond pas au projet du run.".to_owned());
    }
    let Some(project) = project_link.filter(|project| project.project_id == project_id) else {
        return Err(
            "Le rapport est conservé, mais le projet natif du run n’est pas présent dans le catalogue."
                .to_owned(),
        );
    };
    if project.draft_id.as_deref() != Some(requested_draft_id)
        || project.capcut_title.as_deref() != Some(project.title.as_str())
    {
        return Err("Le rapport est conservé, mais le projet natif n’a plus la liaison CapCut exacte requise pour l’enregistrer.".to_owned());
    }
    Ok(())
}

fn caption_conversion_output_error(
    result: Option<Value>,
    report_path: Option<PathBuf>,
    backup_path: Option<PathBuf>,
    error: impl Into<String>,
) -> CaptionConversionWorkerOutput {
    CaptionConversionWorkerOutput {
        result,
        report_path,
        backup_path,
        result_error: Some(error.into()),
        notice: None,
        project_id: None,
        lists: None,
    }
}

fn load_caption_conversion_output(
    run: &Value,
    active_project_id: &str,
    project_link: Option<CaptionConversionProjectLink>,
) -> CaptionConversionWorkerOutput {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let result = match caption_conversion_receipt_from_run(run, script_id) {
        Ok(result) => result,
        Err(error) => return caption_conversion_output_error(None, None, None, error),
    };
    if let Err(error) =
        validate_caption_conversion_link(run, &result, script_id, project_link.as_ref())
    {
        return caption_conversion_output_error(Some(result), None, None, error);
    }
    if script_id == "capcut.caption-conversion-preflight" {
        return CaptionConversionWorkerOutput {
            result: Some(result),
            report_path: None,
            backup_path: None,
            result_error: None,
            notice: None,
            project_id: None,
            lists: None,
        };
    }
    if result.get("status").and_then(Value::as_str) == Some("already_applied") {
        return CaptionConversionWorkerOutput {
            result: Some(result),
            report_path: None,
            backup_path: None,
            result_error: None,
            notice: Some("La piste de textes standards existe déjà et son audit confirme l’état idempotent; aucune écriture n’a été relancée.".to_owned()),
            project_id: None,
            lists: None,
        };
    }
    if result.get("status").and_then(Value::as_str) != Some("completed") {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Le reçu de conversion n’annonce ni un état déjà appliqué ni une conversion terminée.",
        );
    }
    let Some(report_text) = result.get("reportPath").and_then(Value::as_str) else {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Le reçu de conversion n’annonce aucun rapport local consultable.",
        );
    };
    let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport Desktop ne peut pas être consulté.",
        );
    };
    let backup_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("backups")
        .join("capcut");
    let root = match fs::canonicalize(&backup_root) {
        Ok(path) => path,
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                format!("Dossier des sauvegardes Desktop inaccessible : {error}"),
            );
        }
    };
    let raw_report_path = Path::new(report_text);
    if !raw_report_path.is_absolute() {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Le chemin du rapport de conversion n’est pas absolu.",
        );
    }
    match fs::symlink_metadata(raw_report_path) {
        Ok(metadata)
            if metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() <= 4 * 1024 * 1024 => {}
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                "Le rapport de conversion n’est pas un fichier JSON ordinaire de moins de 4 Mio.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                format!("Métadonnées du rapport indisponibles : {error}"),
            );
        }
    };
    let report_path = match fs::canonicalize(raw_report_path) {
        Ok(path)
            if path.starts_with(&root)
                && path
                    .file_name()
                    .is_some_and(|name| name == "conversion-result.json") =>
        {
            path
        }
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                "Le rapport de conversion se trouve hors des sauvegardes CapCut Desktop.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                format!("Rapport CapCut introuvable : {error}"),
            );
        }
    };
    let backup_path = report_path.parent().map(PathBuf::from);
    let mut report_file = match File::open(&report_path) {
        Ok(file) => file,
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                format!("Ouverture du rapport CapCut impossible : {error}"),
            );
        }
    };
    let opened_metadata = match report_file.metadata() {
        Ok(metadata) if metadata.is_file() && metadata.len() <= 4 * 1024 * 1024 => metadata,
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                "Le rapport de conversion a changé ou dépasse la limite de 4 Mio.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                format!("Métadonnées du rapport indisponibles : {error}"),
            );
        }
    };
    let mut report_bytes = Vec::with_capacity(opened_metadata.len() as usize);
    if let Err(error) = report_file
        .by_ref()
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut report_bytes)
    {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            format!("Lecture du rapport de conversion impossible : {error}"),
        );
    }
    if report_bytes.len() > 4 * 1024 * 1024 {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            "Le rapport de conversion dépasse la limite de lecture de 4 Mio.",
        );
    }
    let persisted: Value = match serde_json::from_slice::<Value>(&report_bytes) {
        Ok(value)
            if value.get("format").and_then(Value::as_str)
                == Some("track-content-desktop-capcut-caption-conversion") =>
        {
            value
        }
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                "Le fichier de rapport de conversion n’a pas le format attendu.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                format!("Le JSON du rapport de conversion est illisible : {error}"),
            );
        }
    };
    if persisted.get("operationId") != result.get("operationId")
        || persisted.pointer("/target/draftId") != result.pointer("/target/draftId")
    {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            "Le rapport disque ne correspond pas au reçu du run.",
        );
    }
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if persisted.pointer("/target/draftId").and_then(Value::as_str) != Some(draft_id) {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            "Le draftId du rapport disque ne correspond pas au draftId exact du run.",
        );
    }
    let base_output =
        |result_error: Option<String>,
         notice: Option<String>,
         lists: Option<(Vec<OperationRecord>, Vec<ArtifactRecord>)>| {
            CaptionConversionWorkerOutput {
                result: Some(result.clone()),
                report_path: Some(report_path.clone()),
                backup_path: backup_path.clone(),
                result_error,
                notice,
                project_id: Some(project_id.to_owned()),
                lists,
            }
        };
    if let Err(error) =
        validate_caption_conversion_link(run, &result, script_id, project_link.as_ref())
    {
        return base_output(Some(error), None, None);
    }
    let Some(created_at_ms) = run.get("createdAt").and_then(parse_run_timestamp_ms) else {
        return base_output(
            Some("L’horodatage du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned()),
            None,
            None,
        );
    };
    let Some(completed_at_ms) = run.get("completedAt").and_then(parse_run_timestamp_ms) else {
        return base_output(
            Some("L’horodatage de fin du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned()),
            None,
            None,
        );
    };
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let duration_ms = started_at_ms
        .and_then(|started| completed_at_ms.checked_sub(started))
        .filter(|duration| *duration >= 0);
    let operation_id = persisted
        .get("operationId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(operation_suffix) = operation_id.strip_prefix("caption-conversion-") else {
        return base_output(
            Some("Le rapport n’a pas d’identifiant d’opération.".to_owned()),
            None,
            None,
        );
    };
    if operation_suffix.len() != 36
        || !operation_suffix
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        return base_output(
            Some("L’identifiant d’opération du rapport est invalide.".to_owned()),
            None,
            None,
        );
    }
    let scoped_id = format!(
        "{:x}",
        sha2::Sha256::digest(format!("{project_id}:{operation_id}").as_bytes())
    );
    let artifact_id = format!("reuse-{scoped_id}");
    let sha256 = format!("{:x}", sha2::Sha256::digest(&report_bytes));
    let backup = persisted.get("backup").cloned().unwrap_or(Value::Null);
    let operation = OperationRecord {
        operation_id: operation_id.to_owned(),
        project_id: project_id.to_owned(),
        draft_id: Some(draft_id.to_owned()),
        tool_id: "reuse".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action": "caption-conversion", "alreadyApplied": false}),
        inputs: json!({"draftId": draft_id, "operationId": operation_id}),
        outputs: json!({"artifactId": artifact_id, "reportPath": report_path.display().to_string(), "backup": backup, "track": persisted.get("track"), "audit": persisted.pointer("/conversion/audit")}),
        error: None,
        created_at_ms,
        started_at_ms,
        completed_at_ms: Some(completed_at_ms),
        duration_ms,
    };
    let artifact = ArtifactRecord {
        artifact_id,
        project_id: project_id.to_owned(),
        tool_id: "reuse".to_owned(),
        kind: "report".to_owned(),
        name: format!("caption-conversion-{operation_suffix}.json"),
        mime_type: "application/json".to_owned(),
        storage_ref: report_path.display().to_string(),
        sha256,
        prompt: None,
        metadata: json!({"draftId": draft_id, "operationId": operation_id, "backup": backup}),
        created_at_ms,
        updated_at_ms: completed_at_ms,
    };
    let registration = Database::open().and_then(|mut database| {
        database.save_operation_and_artifact(&operation, &artifact)?;
        if project_lists_belong_to_active_project(active_project_id, project_id) {
            Ok(Some((
                database.list_operations(project_id)?,
                database.list_artifacts(project_id)?,
            )))
        } else {
            Ok(None)
        }
    });
    match registration {
        Ok(lists) => base_output(
            None,
            Some(format!(
                "Opération {operation_id} et rapport enregistrés dans SQLite pour {}.",
                project_link
                    .as_ref()
                    .map(|project| project.title.as_str())
                    .unwrap_or("le projet du run")
            )),
            lists,
        ),
        Err(error) => base_output(
            Some(format!(
                "La conversion a réussi et le rapport est conservé, mais son enregistrement dans SQLite a échoué : {error}"
            )),
            None,
            None,
        ),
    }
}

impl TrackContentApp {
    fn ensure_capture_report_loaded(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.clone() else {
            self.clear_capture_report_context();
            return;
        };
        if run.get("scriptId").and_then(Value::as_str) != Some("video.contact-sheets") {
            self.clear_capture_report_context();
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty() {
            self.clear_capture_report_context();
            return;
        }
        let active_project_id = self.shell.project_id.clone();
        let run_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let context_changed = self.capture.report_context_project_id != active_project_id
            || self.capture.report_context_run_id != run_id
            || self.capture.report_context_run_project_id != run_project_id;
        if context_changed {
            self.capture.report_generation = self.capture.report_generation.wrapping_add(1);
            self.capture.report_context_project_id = active_project_id;
            self.capture.report_context_run_id = run_id.clone();
            self.capture.report_context_run_project_id = run_project_id;
            self.capture.loaded_run_id.clear();
            self.capture.report_rx = None;
            self.capture.report_loading = false;
            self.capture.report_load_failed = false;
            self.capture.report_registration_failed = false;
            self.capture.report = None;
            self.capture.report_path = None;
            self.capture.preview = None;
            self.capture.preview_attempted = None;
            self.capture.preview_load_failed = false;
            self.capture.preview_rx = None;
            self.capture.reveal_rx = None;
            self.capture.selected_sheet = 0;
            self.capture.result_error = None;
            self.capture.result_notice = None;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running")
            || self.capture.loaded_run_id == run_id
            || self.capture.report_loading
        {
            return;
        }
        if status != "completed" {
            self.capture.loaded_run_id = run_id;
            return;
        }
        self.capture.loaded_run_id = run_id;
        self.start_capture_report_worker(ctx, run, false);
    }

    fn clear_capture_report_context(&mut self) {
        let had_context = !self.capture.report_context_run_id.is_empty()
            || self.capture.report.is_some()
            || self.capture.report_path.is_some()
            || self.capture.report_loading;
        if had_context {
            self.capture.report_generation = self.capture.report_generation.wrapping_add(1);
        }
        self.capture.report_context_project_id = self.shell.project_id.clone();
        self.capture.report_context_run_id.clear();
        self.capture.report_context_run_project_id.clear();
        self.capture.loaded_run_id.clear();
        self.capture.report_rx = None;
        self.capture.report_loading = false;
        self.capture.report_load_failed = false;
        self.capture.report_registration_failed = false;
        self.capture.report = None;
        self.capture.report_path = None;
        self.capture.preview = None;
        self.capture.preview_attempted = None;
        self.capture.preview_load_failed = false;
        self.capture.preview_rx = None;
        self.capture.reveal_rx = None;
        self.capture.selected_sheet = 0;
        self.capture.result_error = None;
        self.capture.result_notice = None;
    }

    fn current_capture_worker_context(&self) -> CaptureWorkerContext {
        CaptureWorkerContext {
            generation: self.capture.report_generation,
            active_project_id: self.shell.project_id.clone(),
            run_id: self.capture.report_context_run_id.clone(),
            run_project_id: self.capture.report_context_run_project_id.clone(),
        }
    }

    fn capture_worker_context_is_current(&self, expected: &CaptureWorkerContext) -> bool {
        let current = self.current_capture_worker_context();
        capture_worker_context_matches(expected, &current)
            && self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("scriptId"))
                .and_then(Value::as_str)
                == Some("video.contact-sheets")
            && self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("runId"))
                .and_then(Value::as_str)
                == Some(expected.run_id.as_str())
            && self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("projectId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                == expected.run_project_id
    }

    fn start_capture_report_worker(&mut self, ctx: &egui::Context, run: Value, retry: bool) {
        if retry {
            self.capture.report_generation = self.capture.report_generation.wrapping_add(1);
            self.capture.preview_attempted = None;
            self.capture.preview_rx = None;
            self.capture.reveal_rx = None;
            self.capture.report_load_failed = false;
            self.capture.report_registration_failed = false;
        }
        let context = self.current_capture_worker_context();
        let draft_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .and_then(|project_id| {
                self.project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == project_id)
            })
            .and_then(|project| project.draft_id.clone());
        let (sender, receiver) = mpsc::channel();
        let worker_context = ctx.clone();
        self.capture.report_rx = Some(receiver);
        self.capture.report_loading = true;
        self.capture.result_error = None;
        self.capture.result_notice = None;
        let spawn = std::thread::Builder::new()
            .name("capture-report-loader".to_owned())
            .spawn(move || {
                let result = (|| {
                    let output = capture_output_from_run(&run)?;
                    let report_text = output
                        .get("reportPath")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            "Le reçu de sortie ne contient pas le chemin du rapport.".to_owned()
                        })?;
                    let captures_root = capture_artifacts_root()?;
                    let (report, report_path, report_bytes) = load_capture_report_at(
                        &captures_root,
                        Path::new(report_text),
                        output.get("sourceFingerprint"),
                    )?;
                    let registration = register_capture_result(
                        &report,
                        &report_path,
                        &report_bytes,
                        &run,
                        draft_id,
                        &context.active_project_id,
                    );
                    Ok(CaptureReportLoaded {
                        report,
                        report_path,
                        registration,
                    })
                })();
                let _ = sender.send(CaptureReportWorkerMessage { context, result });
                worker_context.request_repaint();
            });
        if let Err(error) = spawn {
            self.capture.report_rx = None;
            self.capture.report_loading = false;
            self.capture.report_load_failed = true;
            self.capture.result_error = Some(format!(
                "Le worker de lecture du rapport de captures n’a pas pu démarrer : {error}"
            ));
        }
    }

    fn poll_capture_report_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.capture.report_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                self.capture.report_loading = false;
                if !self.capture_worker_context_is_current(&message.context) {
                    return;
                }
                match message.result {
                    Ok(loaded) => {
                        self.capture.report = Some(loaded.report);
                        self.capture.report_path = Some(loaded.report_path);
                        self.capture.preview = None;
                        self.capture.preview_attempted = None;
                        self.capture.preview_load_failed = false;
                        self.capture.preview_rx = None;
                        self.capture.selected_sheet = 0;
                        self.capture.report_load_failed = false;
                        self.capture.result_error = None;
                        match loaded.registration {
                            Ok(CaptureRegistration::Stored {
                                project_id,
                                lists,
                                notice,
                            }) => {
                                if project_id == self.shell.project_id {
                                    if let Some((operations, artifacts)) = lists {
                                        self.shell.operations = operations;
                                        self.shell.artifacts = artifacts;
                                    }
                                }
                                self.capture.report_registration_failed = false;
                                self.capture.result_notice = Some(
                                    if project_id == self.shell.project_id {
                                        notice
                                    } else {
                                        format!(
                                            "{notice} Les listes du projet actif n’ont pas été remplacées."
                                        )
                                    },
                                );
                            }
                            Ok(CaptureRegistration::NotLinked { notice }) => {
                                self.capture.report_registration_failed = false;
                                self.capture.result_notice = Some(notice);
                            }
                            Err(error) => {
                                self.capture.report_registration_failed = true;
                                self.capture.result_error = Some(error);
                            }
                        }
                    }
                    Err(error) => {
                        self.capture.report_load_failed = true;
                        self.capture.result_error = Some(error);
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.capture.report_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(TryRecvError::Disconnected) => {
                self.capture.report_loading = false;
                if self.capture_report_context_is_active() {
                    self.capture.report_load_failed = true;
                    self.capture.result_error = Some(
                        "Le worker du rapport de captures s’est arrêté avant d’avoir transmis son résultat."
                            .to_owned(),
                    );
                }
            }
        }
    }

    fn capture_report_context_is_active(&self) -> bool {
        self.capture.report_context_project_id == self.shell.project_id
            && self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("scriptId"))
                .and_then(Value::as_str)
                == Some("video.contact-sheets")
            && self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("runId"))
                .and_then(Value::as_str)
                == Some(self.capture.report_context_run_id.as_str())
            && self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("projectId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                == self.capture.report_context_run_project_id
    }

    fn poll_capture_preview_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.capture.preview_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                let request_key = (
                    message.context.generation,
                    message.sheet_index,
                    message.report_path.clone(),
                );
                if self.capture.preview_attempted.as_ref() != Some(&request_key) {
                    return;
                }
                if !self.capture_worker_context_is_current(&message.context)
                    || self.capture.report_path.as_ref() != Some(&message.report_path)
                {
                    return;
                }
                match message.result {
                    Ok(pixels) => {
                        let color_image =
                            egui::ColorImage::from_rgba_unmultiplied(pixels.size, &pixels.rgba);
                        let texture = ctx.load_texture(
                            format!(
                                "captures-g{}-sheet-{}",
                                message.context.generation, message.sheet_index
                            ),
                            color_image,
                            egui::TextureOptions::LINEAR,
                        );
                        self.capture.preview = Some((message.sheet_index, texture));
                        self.capture.preview_load_failed = false;
                        if !self.capture.report_load_failed
                            && !self.capture.report_registration_failed
                        {
                            self.capture.result_error = None;
                        }
                    }
                    Err(error) => {
                        self.capture.preview_load_failed = true;
                        if !self.capture.report_load_failed
                            && !self.capture.report_registration_failed
                        {
                            self.capture.result_error = Some(error);
                        }
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.capture.preview_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(TryRecvError::Disconnected) => {
                let active =
                    self.capture
                        .preview_attempted
                        .as_ref()
                        .is_some_and(|(generation, _, _)| {
                            *generation == self.capture.report_generation
                        });
                if active
                    && self.capture_report_context_is_active()
                    && !self.capture.report_load_failed
                    && !self.capture.report_registration_failed
                {
                    self.capture.preview_load_failed = true;
                    self.capture.result_error = Some(
                        "Le worker de prévisualisation s’est arrêté avant d’avoir transmis son résultat."
                            .to_owned(),
                    );
                }
            }
        }
    }

    fn poll_capture_reveal_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.capture.reveal_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                if !self.capture_worker_context_is_current(&message.context) {
                    return;
                }
                if let Err(error) = message.result {
                    if !self.capture.report_load_failed && !self.capture.report_registration_failed
                    {
                        self.capture.result_error = Some(format!(
                            "Impossible d’ouvrir l’Explorateur sur le fichier : {error}"
                        ));
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.capture.reveal_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(TryRecvError::Disconnected) => {
                if self.capture_report_context_is_active()
                    && !self.capture.report_load_failed
                    && !self.capture.report_registration_failed
                {
                    self.capture.result_error = Some(
                        "Le worker d’ouverture de l’Explorateur s’est arrêté sans confirmer le lancement."
                            .to_owned(),
                    );
                }
            }
        }
    }

    fn poll_capture_workers(&mut self, ctx: &egui::Context) {
        self.poll_capture_report_worker(ctx);
        self.poll_capture_preview_worker(ctx);
        self.poll_capture_reveal_worker(ctx);
    }

    pub(super) fn ensure_caption_conversion_result_loaded(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.clone() else {
            self.reset_caption_conversion_context();
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
        ) {
            self.reset_caption_conversion_context();
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let run_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty() {
            self.reset_caption_conversion_context();
            return;
        }
        let context_changed = self.capture.caption_conversion_context_project_id
            != self.shell.project_id
            || self.capture.caption_conversion_context_run_id != run_id
            || self.capture.caption_conversion_context_run_project_id != run_project_id
            || self.capture.caption_conversion_context_script_id != script_id
            || self.capture.caption_conversion_context_draft_id != draft_id;
        if context_changed {
            self.capture.caption_conversion_generation =
                self.capture.caption_conversion_generation.wrapping_add(1);
            self.capture.caption_conversion_context_project_id = self.shell.project_id.clone();
            self.capture.caption_conversion_context_run_id = run_id.clone();
            self.capture.caption_conversion_context_run_project_id = run_project_id;
            self.capture.caption_conversion_context_script_id = script_id.to_owned();
            self.capture.caption_conversion_context_draft_id = draft_id;
            self.capture.caption_conversion_loaded_run_id.clear();
            self.capture.caption_conversion_rx = None;
            self.capture.caption_conversion_loading = false;
            self.capture.caption_conversion_result = None;
            self.capture.caption_conversion_report_path = None;
            self.capture.caption_conversion_backup_path = None;
            self.capture.caption_conversion_result_error = None;
        }
        self.poll_caption_conversion_worker(ctx);
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running")
            || self.capture.caption_conversion_loaded_run_id == run_id
            || self.capture.caption_conversion_loading
        {
            return;
        }
        if status != "completed" {
            self.capture.caption_conversion_loaded_run_id = run_id;
            if matches!(status, "failed" | "cancelled") {
                self.capture.caption_conversion_result_error = Some(format!(
                    "Le run de conversion CapCut s’est terminé avec l’état « {status} »."
                ));
            }
            return;
        }
        self.capture.caption_conversion_loaded_run_id = run_id;
        self.start_caption_conversion_worker(ctx, run);
    }

    fn reset_caption_conversion_context(&mut self) {
        let had_context = !self.capture.caption_conversion_context_run_id.is_empty()
            || self.capture.caption_conversion_loading
            || self.capture.caption_conversion_rx.is_some()
            || self.capture.caption_conversion_result.is_some();
        if had_context {
            self.capture.caption_conversion_generation =
                self.capture.caption_conversion_generation.wrapping_add(1);
        }
        self.capture.caption_conversion_context_project_id = self.shell.project_id.clone();
        self.capture.caption_conversion_context_run_id.clear();
        self.capture
            .caption_conversion_context_run_project_id
            .clear();
        self.capture.caption_conversion_context_script_id.clear();
        self.capture.caption_conversion_context_draft_id.clear();
        self.capture.caption_conversion_loaded_run_id.clear();
        self.capture.caption_conversion_rx = None;
        self.capture.caption_conversion_loading = false;
        self.capture.caption_conversion_result = None;
        self.capture.caption_conversion_report_path = None;
        self.capture.caption_conversion_backup_path = None;
        self.capture.caption_conversion_result_error = None;
    }

    fn current_caption_conversion_context(&self) -> CaptionConversionWorkerContext {
        CaptionConversionWorkerContext {
            generation: self.capture.caption_conversion_generation,
            active_project_id: self.capture.caption_conversion_context_project_id.clone(),
            run_id: self.capture.caption_conversion_context_run_id.clone(),
            run_project_id: self
                .capture
                .caption_conversion_context_run_project_id
                .clone(),
            script_id: self.capture.caption_conversion_context_script_id.clone(),
            draft_id: self.capture.caption_conversion_context_draft_id.clone(),
        }
    }

    fn caption_conversion_context_is_current(
        &self,
        expected: &CaptionConversionWorkerContext,
    ) -> bool {
        let Some(run) = self.scripts.run.as_ref() else {
            return false;
        };
        caption_conversion_context_matches(expected, &self.current_caption_conversion_context())
            && self.shell.project_id == expected.active_project_id
            && run.get("scriptId").and_then(Value::as_str) == Some(expected.script_id.as_str())
            && run.get("runId").and_then(Value::as_str) == Some(expected.run_id.as_str())
            && run
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                == expected.run_project_id
            && run
                .pointer("/inputs/draftId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                == expected.draft_id
    }

    fn start_caption_conversion_worker(&mut self, ctx: &egui::Context, run: Value) {
        self.capture.caption_conversion_generation =
            self.capture.caption_conversion_generation.wrapping_add(1);
        let context = self.current_caption_conversion_context();
        let project_link = run
            .get("projectId")
            .and_then(Value::as_str)
            .and_then(|project_id| {
                self.project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == project_id)
            })
            .map(|project| CaptionConversionProjectLink {
                project_id: project.project_id.clone(),
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
            });
        let active_project_id = context.active_project_id.clone();
        let worker_ctx = ctx.clone();
        let (sender, receiver) = mpsc::channel();
        self.capture.caption_conversion_rx = Some(receiver);
        self.capture.caption_conversion_loading = true;
        let spawn = std::thread::Builder::new()
            .name("caption-conversion-result-loader".to_owned())
            .spawn(move || {
                let output = load_caption_conversion_output(&run, &active_project_id, project_link);
                let _ = sender.send(CaptionConversionWorkerMessage { context, output });
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawn {
            self.capture.caption_conversion_rx = None;
            self.capture.caption_conversion_loading = false;
            self.capture.caption_conversion_result_error = Some(format!(
                "Le worker de lecture du résultat de conversion CapCut n’a pas pu démarrer : {error}"
            ));
        }
    }

    fn poll_caption_conversion_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.capture.caption_conversion_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                self.capture.caption_conversion_loading = false;
                if !self.caption_conversion_context_is_current(&message.context) {
                    return;
                }
                if let Some(result) = message.output.result {
                    self.capture.caption_conversion_result = Some(result);
                }
                if let Some(path) = message.output.report_path {
                    self.capture.caption_conversion_report_path = Some(path);
                }
                if let Some(path) = message.output.backup_path {
                    self.capture.caption_conversion_backup_path = Some(path);
                }
                self.capture.caption_conversion_result_error = message.output.result_error;
                if let Some(notice) = message.output.notice {
                    self.shell.notice = Some(notice);
                }
                if message.output.project_id.as_deref() == Some(self.shell.project_id.as_str()) {
                    if let Some((operations, artifacts)) = message.output.lists {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.capture.caption_conversion_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(TryRecvError::Disconnected) => {
                self.capture.caption_conversion_loading = false;
                if self.caption_conversion_context_is_current(
                    &self.current_caption_conversion_context(),
                ) {
                    self.capture.caption_conversion_result_error = Some(
                        "Le worker du résultat de conversion CapCut s’est arrêté sans transmettre son résultat."
                            .to_owned(),
                    );
                }
            }
        }
    }
    fn request_capture_sources(&mut self) {
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.capture.result_error =
                Some("Choisis un projet Desktop avant d’inspecter ses vidéos CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        else {
            self.capture.result_error =
                Some("Ce projet n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || self.shell.draft_id != draft_id
        {
            self.capture.result_error = Some("Inspection bloquée : le titre Studio et CapCut doit être identique et le draftId doit venir de la liaison persistante.".to_owned());
            return;
        }
        let Some(bridge) = &self.scripts.bridge else {
            self.capture.result_error = Some(
                "Le moteur local du registre et des adaptateurs n’est pas disponible.".to_owned(),
            );
            return;
        };
        self.capture.sources_report = None;
        self.capture.sources_selected_media_id.clear();
        self.capture.sources_loading = true;
        self.capture.result_error = None;
        self.capture.result_notice = None;
        self.capture.sources_loaded_project_id = format!(
            "{}\u{1f}{}\u{1f}{}",
            project.project_id, draft_id, project.title
        );
        if let Err(error) = bridge.send(json!({
            "id": "captures.sources",
            "command": "captures.sources",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            self.capture.sources_loading = false;
            self.capture.result_error = Some(error);
        }
    }

    fn load_capture_preview(&mut self, ctx: &egui::Context, sheet_index: usize) {
        if self
            .capture
            .preview
            .as_ref()
            .is_some_and(|(loaded, _)| *loaded == sheet_index)
        {
            return;
        }
        let Some(path) = self
            .capture
            .report
            .as_ref()
            .and_then(|report| report.get("sheets"))
            .and_then(Value::as_array)
            .and_then(|sheets| sheets.get(sheet_index))
            .and_then(|sheet| sheet.get("path"))
            .and_then(Value::as_str)
            .map(PathBuf::from)
        else {
            return;
        };
        let Some(report_path) = self.capture.report_path.clone() else {
            return;
        };
        let request_key = (
            self.capture.report_generation,
            sheet_index,
            report_path.clone(),
        );
        if self.capture.preview_attempted.as_ref() == Some(&request_key) {
            return;
        }
        self.capture.preview = None;
        self.capture.preview_attempted = Some(request_key);
        self.capture.preview_load_failed = false;
        let context = self.current_capture_worker_context();
        let worker_context = ctx.clone();
        let (sender, receiver) = mpsc::channel();
        self.capture.preview_rx = Some(receiver);
        let spawn = std::thread::Builder::new()
            .name("capture-preview-loader".to_owned())
            .spawn(move || {
                let result = read_capture_preview(&path, &report_path);
                let _ = sender.send(CapturePreviewWorkerMessage {
                    context,
                    sheet_index,
                    report_path,
                    result,
                });
                worker_context.request_repaint();
            });
        if let Err(error) = spawn {
            self.capture.preview_rx = None;
            self.capture.preview_load_failed = true;
            if !self.capture.report_load_failed && !self.capture.report_registration_failed {
                self.capture.result_error = Some(format!(
                    "Le worker de prévisualisation de la planche n’a pas pu démarrer : {error}"
                ));
            }
        }
    }

    fn reveal_capture_path(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let context = self.current_capture_worker_context();
        let worker_context = ctx.clone();
        let path = path.to_path_buf();
        let (sender, receiver) = mpsc::channel();
        self.capture.reveal_rx = Some(receiver);
        let spawn = std::thread::Builder::new()
            .name("capture-reveal-path".to_owned())
            .spawn(move || {
                let result = Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(path)
                    .spawn()
                    .map(|_| ())
                    .map_err(|error| error.to_string());
                let _ = sender.send(CaptureRevealWorkerMessage { context, result });
                worker_context.request_repaint();
            });
        if let Err(error) = spawn {
            self.capture.reveal_rx = None;
            if !self.capture.report_load_failed && !self.capture.report_registration_failed {
                self.capture.result_error = Some(format!(
                    "Le worker d’ouverture de l’Explorateur n’a pas pu démarrer : {error}"
                ));
            }
        }
    }

    pub(super) fn reveal_desktop_path(&mut self, path: &std::path::Path, select_file: bool) {
        let mut command = Command::new("explorer.exe");
        if select_file {
            command.arg("/select,");
        }
        match command.arg(path).spawn() {
            Ok(_) => {}
            Err(error) => {
                self.capture.caption_conversion_result_error = Some(format!(
                    "Impossible d’ouvrir l’Explorateur sur le résultat Desktop : {error}"
                ))
            }
        }
    }

    fn capture_step_header(ui: &mut egui::Ui, number: &str, label: &str, title: &str) {
        ui.horizontal(|ui| {
            egui::Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(egui::CornerRadius::same(18))
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(number).strong());
                });
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(label.to_uppercase())
                        .small()
                        .strong()
                        .color(ui.visuals().hyperlink_color),
                );
                ui.strong(title);
            });
        });
        ui.add_space(4.0);
    }

    fn render_capture_source_section(&mut self, ui: &mut egui::Ui, link_ready: bool) {
        ui.small(format!(
            "projectId · {}",
            if self.shell.project_id.is_empty() {
                "aucun projet"
            } else {
                self.shell.project_id.as_str()
            }
        ));
        ui.small(format!(
            "draftId CapCut · {}",
            if self.shell.draft_id.is_empty() {
                "aucune liaison"
            } else {
                self.shell.draft_id.as_str()
            }
        ));
        ui.add_space(4.0);
        let refresh_label = if self.capture.sources_loading {
            "Lecture du brouillon…"
        } else {
            "Actualiser les vidéos CapCut"
        };
        if ui
            .add_enabled(
                link_ready && !self.capture.sources_loading,
                egui::Button::new(refresh_label).min_size(egui::vec2(ui.available_width(), 0.0)),
            )
            .clicked()
        {
            self.request_capture_sources();
        }
        if self.capture.sources_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.small("Lecture des médias du brouillon CapCut…");
            });
        }
        if self.capture.sources_report.is_none() && !self.capture.sources_loading {
            ui.small("La source est toujours résolue depuis le brouillon lié; aucun chemin de fichier n’est accepté.");
        }
        if let Some(report) = self.capture.sources_report.clone() {
            ui.add_space(4.0);
            let media = report
                .get("media")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucune vidéo n’a été trouvée dans les médias du brouillon CapCut lié.");
            } else {
                ui.label(egui::RichText::new("Vidéos du brouillon CapCut").strong());
                for item in &media {
                    let media_id = item
                        .get("mediaId")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Vidéo sans nom");
                    let duration = item.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
                    let dimensions = format!(
                        "{}×{}",
                        item.get("width").and_then(Value::as_u64).unwrap_or(0),
                        item.get("height").and_then(Value::as_u64).unwrap_or(0)
                    );
                    let available = item.get("available").and_then(Value::as_bool) == Some(true);
                    let selected = self.capture.sources_selected_media_id == media_id;
                    if ui
                        .add_enabled(
                            available,
                            egui::Button::selectable(
                                selected,
                                format!("{name} · {duration:.1} s · {dimensions}"),
                            )
                            .wrap()
                            .min_size(egui::vec2(ui.available_width(), 0.0)),
                        )
                        .clicked()
                    {
                        self.capture.sources_selected_media_id = media_id.to_owned();
                        self.scripts
                            .inputs
                            .insert("projectId".to_owned(), self.shell.project_id.clone());
                        self.scripts
                            .inputs
                            .insert("mediaId".to_owned(), media_id.to_owned());
                        self.capture.preview = None;
                        self.scripts.plan = None;
                    }
                    if available {
                        ui.small(format!(
                            "{} · {} occurrence(s)",
                            item.get("sourceEncoding")
                                .and_then(Value::as_str)
                                .unwrap_or("plain"),
                            item.get("occurrenceCount")
                                .and_then(Value::as_u64)
                                .unwrap_or(0)
                        ));
                    } else if let Some(blocker) = item.get("blocker").and_then(Value::as_str) {
                        ui.colored_label(crate::ui_theme::warning(ui), blocker);
                    }
                }
            }
        }
    }

    fn render_capture_settings_section(&mut self, ui: &mut egui::Ui) {
        let mut mode = self
            .scripts
            .inputs
            .get("mode")
            .cloned()
            .unwrap_or_else(|| "interval".to_owned());
        ui.horizontal_wrapped(|ui| {
            ui.label("Sélection");
            let combo_width = (ui.available_width() * 0.74).max(130.0);
            egui::ComboBox::from_id_salt("captures-mode")
                .width(combo_width)
                .selected_text(match mode.as_str() {
                    "scene" => "Changements de scène",
                    _ => "Intervalle régulier",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut mode, "interval".to_owned(), "Intervalle régulier");
                    ui.selectable_value(&mut mode, "scene".to_owned(), "Changements de scène");
                });
        });
        self.scripts.inputs.insert("mode".to_owned(), mode.clone());
        if mode == "interval" {
            ui.horizontal_wrapped(|ui| {
                ui.label("Secondes entre les captures");
                let mut interval = self
                    .scripts
                    .inputs
                    .get("intervalSeconds")
                    .and_then(|value| value.parse::<f64>().ok())
                    .unwrap_or(2.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut interval)
                            .speed(0.5)
                            .range(0.1..=300.0)
                            .fixed_decimals(1),
                    )
                    .changed()
                {
                    self.scripts
                        .inputs
                        .insert("intervalSeconds".to_owned(), interval.to_string());
                }
            });
        } else {
            ui.small("L’intervalle reste mémorisé mais ne change pas la détection de scène.");
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Captures par planche");
            let density = self
                .scripts
                .inputs
                .entry("capturesPerSheet".to_owned())
                .or_insert_with(|| "6".to_owned());
            egui::ComboBox::from_id_salt("captures-density")
                .width(ui.available_width().min(100.0).max(68.0))
                .selected_text(density.as_str())
                .show_ui(ui, |ui| {
                    for choice in ["4", "6", "9"] {
                        ui.selectable_value(density, choice.to_owned(), choice);
                    }
                });
        });
        ui.small("Le précontrôle valide la vidéo CapCut sélectionnée, les paramètres et la commande allowlistée. Le moteur revérifie le fichier, le décodage et FFmpeg avant l’extraction; un bail de rendu partagé est réservé pour toute la tâche.");
    }

    fn render_capture_launch_section(
        &mut self,
        ui: &mut egui::Ui,
        script_id: &str,
        link_ready: bool,
    ) {
        let current_inputs = json!(self.scripts.inputs);
        let plan_matches_inputs = self
            .scripts
            .plan
            .as_ref()
            .is_some_and(|plan| plan.get("resolved_inputs") == Some(&current_inputs));
        let active = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some(script_id)
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let selected_source_ready = self.capture.sources_report.as_ref().is_some_and(|report| {
            report.get("projectId").and_then(Value::as_str) == Some(self.shell.project_id.as_str())
                && report.get("draftId").and_then(Value::as_str)
                    == Some(self.shell.draft_id.as_str())
                && active_project.is_some_and(|project| {
                    report.get("projectTitle").and_then(Value::as_str)
                        == Some(project.title.as_str())
                })
        }) && self
            .capture
            .sources_report
            .as_ref()
            .and_then(|report| report.get("media"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|item| {
                item.get("mediaId").and_then(Value::as_str)
                    == Some(self.capture.sources_selected_media_id.as_str())
                    && item.get("available").and_then(Value::as_bool) == Some(true)
            });

        if ui
            .add_enabled(
                link_ready && selected_source_ready,
                egui::Button::new("Valider les paramètres")
                    .min_size(egui::vec2(ui.available_width(), 0.0)),
            )
            .clicked()
        {
            let inputs = self
                .scripts
                .inputs
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect::<serde_json::Map<_, _>>();
            self.send_script_request(
                "scripts.plan",
                "plan",
                json!({"script_id": script_id, "inputs": inputs}),
            );
        }
        ui.checkbox(
            &mut self.scripts.write_confirmed,
            "Confirmer le rendu local",
        );
        if ui
            .add_enabled(
                plan_matches_inputs
                    && link_ready
                    && selected_source_ready
                    && self.scripts.write_confirmed
                    && !active,
                egui::Button::new("Démarrer les captures")
                    .min_size(egui::vec2(ui.available_width(), 0.0)),
            )
            .clicked()
        {
            let inputs = self
                .scripts
                .inputs
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect::<serde_json::Map<_, _>>();
            let payload = json!({"script_id": script_id, "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }, "inputs": inputs});
            self.scripts.pending_approval = Some(payload.clone());
            self.send_script_request("scripts.approve", "approve", payload);
        }
        if active && ui.button("Annuler").clicked() {
            if let Some(run) = &self.scripts.run {
                self.send_script_request(
                    "scripts.cancel",
                    "cancel",
                    json!({"run_id": run.get("runId"), "project_id": run.get("projectId")}),
                );
            }
        }
        if !plan_matches_inputs && self.scripts.plan.is_some() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Les paramètres ont changé. Valide-les à nouveau avant le rendu.",
            );
        }
        if let Some(plan) = &self.scripts.plan {
            ui.add_space(8.0);
            egui::CollapsingHeader::new("Précontrôle du registre")
                .id_salt("capture-registry-preflight")
                .show(ui, |ui| {
                    if let Some(commands) = plan.get("resolved_commands") {
                        ui.monospace(serde_json::to_string_pretty(commands).unwrap_or_default());
                    }
                    if let Some(resources) = plan
                        .get("script")
                        .and_then(|script| script.get("resources"))
                    {
                        ui.small(format!("Bail estimé : {resources}"));
                    }
                });
        }
        if let Some(run) = &self.scripts.run {
            if run.get("scriptId").and_then(Value::as_str) == Some(script_id) {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.strong("Exécution");
                    ui.label(run.get("status").and_then(Value::as_str).unwrap_or("—"));
                    if active {
                        ui.spinner();
                    }
                });
                if let Some(error) = run.get("error").and_then(Value::as_str) {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                ui.small(format!(
                    "{} · {}",
                    run.get("runId").and_then(Value::as_str).unwrap_or("—"),
                    run.get("createdAt")
                        .and_then(Value::as_str)
                        .unwrap_or("date inconnue")
                ));
            }
        }
        if self.capture.report_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.small("Lecture et validation du rapport de captures…");
            });
        }
        if (self.capture.report_load_failed || self.capture.report_registration_failed)
            && self.scripts.run.as_ref().is_some_and(|run| {
                run.get("scriptId").and_then(Value::as_str) == Some(script_id)
                    && run.get("status").and_then(Value::as_str) == Some("completed")
            })
            && ui
                .button("Réessayer la lecture et l’enregistrement")
                .clicked()
        {
            if let Some(run) = self.scripts.run.clone() {
                self.start_capture_report_worker(ui.ctx(), run, true);
            }
        }
        if let Some(error) = &self.capture.result_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.capture.result_notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }

    pub(super) fn captures_module_screen(&mut self, ui: &mut egui::Ui) {
        const SCRIPT_ID: &str = "video.contact-sheets";
        let capture_link_key = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                format!(
                    "{}\u{1f}{}\u{1f}{}\u{1f}{}",
                    project.project_id,
                    project.draft_id.as_deref().unwrap_or_default(),
                    project.title,
                    project.capcut_title.as_deref().unwrap_or_default()
                )
            })
            .unwrap_or_default();
        if self.capture.sources_loaded_project_id != capture_link_key {
            self.capture.sources_report = None;
            self.capture.sources_selected_media_id.clear();
            self.capture.sources_loading = false;
            self.capture.sources_loaded_project_id = capture_link_key;
        }
        if self.scripts.selected_id != SCRIPT_ID {
            self.scripts.selected_id = SCRIPT_ID.to_owned();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
        for (id, value) in [
            ("mode", "interval"),
            ("intervalSeconds", "2"),
            ("capturesPerSheet", "6"),
        ] {
            self.scripts
                .inputs
                .entry(id.to_owned())
                .or_insert_with(|| value.to_owned());
        }
        self.scripts.inputs.remove("sourcePath");
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}));
        }
        self.ensure_capture_report_loaded(ui.ctx());
        self.poll_capture_workers(ui.ctx());

        ui.heading("Captures vidéo");
        ui.label("Crée des planches JPEG, une timeline et un brief éditorial depuis une vidéo du brouillon CapCut lié.");
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let link_ready = active_project.is_some_and(|project| {
            project
                .draft_id
                .as_deref()
                .is_some_and(|draft_id| !draft_id.trim().is_empty())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
                && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
        });

        let status_error = self.shell.error.clone();
        let status_notice = self.shell.notice.clone();
        let mut request_history_refresh = false;
        let status_fill = if status_error.is_some() {
            egui::Color32::from_rgb(255, 242, 240)
        } else if status_notice.is_some() {
            egui::Color32::from_rgb(239, 249, 241)
        } else {
            ui.visuals().faint_bg_color
        };
        let status_stroke = if status_error.is_some() {
            egui::Color32::from_rgb(238, 198, 194)
        } else if status_notice.is_some() {
            egui::Color32::from_rgb(190, 221, 196)
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        };
        egui::Frame::new()
            .fill(status_fill)
            .stroke(egui::Stroke::new(1.0, status_stroke))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let button_width = 146.0;
                    let label_width =
                        (ui.available_width() - button_width - ui.spacing().item_spacing.x)
                            .max(100.0);
                    if let Some(error) = &status_error {
                        ui.add_sized(
                            [label_width, 0.0],
                            egui::Label::new(
                                egui::RichText::new(error).color(crate::ui_theme::error(ui)),
                            )
                            .wrap(),
                        );
                    } else if let Some(notice) = &status_notice {
                        ui.add_sized(
                            [label_width, 0.0],
                            egui::Label::new(
                                egui::RichText::new(notice).color(crate::ui_theme::success(ui)),
                            )
                            .wrap(),
                        );
                    } else {
                        ui.add_sized(
                            [label_width, 0.0],
                            egui::Label::new(egui::RichText::new("État des captures").small())
                                .wrap(),
                        );
                    }
                    if ui
                        .add_sized(
                            [button_width, 0.0],
                            egui::Button::new("Actualiser l’historique"),
                        )
                        .clicked()
                    {
                        request_history_refresh = true;
                    }
                });
            });
        if request_history_refresh {
            self.send_script_request(
                "scripts.history",
                "runs",
                json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}),
            );
        }

        let wide_layout = ui.available_width() >= 900.0;
        crate::ui_theme::workspace_panel(ui, |ui| {
            if wide_layout {
                ui.columns(3, |columns| {
                    Self::capture_step_header(
                        &mut columns[0],
                        "01",
                        "Source",
                        "Contexte du projet",
                    );
                    self.render_capture_source_section(&mut columns[0], link_ready);
                    self.scripts.inputs.insert(
                        "projectId".to_owned(),
                        if link_ready {
                            self.shell.project_id.clone()
                        } else {
                            String::new()
                        },
                    );
                    self.scripts.inputs.insert(
                        "mediaId".to_owned(),
                        self.capture.sources_selected_media_id.clone(),
                    );

                    Self::capture_step_header(
                        &mut columns[1],
                        "02",
                        "Réglages",
                        "Paramètres de capture",
                    );
                    self.render_capture_settings_section(&mut columns[1]);

                    Self::capture_step_header(
                        &mut columns[2],
                        "03",
                        "Lancement",
                        "Valider et démarrer",
                    );
                    self.render_capture_launch_section(&mut columns[2], SCRIPT_ID, link_ready);

                    let rects: Vec<_> = columns
                        .iter()
                        .map(|column| (column.max_rect(), column.min_rect()))
                        .collect();
                    let top = rects
                        .iter()
                        .map(|(_, content)| content.top())
                        .fold(f32::INFINITY, f32::min);
                    let bottom = rects
                        .iter()
                        .map(|(_, content)| content.bottom())
                        .fold(f32::NEG_INFINITY, f32::max);
                    let stroke = columns[0].visuals().widgets.noninteractive.bg_stroke;
                    for index in 0..2 {
                        let x = (rects[index].0.right() + rects[index + 1].0.left()) / 2.0;
                        columns[0].painter().vline(x, top..=bottom, stroke);
                    }
                });
            } else {
                Self::capture_step_header(ui, "01", "Source", "Contexte du projet");
                self.render_capture_source_section(ui, link_ready);
                self.scripts.inputs.insert(
                    "projectId".to_owned(),
                    if link_ready {
                        self.shell.project_id.clone()
                    } else {
                        String::new()
                    },
                );
                self.scripts.inputs.insert(
                    "mediaId".to_owned(),
                    self.capture.sources_selected_media_id.clone(),
                );
                ui.add_space(4.0);
                ui.separator();

                Self::capture_step_header(ui, "02", "Réglages", "Paramètres de capture");
                self.render_capture_settings_section(ui);
                ui.add_space(4.0);
                ui.separator();

                Self::capture_step_header(ui, "03", "Lancement", "Valider et démarrer");
                self.render_capture_launch_section(ui, SCRIPT_ID, link_ready);
            }
        });
        if let (Some(report), Some(report_path)) = (
            self.capture.report.clone(),
            self.capture.report_path.clone(),
        ) {
            ui.add_space(10.0);
            ui.heading("Résultat consultable");
            ui.label(format!(
                "{} capture(s) · {} planche(s) · {} s · cache : {}",
                report
                    .get("captureCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                report
                    .get("sheetCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                report
                    .get("durationSeconds")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                if report
                    .get("cacheHit")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    "oui"
                } else {
                    "non"
                }
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label("Rapport");
                ui.monospace(report_path.display().to_string());
                if ui.button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(report_path.display().to_string());
                }
                if ui.button("Afficher le rapport").clicked() {
                    self.reveal_capture_path(ui.ctx(), &report_path);
                }
            });
            let sheets = report
                .get("sheets")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if !sheets.is_empty() {
                self.capture.selected_sheet = self.capture.selected_sheet.min(sheets.len() - 1);
                ui.horizontal(|ui| {
                    ui.label("Planche");
                    egui::ComboBox::from_id_salt("capture-sheet-select")
                        .selected_text(format!(
                            "{} / {}",
                            self.capture.selected_sheet + 1,
                            sheets.len()
                        ))
                        .show_ui(ui, |ui| {
                            for index in 0..sheets.len() {
                                ui.selectable_value(
                                    &mut self.capture.selected_sheet,
                                    index,
                                    format!("{} / {}", index + 1, sheets.len()),
                                );
                            }
                        });
                    if let Some(sheet_path) = sheets
                        .get(self.capture.selected_sheet)
                        .and_then(|sheet| sheet.get("path"))
                        .and_then(Value::as_str)
                    {
                        if ui.button("Copier le chemin de l’image").clicked() {
                            ui.ctx().copy_text(sheet_path.to_owned());
                        }
                        if ui.button("Afficher l’image").clicked() {
                            self.reveal_capture_path(ui.ctx(), &PathBuf::from(sheet_path));
                        }
                    }
                });
                self.load_capture_preview(ui.ctx(), self.capture.selected_sheet);
                if self.capture.preview_rx.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.small("Chargement de l’aperçu…");
                    });
                }
                if let Some((index, texture)) = &self.capture.preview {
                    if *index == self.capture.selected_sheet {
                        ui.add(
                            egui::Image::new((texture.id(), texture.size_vec2()))
                                .max_width(880.0)
                                .max_height(560.0),
                        );
                    }
                }
                if self.capture.preview_load_failed
                    && ui.button("Réessayer le chargement de l’aperçu").clicked()
                {
                    self.capture.preview_attempted = None;
                    self.capture.preview_load_failed = false;
                    self.load_capture_preview(ui.ctx(), self.capture.selected_sheet);
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copier la timeline").clicked() {
                    if let Some(text) = report.get("timelineText").and_then(Value::as_str) {
                        ui.ctx().copy_text(text.to_owned());
                    }
                }
                if ui.button("Copier le brief éditorial").clicked() {
                    if let Some(text) = report.get("aiPrompt").and_then(Value::as_str) {
                        ui.ctx().copy_text(text.to_owned());
                    }
                }
            });
        }
        let recent_runs: Vec<Value> = self
            .scripts
            .history
            .iter()
            .filter(|run| run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID))
            .cloned()
            .collect();
        if !recent_runs.is_empty() {
            ui.add_space(10.0);
            ui.heading(format!(
                "Historique des captures · {} exécution(s)",
                recent_runs.len()
            ));
            let mut selected_run = None;
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for run in &recent_runs {
                        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
                        let label = format!(
                            "{} · {} · {}",
                            run.get("status").and_then(Value::as_str).unwrap_or("—"),
                            run.get("createdAt")
                                .and_then(Value::as_str)
                                .unwrap_or("date inconnue"),
                            run_id
                        );
                        if ui
                            .selectable_label(
                                self.scripts
                                    .run
                                    .as_ref()
                                    .and_then(|current| current.get("runId"))
                                    .and_then(Value::as_str)
                                    == Some(run_id),
                                label,
                            )
                            .clicked()
                        {
                            selected_run = Some(run.clone());
                        }
                    }
                });
            if let Some(run) = selected_run {
                self.scripts.run = Some(run);
                self.ensure_capture_report_loaded(ui.ctx());
            }
        }
        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            let wide_support = ui.available_width() >= 620.0;
            ui.columns(2, |columns| {
                columns[0].label(egui::RichText::new("OUTILS LOCAUX").strong());
                columns[0].strong("Contrôles vidéo disponibles");
                for (label, script_id) in [
                    ("Vérifier les outils vidéo", "video.tools-check"),
                    ("Ouvrir le préflight vidéo", "video.preflight"),
                ] {
                    if columns[0]
                        .add_sized(
                            [columns[0].available_width(), 0.0],
                            egui::Button::new(label).wrap(),
                        )
                        .clicked()
                    {
                        self.scripts.selected_id = script_id.to_owned();
                        self.scripts.search.clear();
                        self.shell.screen = Screen::Module;
                        self.shell.selected_tool_id = "scripts".to_owned();
                    }
                }
                self.render_module_action_shortcuts(&mut columns[1], "captures");

                if wide_support {
                    let left_bounds = columns[0].max_rect();
                    let right_bounds = columns[1].max_rect();
                    let left_content = columns[0].min_rect();
                    let right_content = columns[1].min_rect();
                    let stroke = columns[0].visuals().widgets.noninteractive.bg_stroke;
                    let x = (left_bounds.right() + right_bounds.left()) / 2.0;
                    columns[0].painter().vline(
                        x,
                        left_content.top().min(right_content.top())
                            ..=left_content.bottom().max(right_content.bottom()),
                        stroke,
                    );
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

    struct TemporaryDirectory(PathBuf);

    impl TemporaryDirectory {
        fn new() -> Self {
            let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "track-content-capture-ui-{}-{sequence}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temporary capture test directory");
            Self(path)
        }
    }

    impl Drop for TemporaryDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn capture_worker_context_rejects_results_from_old_runs_and_generations() {
        let expected = CaptureWorkerContext {
            generation: 4,
            active_project_id: "project-a".to_owned(),
            run_id: "run-a".to_owned(),
            run_project_id: "project-a".to_owned(),
        };
        assert!(capture_worker_context_matches(&expected, &expected));

        let mut stale = expected.clone();
        stale.generation += 1;
        assert!(!capture_worker_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.active_project_id = "project-b".to_owned();
        assert!(!capture_worker_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.run_id = "run-b".to_owned();
        assert!(!capture_worker_context_matches(&expected, &stale));
    }

    #[test]
    fn project_lists_are_only_returned_for_the_active_project() {
        assert!(project_lists_belong_to_active_project(
            "project-a",
            "project-a"
        ));
        assert!(!project_lists_belong_to_active_project(
            "project-a",
            "historic-project"
        ));
    }

    #[test]
    fn caption_conversion_context_rejects_results_from_old_contexts() {
        let expected = CaptionConversionWorkerContext {
            generation: 9,
            active_project_id: "active-project".to_owned(),
            run_id: "run-1".to_owned(),
            run_project_id: "run-project".to_owned(),
            script_id: "capcut.caption-conversion-apply".to_owned(),
            draft_id: "draft-1".to_owned(),
        };
        assert!(caption_conversion_context_matches(&expected, &expected));

        let mut stale = expected.clone();
        stale.generation += 1;
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.active_project_id = "another-active-project".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.run_id = "run-2".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.run_project_id = "another-run-project".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.script_id = "capcut.caption-conversion-preflight".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.draft_id = "draft-2".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
    }

    fn caption_conversion_project_link() -> CaptionConversionProjectLink {
        CaptionConversionProjectLink {
            project_id: "project-a".to_owned(),
            draft_id: Some("draft-a".to_owned()),
            title: "Projet A".to_owned(),
            capcut_title: Some("Projet A".to_owned()),
        }
    }

    fn caption_conversion_run(script_id: &str, receipt: Value) -> Value {
        json!({
            "scriptId": script_id,
            "runId": "run-a",
            "projectId": "project-a",
            "status": "completed",
            "inputs": {"draftId": "draft-a"},
            "logs": [{"stream": "stdout", "message": receipt.to_string()}],
        })
    }

    #[test]
    fn caption_conversion_preflight_receipt_is_loaded_without_report_or_database_work() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-preflight",
            "projectId": "project-a",
            "result": {"draftId": "draft-a", "ready": true},
        });
        let run = caption_conversion_run("capcut.caption-conversion-preflight", receipt.clone());

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert_eq!(output.result, Some(receipt));
        assert_eq!(output.report_path, None);
        assert_eq!(output.backup_path, None);
        assert_eq!(output.result_error, None);
        assert!(output.lists.is_none());
    }

    #[test]
    fn caption_conversion_already_applied_receipt_remains_idempotent() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-conversion",
            "status": "already_applied",
            "projectId": "project-a",
            "target": {"draftId": "draft-a"},
        });
        let run = caption_conversion_run("capcut.caption-conversion-apply", receipt.clone());

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert_eq!(output.result, Some(receipt));
        assert_eq!(output.report_path, None);
        assert_eq!(output.backup_path, None);
        assert_eq!(output.result_error, None);
        assert!(output.notice.unwrap().contains("idempotent"));
        assert!(output.lists.is_none());
    }

    #[test]
    fn caption_conversion_rejects_a_receipt_for_another_draft() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-conversion",
            "status": "already_applied",
            "projectId": "project-a",
            "target": {"draftId": "draft-other"},
        });
        let run = caption_conversion_run("capcut.caption-conversion-apply", receipt);

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert!(
            output
                .result_error
                .as_deref()
                .is_some_and(|error| error.contains("draftId du reçu"))
        );
        assert_eq!(output.report_path, None);
        assert!(output.lists.is_none());
    }

    #[test]
    fn caption_conversion_rejects_a_receipt_for_another_project() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-conversion",
            "status": "already_applied",
            "projectId": "project-other",
            "target": {"draftId": "draft-a"},
        });
        let run = caption_conversion_run("capcut.caption-conversion-apply", receipt);

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert!(
            output
                .result_error
                .as_deref()
                .is_some_and(|error| error.contains("projectId du reçu"))
        );
        assert!(output.report_path.is_none());
        assert!(output.lists.is_none());
    }

    #[test]
    fn capture_preview_decoder_accepts_small_images_and_rejects_invalid_or_oversized_bytes() {
        let mut encoded = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            2,
            3,
            image::Rgba([12, 34, 56, 255]),
        ))
        .write_to(&mut encoded, image::ImageFormat::Png)
        .expect("encode small preview image");
        let pixels = decode_capture_preview_bytes(&encoded.into_inner())
            .expect("decode small preview image");
        assert_eq!(pixels.size, [2, 3]);
        assert_eq!(pixels.rgba.len(), 2 * 3 * 4);
        assert!(decode_capture_preview_bytes(b"not an image").is_err());

        let oversized = vec![0_u8; (CAPTURE_PREVIEW_BYTES_LIMIT + 1) as usize];
        let error = decode_capture_preview_bytes(&oversized)
            .expect_err("reject preview over the byte limit");
        assert!(error.contains("32 Mio"));
    }

    #[test]
    fn capture_report_rejects_sheets_outside_its_directory() {
        let temporary = TemporaryDirectory::new();
        let captures_root = temporary.0.join("captures");
        let report_directory = captures_root.join("cache");
        fs::create_dir_all(&report_directory).expect("create report directory");
        let outside_sheet = captures_root.join("outside.jpg");
        fs::write(&outside_sheet, b"placeholder").expect("create outside sheet file");
        let fingerprint = json!("fingerprint-a");
        let report_path = report_directory.join("report.json");
        fs::write(
            &report_path,
            serde_json::to_vec(&json!({
                "format": "track-content-contact-sheets",
                "sourceFingerprint": fingerprint,
                "sheets": [{"path": outside_sheet.display().to_string()}],
            }))
            .expect("serialize report"),
        )
        .expect("write report");

        let error = load_capture_report_at(&captures_root, &report_path, Some(&fingerprint))
            .expect_err("reject sheet outside report directory");
        assert!(error.contains("sort du dossier du rapport"));
    }

    #[test]
    fn capture_report_json_errors_are_exposed_to_the_caller() {
        let temporary = TemporaryDirectory::new();
        let captures_root = temporary.0.join("captures");
        let report_directory = captures_root.join("cache");
        fs::create_dir_all(&report_directory).expect("create report directory");
        let report_path = report_directory.join("report.json");
        fs::write(&report_path, b"{").expect("write malformed report");

        let error = load_capture_report_at(&captures_root, &report_path, None)
            .expect_err("reject malformed report JSON");
        assert!(error.contains("JSON du rapport de captures est illisible"));
    }
}
