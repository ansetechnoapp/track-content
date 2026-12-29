//! Bounded media ingestion and project receipts; never stores browser credentials.
use crate::storage::{ArtifactRecord, Database, OperationRecord};
use crate::project_media_paths::{ProjectMediaCategory, ProjectMediaPaths};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const MAX_FILE_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_BATCH_BYTES: u64 = 2 * MAX_FILE_BYTES;
const TOOL_ID: &str = "sites-browser";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct ImportFailure {
    pub selection_index: usize,
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct FileVerification {
    pub path: String,
    pub bytes: Option<u64>,
    pub expected_sha256: String,
    pub actual_sha256: Option<String>,
    pub project_reference_matches: bool,
    pub present: bool,
    pub size_matches: bool,
    pub hash_matches: bool,
    pub preview_supported: Option<bool>,
    pub dimensions: Option<(u32, u32)>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct ImportedMedia {
    pub artifact: ArtifactRecord,
    pub verification: FileVerification,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct ImportReport {
    pub operation_id: String,
    pub project_id: String,
    pub project_title: String,
    pub requested_count: usize,
    pub saved_count: usize,
    pub deduplicated_count: usize,
    pub failed_count: usize,
    pub verified: bool,
    pub directory: String,
    pub artifacts: Vec<ImportedMedia>,
    pub failures: Vec<ImportFailure>,
    pub cleanup_warnings: Vec<String>,
    pub completed_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct Project {
    pub project_id: String,
    pub title: String,
    pub revision: Option<i64>,
    pub draft_id: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct ProjectTarget {
    pub project_id: String,
    pub title: String,
    pub import_block_reason: Option<String>,
}

pub(super) struct ProjectContext {
    pub target: ProjectTarget,
    pub import_project: Option<Project>,
}

pub(super) fn project_context(project_id: &str) -> Result<ProjectContext, String> {
    let database = Database::open()?;
    let identity = database
        .list_project_registry(false)?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            "L’identité du projet actif est absente du registre Desktop synchronisé.".to_owned()
        })?;

    // Browser media belong to the canonical identity, independently of business
    // imports, revisions, existing media and optional CapCut links.
    Ok(ProjectContext {
        target: ProjectTarget {
            project_id: identity.project_id.clone(),
            title: identity.title.clone(),
            import_block_reason: None,
        },
        import_project: Some(Project {
            project_id: identity.project_id,
            title: identity.title,
            revision: None,
            draft_id: identity.draft_id,
        }),
    })
}

pub(super) fn clean_url(input: &str) -> String {
    let Ok(mut url) = url::Url::parse(input) else {
        return String::new();
    };
    url.set_query(None);
    url.set_fragment(None);
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.to_string()
}

pub(super) fn declared_body_length(resource: &serde_json::Value) -> Option<u64> {
    let headers = resource.get("headers")?.as_object()?;
    let header = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    };
    let content_encoding = header("content-encoding")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("identity"));
    if content_encoding.is_some() {
        return None;
    }
    header("content-length").and_then(|value| {
        value
            .as_u64()
            .or_else(|| value.as_str()?.trim().parse::<u64>().ok())
    })
}

fn now_ms() -> i64 {
    super::super::now_ms()
}

fn media_format(header: &[u8]) -> Option<(&'static str, &'static str, &'static str)> {
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image", "image/png", "png"))
    } else if header.starts_with(b"\xff\xd8\xff") {
        Some(("image", "image/jpeg", "jpg"))
    } else if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        Some(("image", "image/gif", "gif"))
    } else if header.starts_with(b"BM") {
        Some(("image", "image/bmp", "bmp"))
    } else if header.len() >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        Some(("image", "image/webp", "webp"))
    } else if header.len() >= 12 && &header[4..8] == b"ftyp" {
        if &header[8..12] == b"avif" || &header[8..12] == b"avis" {
            Some(("image", "image/avif", "avif"))
        } else {
            Some(("video", "video/mp4", "mp4"))
        }
    } else if header.starts_with(b"\x1a\x45\xdf\xa3") {
        Some(("video", "video/webm", "webm"))
    } else if header.len() >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WAVE" {
        Some(("audio", "audio/wav", "wav"))
    } else if header.starts_with(b"ID3")
        || (header.len() >= 2 && header[0] == 255 && header[1] & 0xe0 == 0xe0)
    {
        Some(("audio", "audio/mpeg", "mp3"))
    } else if header.starts_with(b"OggS") {
        Some(("audio", "audio/ogg", "ogg"))
    } else {
        None
    }
}

fn available_bytes(path: &Path) -> Result<u64, String> {
    use std::os::windows::ffi::OsStrExt;
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            path: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available = 0;
    // SAFETY: The terminated path and writable output remain valid for this call.
    if unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(format!(
            "Espace disque du projet indisponible : {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(available)
}

fn persist_image_in_hub(
    source: &Path,
    destination_directory: &Path,
    staging_directory: &Path,
    hash: &str,
    extension: &str,
    expected_bytes: u64,
) -> Result<PathBuf, String> {
    let destination = destination_directory.join(format!("{hash}.{extension}"));
    if destination.exists() {
        if !file_matches_hash(&destination, hash, expected_bytes)? {
            return Err("Une image existe dans le hub sous cette empreinte, mais son contenu diffère.".to_owned());
        }
        return Ok(destination);
    }

    let staging = staging_directory.join(format!(
        "{hash}-{}.part",
        uuid::Uuid::new_v4().simple()
    ));
    let copy_result = (|| -> Result<(), String> {
        let mut input = File::open(source)
            .map_err(|error| format!("Image temporaire illisible avant son import au hub : {error}"))?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)
            .map_err(|error| format!("Staging de l’image dans le hub impossible : {error}"))?;
        std::io::copy(&mut input, &mut output)
            .map_err(|error| format!("Copie de l’image vers le hub interrompue : {error}"))?;
        output
            .sync_all()
            .map_err(|error| format!("Synchronisation de l’image dans le hub impossible : {error}"))?;
        drop(output);
        if !file_matches_hash(&staging, hash, expected_bytes)? {
            return Err("La copie de l’image dans le hub ne correspond pas à son empreinte.".to_owned());
        }
        Ok(())
    })();
    if let Err(error) = copy_result {
        let _ = fs::remove_file(&staging);
        return Err(error);
    }

    if let Err(error) = fs::rename(&staging, &destination) {
        let matching_existing = destination.exists()
            && file_matches_hash(&destination, hash, expected_bytes).unwrap_or(false);
        if matching_existing {
            fs::remove_file(&staging)
                .map_err(|cleanup| format!("Image existante vérifiée, mais staging impossible à nettoyer : {cleanup}"))?;
            return Ok(destination);
        }
        let _ = fs::remove_file(&staging);
        return Err(format!("Finalisation de l’image dans le hub impossible : {error}"));
    }
    Ok(destination)
}

fn file_matches_hash(path: &Path, expected_hash: &str, expected_bytes: u64) -> Result<bool, String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("La référence d’image du hub n’est pas un fichier régulier.".to_owned());
    }
    if metadata.len() != expected_bytes {
        return Ok(false);
    }
    let actual_hash = crate::editing_studio::hash_file(path)?;
    Ok(actual_hash.eq_ignore_ascii_case(expected_hash))
}

pub(super) struct Batch {
    project: Project,
    directory: PathBuf,
    hub_images_directory: PathBuf,
    hub_staging_directory: PathBuf,
    hub_videos_directory: PathBuf,
    hub_videos_staging_directory: PathBuf,
    operation_id: String,
    page: String,
    quality: &'static str,
    started_at: i64,
    bytes: u64,
    requested_count: usize,
    deduplicated_count: usize,
    retrying: bool,
    artifacts: Vec<ArtifactRecord>,
    failures: Vec<ImportFailure>,
    cleanup_warnings: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    operation: OperationRecord,
    artifacts: Vec<ArtifactRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expected_revision: Option<i64>,
    #[serde(default)]
    transferred_bytes: u64,
    #[serde(default)]
    report: Option<ImportReport>,
}

impl Batch {
    pub fn new(project: Project, page: &str, quality: &'static str) -> Result<Self, String> {
        Self::with_id(
            project,
            page,
            quality,
            format!("browser-{}", uuid::Uuid::new_v4().simple()),
        )
    }

    pub fn new_download(project: Project, page: &str, guid: &str) -> Result<Self, String> {
        let guid =
            uuid::Uuid::parse_str(guid).map_err(|_| "Identifiant de téléchargement invalide.")?;
        Self::with_id(
            project,
            page,
            "site_download",
            format!("browser-download-{guid}"),
        )
    }

