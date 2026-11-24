//! Domain model for project-owned fabrication code and temporary outputs.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactCreativeRole {
    ARoll,
    BRoll,
    Typography,
    AudioNarration,
    #[default]
    ToolingUtility,
    TemplateReusable,
    DiscardedDraft,
}

impl ArtifactCreativeRole {
    pub const ALL: [Self; 7] = [
        Self::ARoll,
        Self::BRoll,
        Self::Typography,
        Self::AudioNarration,
        Self::ToolingUtility,
        Self::TemplateReusable,
        Self::DiscardedDraft,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ARoll => "A-roll",
            Self::BRoll => "B-roll",
            Self::Typography => "Typographie",
            Self::AudioNarration => "Narration audio",
            Self::ToolingUtility => "Utilitaire",
            Self::TemplateReusable => "Modèle réutilisable",
            Self::DiscardedDraft => "Brouillon abandonné",
        }
    }

    pub const fn cli_value(self) -> &'static str {
        match self {
            Self::ARoll => "a-roll",
            Self::BRoll => "b-roll",
            Self::Typography => "typography",
            Self::AudioNarration => "audio-narration",
            Self::ToolingUtility => "utility",
            Self::TemplateReusable => "reusable",
            Self::DiscardedDraft => "discarded",
        }
    }

    pub fn parse_cli(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.cli_value() == value)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CodeArtifactCategoryFilter {
    #[default]
    All,
    Code,
    PurgeableTemp,
    Orphans,
    ActiveTimeline,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum ArtifactLifecycleStatus {
    ActiveInTimeline,
    SourceRecipe { engine: String },
    SupersededDraft { superseded_by: Option<PathBuf> },
    IntermediateStaging,
    OrphanUnreferenced,
    ActiveJobRunning { lock_file: Option<PathBuf> },
    ProtectedProjectFile { reason: String },
    ExecutionStateUnknown { reason: String },
}

impl ArtifactLifecycleStatus {
    pub const fn label(&self) -> &'static str {
        match self {
            Self::ActiveInTimeline => "Sur la timeline",
            Self::SourceRecipe { .. } => "Code source",
            Self::SupersededDraft { .. } => "Rendu obsolète",
            Self::IntermediateStaging => "Temporaire / staging",
            Self::OrphanUnreferenced => "Orphelin",
            Self::ActiveJobRunning { .. } => "Calcul en cours",
            Self::ProtectedProjectFile { .. } => "Fichier protégé",
            Self::ExecutionStateUnknown { .. } => "État à vérifier",
        }
    }

    pub const fn is_purge_candidate(&self) -> bool {
        matches!(
            self,
            Self::SupersededDraft { .. } | Self::IntermediateStaging | Self::OrphanUnreferenced
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineArtifactUsage {
    pub composition_id: String,
    pub chronology_name: String,
    pub clip_id: String,
    pub track_id: String,
    pub track_name: String,
    pub time_us: i64,
    pub duration_us: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScannedProjectArtifact {
    pub id: String,
    pub absolute_path: PathBuf,
    /// Stable path passed to the CLI and written to `lifecycle-index.json`.
    pub relative_project_path: String,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
    pub sha256: Option<String>,
    pub is_code: bool,
    pub is_directory: bool,
    pub creative_role: ArtifactCreativeRole,
    pub status: ArtifactLifecycleStatus,
    pub timeline_usages: Vec<TimelineArtifactUsage>,
    pub generated_outputs: Vec<PathBuf>,
    pub produced_by_code: Option<PathBuf>,
    pub purgeable: bool,
    pub purge_block_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProjectStorageMetrics {
    pub total_project_bytes: u64,
    pub code_files_count: usize,
    pub code_total_bytes: u64,
    pub active_timeline_bytes: u64,
    pub purgeable_temp_bytes: u64,
    pub purgeable_orphan_bytes: u64,
    pub total_purgeable_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectCodeArtifactsSnapshot {
    pub project_id: String,
    pub scanned_at_ms: i64,
    pub timeline_verified: bool,
    pub render_state_verified: bool,
    pub render_lock_files: Vec<PathBuf>,
    pub metrics: ProjectStorageMetrics,
    pub artifacts: Vec<ScannedProjectArtifact>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactLifecycleAction {
    RoleClassified,
    PurgeStarted,
    DirectPurge,
    PurgeFailed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArtifactLifecycleEvent {
    #[serde(default)]
    pub event_id: String,
    pub timestamp_ms: i64,
    pub action: ArtifactLifecycleAction,
    pub relative_path: String,
    #[serde(default)]
    pub bytes_freed: u64,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub operator: String,
    #[serde(default)]
    pub creative_role: Option<ArtifactCreativeRole>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArtifactLifecycleIndex {
    #[serde(default = "lifecycle_index_version")]
    pub version: u32,
    #[serde(default)]
    pub events: Vec<ArtifactLifecycleEvent>,
}

const fn lifecycle_index_version() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArtifactPurgeOutcome {
    pub relative_path: String,
    pub bytes_freed: u64,
    pub sha256: Option<String>,
    pub dry_run: bool,
}
