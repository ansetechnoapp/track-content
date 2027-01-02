//! Shared backend trait so DesktopFolder (Phase 1) and Google Drive API v3
//! (Phase 2) run through the exact same 3-way sync engine, UI, and CLI.

use super::types::{DriveBackendKind, FileSnapshot, SkippedFile};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct RemoteListing {
    pub files: BTreeMap<String, FileSnapshot>,
    pub skipped_remote: Vec<SkippedFile>,
    pub gdoc_shortcuts: Vec<String>,
    pub remote_folder_display: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InboxEntry {
    /// Identifiant unique côté moteur : Drive fileId en API v3, nom de fichier en Drive Desktop.
    pub id: String,
    pub name: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub modified_ms: i64,
}

pub trait DriveSyncBackend {
    fn kind(&self) -> DriveBackendKind;

    /// Verifies that the configured remote root is reachable without mutating it.
    fn probe(&self) -> Result<String, String>;

    /// Ensures the project mirror folder exists on Drive and returns a human-readable
    /// location string (mounted path or Drive folder URI/ID).
    fn ensure_project_folder(&self, folder_name: &str) -> Result<String, String>;

    /// Lists all files inside the project mirror folder (non-destructive if folder
    /// does not exist yet on Drive).
    fn list_project_files(
        &self,
        folder_name: &str,
        max_media_bytes: u64,
    ) -> Result<RemoteListing, String>;

    fn read_file(&self, folder_name: &str, relative_path: &str) -> Result<Vec<u8>, String>;

    fn write_file(
        &self,
        folder_name: &str,
        relative_path: &str,
        bytes: &[u8],
    ) -> Result<(), String>;

    /// Liste uniquement les fichiers à la racine d'un dossier boîte aux lettres plat
    /// (ex. `_vision_inbox`), sans parcourir le projet complet.
    fn list_inbox(&self, folder_name: &str) -> Result<Vec<InboxEntry>, String> {
        let _ = folder_name;
        Ok(Vec::new())
    }

    /// Lit les octets d'une entrée listée par `list_inbox` (par Drive fileId ou nom local).
    fn read_inbox(&self, folder_name: &str, entry_id: &str) -> Result<Vec<u8>, String> {
        let _ = (folder_name, entry_id);
        Err("Lecture de boîte aux lettres non prise en charge sur ce moteur.".to_owned())
    }

    /// Lit un fichier dans un dossier boîte aux lettres dédié (ex. `_vision_outbox`).
    /// Retourne `Ok(None)` si le dossier ou le fichier n'existe pas encore.
    fn read_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let _ = (folder_name, relative_path);
        Err("Lecture boîte aux lettres ciblée non prise en charge sur ce moteur.".to_owned())
    }

    /// Écrit ou met à jour en place un fichier dans un dossier boîte aux lettres dédié
    /// (ex. `_vision_outbox/<projectId>/preview.mp4`), sans créer de doublon.
    fn write_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        let _ = (folder_name, relative_path, bytes);
        Err("Écriture boîte aux lettres ciblée non prise en charge sur ce moteur.".to_owned())
    }

    /// Supprime définitivement un fichier d'un dossier boîte aux lettres (politique anti-corbeille).
    /// Retourne `Ok(true)` si supprimé, `Ok(false)` s'il était déjà absent.
    fn delete_mailbox_file(
        &self,
        folder_name: &str,
        relative_path: &str,
    ) -> Result<bool, String> {
        let _ = (folder_name, relative_path);
        Err("Suppression boîte aux lettres ciblée non prise en charge sur ce moteur.".to_owned())
    }
}