    fn with_id(
        project: Project,
        page: &str,
        quality: &'static str,
        operation_id: String,
    ) -> Result<Self, String> {
        let hash = format!("{:x}", Sha256::digest(project.project_id.as_bytes()));
        let directory = crate::desktop_data::root()?
            .join("artifacts/sites")
            .join(hash)
            .join(&operation_id);
        fs::create_dir_all(&directory)
            .map_err(|error| format!("Stockage des médias indisponible : {error}"))?;
        let media_paths = ProjectMediaPaths::for_project_id(&project.project_id)?;
        media_paths.ensure_standard_tree()?;
        let hub_images_directory =
            media_paths.ensure_category_directory(ProjectMediaCategory::FlowImages)?;
        let hub_staging_directory =
            media_paths.ensure_staging_directory(ProjectMediaCategory::FlowImages, &operation_id)?;
        let hub_videos_directory =
            media_paths.ensure_category_directory(ProjectMediaCategory::GeneratedVideo)?;
        let hub_videos_staging_directory = media_paths
            .ensure_staging_directory(ProjectMediaCategory::GeneratedVideo, &operation_id)?;
        Ok(Self {
            project,
            directory,
            hub_images_directory,
            hub_staging_directory,
            hub_videos_directory,
            hub_videos_staging_directory,
            operation_id,
            page: clean_url(page),
            quality,
            started_at: now_ms(),
            bytes: 0,
            requested_count: usize::from(quality == "site_download"),
            deduplicated_count: 0,
            retrying: false,
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
        })
    }

    pub fn set_requested_count(&mut self, count: usize) {
        self.requested_count = count;
    }

    pub fn operation_id(&self) -> &str {
        &self.operation_id
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn reverify(
        project: Project,
        page: &str,
        operation_id: &str,
    ) -> Result<ImportReport, String> {
        let batch = Self::with_id(project, page, "displayed_source", operation_id.to_owned())?;
        batch.resume_receipt()
    }

    pub fn retry(
        project: Project,
        page: &str,
        quality: &'static str,
        operation_id: &str,
        retry_indexes: &[usize],
    ) -> Result<Self, String> {
        let mut batch = Self::with_id(project, page, quality, operation_id.to_owned())?;
        let receipt_path = batch.directory.join("import-receipt.json");
        let file = File::open(&receipt_path).map_err(|error| {
            format!(
                "Le reçu de l’opération {} est indisponible : {error}",
                operation_id
            )
        })?;
        let receipt: Receipt = serde_json::from_reader(file.take(4 * 1024 * 1024))
            .map_err(|_| "Le reçu de reprise est illisible; les fichiers conservés.".to_owned())?;
        if receipt.operation.operation_id != operation_id
            || receipt.operation.project_id != batch.project.project_id
            || receipt.operation.tool_id != TOOL_ID
        {
            return Err("Le projet ou sa révision diffère du reçu; reprise refusée.".to_owned());
        }
        let previous = receipt.report.unwrap_or(ImportReport {
            operation_id: receipt.operation.operation_id.clone(),
            project_id: receipt.operation.project_id.clone(),
            project_title: batch.project.title.clone(),
            requested_count: receipt.artifacts.len(),
            saved_count: receipt.artifacts.len(),
            deduplicated_count: 0,
            failed_count: 0,
            verified: false,
            directory: batch.directory.to_string_lossy().into_owned(),
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
            completed_at_ms: now_ms(),
        });
        if retry_indexes.iter().any(|index| {
            !previous
                .failures
                .iter()
                .any(|failure| failure.selection_index == *index)
        }) {
            return Err(
                "La reprise doit viser uniquement les médias en échec de cette opération."
                    .to_owned(),
            );
        }
        let (stored_artifact_bytes, largest_artifact_bytes) = Self::receipt_artifact_byte_totals(
            &receipt.artifacts,
            &batch.directory,
            &batch.hub_images_directory,
            &batch.hub_videos_directory,
            &batch.project.project_id,
        )?;
        if previous.deduplicated_count > 0
            && (receipt.artifacts.is_empty() || largest_artifact_bytes == 0)
        {
            return Err(
                "Le reçu de reprise ne permet pas de vérifier les médias dédupliqués.".to_owned(),
            );
        }
        let transferred_bytes = if receipt.transferred_bytes > 0 {
            receipt.transferred_bytes
        } else {
            let legacy_duplicate_bytes = u64::try_from(previous.deduplicated_count)
                .ok()
                .and_then(|count| count.checked_mul(largest_artifact_bytes))
                .ok_or("Le total d’octets du reçu de reprise est illisible.")?;
            stored_artifact_bytes
                .checked_add(legacy_duplicate_bytes)
                .ok_or("Le total d’octets du reçu de reprise est illisible.")?
        };
        if transferred_bytes < stored_artifact_bytes
            || transferred_bytes > MAX_BATCH_BYTES
            || (transferred_bytes > 0 && receipt.artifacts.is_empty())
        {
            return Err(
                "Le total d’octets du lot dépasse sa limite ou diffère de ses fichiers; reprise refusée."
                    .to_owned(),
            );
        }
        batch.started_at = receipt
            .operation
            .started_at_ms
            .unwrap_or(receipt.operation.created_at_ms);
        batch.retrying = true;
        batch.requested_count = previous.requested_count;
        batch.deduplicated_count = previous.deduplicated_count;
        batch.bytes = transferred_bytes;
        batch.artifacts = receipt.artifacts;
        batch.cleanup_warnings = previous.cleanup_warnings.clone();
        batch.failures = previous
            .failures
            .into_iter()
            .filter(|failure| !retry_indexes.contains(&failure.selection_index))
            .collect();
        Ok(batch)
    }

    fn receipt_artifact_byte_totals(
        artifacts: &[ArtifactRecord],
        directory: &Path,
        hub_directory: &Path,
        hub_videos_directory: &Path,
        project_id: &str,
    ) -> Result<(u64, u64), String> {
        let canonical_directory = directory
            .canonicalize()
            .map_err(|error| format!("Dossier du reçu de reprise illisible : {error}"))?;
        let canonical_hub_directory = hub_directory
            .canonicalize()
            .map_err(|error| format!("Dossier du hub média illisible : {error}"))?;
        let canonical_hub_videos_directory = hub_videos_directory
            .canonicalize()
            .map_err(|error| format!("Dossier vidéo du hub média illisible : {error}"))?;
        let mut total = 0_u64;
        let mut largest = 0_u64;
        for artifact in artifacts {
            if artifact.project_id != project_id || artifact.tool_id != TOOL_ID {
                return Err("Le reçu de reprise contient un média d’un autre projet.".to_owned());
            }
            let path = Path::new(&artifact.storage_ref);
            let metadata = fs::symlink_metadata(path)
                .map_err(|error| format!("Fichier conservé du reçu illisible : {error}"))?;
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err("Le reçu de reprise ne référence pas un fichier ordinaire.".to_owned());
            }
            let canonical_path = path
                .canonicalize()
                .map_err(|error| format!("Fichier conservé du reçu illisible : {error}"))?;
            let in_operation = canonical_path.parent() == Some(canonical_directory.as_path());
            let in_image_hub = canonical_path.parent() == Some(canonical_hub_directory.as_path())
                && artifact.kind == "image";
            let in_video_hub =
                canonical_path.parent() == Some(canonical_hub_videos_directory.as_path())
                    && artifact.kind == "video";
            if !in_operation && !in_image_hub && !in_video_hub {
                return Err("Le reçu de reprise référence un fichier hors de son lot.".to_owned());
            }
            let bytes = metadata.len();
            if bytes > MAX_FILE_BYTES
                || artifact
                    .metadata
                    .get("bytes")
                    .and_then(serde_json::Value::as_u64)
                    .is_some_and(|expected| expected != bytes)
            {
                return Err(
                    "La taille d’un fichier conservé diffère du reçu de reprise.".to_owned(),
                );
            }
            total = total
                .checked_add(bytes)
                .filter(|total| *total <= MAX_BATCH_BYTES)
                .ok_or("Les fichiers conservés dépassent la limite totale du lot.")?;
            largest = largest.max(bytes);
        }
        Ok((total, largest))
    }

    pub fn has_receipt(&self) -> bool {
        self.directory.join("import-receipt.json").is_file()
    }

    pub fn note_failure(&mut self, index: usize, name: &str, reason: &str) {
        self.failures.push(ImportFailure {
            selection_index: index,
            name: name.to_owned(),
            reason: reason.to_owned(),
        });
    }

    pub fn note_cleanup_warning(&mut self, warning: impl Into<String>) {
        self.cleanup_warnings.push(warning.into());
    }

