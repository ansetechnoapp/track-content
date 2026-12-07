//! Project-local audio results waiting for review in Studio.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use sha2::Digest;

const RESULT_FORMAT: &str = "track-content-studio-audio-result-v1";
const REVIEW_FORMAT: &str = "track-content-studio-audio-review-v1";
const MAX_RECEIPT_BYTES: u64 = 512 * 1024;
const MAX_REPORT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_REVIEW_FILES: usize = 512;
const MAX_RESULT_FILES: usize = 250;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAudioResult {
    pub format: String,
    pub schema_version: u32,
    pub status: String,
    pub purpose: String,
    pub project_id: String,
    pub request_id: String,
    pub title: String,
    pub engine: String,
    pub source_script_path: String,
    pub source_script_sha256: String,
    pub spoken_text: String,
    pub text_sha256: String,
    pub text_audit: ProjectAudioTextAudit,
    pub audio: ProjectAudioFile,
    pub report_path: String,
    pub turn_subtitles_path: String,
    pub word_subtitles_path: Option<String>,
    pub word_timing_status: String,
    pub word_timing_warning: Option<String>,
    pub word_timing_audit: serde_json::Value,
    pub turn_count: usize,
    pub voices: Vec<ProjectAudioVoice>,
    pub created_at: String,
    #[serde(skip)]
    pub receipt_path: PathBuf,
    #[serde(skip)]
    pub audio_absolute_path: PathBuf,
    #[serde(skip)]
    pub review_status: Option<String>,
    #[serde(skip)]
    pub review_composition_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAudioTextAudit {
    pub character_count: usize,
    pub word_count: usize,
    pub paragraph_count: usize,
    pub text_hash: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAudioFile {
    #[serde(default)]
    pub storage: Option<String>,
    pub path: String,
    pub mime_type: String,
    pub byte_count: u64,
    pub duration_seconds: f64,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAudioVoice {
    pub speaker_number: u32,
    pub speaker_label: String,
    pub voice_key: String,
    pub voice_id: String,
    pub voice_label: String,
    pub profile: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAudioReviewDecision {
    pub format: String,
    pub schema_version: u32,
    pub project_id: String,
    pub request_id: String,
    pub audio_sha256: String,
    pub composition_id: String,
    pub decision: String,
    pub decided_at: String,
}

pub fn load_project_audio_results(project_id: &str) -> Result<Vec<ProjectAudioResult>, String> {
    let projects = crate::project_registry_sync::read_canonical_projects(&[])?;
    let project = projects
        .into_iter()
        .find(|project| project.project_id == project_id && !project.archived)
        .ok_or_else(|| format!("Le projet actif {project_id} est absent du registre canonique."))?;
    let root = crate::project_root::discover_canonical_project_root()?;
    let folder_id = project.folder_id.clone();
    let project_folder = root.join(&folder_id);
    let project_folder = canonical_regular_directory(&project_folder, &root)?;
    let audio_root = project_folder.join("production").join("audio");
    let mut receipt_paths = Vec::new();
    if audio_root.exists() {
        collect_receipts(&audio_root, 0, &mut receipt_paths)?;
    }
    receipt_paths.sort();
    if receipt_paths.len() > MAX_RESULT_FILES {
        return Err(format!(
            "Le projet contient plus de {MAX_RESULT_FILES} reçus audio; l’actualisation est arrêtée."
        ));
    }

    let mut results = Vec::with_capacity(receipt_paths.len());
    for receipt_path in receipt_paths {
        match load_one_result(&receipt_path, &project_folder, project_id, &folder_id) {
            Ok(mut result) => {
                apply_latest_review(&mut result)?;
                if result.review_status.as_deref() != Some("rejected") {
                    results.push(result);
                }
            }
            Err(error) => return Err(error),
        }
    }
    results.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    Ok(results)
}

pub fn record_project_audio_approval(
    result: &ProjectAudioResult,
    project_id: &str,
    composition_id: &str,
) -> Result<ProjectAudioReviewDecision, String> {
    record_project_audio_decision(result, project_id, composition_id, "approved")
}

/// Persists a Studio audio review decision (`pending`, `approved`, or `rejected`)
/// against the verified project audio receipt on disk.
pub fn record_project_audio_decision(
    result: &ProjectAudioResult,
    project_id: &str,
    composition_id: &str,
    decision_value: &str,
) -> Result<ProjectAudioReviewDecision, String> {
    if !matches!(decision_value, "pending" | "approved" | "rejected") {
        return Err("review_status doit être pending, approved ou rejected.".to_owned());
    }
    if result.project_id != project_id
        || project_id.trim().is_empty()
        || composition_id.trim().is_empty()
    {
        return Err("Le reçu audio ne correspond pas au projet et au montage actifs.".to_owned());
    }
    let root = crate::project_root::discover_canonical_project_root()?;
    let projects = crate::project_registry_sync::read_canonical_projects(&[])?;
    let project = projects
        .into_iter()
        .find(|project| project.project_id == project_id && !project.archived)
        .ok_or_else(|| {
            "Le projet du reçu n’est plus actif dans le registre canonique.".to_owned()
        })?;
    let project_folder = canonical_regular_directory(&root.join(&project.folder_id), &root)?;
    let current = load_one_result(
        &result.receipt_path,
        &project_folder,
        project_id,
        &project.folder_id,
    )?;
    if current.request_id != result.request_id || current.audio.sha256 != result.audio.sha256 {
        return Err(
            "Le reçu ou le fichier audio a changé depuis l’ouverture de l’écoute.".to_owned(),
        );
    }
    let decision = ProjectAudioReviewDecision {
        format: REVIEW_FORMAT.to_owned(),
        schema_version: 1,
        project_id: project_id.to_owned(),
        request_id: result.request_id.clone(),
        audio_sha256: result.audio.sha256.clone(),
        composition_id: composition_id.to_owned(),
        decision: decision_value.to_owned(),
        decided_at: format!(
            "{:020}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| format!("Horloge système indisponible : {error}"))?
                .as_nanos()
        ),
    };
    write_review_decision(&result.receipt_path, &decision)?;
    Ok(decision)
}

pub fn verify_project_audio_approval(
    result: &ProjectAudioResult,
    project_id: &str,
    composition_id: &str,
) -> Result<(), String> {
    if result.project_id != project_id {
        return Err("Le rendu appartient à un autre projet.".to_owned());
    }
    let root = crate::project_root::discover_canonical_project_root()?;
    let projects = crate::project_registry_sync::read_canonical_projects(&[])?;
    let project = projects
        .into_iter()
        .find(|project| project.project_id == project_id && !project.archived)
        .ok_or_else(|| {
            "Le projet du reçu n’est plus actif dans le registre canonique.".to_owned()
        })?;
    let project_folder = canonical_regular_directory(&root.join(&project.folder_id), &root)?;
    let current = load_one_result(
        &result.receipt_path,
        &project_folder,
        project_id,
        &project.folder_id,
    )?;
    if current.request_id != result.request_id || current.audio.sha256 != result.audio.sha256 {
        return Err(
            "Le rendu a changé depuis son écoute; actualise la liste et écoute-le à nouveau."
                .to_owned(),
        );
    }
    let decisions = read_review_decisions(
        &result.receipt_path,
        project_id,
        &result.request_id,
        &result.audio.sha256,
    )?;
    let approved = decisions
        .iter()
        .max_by(|left, right| left.decided_at.cmp(&right.decided_at))
        .is_some_and(|decision| {
            decision.decision == "approved" && decision.composition_id == composition_id
        });
    if !approved {
        return Err(
            "La validation Studio ne correspond plus à ce projet, ce montage et ce MP3.".to_owned(),
        );
    }
    Ok(())
}

pub fn record_project_audio_insertion(
    result: &ProjectAudioResult,
    project_id: &str,
    composition_id: &str,
) -> Result<ProjectAudioReviewDecision, String> {
    verify_project_audio_approval(result, project_id, composition_id)?;
    let decision = ProjectAudioReviewDecision {
        format: REVIEW_FORMAT.to_owned(),
        schema_version: 1,
        project_id: project_id.to_owned(),
        request_id: result.request_id.clone(),
        audio_sha256: result.audio.sha256.clone(),
        composition_id: composition_id.to_owned(),
        decision: "inserted".to_owned(),
        decided_at: format!(
            "{:020}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| format!("Horloge système indisponible : {error}"))?
                .as_nanos()
        ),
    };
    write_review_decision(&result.receipt_path, &decision)?;
    Ok(decision)
}

fn collect_receipts(
    directory: &Path,
    depth: usize,
    output: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > 6 {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(directory).map_err(|error| {
        format!("Impossible de vérifier le dossier de résultats audio : {error}")
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(
            "Un dossier de résultats audio est un lien ou n’est pas un dossier régulier."
                .to_owned(),
        );
    }
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() {
            return Err(
                "Un lien symbolique a été trouvé dans les résultats audio du projet.".to_owned(),
            );
        }
        if file_type.is_dir() {
            collect_receipts(&entry.path(), depth + 1, output)?;
        } else if file_type.is_file() && entry.file_name() == "studio-result.json" {
            output.push(entry.path());
            if output.len() > MAX_RESULT_FILES {
                return Err(format!(
                    "Le projet contient plus de {MAX_RESULT_FILES} reçus audio; l’actualisation est arrêtée."
                ));
            }
        }
    }
    Ok(())
}

fn load_one_result(
    receipt_path: &Path,
    project_folder: &Path,
    expected_project_id: &str,
    expected_folder_id: &str,
) -> Result<ProjectAudioResult, String> {
    ensure_path_inside(receipt_path, project_folder)?;
    let receipt_bytes = read_bounded_regular_file(receipt_path, MAX_RECEIPT_BYTES)?;
    let mut result: ProjectAudioResult = serde_json::from_slice(&receipt_bytes)
        .map_err(|error| format!("Le reçu {} est invalide : {error}", receipt_path.display()))?;
    if result.format != RESULT_FORMAT
        || result.schema_version != 1
        || result.status != "pending"
        || result.purpose != "narration"
        || result.project_id != expected_project_id
        || result.request_id.trim().is_empty()
        || result.title.trim().is_empty()
        || result.engine != "edge-tts"
        || result.turn_count == 0
        || result.voices.len() != 2
        || result.text_sha256 != result.text_audit.text_hash
        || !valid_sha256(&result.source_script_sha256)
        || !valid_sha256(&result.text_sha256)
        || !valid_sha256(&result.audio.sha256)
        || result.audio.mime_type != "audio/mpeg"
        || result.audio.byte_count == 0
        || !result.audio.duration_seconds.is_finite()
        || result.audio.duration_seconds <= 0.0
        || result.spoken_text.trim().is_empty()
    {
        return Err(format!(
            "Le reçu {} ne respecte pas le contrat audio Studio v1.",
            receipt_path.display()
        ));
    }
    let actual_text_sha256 = format!("{:x}", sha2::Sha256::digest(result.spoken_text.as_bytes()));
    if actual_text_sha256 != result.text_sha256 {
        return Err(
            "Le texte associé au rendu a changé ou ne correspond pas à son empreinte.".to_owned(),
        );
    }

    let source_path = safe_project_file(project_folder, &result.source_script_path)?;
    let source_sha256 = crate::editing_studio::hash_file(&source_path)?;
    if !source_sha256.eq_ignore_ascii_case(&result.source_script_sha256) {
        return Err("Le script source du rendu a changé depuis la génération.".to_owned());
    }
    let audio_path = match result.audio.storage.as_deref() {
        None => safe_project_file(project_folder, &result.audio.path)?,
        Some("media-hub") => {
            let media_paths =
                crate::project_media_paths::ProjectMediaPaths::for_project_id(expected_project_id)?;
            if media_paths.folder_id != expected_folder_id {
                return Err(
                    "Le reçu audio et le hub média ne pointent pas vers le même dossier canonique."
                        .to_owned(),
                );
            }
            media_paths.resolve_existing_file(
                crate::project_media_paths::ProjectMediaCategory::GeneratedVoice,
                &result.audio.path,
            )?
        }
        Some(storage) => {
            return Err(format!(
                "Mode de stockage audio inconnu dans le reçu : {storage}"
            ));
        }
    };
    let audio_meta = fs::metadata(&audio_path)
        .map_err(|error| format!("Fichier audio absent ou illisible : {error}"))?;
    if !audio_meta.is_file() || audio_meta.len() != result.audio.byte_count {
        return Err("La taille du MP3 ne correspond plus au reçu Studio.".to_owned());
    }
    let audio_sha256 = crate::editing_studio::hash_file(&audio_path)?;
    if !audio_sha256.eq_ignore_ascii_case(&result.audio.sha256) {
        return Err("L’empreinte du MP3 ne correspond plus au reçu Studio.".to_owned());
    }
    let report_path = safe_project_file(project_folder, &result.report_path)?;
    let _ = read_bounded_regular_file(&report_path, MAX_REPORT_BYTES)?;
    let turns_path = safe_project_file(project_folder, &result.turn_subtitles_path)?;
    let _ = read_bounded_regular_file(&turns_path, 8 * 1024 * 1024)?;
    if let Some(path) = result.word_subtitles_path.as_deref() {
        let word_path = safe_project_file(project_folder, path)?;
        let _ = read_bounded_regular_file(&word_path, 16 * 1024 * 1024)?;
    }
    result.receipt_path = receipt_path.to_path_buf();
    result.audio_absolute_path = audio_path;
    Ok(result)
}

fn apply_latest_review(result: &mut ProjectAudioResult) -> Result<(), String> {
    let decisions = read_review_decisions(
        &result.receipt_path,
        &result.project_id,
        &result.request_id,
        &result.audio.sha256,
    )?;
    if let Some(latest) = decisions
        .iter()
        .max_by(|left, right| left.decided_at.cmp(&right.decided_at))
    {
        result.review_status = Some(latest.decision.clone());
        result.review_composition_id = Some(latest.composition_id.clone());
    }
    Ok(())
}

fn read_review_decisions(
    receipt_path: &Path,
    project_id: &str,
    request_id: &str,
    audio_sha256: &str,
) -> Result<Vec<ProjectAudioReviewDecision>, String> {
    let Some(directory) = receipt_path.parent() else {
        return Err("Le reçu audio ne possède pas de dossier parent.".to_owned());
    };
    let mut decisions = Vec::new();
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("studio-review-") || !name.ends_with(".json") {
            continue;
        }
        if decisions.len() >= MAX_REVIEW_FILES {
            return Err(
                "Le nombre de décisions de revue dépasse la limite du reçu audio.".to_owned(),
            );
        }
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(
                "Un reçu de revue audio est un lien ou n’est pas un fichier régulier.".to_owned(),
            );
        }
        let bytes = read_bounded_regular_file(&entry.path(), 32 * 1024)?;
        let decision: ProjectAudioReviewDecision = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Décision de revue audio invalide : {error}"))?;
        if decision.format != REVIEW_FORMAT
            || decision.schema_version != 1
            || decision.project_id != project_id
            || decision.request_id != request_id
            || !decision.audio_sha256.eq_ignore_ascii_case(audio_sha256)
            || decision.composition_id.trim().is_empty()
            || !matches!(
                decision.decision.as_str(),
                "approved" | "rejected" | "inserted"
            )
        {
            return Err("Une décision de revue audio ne correspond pas à son rendu.".to_owned());
        }
        decisions.push(decision);
    }
    Ok(decisions)
}

fn write_review_decision(
    receipt_path: &Path,
    decision: &ProjectAudioReviewDecision,
) -> Result<(), String> {
    let parent = receipt_path
        .parent()
        .ok_or_else(|| "Le reçu audio ne possède pas de dossier parent.".to_owned())?;
    let metadata = fs::symlink_metadata(parent).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Le dossier du rendu audio n’est pas un dossier local régulier.".to_owned());
    }
    let nonce = uuid::Uuid::new_v4();
    let pending = parent.join(format!("studio-review-{nonce}.pending"));
    let target = parent.join(format!("studio-review-{nonce}.json"));
    let bytes = serde_json::to_vec_pretty(decision).map_err(|error| error.to_string())?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .map_err(|error| format!("Impossible de créer la décision audio temporaire : {error}"))?;
    let write_result = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        let _ = fs::remove_file(&pending);
        return Err(format!(
            "Impossible d’enregistrer la décision audio : {error}"
        ));
    }
    if let Err(error) = fs::rename(&pending, &target) {
        let _ = fs::remove_file(&pending);
        return Err(format!("Impossible de publier la décision audio : {error}"));
    }
    Ok(())
}

fn safe_project_file(project_folder: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative.trim().is_empty()
        || relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(
            "Le reçu audio contient un chemin non relatif au dossier du projet.".to_owned(),
        );
    }
    let mut current = project_folder.to_path_buf();
    for component in relative_path.components() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            format!(
                "Fichier du reçu absent ou illisible ({}): {error}",
                current.display()
            )
        })?;
        if metadata.file_type().is_symlink() {
            return Err("Un lien symbolique est interdit dans le chemin du reçu audio.".to_owned());
        }
    }
    let metadata = fs::metadata(&current).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("Un chemin du reçu audio ne désigne pas un fichier régulier.".to_owned());
    }
    ensure_path_inside(&current, project_folder)?;
    Ok(current)
}

