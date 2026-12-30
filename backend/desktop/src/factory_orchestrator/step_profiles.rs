//! Table déterministe des 19 micro-étapes compilées d'`active_planner` -> profil d'exécution.
//!
//! Remplace les 6 personas redondantes (décision D9 validée) : un seul runner éphémère
//! + profil par étape (`Tier0Rust | Tier1Fast | Tier2Strong`), escalade automatique
//!   `Tier1Fast -> Tier2Strong` dès `attempt >= 2`, et verrou Porte B Storyboard avant montage.

use crate::dispatch_supervisor::{QueueLane, kanban_priority_for_phase};
use crate::workspace_leases::LeaseScopeKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionTier {
    /// Exécution pure Rust déterministe (0 token LLM).
    Tier0Rust,
    /// Modèle rapide (Sonnet / GPT-5.1-codex-mini / Gemini Neon).
    Tier1Fast,
    /// Modèle raisonnement fort (Opus / GPT-5.4 / Gemini Carbon) — réservé Hook, Script, Héros & escalade.
    Tier2Strong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepExecutionProfile {
    pub step_key: &'static str,
    pub phase: &'static str,
    pub base_tier: ExecutionTier,
    pub lane: QueueLane,
    pub lease_scope: LeaseScopeKind,
    pub step_timeout_sec: u64,
    pub idle_timeout_sec: u64,
    pub requires_storyboard_gate_b: bool,
    pub idempotent_retry: bool,
    pub requires_cef: bool,
}

impl StepExecutionProfile {
    /// Escalade automatique `Tier1Fast -> Tier2Strong` à la 2e tentative (zéro rôle Arbitre séparé).
    pub fn effective_tier(&self, attempt: u32) -> ExecutionTier {
        if self.base_tier == ExecutionTier::Tier1Fast && attempt >= 2 {
            ExecutionTier::Tier2Strong
        } else {
            self.base_tier
        }
    }

    pub fn priority(&self) -> i32 {
        kanban_priority_for_phase(self.phase)
    }
}

pub const DEFAULT_STEP_TIMEOUT_FAST_SEC: u64 = 480; // 8 min
pub const DEFAULT_STEP_TIMEOUT_HEAVY_SEC: u64 = 900; // 15 min
pub const DEFAULT_IDLE_TIMEOUT_SEC: u64 = 180; // 3 min

/// Retourne le profil exact pour chacune des 19 étapes `STEP_SEEDS` de `niche_forge/compiler.rs`
/// (avec repli sûr par phase pour les étapes insérées dynamiquement via `insert-step`).
pub fn profile_for_step(step_key: &str, phase: &str) -> StepExecutionProfile {
    match step_key.trim() {
        "idea_angle_selection" => StepExecutionProfile {
            step_key: "idea_angle_selection",
            phase: "ideation",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Script,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "project_brief_lock" => StepExecutionProfile {
            step_key: "project_brief_lock",
            phase: "ideation",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Script,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "hook_draft" => StepExecutionProfile {
            step_key: "hook_draft",
            phase: "script",
            base_tier: ExecutionTier::Tier2Strong,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Script,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "script_full_draft" => StepExecutionProfile {
            step_key: "script_full_draft",
            phase: "script",
            base_tier: ExecutionTier::Tier2Strong,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Script,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: false,
            requires_cef: false,
        },
        "script_beat_segmentation" => StepExecutionProfile {
            step_key: "script_beat_segmentation",
            phase: "script",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Script,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "voice_generation_or_import" => StepExecutionProfile {
            step_key: "voice_generation_or_import",
            phase: "audio",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::ApiLight,
            lease_scope: LeaseScopeKind::AudioVoiceQueue,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "audio_silence_cleanup" => StepExecutionProfile {
            step_key: "audio_silence_cleanup",
            phase: "audio",
            base_tier: ExecutionTier::Tier0Rust,
            lane: QueueLane::MediaHeavy,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: false,
            requires_cef: false,
        },
        "audio_lufs_mix" => StepExecutionProfile {
            step_key: "audio_lufs_mix",
            phase: "audio",
            base_tier: ExecutionTier::Tier0Rust,
            lane: QueueLane::MediaHeavy,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "visual_shot_list" => StepExecutionProfile {
            step_key: "visual_shot_list",
            phase: "visuals",
            base_tier: ExecutionTier::Tier2Strong,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Visuals,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "broll_and_archive_sourcing" => StepExecutionProfile {
            step_key: "broll_and_archive_sourcing",
            phase: "visuals",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Visuals,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "visual_coverage_check" => StepExecutionProfile {
            step_key: "visual_coverage_check",
            phase: "visuals",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Visuals,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "timeline_rough_cut" => StepExecutionProfile {
            step_key: "timeline_rough_cut",
            phase: "assembly",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: false,
            requires_cef: false,
        },
        "stage_25d_and_motion_pass" => StepExecutionProfile {
            step_key: "stage_25d_and_motion_pass",
            phase: "assembly",
            base_tier: ExecutionTier::Tier2Strong,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: false,
            requires_cef: false,
        },
        "sfx_and_music_polish" => StepExecutionProfile {
            step_key: "sfx_and_music_polish",
            phase: "assembly",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: false,
            requires_cef: false,
        },
        "pacing_and_style_self_audit" => StepExecutionProfile {
            step_key: "pacing_and_style_self_audit",
            phase: "benchmark_audit",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: true,
            requires_cef: false,
        },
        "human_segment_review" => StepExecutionProfile {
            step_key: "human_segment_review",
            phase: "benchmark_audit",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::TimelineAll,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: true,
            requires_cef: false,
        },
        "episode_postmortem_skill_upgrade" => StepExecutionProfile {
            step_key: "episode_postmortem_skill_upgrade",
            phase: "benchmark_audit",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Script,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: false,
            idempotent_retry: true,
            requires_cef: false,
        },
        "thumbnail_variants_creation" => StepExecutionProfile {
            step_key: "thumbnail_variants_creation",
            phase: "delivery",
            base_tier: ExecutionTier::Tier2Strong,
            lane: QueueLane::LlmAgent,
            lease_scope: LeaseScopeKind::Visuals,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: true,
            requires_cef: false,
        },
        "final_export_and_archive" => StepExecutionProfile {
            step_key: "final_export_and_archive",
            phase: "delivery",
            base_tier: ExecutionTier::Tier1Fast,
            lane: QueueLane::MediaHeavy,
            lease_scope: LeaseScopeKind::Render,
            step_timeout_sec: DEFAULT_STEP_TIMEOUT_HEAVY_SEC,
            idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
            requires_storyboard_gate_b: true,
            idempotent_retry: false,
            requires_cef: false,
        },
        _ => fallback_profile_for_phase(phase),
    }
}

fn fallback_profile_for_phase(phase: &str) -> StepExecutionProfile {
    let (lease_scope, gate_b, lane) = match phase.trim() {
        "ideation" | "script" => (LeaseScopeKind::Script, false, QueueLane::LlmAgent),
        "audio" => (LeaseScopeKind::AudioVoiceQueue, false, QueueLane::ApiLight),
        "visuals" => (LeaseScopeKind::Visuals, false, QueueLane::LlmAgent),
        "assembly" | "benchmark_audit" => (LeaseScopeKind::TimelineAll, true, QueueLane::LlmAgent),
        "delivery" => (LeaseScopeKind::Render, true, QueueLane::MediaHeavy),
        _ => (LeaseScopeKind::TimelineAll, false, QueueLane::LlmAgent),
    };
    StepExecutionProfile {
        step_key: "custom_step",
        phase: "assembly",
        base_tier: ExecutionTier::Tier1Fast,
        lane,
        lease_scope,
        step_timeout_sec: DEFAULT_STEP_TIMEOUT_FAST_SEC,
        idle_timeout_sec: DEFAULT_IDLE_TIMEOUT_SEC,
        requires_storyboard_gate_b: gate_b,
        idempotent_retry: false,
        requires_cef: false,
    }
}