    pub fn finish_page_stream_stage(
        &mut self,
        staged: Result<Option<ArtifactRecord>, String>,
        close_result: Result<(), String>,
    ) -> Result<(), String> {
        const NOT_MEDIA: &str = "La source temporaire ne contient pas un fichier média reconnu.";

        match (staged, close_result) {
            (Ok(Some(_)), Ok(())) => Ok(()),
            (Ok(Some(_)), Err(error)) => {
                self.note_cleanup_warning(format!(
                    "Le média a été importé, mais la fermeture du flux média temporaire a échoué : {error}"
                ));
                Ok(())
            }
            (Ok(None), Ok(())) => Err(NOT_MEDIA.to_owned()),
            (Ok(None), Err(error)) => {
                self.note_cleanup_warning(format!(
                    "Fermeture du flux média temporaire impossible après rejet de la source : {error}"
                ));
                Err(NOT_MEDIA.to_owned())
            }
            (Err(primary), Ok(())) => Err(primary),
            (Err(primary), Err(close)) => {
                self.note_cleanup_warning(format!(
                    "Fermeture du flux média temporaire impossible après l’échec du staging : {close}"
                ));
                Err(primary)
            }
        }
    }

    pub fn stage<R: Read>(
        &mut self,
        reader: R,
        name: &str,
        stop: &AtomicBool,
    ) -> Result<Option<ArtifactRecord>, String> {
        self.stage_with_expected_bytes(reader, name, stop, None)
    }

    pub fn stage_with_expected_bytes<R: Read>(
        &mut self,
        reader: R,
        name: &str,
        stop: &AtomicBool,
        expected_bytes: Option<u64>,
    ) -> Result<Option<ArtifactRecord>, String> {
        if self.artifacts.len() >= 100 {
            return Err("Un import est limité à 100 médias.".to_owned());
        }
        let temporary = self
            .directory
            .join(format!("{}.part", uuid::Uuid::new_v4().simple()));
        let result = self.stage_inner(reader, name, stop, expected_bytes, &temporary);
        if temporary.exists() {
            fs::remove_file(&temporary).map_err(|error| {
                format!("Nettoyage du fichier partiel échoué : {error}; import : {result:?}")
            })?;
        }
        let artifact = result?;
        if let Some(artifact) = &artifact {
            if !self
                .artifacts
                .iter()
                .any(|existing| existing.sha256 == artifact.sha256)
            {
                self.artifacts.push(artifact.clone());
            } else {
                self.deduplicated_count += 1;
            }
        }
        Ok(artifact)
    }

