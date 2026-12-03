//! Shared types for the hybrid Google Drive editing bridge subsystem.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION: u32 = 2;
pub const GOOGLE_DRIVE_STATE_SCHEMA_VERSION: u32 = 1;
pub const GOOGLE_DRIVE_PLAN_SCHEMA_VERSION: u32 = 1;
pub const GOOGLE_DRIVE_REPORT_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_MAX_MEDIA_FILE_MB: u32 = 50;
pub const MIN_MAX_MEDIA_FILE_MB: u32 = 1;
pub const MAX_MAX_MEDIA_FILE_MB: u32 = 500;
pub const DEFAULT_AUTO_SYNC_INTERVAL_SECS: u64 = 300;
pub const MIN_AUTO_SYNC_INTERVAL_SECS: u64 = 60;
pub const MAX_AUTO_SYNC_INTERVAL_SECS: u64 = 3600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriveBackendKind {
    #[default]
    ApiV3,
    DesktopFolder,
}

impl DriveBackendKind {
    pub const fn cli_value(self) -> &'static str {
        match self {
            Self::ApiV3 => "api_v3",
            Self::DesktopFolder => "desktop_folder",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDirection {
    #[default]
    Bidirectional,
    PushOnly,
    PullOnly,
}

impl SyncDirection {
    pub fn parse_cli(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "bidirectional" | "bidir" | "both" => Ok(Self::Bidirectional),
            "push" | "push_only" | "export" => Ok(Self::PushOnly),
            "pull" | "pull_only" | "import" => Ok(Self::PullOnly),
            other => Err(format!(
                "Direction Google Drive inconnue « {other} » (attendu : bidirectional, push ou pull)."
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    /// Fail-closed default: conflicts are reported and never overwritten automatically.
    #[default]
    Skip,
    KeepLocal,
    KeepRemote,
    /// Keeps the local file untouched and imports the remote version as a sibling
    /// `*.drive-conflict-<timestamp>.*` file for manual or Gemini review.
    CopyConflict,
}

impl ConflictPolicy {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Skip => "Ignorer les conflits (sécurisé)",
            Self::CopyConflict => "Copier la version Drive à côté",
            Self::KeepLocal => "Garder la version locale (écraser Drive)",
            Self::KeepRemote => "Garder la version Drive (hors Info.md)",
        }
    }

    pub fn parse_cli(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "skip" => Ok(Self::Skip),
            "keep-local" | "keep_local" => Ok(Self::KeepLocal),
            "keep-remote" | "keep_remote" => Ok(Self::KeepRemote),
            "copy-conflict" | "copy_conflict" => Ok(Self::CopyConflict),
            other => Err(format!(
                "Politique de conflit inconnue « {other} » (attendu : skip, keep-local, keep-remote ou copy-conflict)."
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DriveScopeConfig {
    pub include_documents: bool,
    pub export_editing_context: bool,
    pub export_contact_sheet: bool,
    pub include_images_and_refs: bool,
    pub include_audio_and_voice: bool,
    pub include_flow_images: bool,
    pub include_light_previews: bool,
    pub include_broll: bool,
    pub max_media_file_mb: u32,
    pub generate_gemini_index: bool,
}

impl Default for DriveScopeConfig {
    fn default() -> Self {
        Self {
            include_documents: true,
            export_editing_context: true,
            export_contact_sheet: true,
            include_images_and_refs: false,
            include_audio_and_voice: false,
            include_flow_images: false,
            include_light_previews: false,
            include_broll: false,
            max_media_file_mb: DEFAULT_MAX_MEDIA_FILE_MB,
            generate_gemini_index: true,
        }
    }
}

impl DriveScopeConfig {
    pub fn normalized(mut self) -> Self {
        self.max_media_file_mb = self
            .max_media_file_mb
            .clamp(MIN_MAX_MEDIA_FILE_MB, MAX_MAX_MEDIA_FILE_MB);
        self
    }

    pub fn max_media_bytes(&self) -> u64 {
        u64::from(
            self.max_media_file_mb
                .clamp(MIN_MAX_MEDIA_FILE_MB, MAX_MAX_MEDIA_FILE_MB),
        ) * 1024
            * 1024
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoogleDriveConfig {
    pub schema_version: u32,
    pub backend: DriveBackendKind,
    pub fallback_to_desktop: bool,
    pub auto_sync_enabled: bool,
    pub auto_sync_interval_secs: u64,
    pub desktop_root_path: String,
    pub default_direction: SyncDirection,
    pub scope: DriveScopeConfig,
    pub api_v3_client_id: String,
    pub api_v3_root_folder_id: String,
    pub api_v3_convert_google_docs: bool,
}

impl Default for GoogleDriveConfig {
    fn default() -> Self {
        Self {
            schema_version: GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION,
            backend: DriveBackendKind::ApiV3,
            fallback_to_desktop: true,
            auto_sync_enabled: true,
            auto_sync_interval_secs: DEFAULT_AUTO_SYNC_INTERVAL_SECS,
            desktop_root_path: String::new(),
            default_direction: SyncDirection::Bidirectional,
            scope: DriveScopeConfig::default(),
            api_v3_client_id: String::new(),
            api_v3_root_folder_id: String::new(),
            api_v3_convert_google_docs: true,
        }
    }
}

impl GoogleDriveConfig {
    /// Migrates v1 raw-storage mirror profiles to the lightweight v2 Gemini
    /// editing bridge defaults (5-minute cadence, timeline snapshot + contact
    /// sheet instead of raw audio/video mirror) while preserving OAuth and
    /// folder credentials.
    pub fn migrate_from_v1(&mut self) {
        if self.auto_sync_interval_secs <= 60 {
            self.auto_sync_interval_secs = DEFAULT_AUTO_SYNC_INTERVAL_SECS;
        }
        self.default_direction = SyncDirection::Bidirectional;
        self.scope.include_documents = true;
        self.scope.export_editing_context = true;
        self.scope.export_contact_sheet = true;
        self.scope.generate_gemini_index = true;
        self.scope.include_images_and_refs = false;
        self.scope.include_audio_and_voice = false;
        self.scope.include_flow_images = false;
        self.scope.include_light_previews = false;
        self.scope.include_broll = false;
        self.schema_version = GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION;
    }

    pub fn normalized(mut self) -> Self {
        self.schema_version = GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION;
        self.auto_sync_interval_secs = self
            .auto_sync_interval_secs
            .clamp(MIN_AUTO_SYNC_INTERVAL_SECS, MAX_AUTO_SYNC_INTERVAL_SECS);
        self.desktop_root_path = self.desktop_root_path.trim().to_owned();
        self.api_v3_client_id = self.api_v3_client_id.trim().to_owned();
        self.api_v3_root_folder_id = self.api_v3_root_folder_id.trim().to_owned();
        self.scope = self.scope.normalized();
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveDetectionStatus {
    pub drive_desktop_installed: bool,
    pub drive_desktop_running: bool,
    pub detected_mounts: Vec<String>,
    pub suggested_root: Option<String>,
    pub configured_root_accessible: bool,
    pub api_v3_client_secret_present: bool,
    pub api_v3_token_present: bool,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncBaselineEntry {
    pub sha256: String,
    pub size_bytes: u64,
    pub synced_at_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DriveProjectSyncState {
    pub schema_version: u32,
    pub folder_id: String,
    pub project_id: String,
    pub project_title: String,
    pub remote_folder_name: String,
    pub remote_folder_id: Option<String>,
    pub last_synced_at_ms: Option<i64>,
    pub last_direction: Option<SyncDirection>,
    pub entries: BTreeMap<String, SyncBaselineEntry>,
}

impl DriveProjectSyncState {
    pub fn for_project(
        folder_id: &str,
        project_id: &str,
        project_title: &str,
        remote_folder_name: String,
    ) -> Self {
        Self {
            schema_version: GOOGLE_DRIVE_STATE_SCHEMA_VERSION,
            folder_id: folder_id.to_owned(),
            project_id: project_id.to_owned(),
            project_title: project_title.to_owned(),
            remote_folder_name,
            remote_folder_id: None,
            last_synced_at_ms: None,
            last_direction: None,
            entries: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSnapshot {
    pub relative_path: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncActionKind {
    PushToDrive,
    PullToLocal,
    Conflict,
    ProtectedIdentityConflict,
    RemoteDeletedKeepLocal,
    LocalDeletedKeepRemote,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncAction {
    pub relative_path: String,
    pub kind: SyncActionKind,
    pub local_sha256: Option<String>,
    pub remote_sha256: Option<String>,
    pub baseline_sha256: Option<String>,
    pub size_bytes: u64,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedFile {
    pub relative_path: String,
    pub reason: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPlan {
    pub schema_version: u32,
    pub folder_id: String,
    pub project_id: String,
    pub project_title: String,
    pub backend: DriveBackendKind,
    pub direction: SyncDirection,
    pub remote_folder_name: String,
    pub remote_folder_display: String,
    pub plan_digest: String,
    pub actions: Vec<SyncAction>,
    pub skipped_local: Vec<SkippedFile>,
    pub skipped_remote: Vec<SkippedFile>,
    pub gdoc_shortcuts_detected: Vec<String>,
    pub unchanged_count: usize,
    pub push_count: usize,
    pub pull_count: usize,
    pub conflict_count: usize,
    pub total_transfer_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncApplyReport {
    pub schema_version: u32,
    pub folder_id: String,
    pub project_id: String,
    pub project_title: String,
    pub backend: DriveBackendKind,
    pub direction: SyncDirection,
    pub conflict_policy: ConflictPolicy,
    pub remote_folder_display: String,
    pub pushed_files: Vec<String>,
    pub pulled_files: Vec<String>,
    pub conflict_copies_created: Vec<String>,
    pub skipped_conflicts: Vec<String>,
    pub gemini_index_written: bool,
    pub receipt_path: Option<String>,
    pub synced_at_ms: i64,
}
