//! Phase 1 backend: controlled mirror over a mounted Google Drive for Desktop folder.

use super::backend::{DriveSyncBackend, InboxEntry, RemoteListing};
use super::scope::{
    GEMINI_INDEX_FILE, file_modified_ms, sha256_file, validate_mirror_relative_path,
    write_bytes_atomic,
};
use super::types::{DriveBackendKind, DriveDetectionStatus, FileSnapshot, SkippedFile};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

const GOOGLE_SHORTCUT_EXTENSIONS: &[&str] = &["gdoc", "gsheet", "gslides", "gdraw", "gform"];
const MAX_REMOTE_FOLDER_NAME_LEN: usize = 72;

#[derive(Clone, Debug)]
pub struct DesktopFolderBackend {
    root_dir: PathBuf,
}

impl DesktopFolderBackend {
    pub fn new(root_path: &str) -> Result<Self, String> {
        let trimmed = root_path.trim();
        if trimmed.is_empty() {
            return Err(
                "Aucun dossier racine Google Drive Desktop n’est configuré. Ouvre Paramètres → Google Drive pour choisir ton dossier (ex. G:\\Mon Drive\\TrackContent)."
                    .to_owned(),
            );
        }
        let path = PathBuf::from(trimmed);
        if !path.is_absolute() {
            return Err("Le dossier racine Google Drive doit être un chemin absolu.".to_owned());
        }
        if path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            return Err("Le dossier racine Google Drive ne peut pas contenir « .. ».".to_owned());
        }
        Ok(Self { root_dir: path })
    }

    pub fn project_folder_path(&self, folder_name: &str) -> Result<PathBuf, String> {
        validate_folder_name(folder_name)?;
        Ok(self.root_dir.join(folder_name))
    }

    fn resolve_remote_file_path(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<PathBuf, String> {
        let project_root = self.project_folder_path(folder_name)?;
        if relative_path != GEMINI_INDEX_FILE {
            validate_mirror_relative_path(relative_path)?;
        }
        let mut current = project_root;
        for segment in relative_path.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(format!("Chemin distant invalide : {relative_path}"));
            }
            current.push(segment);
            if let Ok(meta) = fs::symlink_metadata(&current)
                && meta.file_type().is_symlink() {
                return Err(format!(
                    "Lien symbolique interdit dans le dossier Drive : {}",
                    current.display()
                ));
            }
        }
        Ok(current)
    }

    fn resolve_mailbox_file_path(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<PathBuf, String> {
        let mailbox_root = self.project_folder_path(folder_name)?;
        let normalized = relative_path.replace('\\', "/");
        if normalized.trim().is_empty() || normalized.starts_with('/') {
            return Err(format!("Chemin boîte aux lettres invalide : {relative_path}"));
        }
        let mut current = mailbox_root;
        for segment in normalized.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(format!("Chemin boîte aux lettres invalide : {relative_path}"));
            }
            validate_folder_name(segment)?;
            current.push(segment);
            if let Ok(meta) = fs::symlink_metadata(&current)
                && meta.file_type().is_symlink()
            {
                return Err(format!(
                    "Lien symbolique interdit dans la boîte aux lettres Drive : {}",
                    current.display()
                ));
            }
        }
        Ok(current)
    }
}

impl DriveSyncBackend for DesktopFolderBackend {
    fn kind(&self) -> DriveBackendKind {
        DriveBackendKind::DesktopFolder
    }

    fn probe(&self) -> Result<String, String> {
        if self.root_dir.is_dir() {
            return Ok(format!(
                "Dossier Google Drive accessible : {}",
                self.root_dir.display()
            ));
        }
        if let Some(parent) = self.root_dir.parent()
            && parent.is_dir() {
            return Ok(format!(
                "Parent Drive monté accessible ({}) ; le dossier {} sera créé à la première synchronisation.",
                parent.display(),
                self.root_dir.display()
            ));
        }
        Err(format!(
            "Dossier Google Drive inaccessible : {}. Vérifie que Google Drive pour ordinateur est démarré et que le lecteur est monté.",
            self.root_dir.display()
        ))
    }