    fn stage_inner<R: Read>(
        &mut self,
        mut reader: R,
        name: &str,
        stop: &AtomicBool,
        expected_bytes: Option<u64>,
        temporary: &Path,
    ) -> Result<Option<ArtifactRecord>, String> {
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temporary)
            .map_err(|error| format!("Écriture du média impossible : {error}"))?;
        let mut digest = Sha256::new();
        let mut header = Vec::new();
        let mut length = 0_u64;
        let mut buffer = vec![0_u8; 256 * 1024];
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err("Import interrompu; médias complets conservés.".to_owned());
            }
            let count = reader
                .read(&mut buffer)
                .map_err(|error| format!("Lecture du média interrompue : {error}"))?;
            if count == 0 {
                break;
            }
            length += count as u64;
            if length > MAX_FILE_BYTES || self.bytes + length > MAX_BATCH_BYTES {
                return Err("Import limité à 1 Gio par fichier et 2 Gio par lot.".to_owned());
            }
            if length % (8 * 1024 * 1024) < count as u64 {
                let required = count as u64 + 256 * 1024 * 1024;
                if available_bytes(&self.directory)? < required
                    || available_bytes(&self.hub_images_directory)? < required
                    || available_bytes(&self.hub_videos_directory)? < required
                {
                    return Err("Espace disque insuffisant pour poursuivre l’import dans le dossier temporaire ou le hub média.".to_owned());
                }
            }
            if header.len() < 64 {
                header.extend_from_slice(&buffer[..count.min(64 - header.len())]);
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| format!("Écriture du média échouée : {error}"))?;
            digest.update(&buffer[..count]);
        }
        if expected_bytes.is_some_and(|expected| expected != length) {
            return Err(format!(
                "Téléchargement incomplet : {length} octets reçus, alors que le serveur en a déclaré {}.",
                expected_bytes.unwrap_or_default()
            ));
        }
        let Some((kind, mime, extension)) = media_format(&header) else {
            return Ok(None);
        };
        let hash = format!("{:x}", digest.finalize());
        output
            .sync_all()
            .map_err(|error| format!("Enregistrement du média échoué : {error}"))?;
        drop(output);
        let final_path = if kind == "image" {
            persist_image_in_hub(
                temporary,
                &self.hub_images_directory,
                &self.hub_staging_directory,
                &hash,
                extension,
                length,
            )?
        } else if kind == "video" {
            persist_image_in_hub(
                temporary,
                &self.hub_videos_directory,
                &self.hub_videos_staging_directory,
                &hash,
                extension,
                length,
            )?
        } else {
            let path = self.directory.join(format!("{hash}.{extension}"));
            if path.exists() {
                fs::remove_file(temporary).map_err(|error| error.to_string())?;
            } else {
                fs::rename(temporary, &path)
                    .map_err(|error| format!("Finalisation du média échouée : {error}"))?;
            }
            path
        };
        self.bytes += length;
        let name: String = name.chars().filter(|c| !c.is_control()).take(160).collect();
        let name = if name.trim().is_empty() {
            format!("Média Web.{extension}")
        } else {
            name
        };
        let mut metadata = json!({"source_page": self.page,"quality":self.quality,"bytes":length,
            "import_method":"native_browser","project_revision":self.project.revision,
            "storage": if kind == "image" || kind == "video" { "media-hub" } else { "desktop-artifact" }});
        if let Some(prov_summary) = super::provider_provenance::seal_browser_import_provenance(
            &self.project.project_id,
            &self.page,
            &final_path.to_string_lossy(),
            kind,
            &hash,
            None,
        ) && let Some(obj) = metadata.as_object_mut()
        {
            obj.insert("provenance".to_owned(), prov_summary);
        }
        Ok(Some(ArtifactRecord {
            artifact_id: format!("{}-{}", self.operation_id, &hash[..24]),
            project_id: self.project.project_id.clone(),
            tool_id: TOOL_ID.to_owned(),
            kind: kind.to_owned(),
            name,
            mime_type: mime.to_owned(),
            storage_ref: final_path.to_string_lossy().into_owned(),
            sha256: hash,
            prompt: None,
            metadata,
            created_at_ms: now_ms(),
            updated_at_ms: now_ms(),
        }))
    }

    pub fn import_download(
        &mut self,
        path: &Path,
        name: &str,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
        if !metadata.is_file()
            || metadata.file_type().is_symlink()
            || metadata.len() > MAX_FILE_BYTES
        {
            return Err(
                "Le téléchargement doit être un fichier ordinaire de 1 Gio maximum.".to_owned(),
            );
        }
        let mut file = File::open(path).map_err(|error| error.to_string())?;
        let mut magic = [0_u8; 4];
        let count = file.read(&mut magic).map_err(|error| error.to_string())?;
        drop(file);
        if count == 4 && magic == *b"PK\x03\x04" {
            let file = File::open(path).map_err(|error| error.to_string())?;
            let mut archive =
                zip::ZipArchive::new(file).map_err(|_| "Archive ZIP du site illisible.")?;
            if archive.len() > 1000 {
                return Err("Archive limitée à 1 000 entrées et 100 médias.".to_owned());
            }
            for index in 0..archive.len() {
                if stop.load(Ordering::Relaxed) {
                    return Err("Import de l’archive interrompu.".to_owned());
                }
                let mut entry = archive
                    .by_index(index)
                    .map_err(|_| "Entrée ZIP illisible.")?;
                if entry.is_dir() {
                    continue;
                }
                // Never use archive paths as output paths, nor extract links/executables.
                let enclosed = entry
                    .enclosed_name()
                    .ok_or("Chemin dangereux dans l’archive.")?;
                let name = enclosed
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("Média Web")
                    .to_owned();
                if entry
                    .unix_mode()
                    .is_some_and(|mode| mode & 0o170000 == 0o120000)
                {
                    return Err("Lien symbolique refusé dans l’archive.".to_owned());
                }
                if entry.size() > MAX_FILE_BYTES {
                    return Err("Une entrée ZIP dépasse 1 Gio.".to_owned());
                }
                self.stage(&mut entry, &name, stop)?;
            }
        } else {
            let file = File::open(path).map_err(|error| error.to_string())?;
            self.stage(file, name, stop)?
                .ok_or("Le site a téléchargé un format qui n’est pas un média pris en charge.")?;
        }
        Ok(())
    }

    pub fn commit(self) -> Result<ImportReport, String> {
        if self.has_receipt() && !self.retrying {
            return self.resume_receipt();
        }
        let completed = now_ms();
        let mut operation = OperationRecord {
            operation_id: self.operation_id.clone(),
            project_id: self.project.project_id.clone(),
            draft_id: self.project.draft_id.clone(),
            tool_id: TOOL_ID.to_owned(),
            status: "verifying".to_owned(),
            settings: json!({"quality":self.quality,"revision":self.project.revision}),
            inputs: json!({"source_page":self.page,"requested_count":self.requested_count}),
            outputs: json!({"artifacts":self.artifacts.iter().map(|item| &item.artifact_id).collect::<Vec<_>>(),
                "failures":self.failures}),
            error: None,
            created_at_ms: self.started_at,
            started_at_ms: Some(self.started_at),
            completed_at_ms: Some(completed),
            duration_ms: Some(completed - self.started_at),
        };
        let mut report = ImportReport {
            operation_id: self.operation_id.clone(),
            project_id: self.project.project_id.clone(),
            project_title: self.project.title.clone(),
            requested_count: self.requested_count,
            saved_count: self.artifacts.len(),
            deduplicated_count: self.deduplicated_count,
            failed_count: self.failures.len(),
            verified: false,
            directory: self.directory.to_string_lossy().into_owned(),
            artifacts: Vec::new(),
            failures: self.failures.clone(),
            cleanup_warnings: self.cleanup_warnings.clone(),
            completed_at_ms: completed,
        };
        let receipt_path = self.directory.join("import-receipt.json");
        write_receipt(
            &receipt_path,
            &operation,
            &self.artifacts,
            self.project.revision,
            self.bytes,
            &report,
        )
        .map_err(|error| {
            format!(
                "Reçu d’import impossible : {error}. Fichiers conservés dans {}.",
                self.directory.display()
            )
        })?;

        // First commit the receipt and exact project references atomically. A
        // separate Database::open below proves the result from a fresh reader.
        let persist = Database::open()?.save_browser_media_import(&operation, &self.artifacts);
        if let Err(error) = persist {
            let failed_at = now_ms();
            operation.status = "failed".to_owned();
            operation.error = Some(error.clone());
            operation.completed_at_ms = Some(failed_at);
            operation.duration_ms = Some(failed_at.saturating_sub(self.started_at));
            report.failed_count = report.failed_count.saturating_add(1);
            report.failures.push(ImportFailure {
                selection_index: 0,
                name: "Rattachement au projet".to_owned(),
                reason: error.clone(),
            });
            report.completed_at_ms = failed_at;
            operation.outputs = serde_json::to_value(&report).map_err(|serialize_error| {
                format!("{error}; reçu d’échec illisible : {serialize_error}")
            })?;
            write_receipt(
                &receipt_path,
                &operation,
                &self.artifacts,
                self.project.revision,
                self.bytes,
                &report,
            )
            .map_err(|receipt_error| {
                format!(
                    "{error} Le reçu d’échec n’a pas pu être actualisé : {receipt_error}. Fichiers conservés dans {}.",
                    self.directory.display()
                )
            })?;
            return Err(format!(
                "{error} Le rattachement au projet n’est pas confirmé; fichiers et reçu d’échec conservés dans {}.",
                self.directory.display()
            ));
        }

        let fresh = Database::open()?;
        let database_artifacts = fresh.list_artifacts(&self.project.project_id)?;
        let database_operations = fresh.list_operations(&self.project.project_id)?;
        let attached_operation = database_operations
            .iter()
            .find(|candidate| candidate.operation_id == self.operation_id);
        let canonical_directory = self
            .directory
            .canonicalize()
            .map_err(|error| format!("Relecture du dossier d’import impossible : {error}"))?;
        let canonical_hub_directory = self
            .hub_images_directory
            .canonicalize()
            .map_err(|error| format!("Relecture du dossier hub média impossible : {error}"))?;
        let canonical_hub_videos_directory = self
            .hub_videos_directory
            .canonicalize()
            .map_err(|error| format!("Relecture du dossier vidéo hub média impossible : {error}"))?;
        for artifact in &self.artifacts {
            let database_reference_matches = database_artifacts.iter().any(|saved| {
                saved.artifact_id == artifact.artifact_id
                    && saved.project_id == self.project.project_id
                    && saved.tool_id == artifact.tool_id
                    && saved.sha256 == artifact.sha256
                    && saved.storage_ref == artifact.storage_ref
            }) && attached_operation
                .is_some_and(|saved| operation_contains_artifact(saved, &artifact.artifact_id));
            let verification = verify_artifact(
                artifact,
                &canonical_directory,
                &canonical_hub_directory,
                &canonical_hub_videos_directory,
                database_reference_matches,
            );
            if !is_verified(&verification) {
                report.failed_count += 1;
                report.failures.push(ImportFailure {
                    selection_index: 0,
                    name: artifact.name.clone(),
                    reason: verification.error.clone().unwrap_or_else(|| {
                        "La relecture du fichier, de son empreinte ou de son rattachement a échoué.".to_owned()
                    }),
                });
            }
            report.artifacts.push(ImportedMedia {
                artifact: artifact.clone(),
                verification,
            });
        }
        report.verified = !report.artifacts.is_empty()
            && report
                .artifacts
                .iter()
                .all(|item| is_verified(&item.verification));
        let verified_count = report
            .artifacts
            .iter()
            .filter(|item| is_verified(&item.verification))
            .count();
        operation.status = if report.verified && report.failed_count == 0 {
            "completed"
        } else if verified_count > 0 {
            "partial"
        } else {
            "failed"
        }
        .to_owned();
        operation.error = if report.failed_count > 0 {
            Some(format!(
                "{} média(s) demandent une reprise ou une vérification.",
                report.failed_count
            ))
        } else {
            None
        };
        operation.outputs = serde_json::to_value(&report)
            .map_err(|error| format!("Rapport d’import illisible : {error}"))?;
        let mut finalizer = Database::open()?;
        finalizer.save_browser_media_import(&operation, &[]).map_err(|error| {
            format!(
                "Les fichiers ont été rattachés, mais le résultat final n’a pas pu être inscrit : {error}. Dossier : {}.",
                self.directory.display()
            )
        })?;
        if let Err(error) = write_receipt(
            &receipt_path,
            &operation,
            &self.artifacts,
            self.project.revision,
            self.bytes,
            &report,
        ) {
            let warning = format!("La mise à jour finale du reçu a échoué : {error}");
            report.cleanup_warnings.push(warning);
            operation.outputs = serde_json::to_value(&report)
                .map_err(|error| format!("Rapport d’import illisible : {error}"))?;
            finalizer.save_browser_media_import(&operation, &[]).map_err(|save_error| {
                format!("{}; le rapport SQLite n’a pas pu conserver cet avertissement : {save_error}", report.cleanup_warnings[0])
            })?;
        }

        // Confirm the terminal operation/report on another fresh connection.
        let confirmed = Database::open()?;
        let confirmed_operations = confirmed.list_operations(&self.project.project_id)?;
        let saved_report = confirmed_operations
            .iter()
            .find(|saved| saved.operation_id == self.operation_id)
            .ok_or("L’opération n’apparaît pas dans la relecture finale SQLite.")?;
        if saved_report.outputs["operation_id"].as_str() != Some(&self.operation_id) {
            return Err(
                "Le rapport final relu dans SQLite ne correspond pas à cette opération.".to_owned(),
            );
        }
        Ok(report)
    }

    fn resume_receipt(self) -> Result<ImportReport, String> {
        let file = File::open(self.directory.join("import-receipt.json"))
            .map_err(|error| error.to_string())?;
        let receipt: Receipt = serde_json::from_reader(file.take(4 * 1024 * 1024))
            .map_err(|_| "Reçu d’import conservé mais illisible.")?;
        if receipt.operation.operation_id != self.operation_id
            || receipt.operation.project_id != self.project.project_id
            || receipt.operation.tool_id != TOOL_ID
            || receipt.artifacts.len() > 100
        {
            return Err(
                "Le reçu d’import ne correspond pas au téléchargement; fichiers conservés."
                    .to_owned(),
            );
        }
        let directory = self
            .directory
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let hub_directory = self
            .hub_images_directory
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let hub_videos_directory = self
            .hub_videos_directory
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let mut report = receipt.report.unwrap_or(ImportReport {
            operation_id: receipt.operation.operation_id.clone(),
            project_id: receipt.operation.project_id.clone(),
            project_title: self.project.title.clone(),
            requested_count: receipt.artifacts.len(),
            saved_count: receipt.artifacts.len(),
            deduplicated_count: 0,
            failed_count: 0,
            verified: false,
            directory: self.directory.to_string_lossy().into_owned(),
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
            completed_at_ms: now_ms(),
        });
        if report.operation_id != self.operation_id || report.project_id != self.project.project_id
        {
            return Err(
                "Le rapport conservé appartient à une autre opération ou un autre projet."
                    .to_owned(),
            );
        }
        report
            .failures
            .retain(|failure| failure.selection_index > 0);
        let mut database = Database::open()?;
        let has_operation = database
            .list_operations(&self.project.project_id)?
            .iter()
            .any(|operation| operation.operation_id == self.operation_id);
        if !has_operation && !receipt.artifacts.is_empty() {
            // A previous database failure leaves a durable receipt. Validate
            // every file before attaching it, then verify the fresh references
            // in this same recovery attempt.
            for artifact in &receipt.artifacts {
                if artifact.project_id != self.project.project_id
                    || artifact.tool_id != TOOL_ID
                    || !artifact
                        .artifact_id
                        .starts_with(&format!("{}-", self.operation_id))
                    || !is_verified(&verify_artifact(artifact, &directory, &hub_directory, &hub_videos_directory, true))
                {
                    return Err("Le reçu ne contient pas des médias valides de ce projet; fichiers conservés.".to_owned());
                }
            }
            let mut attachment = receipt.operation.clone();
            attachment.status = "verifying".to_owned();
            attachment.error = None;
            attachment.outputs["artifacts"] = json!(
                receipt
                    .artifacts
                    .iter()
                    .map(|artifact| &artifact.artifact_id)
                    .collect::<Vec<_>>()
            );
            database.save_browser_media_import(&attachment, &receipt.artifacts)?;
        }
        let database = Database::open()?;
        let stored_artifacts = database.list_artifacts(&self.project.project_id)?;
        let stored_operation = database
            .list_operations(&self.project.project_id)?
            .into_iter()
            .find(|operation| operation.operation_id == self.operation_id);
        if stored_operation.is_none()
            && receipt.artifacts.is_empty()
            && receipt.operation.status == "failed"
        {
            return Err(receipt.operation.error.unwrap_or_else(|| {
                "L’opération a échoué avant son enregistrement; aucun média n’a été rattaché."
                    .to_owned()
            }));
        }
        report.artifacts.clear();
        report.failed_count = report.failures.len();
        for artifact in &receipt.artifacts {
            if artifact.project_id != self.project.project_id
                || artifact.tool_id != TOOL_ID
                || !artifact
                    .artifact_id
                    .starts_with(&format!("{}-", self.operation_id))
            {
                return Err(
                    "Un média du reçu appartient à un autre projet ou outil; fichiers conservés."
                        .to_owned(),
                );
            }
            let database_reference_matches = stored_artifacts.iter().any(|saved| {
                saved.artifact_id == artifact.artifact_id
                    && saved.project_id == self.project.project_id
                    && saved.sha256 == artifact.sha256
                    && saved.storage_ref == artifact.storage_ref
            }) && stored_operation.as_ref().is_some_and(
                |operation| operation_contains_artifact(operation, &artifact.artifact_id),
            );
            let verification = verify_artifact(
                artifact,
                &directory,
                &hub_directory,
                &hub_videos_directory,
                database_reference_matches,
            );
            if !is_verified(&verification) {
                report.failed_count += 1;
                report.failures.push(ImportFailure {
                    selection_index: 0,
                    name: artifact.name.clone(),
                    reason: verification
                        .error
                        .clone()
                        .unwrap_or_else(|| "Vérification du reçu échouée.".to_owned()),
                });
            }
            report.artifacts.push(ImportedMedia {
                artifact: artifact.clone(),
                verification,
            });
        }
        report.verified = !report.artifacts.is_empty()
            && report
                .artifacts
                .iter()
                .all(|item| is_verified(&item.verification));
        let mut operation = stored_operation.unwrap_or_else(|| receipt.operation.clone());
        operation.status = if report.verified && report.failed_count == 0 {
            "completed"
        } else if report
            .artifacts
            .iter()
            .any(|item| is_verified(&item.verification))
        {
            "partial"
        } else {
            "failed"
        }
        .to_owned();
        operation.error = (report.failed_count > 0).then(|| {
            format!(
                "{} média(s) demandent une reprise ou une vérification.",
                report.failed_count
            )
        });
        operation.outputs = serde_json::to_value(&report)
            .map_err(|error| format!("Rapport de reprise illisible : {error}"))?;
        Database::open()?.save_browser_media_import(&operation, &receipt.artifacts)?;
        write_receipt(
            &self.directory.join("import-receipt.json"),
            &operation,
            &receipt.artifacts,
            receipt.expected_revision,
            receipt.transferred_bytes,
            &report,
        )?;
        Ok(report)
    }
}