fn canonical_regular_directory(path: &Path, expected_parent: &Path) -> Result<PathBuf, String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Le dossier du projet n’est pas un dossier local régulier.".to_owned());
    }
    let canonical = path.canonicalize().map_err(|error| error.to_string())?;
    if !canonical.starts_with(expected_parent) {
        return Err("Le dossier du projet sort du registre canonique.".to_owned());
    }
    Ok(canonical)
}

fn ensure_path_inside(path: &Path, project_folder: &Path) -> Result<(), String> {
    let canonical_project = project_folder
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let canonical_path = path.canonicalize().map_err(|error| error.to_string())?;
    if !canonical_path.starts_with(&canonical_project) {
        return Err(
            "Le reçu audio référence un fichier hors du dossier canonique du projet.".to_owned(),
        );
    }
    Ok(())
}

fn read_bounded_regular_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de vérifier {} : {error}", path.display()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > max_bytes {
        return Err(format!(
            "{} n’est pas un fichier régulier de taille autorisée.",
            path.display()
        ));
    }
    fs::read(path).map_err(|error| format!("Impossible de lire {} : {error}", path.display()))
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::ProjectAudioFile;

    #[test]
    fn audio_receipt_storage_is_optional_for_legacy_receipts() {
        let legacy: ProjectAudioFile = serde_json::from_value(serde_json::json!({
            "path": "narration.mp3",
            "mimeType": "audio/mpeg",
            "byteCount": 12,
            "durationSeconds": 1.25,
            "sha256": "a".repeat(64)
        }))
        .unwrap();
        assert_eq!(legacy.storage, None);
        assert_eq!(legacy.path, "narration.mp3");

        let hub: ProjectAudioFile = serde_json::from_value(serde_json::json!({
            "storage": "media-hub",
            "path": "narration.mp3",
            "mimeType": "audio/mpeg",
            "byteCount": 12,
            "durationSeconds": 1.25,
            "sha256": "a".repeat(64)
        }))
        .unwrap();
        assert_eq!(hub.storage.as_deref(), Some("media-hub"));
    }
}