    fn ensure_project_folder(&self, folder_name: &str) -> Result<String, String> {
        let project_dir = self.project_folder_path(folder_name)?;
        if !self.root_dir.exists() {
            let parent = self.root_dir.parent().ok_or_else(|| {
                format!(
                    "Dossier racine Google Drive introuvable : {}",
                    self.root_dir.display()
                )
            })?;
            if !parent.is_dir() {
                return Err(format!(
                    "Le lecteur ou dossier parent Google Drive n’est pas monté : {}",
                    parent.display()
                ));
            }
            fs::create_dir(&self.root_dir).map_err(|error| {
                format!(
                    "Impossible de créer le dossier racine TrackContent sur Drive ({}) : {error}",
                    self.root_dir.display()
                )
            })?;
        }
        fs::create_dir_all(&project_dir).map_err(|error| {
            format!(
                "Impossible de préparer le dossier projet sur Drive ({}) : {error}",
                project_dir.display()
            )
        })?;
        Ok(project_dir.display().to_string())
    }

    fn list_project_files(
        &self,
        folder_name: &str,
        max_media_bytes: u64,
    ) -> Result<RemoteListing, String> {
        let project_dir = self.project_folder_path(folder_name)?;
        let display = project_dir.display().to_string();
        if !project_dir.exists() {
            // Probe root/parent so we fail fast when Drive isn't mounted at all.
            self.probe()?;
            return Ok(RemoteListing {
                files: BTreeMap::new(),
                skipped_remote: Vec::new(),
                gdoc_shortcuts: Vec::new(),
                remote_folder_display: display,
            });
        }
        if !project_dir.is_dir() {
            return Err(format!(
                "La cible Drive projet n’est pas un dossier : {}",
                project_dir.display()
            ));
        }

        let mut listing = RemoteListing {
            files: BTreeMap::new(),
            skipped_remote: Vec::new(),
            gdoc_shortcuts: Vec::new(),
            remote_folder_display: display,
        };
        collect_remote_recursive(&project_dir, &project_dir, max_media_bytes, &mut listing)?;
        Ok(listing)
    }

    fn read_file(&self, folder_name: &str, relative_path: &str) -> Result<Vec<u8>, String> {
        let path = self.resolve_remote_file_path(folder_name, relative_path)?;
        let meta = fs::symlink_metadata(&path)
            .map_err(|error| format!("Fichier Drive introuvable ({relative_path}) : {error}"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!("Fichier Drive invalide : {relative_path}"));
        }
        fs::read(&path)
            .map_err(|error| format!("Lecture Drive impossible ({relative_path}) : {error}"))
    }

    fn write_file(
        &self,
        folder_name: &str,
        relative_path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let path = self.resolve_remote_file_path(folder_name, relative_path)?;
        write_bytes_atomic(&path, bytes)
    }

    fn list_inbox(&self, folder_name: &str) -> Result<Vec<InboxEntry>, String> {
        let inbox_dir = self.project_folder_path(folder_name)?;
        if !inbox_dir.exists() {
            self.probe()?;
            return Ok(Vec::new());
        }
        if !inbox_dir.is_dir() {
            return Err(format!(
                "La boîte Drive `{folder_name}` n'est pas un dossier : {}",
                inbox_dir.display()
            ));
        }
        let mut items = Vec::new();
        let entries = fs::read_dir(&inbox_dir).map_err(|error| {
            format!("Lecture boîte Drive {} impossible : {error}", inbox_dir.display())
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || name.ends_with(".tmp")
                || name.ends_with(".lock")
                || name.eq_ignore_ascii_case("desktop.ini")
                || name.eq_ignore_ascii_case("thumbs.db")
            {
                continue;
            }
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if meta.file_type().is_symlink() || !meta.is_file() {
                continue;
            }
            if is_google_workspace_shortcut(&name) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".json") && !lower.ends_with(".zip") {
                continue;
            }
            items.push(InboxEntry {
                id: name.clone(),
                name,
                size_bytes: meta.len(),
                sha256: None,
                modified_ms: file_modified_ms(&meta),
            });
        }
        items.sort_by(|a, b| a.modified_ms.cmp(&b.modified_ms).then_with(|| a.name.cmp(&b.name)));
        Ok(items)
    }