pub fn persist_report(report: &ImportReport) -> Result<(), String> {
    let mut database = Database::open()?;
    let mut operation = database
        .list_operations(&report.project_id)?
        .into_iter()
        .find(|operation| {
            operation.operation_id == report.operation_id
                && operation.project_id == report.project_id
                && operation.tool_id == TOOL_ID
        })
        .ok_or("L’opération d’import n’est plus présente dans ce projet.")?;
    operation.outputs = serde_json::to_value(report)
        .map_err(|error| format!("Rapport d’import illisible : {error}"))?;
    database.save_browser_media_import(&operation, &[])?;

    let receipt_path = Path::new(&report.directory).join("import-receipt.json");
    if receipt_path.is_file() {
        let file = File::open(&receipt_path).map_err(|error| error.to_string())?;
        let receipt: Receipt = serde_json::from_reader(file.take(4 * 1024 * 1024))
            .map_err(|_| "Reçu d’import conservé mais illisible.")?;
        if receipt.operation.operation_id != report.operation_id
            || receipt.operation.project_id != report.project_id
        {
            return Err(
                "Le reçu n’appartient pas à cette opération; avertissement non archivé.".to_owned(),
            );
        }
        write_receipt(
            &receipt_path,
            &operation,
            &receipt.artifacts,
            receipt.expected_revision,
            receipt.transferred_bytes,
            report,
        )?;
    }

    let confirmed = Database::open()?
        .list_operations(&report.project_id)?
        .into_iter()
        .find(|saved| saved.operation_id == report.operation_id)
        .ok_or("Rapport mis à jour mais absent de la relecture SQLite.")?;
    if confirmed.outputs != serde_json::to_value(report).map_err(|error| error.to_string())? {
        return Err("Le rapport mis à jour diffère de sa relecture SQLite.".to_owned());
    }
    Ok(())
}

fn write_receipt(
    path: &Path,
    operation: &OperationRecord,
    artifacts: &[ArtifactRecord],
    expected_revision: Option<i64>,
    transferred_bytes: u64,
    report: &ImportReport,
) -> Result<(), String> {
    let parent = path.parent().ok_or("Dossier du reçu manquant.")?;
    let temporary = parent.join(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)
        .map_err(|error| error.to_string())?;
    serde_json::to_writer_pretty(
        &mut file,
        &Receipt {
            operation: operation.clone(),
            artifacts: artifacts.to_vec(),
            expected_revision,
            transferred_bytes,
            report: Some(report.clone()),
        },
    )
    .map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    drop(file);
    replace_file(&temporary, path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        error.to_string()
    })
}

