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
}