    fn read_inbox(&self, folder_name: &str, entry_id: &str) -> Result<Vec<u8>, String> {
        validate_folder_name(entry_id)?;
        let inbox_dir = self.project_folder_path(folder_name)?;
        let path = inbox_dir.join(entry_id);
        let meta = fs::symlink_metadata(&path)
            .map_err(|error| format!("Entrée boîte Drive introuvable ({entry_id}) : {error}"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!("Entrée boîte Drive invalide : {entry_id}"));
        }
        fs::read(&path)
            .map_err(|error| format!("Lecture entrée boîte Drive ({entry_id}) impossible : {error}"))
    }

    fn read_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let path = self.resolve_mailbox_file_path(folder_name, relative_path)?;
        if !path.exists() {
            return Ok(None);
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|error| format!("Lecture métadonnées boîte Drive ({relative_path}) : {error}"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!("Fichier boîte Drive invalide : {relative_path}"));
        }
        fs::read(&path)
            .map(Some)
            .map_err(|error| format!("Lecture boîte Drive ({relative_path}) impossible : {error}"))
    }

    fn write_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let _ = self.ensure_project_folder(folder_name)?;
        let path = self.resolve_mailbox_file_path(folder_name, relative_path)?;
        write_bytes_atomic(&path, bytes)
    }

    fn delete_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<bool, String> {
        let path = self.resolve_mailbox_file_path(folder_name, relative_path)?;
        if !path.exists() {
            return Ok(false);
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|error| format!("Suppression boîte Drive ({relative_path}) : {error}"))?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(format!("Cible de suppression boîte Drive invalide : {relative_path}"));
        }
        // Politique anti-corbeille Drive Desktop : tronquer à 0 octet avant suppression
        // pour éviter qu'un binaire multi-Mo ne reste facturé dans la Corbeille Drive.
        if let Ok(file) = fs::OpenOptions::new().write(true).truncate(true).open(&path) {
            let _ = file.sync_data();
        }
        fs::remove_file(&path)
            .map_err(|error| format!("Suppression boîte Drive ({relative_path}) impossible : {error}"))?;
        Ok(true)
    }
}

pub fn sanitize_drive_folder_name(folder_id: &str, project_title: &str) -> String {
    let clean_title: String = project_title
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let clean_title = clean_title.trim_matches(|ch| ch == '.' || ch == ' ');
    let raw = if clean_title.is_empty() || clean_title == folder_id {
        folder_id.to_owned()
    } else {
        format!("{folder_id} - {clean_title}")
    };
    let mut bounded: String = raw.chars().take(MAX_REMOTE_FOLDER_NAME_LEN).collect();
    while bounded.ends_with('.') || bounded.ends_with(' ') {
        bounded.pop();
    }
    if bounded.is_empty() {
        folder_id.to_owned()
    } else {
        bounded
    }
}

pub fn detect_google_drive_desktop(
    configured_root: &str,
    api_v3_client_secret_present: bool,
    api_v3_token_present: bool,
) -> DriveDetectionStatus {
    let drive_desktop_installed = is_google_drive_desktop_installed();
    let drive_desktop_running = is_google_drive_desktop_running();
    let detected_mounts = scan_mounted_google_drive_roots();
    let suggested_root = detected_mounts.first().map(|mount| {
        PathBuf::from(mount)
            .join("TrackContent")
            .display()
            .to_string()
    });
    let configured_root_accessible = !configured_root.trim().is_empty()
        && DesktopFolderBackend::new(configured_root)
            .and_then(|backend| backend.probe())
            .is_ok();

    let summary = if configured_root_accessible {
        format!("Pont Drive Desktop prêt ({})", configured_root.trim())
    } else if let Some(first_mount) = detected_mounts.first() {
        format!(
            "Google Drive monté détecté ({first_mount}) — configure le dossier racine pour activer la synchronisation."
        )
    } else if drive_desktop_installed && !drive_desktop_running {
        "Google Drive pour ordinateur est installé mais arrêté. Démarre-le pour monter ton lecteur Drive (ex. G:\\Mon Drive).".to_owned()
    } else if drive_desktop_installed {
        "Google Drive pour ordinateur tourne, mais aucun dossier « Mon Drive / My Drive » n’a été détecté automatiquement. Choisis le dossier manuellement.".to_owned()
    } else {
        "Google Drive pour ordinateur non détecté sur ce PC. Installe-le (gratuit) ou indique un dossier synchronisé.".to_owned()
    };

    DriveDetectionStatus {
        drive_desktop_installed,
        drive_desktop_running,
        detected_mounts,
        suggested_root,
        configured_root_accessible,
        api_v3_client_secret_present,
        api_v3_token_present,
        summary,
    }
}