#[cfg(windows)]
pub(super) fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }
    fn extended_path(path: &Path) -> std::io::Result<Vec<u16>> {
        let parent = path.parent().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Dossier parent du reçu absent : {}", path.display()),
            )
        })?;
        let filename = path.file_name().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Nom de fichier du reçu absent : {}", path.display()),
            )
        })?;
        // Windows canonicalize supplies the extended path prefix. Resolve only
        // the existing directory: the destination file may not exist, and a
        // destination link must be replaced rather than followed.
        let parent = parent.canonicalize().map_err(|error| {
            std::io::Error::new(
                error.kind(),
                format!(
                    "Dossier parent du reçu inaccessible {} : {error}",
                    parent.display()
                ),
            )
        })?;
        let resolved = parent.join(filename);
        let mut encoded: Vec<u16> = resolved.as_os_str().encode_wide().collect();
        if encoded.contains(&0) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Chemin du reçu contenant un NUL : {}", path.display()),
            ));
        }
        encoded.push(0);
        Ok(encoded)
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    let existing = extended_path(source)?;
    let replacement = extended_path(destination)?;
    // SAFETY: Both extended Win32 paths contain exactly one terminal NUL and
    // remain alive for this synchronous call. Only the final directory entries
    // are replaced, retaining atomic replacement and write-through behavior.
    if unsafe {
        MoveFileExW(
            existing.as_ptr(),
            replacement.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        let error = std::io::Error::last_os_error();
        Err(std::io::Error::new(
            error.kind(),
            format!(
                "Remplacement du reçu {} par {} impossible : {error}",
                destination.display(),
                source.display()
            ),
        ))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(super) fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::rename(source, destination)
}

fn verify_artifact(
    artifact: &ArtifactRecord,
    directory: &Path,
    hub_directory: &Path,
    hub_videos_directory: &Path,
    project_reference_matches: bool,
) -> FileVerification {
    let path = Path::new(&artifact.storage_ref);
    let mut verification = FileVerification {
        path: artifact.storage_ref.clone(),
        bytes: None,
        expected_sha256: artifact.sha256.clone(),
        actual_sha256: None,
        project_reference_matches,
        present: false,
        size_matches: false,
        hash_matches: false,
        preview_supported: None,
        dimensions: None,
        error: None,
    };
    let result = (|| -> Result<(), String> {
        let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err("La référence ne désigne pas un fichier ordinaire.".to_owned());
        }
        let canonical = path.canonicalize().map_err(|error| error.to_string())?;
        let in_operation = canonical.parent() == Some(directory);
        let in_image_hub = canonical.parent() == Some(hub_directory) && artifact.kind == "image";
        let in_video_hub =
            canonical.parent() == Some(hub_videos_directory) && artifact.kind == "video";
        if !in_operation && !in_image_hub && !in_video_hub {
            return Err("Le fichier n’est ni dans le dossier de cette opération ni dans son dossier hub autorisé.".to_owned());
        }
        if metadata.len() > MAX_FILE_BYTES {
            return Err("Le fichier dépasse la limite de vérification de 1 Gio.".to_owned());
        }
        verification.present = true;
        verification.bytes = Some(metadata.len());
        let expected_bytes = artifact.metadata["bytes"].as_u64();
        verification.size_matches =
            expected_bytes.is_none_or(|expected| expected == metadata.len());
        let mut file = File::open(&canonical).map_err(|error| error.to_string())?;
        let mut digest = Sha256::new();
        let mut buffer = vec![0; 256 * 1024];
        loop {
            let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            digest.update(&buffer[..count]);
        }
        let actual = format!("{:x}", digest.finalize());
        verification.hash_matches = actual.eq_ignore_ascii_case(&artifact.sha256);
        verification.actual_sha256 = Some(actual);
        if artifact.kind == "image" {
            match path.extension().and_then(|value| value.to_str()) {
                Some("png" | "jpg" | "jpeg" | "bmp" | "webp") => {
                    let mut reader = image::ImageReader::open(&canonical)
                        .map_err(|error| error.to_string())?
                        .with_guessed_format()
                        .map_err(|error| error.to_string())?;
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(10_000);
                    limits.max_image_height = Some(10_000);
                    limits.max_alloc = Some(512 * 1024 * 1024);
                    reader.limits(limits);
                    let decoded = reader.decode().map_err(|error| {
                        format!("Décodage complet de l’image impossible : {error}")
                    })?;
                    verification.dimensions = Some(image::GenericImageView::dimensions(&decoded));
                    verification.preview_supported = Some(true);
                }
                _ => {
                    // GIF and AVIF are recognized as image files, but their
                    // decoders are not bundled. Keep them accessible while
                    // reporting that native preview is unavailable.
                    verification.preview_supported = Some(false);
                }
            }
        }
        if !verification.project_reference_matches {
            return Err(
                "Le fichier n’est pas rattaché au bon projet dans une nouvelle lecture SQLite."
                    .to_owned(),
            );
        }
        if !verification.size_matches {
            return Err(
                "La taille du fichier ne correspond pas aux métadonnées enregistrées.".to_owned(),
            );
        }
        if !verification.hash_matches {
            return Err("L’empreinte SHA-256 du fichier ne correspond pas au reçu.".to_owned());
        }
        Ok(())
    })();
    if let Err(error) = result {
        verification.error = Some(error);
    }
    verification
}

fn is_verified(verification: &FileVerification) -> bool {
    verification.present
        && verification.size_matches
        && verification.hash_matches
        && verification.project_reference_matches
        && verification.error.is_none()
}

