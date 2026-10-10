//! Bounded media ingestion and project receipts; never stores browser credentials.
use crate::storage::{ArtifactRecord, Database, OperationRecord};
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
pub(super) struct Project {
    pub project_id: String,
    pub title: String,
    pub revision: i64,
    pub draft_id: Option<String>,
}

pub(super) fn project(project_id: &str) -> Result<Project, String> {
    Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .map(|project| Project {
            project_id: project.project_id,
            title: project.title,
            revision: project.current_revision,
            draft_id: project.draft_id,
        })
        .ok_or_else(|| "Sélectionne un projet actif avant l’import des médias.".to_owned())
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

pub(super) struct Batch {
    project: Project,
    directory: PathBuf,
    operation_id: String,
    page: String,
    quality: &'static str,
    started_at: i64,
    bytes: u64,
    artifacts: Vec<ArtifactRecord>,
    failures: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    operation: OperationRecord,
    artifacts: Vec<ArtifactRecord>,
    expected_revision: i64,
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
        Ok(Self {
            project,
            directory,
            operation_id,
            page: clean_url(page),
            quality,
            started_at: now_ms(),
            bytes: 0,
            artifacts: Vec::new(),
            failures: Vec::new(),
        })
    }

    pub fn has_receipt(&self) -> bool {
        self.directory.join("import-receipt.json").is_file()
    }

    pub fn note_failure(&mut self, index: usize, reason: &str) {
        self.failures
            .push(json!({"selection_index":index,"reason":reason}));
    }

    pub fn stage<R: Read>(
        &mut self,
        reader: R,
        name: &str,
        stop: &AtomicBool,
    ) -> Result<Option<ArtifactRecord>, String> {
        if self.artifacts.len() >= 100 {
            return Err("Un import est limité à 100 médias.".to_owned());
        }
        let temporary = self
            .directory
            .join(format!("{}.part", uuid::Uuid::new_v4().simple()));
        let result = self.stage_inner(reader, name, stop, &temporary);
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
            }
        }
        Ok(artifact)
    }

    fn stage_inner<R: Read>(
        &mut self,
        mut reader: R,
        name: &str,
        stop: &AtomicBool,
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
            if length % (8 * 1024 * 1024) < count as u64
                && available_bytes(&self.directory)? < count as u64 + 256 * 1024 * 1024
            {
                return Err("Espace disque insuffisant pour poursuivre l’import.".to_owned());
            }
            if header.len() < 64 {
                header.extend_from_slice(&buffer[..count.min(64 - header.len())]);
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| format!("Écriture du média échouée : {error}"))?;
            digest.update(&buffer[..count]);
        }
        self.bytes += length;
        let Some((kind, mime, extension)) = media_format(&header) else {
            return Ok(None);
        };
        let hash = format!("{:x}", digest.finalize());
        output
            .sync_all()
            .map_err(|error| format!("Enregistrement du média échoué : {error}"))?;
        drop(output);
        let final_path = self.directory.join(format!("{hash}.{extension}"));
        if final_path.exists() {
            // Only this batch writes this directory. Identical entries keep one file.
            fs::remove_file(temporary).map_err(|error| error.to_string())?;
        } else {
            fs::rename(temporary, &final_path)
                .map_err(|error| format!("Finalisation du média échouée : {error}"))?;
        }
        let name: String = name.chars().filter(|c| !c.is_control()).take(160).collect();
        let name = if name.trim().is_empty() {
            format!("Média Web.{extension}")
        } else {
            name
        };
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
            metadata: json!({"source_page": self.page,"quality":self.quality,"bytes":length,
                "import_method":"native_browser","project_revision":self.project.revision}),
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

    pub fn commit(self) -> Result<(usize, String), String> {
        if self.has_receipt() {
            return self.resume_receipt();
        }
        if self.artifacts.is_empty() {
            return Err("Aucun média reconnu dans le téléchargement.".to_owned());
        }
        let completed = now_ms();
        let operation = OperationRecord {
            operation_id: self.operation_id,
            project_id: self.project.project_id.clone(),
            draft_id: self.project.draft_id,
            tool_id: TOOL_ID.to_owned(),
            status: if self.failures.is_empty() {
                "completed"
            } else {
                "partial"
            }
            .to_owned(),
            settings: json!({"quality":self.quality,"revision":self.project.revision}),
            inputs: json!({"source_page":self.page}),
            outputs: json!({"artifacts":self.artifacts.iter().map(|item| &item.artifact_id).collect::<Vec<_>>(),
                "failures":self.failures}),
            error: None,
            created_at_ms: self.started_at,
            started_at_ms: Some(self.started_at),
            completed_at_ms: Some(completed),
            duration_ms: Some(completed - self.started_at),
        };
        // Keep a real receipt for recovery if SQLite rejects a changed/archived project.
        let receipt = self.directory.join("import-receipt.json");
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&receipt)
            .map_err(|error| format!("Reçu d’import impossible : {error}"))?;
        serde_json::to_writer_pretty(
            &mut file,
            &json!({"operation":operation,
            "artifacts":self.artifacts,"expected_revision":self.project.revision}),
        )
        .map_err(|error| format!("Reçu d’import illisible : {error}"))?;
        file.sync_all().map_err(|error| error.to_string())?;
        Database::open()?
            .save_operation_and_artifacts_at_revision(
                &operation,
                &self.artifacts,
                self.project.revision,
            )
            .map_err(|error| {
                format!(
                    "{error} Médias et reçu conservés dans {}.",
                    self.directory.display()
                )
            })?;
        Ok((self.artifacts.len(), self.project.project_id))
    }

    fn resume_receipt(self) -> Result<(usize, String), String> {
        let file = File::open(self.directory.join("import-receipt.json"))
            .map_err(|error| error.to_string())?;
        let receipt: Receipt = serde_json::from_reader(file.take(2 * 1024 * 1024))
            .map_err(|_| "Reçu d’import conservé mais illisible.")?;
        if receipt.operation.operation_id != self.operation_id
            || receipt.operation.project_id != self.project.project_id
            || receipt.operation.tool_id != TOOL_ID
            || receipt.expected_revision != self.project.revision
            || receipt.artifacts.is_empty()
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
        let mut total = 0;
        for artifact in &receipt.artifacts {
            let path = Path::new(&artifact.storage_ref);
            let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
            if artifact.project_id != self.project.project_id
                || artifact.tool_id != TOOL_ID
                || !artifact
                    .artifact_id
                    .starts_with(&format!("{}-", self.operation_id))
                || metadata.file_type().is_symlink()
                || !metadata.is_file()
                || path
                    .canonicalize()
                    .map_err(|error| error.to_string())?
                    .parent()
                    != Some(directory.as_path())
                || metadata.len() > MAX_FILE_BYTES
            {
                return Err("Un média du reçu est invalide; fichiers conservés.".to_owned());
            }
            total += metadata.len();
            if total > MAX_BATCH_BYTES {
                return Err("Le reçu dépasse la taille d’un lot.".to_owned());
            }
            let mut file = File::open(path).map_err(|error| error.to_string())?;
            let mut digest = Sha256::new();
            let mut buffer = vec![0_u8; 256 * 1024];
            loop {
                let count = file.read(&mut buffer).map_err(|error| error.to_string())?;
                if count == 0 {
                    break;
                }
                digest.update(&buffer[..count]);
            }
            if format!("{:x}", digest.finalize()) != artifact.sha256 {
                return Err("Un média a changé depuis son reçu; reprise suspendue.".to_owned());
            }
        }
        Database::open()?.save_operation_and_artifacts_at_revision(
            &receipt.operation,
            &receipt.artifacts,
            receipt.expected_revision,
        )?;
        Ok((receipt.artifacts.len(), self.project.project_id))
    }
}