fn validate_folder_name(folder_name: &str) -> Result<(), String> {
    if folder_name.trim().is_empty()
        || folder_name.contains('/')
        || folder_name.contains('\\')
        || folder_name == "."
        || folder_name == ".."
        || folder_name.contains("..")
    {
        return Err(format!(
            "Nom de dossier projet Drive invalide : {folder_name}"
        ));
    }
    Ok(())
}

fn collect_remote_recursive(
    root: &Path,
    current: &Path,
    max_media_bytes: u64,
    listing: &mut RemoteListing,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|error| {
        format!(
            "Lecture du dossier Drive {} impossible : {error}",
            current.display()
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name.starts_with('.')
            || file_name.ends_with(".tmp")
            || file_name.ends_with(".lock")
            || file_name.eq_ignore_ascii_case("desktop.ini")
            || file_name.eq_ignore_ascii_case("thumbs.db")
            || file_name.eq_ignore_ascii_case(GEMINI_INDEX_FILE)
        {
            continue;
        }
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            format!(
                "Métadonnées Drive illisibles ({}) : {error}",
                path.display()
            )
        })?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_remote_recursive(root, &path, max_media_bytes, listing)?;
            continue;
        }
        if !metadata.is_file() {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        if is_google_workspace_shortcut(&rel) {
            listing.gdoc_shortcuts.push(rel);
            continue;
        }
        let size_bytes = metadata.len();
        if rel.starts_with("medias/") && size_bytes > max_media_bytes {
            listing.skipped_remote.push(SkippedFile {
                relative_path: rel,
                reason: format!(
                    "Fichier Drive > {} Mo ignoré selon la limite configurée",
                    max_media_bytes / (1024 * 1024)
                ),
                size_bytes,
            });
            continue;
        }
        if !rel.starts_with("docs/") && !rel.starts_with("medias/") {
            listing.skipped_remote.push(SkippedFile {
                relative_path: rel,
                reason: "Hors dossiers docs/ et medias/ (place les retours Gemini dans docs/)"
                    .to_owned(),
                size_bytes,
            });
            continue;
        }
        let sha256 = sha256_file(&path)?;
        listing.files.insert(
            rel.clone(),
            FileSnapshot {
                relative_path: rel,
                sha256,
                size_bytes,
                modified_ms: file_modified_ms(&metadata),
            },
        );
    }
    Ok(())
}

fn is_google_workspace_shortcut(relative_path: &str) -> bool {
    Path::new(relative_path)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            GOOGLE_SHORTCUT_EXTENSIONS
                .iter()
                .any(|shortcut| *shortcut == lower)
        })
        .unwrap_or(false)
}

fn is_google_drive_desktop_installed() -> bool {
    #[cfg(windows)]
    {
        let candidates = [
            std::env::var_os("ProgramFiles")
                .map(PathBuf::from)
                .map(|root| root.join("Google").join("Drive File Stream")),
            std::env::var_os("ProgramFiles(x86)")
                .map(PathBuf::from)
                .map(|root| root.join("Google").join("Drive File Stream")),
        ];
        candidates.into_iter().flatten().any(|path| path.is_dir())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn is_google_drive_desktop_running() -> bool {
    #[cfg(windows)]
    {
        let output = crate::system_command::background_command("tasklist")
            .args(["/FI", "IMAGENAME eq GoogleDriveFS.exe", "/NH"])
            .output();
        match output {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                text.to_ascii_lowercase().contains("googledrivefs.exe")
            }
            _ => false,
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn scan_mounted_google_drive_roots() -> Vec<String> {
    let mut mounts = Vec::new();
    #[cfg(windows)]
    {
        for letter in b'D'..=b'Z' {
            let drive_root = format!("{}:\\", letter as char);
            let root_path = Path::new(&drive_root);
            if !root_path.is_dir() {
                continue;
            }
            for sub in ["Mon Drive", "My Drive"] {
                let candidate = root_path.join(sub);
                if candidate.is_dir() {
                    mounts.push(candidate.display().to_string());
                }
            }
        }
    }
    mounts
}