fn operation_contains_artifact(operation: &OperationRecord, artifact_id: &str) -> bool {
    operation.outputs["artifacts"]
        .as_array()
        .is_some_and(|artifacts| {
            artifacts.iter().any(|entry| {
                entry.as_str() == Some(artifact_id)
                    || entry["artifact"]["artifact_id"].as_str() == Some(artifact_id)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_artifact(path: &Path, bytes: &[u8]) -> ArtifactRecord {
        ArtifactRecord {
            artifact_id: "browser-test-image".to_owned(),
            project_id: "project-test".to_owned(),
            tool_id: TOOL_ID.to_owned(),
            kind: "image".to_owned(),
            name: "fixture.png".to_owned(),
            mime_type: "image/png".to_owned(),
            storage_ref: path.to_string_lossy().into_owned(),
            sha256: format!("{:x}", Sha256::digest(bytes)),
            prompt: None,
            metadata: json!({"bytes": bytes.len()}),
            created_at_ms: 1,
            updated_at_ms: 1,
        }
    }

    fn operation() -> OperationRecord {
        OperationRecord {
            operation_id: "browser-test-operation".to_owned(),
            project_id: "project-test".to_owned(),
            draft_id: None,
            tool_id: TOOL_ID.to_owned(),
            status: "verifying".to_owned(),
            settings: json!({}),
            inputs: json!({}),
            outputs: json!({"artifacts": []}),
            error: None,
            created_at_ms: 1,
            started_at_ms: Some(1),
            completed_at_ms: None,
            duration_ms: None,
        }
    }

    fn report(project_title: &str) -> ImportReport {
        ImportReport {
            operation_id: "browser-test-operation".to_owned(),
            project_id: "project-test".to_owned(),
            project_title: project_title.to_owned(),
            requested_count: 1,
            saved_count: 0,
            deduplicated_count: 0,
            failed_count: 1,
            verified: false,
            directory: String::new(),
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
            completed_at_ms: 1,
        }
    }

    fn page_stream_finalization_batch(directory: PathBuf) -> Batch {
        fs::create_dir_all(&directory).unwrap();
        let hub_images_directory = directory.join("hub-images");
        let hub_staging_directory = hub_images_directory.join(".staging");
        let hub_videos_directory = directory.join("hub-videos");
        let hub_videos_staging_directory = hub_videos_directory.join(".staging");
        fs::create_dir_all(&hub_staging_directory).unwrap();
        fs::create_dir_all(&hub_videos_staging_directory).unwrap();
        Batch {
            project: Project {
                project_id: "project-test".to_owned(),
                title: "Projet test".to_owned(),
                revision: Some(1),
                draft_id: None,
            },
            directory,
            hub_images_directory,
            hub_staging_directory,
            hub_videos_directory,
            hub_videos_staging_directory,
            operation_id: "browser-test-page-stream-finalization".to_owned(),
            page: "https://example.test/".to_owned(),
            quality: "displayed_source",
            started_at: 1,
            bytes: 0,
            requested_count: 1,
            deduplicated_count: 0,
            retrying: false,
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
        }
    }

    #[test]
    fn durable_receipt_is_atomically_replaced_when_an_operation_is_reverified() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-receipt-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("import-receipt.json");
        let operation = operation();
        let artifacts = Vec::new();

        write_receipt(
            &path,
            &operation,
            &artifacts,
            Some(4),
            0,
            &report("Projet avant"),
        )
        .unwrap();
        write_receipt(
            &path,
            &operation,
            &artifacts,
            Some(4),
            0,
            &report("Projet revérifié"),
        )
        .unwrap();

        let saved: Receipt = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.report.unwrap().project_title, "Projet revérifié");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn verification_checks_presence_size_hash_and_project_reference() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-file-verification-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("fixture.bin");
        let contents = b"durable media fixture";
        fs::write(&path, contents).unwrap();
        let canonical_directory = directory.canonicalize().unwrap();
        let artifact = ArtifactRecord {
            artifact_id: "browser-test-operation-1".to_owned(),
            project_id: "project-test".to_owned(),
            tool_id: TOOL_ID.to_owned(),
            kind: "file".to_owned(),
            name: "fixture.bin".to_owned(),
            mime_type: "application/octet-stream".to_owned(),
            storage_ref: path.to_string_lossy().into_owned(),
            sha256: format!("{:x}", Sha256::digest(contents)),
            prompt: None,
            metadata: json!({"bytes": contents.len()}),
            created_at_ms: 1,
            updated_at_ms: 1,
        };

        let verified = verify_artifact(&artifact, &canonical_directory, &canonical_directory, &canonical_directory, true);
        assert!(is_verified(&verified));
        assert_eq!(verified.bytes, Some(contents.len() as u64));
        assert!(verified.hash_matches);
        assert!(verified.project_reference_matches);
        assert!(!is_verified(&verify_artifact(
            &artifact,
            &canonical_directory,
            &canonical_directory,
            &canonical_directory,
            false
        )));

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn flow_image_staging_publishes_hash_named_asset_in_hub() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-flow-hub-image-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&directory).unwrap();
        let mut png = Vec::new();
        image::DynamicImage::new_rgba8(2, 2)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let expected_hash = format!("{:x}", Sha256::digest(&png));
        let mut batch = page_stream_finalization_batch(directory.join("operation"));
        let artifact = batch
            .stage(
                std::io::Cursor::new(&png),
                "Flow generated image.png",
                &AtomicBool::new(false),
            )
            .unwrap()
            .unwrap();
        let stored_path = PathBuf::from(&artifact.storage_ref);
        assert_eq!(stored_path.parent(), Some(batch.hub_images_directory.as_path()));
        assert_eq!(
            stored_path.file_name().unwrap().to_string_lossy(),
            format!("{expected_hash}.png")
        );
        assert_eq!(artifact.metadata["storage"], "media-hub");
        let verified = verify_artifact(
            &artifact,
            &batch.directory.canonicalize().unwrap(),
            &batch.hub_images_directory.canonicalize().unwrap(),
            &batch.hub_videos_directory.canonicalize().unwrap(),
            true,
        );
        assert!(is_verified(&verified));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn supported_images_must_decode_completely_before_they_are_verified() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-image-verification-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("fixture.png");
        let mut valid_png = Vec::new();
        image::DynamicImage::new_rgba8(2, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut valid_png),
                image::ImageFormat::Png,
            )
            .unwrap();
        fs::write(&path, &valid_png).unwrap();
        let canonical_directory = directory.canonicalize().unwrap();
        let valid_artifact = image_artifact(&path, &valid_png);
        let valid = verify_artifact(&valid_artifact, &canonical_directory, &canonical_directory, &canonical_directory, true);
        assert!(is_verified(&valid));
        assert_eq!(valid.dimensions, Some((2, 2)));
        assert_eq!(valid.preview_supported, Some(true));

        // A PNG through the complete IHDR chunk passes a dimensions-only
        // check, even though its image payload and IEND are missing.
        let truncated_png = &valid_png[..33];
        fs::write(&path, truncated_png).unwrap();
        let truncated_artifact = image_artifact(&path, truncated_png);
        let truncated = verify_artifact(&truncated_artifact, &canonical_directory, &canonical_directory, &canonical_directory, true);
        assert!(!is_verified(&truncated));
        assert!(truncated.hash_matches);
        assert!(truncated.error.is_some());

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn declared_content_length_is_case_insensitive_and_ignored_for_encoded_bodies() {
        assert_eq!(
            declared_body_length(&json!({"headers": {"Content-Length": "42"}})),
            Some(42)
        );
        assert_eq!(
            declared_body_length(&json!({"headers": {"content-length": 42}})),
            Some(42)
        );
        assert_eq!(
            declared_body_length(&json!({
                "headers": {"content-length": "42", "Content-Encoding": "gzip"}
            })),
            None
        );
    }

    #[test]
    fn staging_rejects_a_body_shorter_than_its_reliable_http_length() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-short-body-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir(&directory).unwrap();
        let hub_images_directory = directory.join("hub-images");
        let hub_staging_directory = hub_images_directory.join(".staging");
        let hub_videos_directory = directory.join("hub-videos");
        let hub_videos_staging_directory = hub_videos_directory.join(".staging");
        fs::create_dir_all(&hub_staging_directory).unwrap();
        fs::create_dir_all(&hub_videos_staging_directory).unwrap();
        let mut png = Vec::new();
        image::DynamicImage::new_rgba8(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut batch = Batch {
            project: Project {
                project_id: "project-test".to_owned(),
                title: "Projet test".to_owned(),
                revision: Some(1),
                draft_id: None,
            },
            directory: directory.clone(),
            hub_images_directory,
            hub_staging_directory,
            hub_videos_directory,
            hub_videos_staging_directory,
            operation_id: "browser-test-short-body".to_owned(),
            page: "https://example.test/".to_owned(),
            quality: "displayed_source",
            started_at: 1,
            bytes: 0,
            requested_count: 1,
            deduplicated_count: 0,
            retrying: false,
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
        };
        let error = batch
            .stage_with_expected_bytes(
                std::io::Cursor::new(&png),
                "fixture.png",
                &AtomicBool::new(false),
                Some(png.len() as u64 + 10),
            )
            .unwrap_err();
        assert!(error.contains("Téléchargement incomplet"));
        assert_eq!(batch.bytes, 0);
        assert!(!fs::read_dir(&directory)
            .unwrap()
            .any(|entry| entry.unwrap().path().is_file()));

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn page_stream_close_failure_after_staging_keeps_the_imported_artifact_successful() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-page-stream-close-warning-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir(&directory).unwrap();
        let mut png = Vec::new();
        image::DynamicImage::new_rgba8(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut batch = page_stream_finalization_batch(directory.clone());
        let staged = batch.stage(
            std::io::Cursor::new(&png),
            "fixture.png",
            &AtomicBool::new(false),
        );
        let artifact_id = staged
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .artifact_id
            .clone();

        assert_eq!(batch.bytes, png.len() as u64);
        assert_eq!(batch.artifacts.len(), 1);
        assert_eq!(
            batch.finish_page_stream_stage(staged, Err("close failed".to_owned())),
            Ok(())
        );

        assert_eq!(batch.bytes, png.len() as u64);
        assert_eq!(batch.artifacts.len(), 1);
        assert_eq!(batch.artifacts[0].artifact_id, artifact_id);
        assert_eq!(batch.deduplicated_count, 0);
        assert!(batch.failures.is_empty());
        assert_eq!(
            batch.cleanup_warnings,
            vec![
                "Le média a été importé, mais la fermeture du flux média temporaire a échoué : close failed"
            ]
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn page_stream_close_failures_keep_stage_errors_and_record_cleanup_warnings() {
        let mut failed_stage = page_stream_finalization_batch(PathBuf::new());
        let primary = "staging failed first".to_owned();
        let error = failed_stage
            .finish_page_stream_stage(Err(primary.clone()), Err("close failed".to_owned()))
            .unwrap_err();
        assert_eq!(error, primary);
        failed_stage.note_failure(1, "fixture.png", &error);
        assert_eq!(failed_stage.bytes, 0);
        assert!(failed_stage.artifacts.is_empty());
        assert_eq!(failed_stage.failures.len(), 1);
        assert_eq!(failed_stage.failures[0].reason, "staging failed first");
        assert_eq!(
            failed_stage.cleanup_warnings,
            vec![
                "Fermeture du flux média temporaire impossible après l’échec du staging : close failed"
            ]
        );

        let mut unsupported = page_stream_finalization_batch(PathBuf::new());
        let error = unsupported
            .finish_page_stream_stage(Ok(None), Err("close failed".to_owned()))
            .unwrap_err();
        assert_eq!(
            error,
            "La source temporaire ne contient pas un fichier média reconnu."
        );
        unsupported.note_failure(2, "fixture.bin", &error);
        assert_eq!(unsupported.bytes, 0);
        assert!(unsupported.artifacts.is_empty());
        assert_eq!(unsupported.failures.len(), 1);
        assert_eq!(
            unsupported.failures[0].reason,
            "La source temporaire ne contient pas un fichier média reconnu."
        );
        assert_eq!(
            unsupported.cleanup_warnings,
            vec![
                "Fermeture du flux média temporaire impossible après rejet de la source : close failed"
            ]
        );
    }

    #[test]
    fn rejected_non_media_does_not_consume_batch_bytes_before_the_next_valid_media() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-invalid-media-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir(&directory).unwrap();
        let hub_images_directory = directory.join("hub-images");
        let hub_staging_directory = hub_images_directory.join(".staging");
        let hub_videos_directory = directory.join("hub-videos");
        let hub_videos_staging_directory = hub_videos_directory.join(".staging");
        fs::create_dir_all(&hub_staging_directory).unwrap();
        fs::create_dir_all(&hub_videos_staging_directory).unwrap();
        let mut batch = Batch {
            project: Project {
                project_id: "project-test".to_owned(),
                title: "Projet test".to_owned(),
                revision: Some(1),
                draft_id: None,
            },
            directory: directory.clone(),
            hub_images_directory,
            hub_staging_directory,
            hub_videos_directory,
            hub_videos_staging_directory,
            operation_id: "browser-test-invalid-media".to_owned(),
            page: "https://example.test/".to_owned(),
            quality: "displayed_source",
            started_at: 1,
            bytes: 0,
            requested_count: 2,
            deduplicated_count: 0,
            retrying: false,
            artifacts: Vec::new(),
            failures: Vec::new(),
            cleanup_warnings: Vec::new(),
        };
        let stop = AtomicBool::new(false);
        assert!(
            batch
                .stage(
                    std::io::Cursor::new(b"<html>not an image</html>"),
                    "bad",
                    &stop
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(batch.bytes, 0);

        let png_signature = b"\x89PNG\r\n\x1a\n";
        assert!(
            batch
                .stage(std::io::Cursor::new(png_signature), "good.png", &stop)
                .unwrap()
                .is_some()
        );
        assert_eq!(batch.bytes, png_signature.len() as u64);
        assert_eq!(batch.artifacts.len(), 1);
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    #[ignore = "fixture locale isolée : fournir TRACK_CONTENT_DESKTOP_DATA_DIR et LOCALAPPDATA sous work/"]
    fn isolated_synthetic_import_is_project_scoped_durable_and_idempotent() {
        use std::io::Cursor;

        let data_root = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
            .map(PathBuf::from)
            .expect("la fixture doit définir TRACK_CONTENT_DESKTOP_DATA_DIR");
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .expect("la fixture doit définir LOCALAPPDATA");
        let work = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work");
        let canonical_work = work.canonicalize().unwrap();
        let canonical_data = data_root.canonicalize().unwrap();
        let canonical_local = local_app_data.canonicalize().unwrap();
        assert!(canonical_data.starts_with(&canonical_work));
        assert!(canonical_local.starts_with(&canonical_work));
        assert_eq!(canonical_data, canonical_local.join("TrackContent/Desktop"));
        assert!(!canonical_data.join("track-content.db").exists());

        let project_id = "fixture-sites-media-2026-10-15";
        let project_title = "Fixture locale — import média";
        let database = Database::open().unwrap();
        // Synthetic identity only: no production registry, business project,
        // CapCut session or media is created by this isolated test.
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms) VALUES('00000999',?1,?2,NULL,0,'missing',?3,1)",
            rusqlite::params![project_id, project_title, "a".repeat(64)],
        ).unwrap();
        assert!(database.list_projects().unwrap().is_empty());
        drop(database);
        let context = project_context(project_id).unwrap();
        assert!(context.target.import_block_reason.is_none());
        let project = context.import_project.unwrap();
        let page = "http://127.0.0.1:43123/fixture";
        let mut png = Vec::new();
        image::DynamicImage::new_rgba8(2, 2)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let expected_hash = format!("{:x}", Sha256::digest(&png));
        let mut batch = Batch::new(project.clone(), page, "displayed_source").unwrap();
        batch.set_requested_count(1);
        batch
            .stage(
                Cursor::new(&png),
                "flow-fixture-image.png",
                &AtomicBool::new(false),
            )
            .unwrap()
            .expect("le PNG synthétique doit être accepté");
        let operation_id = batch.operation_id().to_owned();
        let receipt_path = batch.directory().join("import-receipt.json");

        let imported = batch.commit().unwrap();
        assert_eq!(imported.project_id, project_id);
        assert!(imported.verified);
        assert_eq!(imported.saved_count, 1);
        assert_eq!(imported.artifacts[0].artifact.sha256, expected_hash);
        assert!(imported.artifacts[0].verification.hash_matches);
        assert!(imported.artifacts[0].verification.project_reference_matches);
        assert!(receipt_path.is_file(), "le reçu doit être durable");

        let durable: Receipt = serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
        assert_eq!(durable.operation.project_id, project_id);
        assert_eq!(durable.artifacts.len(), 1);
        assert_eq!(durable.artifacts[0].sha256, expected_hash);

        let recovered = Batch::reverify(project.clone(), page, &operation_id).unwrap();
        assert!(
            recovered.verified,
            "la reprise doit relire et revérifier le reçu"
        );
        assert_eq!(recovered.project_id, project_id);
        assert_eq!(recovered.artifacts.len(), 1);
        let fresh = Database::open().unwrap();
        let artifacts = fresh.list_artifacts(project_id).unwrap();
        let operations = fresh.list_operations(project_id).unwrap();
        assert_eq!(artifacts.len(), 1, "la reprise ne duplique pas le média");
        assert_eq!(artifacts[0].project_id, project_id);
        assert_eq!(artifacts[0].sha256, expected_hash);
        assert_eq!(
            operations
                .iter()
                .filter(|operation| operation.tool_id == TOOL_ID)
                .count(),
            1,
            "la reprise ne duplique pas l’opération Sites"
        );

        let zip_path = data_root.join("download-fixture.zip");
        let mut zip_writer = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip_writer.start_file("images/first.png", options).unwrap();
        zip_writer.write_all(&png).unwrap();
        zip_writer
            .start_file("images/duplicate.png", options)
            .unwrap();
        zip_writer.write_all(&png).unwrap();
        zip_writer.finish().unwrap();
        let mut interrupted =
            Batch::new_download(project.clone(), page, &uuid::Uuid::new_v4().to_string()).unwrap();
        interrupted
            .import_download(&zip_path, "download-fixture.zip", &AtomicBool::new(false))
            .unwrap();
        let interrupted_id = interrupted.operation_id().to_owned();
        Database::open()
            .unwrap()
            .connection
            .execute(
                "UPDATE project_registry SET archived=1 WHERE project_id=?1",
                [project_id],
            )
            .unwrap();
        assert!(interrupted.commit().is_err());
        Database::open()
            .unwrap()
            .connection
            .execute(
                "UPDATE project_registry SET archived=0 WHERE project_id=?1",
                [project_id],
            )
            .unwrap();
        let recovered_after_database_failure =
            Batch::reverify(project.clone(), page, &interrupted_id).unwrap();
        assert!(recovered_after_database_failure.verified);
        assert_eq!(recovered_after_database_failure.artifacts.len(), 1);
        assert_eq!(recovered_after_database_failure.deduplicated_count, 1);
        assert!(
            zip_path.is_file(),
            "la source doit rester disponible pour la reprise"
        );

        let stale_project = Project {
            revision: Some(99),
            ..project.clone()
        };
        let stale_batch = Batch::new(stale_project.clone(), page, "displayed_source").unwrap();
        let stale_operation_id = stale_batch.operation_id().to_owned();
        let stale_receipt_path = stale_batch.directory().join("import-receipt.json");
        let revision_independent = stale_batch.commit().unwrap();
        assert_eq!(revision_independent.project_id, project_id);
        assert!(stale_receipt_path.is_file());
        Batch::reverify(stale_project, page, &stale_operation_id).unwrap();

        let invalid_project = Project {
            project_id: "fixture-sites-media-invalid-target".to_owned(),
            title: "Cible absente".to_owned(),
            revision: Some(1),
            draft_id: None,
        };
        let invalid_batch = Batch::new(invalid_project.clone(), page, "displayed_source").unwrap();
        let invalid_operation_id = invalid_batch.operation_id().to_owned();
        let invalid_receipt_path = invalid_batch.directory().join("import-receipt.json");
        let invalid_error = invalid_batch.commit().unwrap_err();
        assert!(
            invalid_error.contains("projet") || invalid_error.contains("project"),
            "le refus de cible doit être explicite : {invalid_error}"
        );
        let invalid_receipt: Receipt =
            serde_json::from_slice(&fs::read(&invalid_receipt_path).unwrap()).unwrap();
        assert_eq!(invalid_receipt.operation.status, "failed");
        assert!(invalid_receipt.operation.error.is_some());
        assert!(
            Batch::reverify(invalid_project, page, &invalid_operation_id)
                .unwrap_err()
                .contains("projet")
        );

        let final_database = Database::open().unwrap();
        assert_eq!(final_database.list_artifacts(project_id).unwrap().len(), 2);
        assert!(
            final_database
                .list_artifacts("fixture-sites-media-invalid-target")
                .unwrap()
                .is_empty()
        );
        assert!(
            final_database
                .list_operations("fixture-sites-media-invalid-target")
                .unwrap()
                .is_empty()
        );
    }
}
