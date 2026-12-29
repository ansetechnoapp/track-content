//! Contrats JSON v1 des missions Vision, rapports en tranches et rendu Markdown SSOT.

use serde::{Deserialize, Serialize};

pub const VISION_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_API_LEASE_MS: i64 = 10 * 60 * 1_000;
pub const DEFAULT_CHAT_RESERVE_MS: i64 = 24 * 60 * 60 * 1_000;
pub const MAX_PARTIAL_RETRIES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionKind {
    NicheInspiration,
    // Sans ce nom explicite, serde écrirait `hook30s_gate`.
    #[serde(rename = "hook_30s_gate")]
    Hook30sGate,
    FinalAbAudit,
}

impl MissionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NicheInspiration => "niche_inspiration",
            Self::Hook30sGate => "hook_30s_gate",
            Self::FinalAbAudit => "final_ab_audit",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "niche_inspiration" => Some(Self::NicheInspiration),
            "hook_30s_gate" => Some(Self::Hook30sGate),
            "final_ab_audit" => Some(Self::FinalAbAudit),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Project,
    Niche,
}

impl TargetKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Niche => "niche",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "project" => Some(Self::Project),
            "niche" => Some(Self::Niche),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    YoutubePublic,
    LocalMp4,
    TiktokUrl,
    CompositionPreview,
}

impl SourceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::YoutubePublic => "youtube_public",
            Self::LocalMp4 => "local_mp4",
            Self::TiktokUrl => "tiktok_url",
            Self::CompositionPreview => "composition_preview",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionState {
    NeedsMedia,
    Queued,
    RunningApi,
    ReadyChat,
    InChat,
    Validating,
    Partial,
    Rejected,
    Accepted,
    WaitingHuman,
    Applied,
    Cancelled,
}

impl MissionState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NeedsMedia => "needs_media",
            Self::Queued => "queued",
            Self::RunningApi => "running_api",
            Self::ReadyChat => "ready_chat",
            Self::InChat => "in_chat",
            Self::Validating => "validating",
            Self::Partial => "partial",
            Self::Rejected => "rejected",
            Self::Accepted => "accepted",
            Self::WaitingHuman => "waiting_human",
            Self::Applied => "applied",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "needs_media" => Some(Self::NeedsMedia),
            "queued" => Some(Self::Queued),
            "running_api" => Some(Self::RunningApi),
            "ready_chat" => Some(Self::ReadyChat),
            "in_chat" => Some(Self::InChat),
            "validating" => Some(Self::Validating),
            "partial" => Some(Self::Partial),
            "rejected" => Some(Self::Rejected),
            "accepted" => Some(Self::Accepted),
            "waiting_human" => Some(Self::WaitingHuman),
            "applied" => Some(Self::Applied),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    Seen,
    Inferred,
    Unknown,
}

/// Lecture tolérante : les modèles emploient souvent un synonyme. Un mot inconnu devient
/// `mixed` au lieu de faire refuser tout le rapport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum FabricationKind {
    Filmed,
    AiGenerated,
    Code,
    ThreeD,
    ScreenCapture,
    Archive,
    Mixed,
}

impl From<String> for FabricationKind {
    fn from(raw: String) -> Self {
        let name = raw.trim().to_lowercase().replace(['-', ' ', '/'], "_");
        match name.as_str() {
            "filmed" | "film" | "footage" | "live_action" | "camera" | "real_footage"
            | "stock_footage" => Self::Filmed,
            "ai_generated" | "ai" | "ia" | "generated" | "ai_video" | "ai_image" => {
                Self::AiGenerated
            }
            "code" | "animation" | "motion_graphics" | "motion_graphic" | "motion_design"
            | "2d" | "2d_animation" | "kinetic_typography" => Self::Code,
            "three_d" | "3d" | "threed" | "3d_animation" | "3d_render" | "cgi" => Self::ThreeD,
            "screen_capture" | "screencast" | "screen_recording" | "screenshot" | "screen" => {
                Self::ScreenCapture
            }
            "archive" | "archival" | "archives" | "archive_footage" => Self::Archive,
            _ => Self::Mixed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FindingSeverity {
    P0,
    P1,
    P2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Global,
    Hook,
    Slice,
    Synthesis,
}

impl PartKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Hook => "hook",
            Self::Slice => "slice",
            Self::Synthesis => "synthesis",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionVideoRef {
    pub video_ref: String,
    pub source_kind: SourceKind,
    pub label: String,
    #[serde(default)]
    pub creator_id: Option<String>,
    #[serde(default)]
    pub creator_title: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub local_path: Option<String>,
    #[serde(default)]
    pub duration_ms: i64,
    #[serde(default)]
    pub is_our_video: bool,
    #[serde(default)]
    pub is_vertical_short: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewingMeta {
    pub model: String,
    pub ranges_ms: Vec<[i64; 2]>,
    pub fps_sampled: f32,
    pub audio_heard: bool,
    pub control_codes_seen: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NarrativeSummary {
    pub promise: String,
    pub acts: Vec<String>,
    pub continuous_summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HookSecondEntry {
    pub second: u32,
    pub visual: String,
    pub on_screen_text: String,
    pub voice: String,
    pub sound: String,
    pub open_question: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotFinding {
    pub severity: FindingSeverity,
    pub why: String,
    pub change: String,
    pub tool: String,
    pub acceptance: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotBreakdown {
    pub id: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub fabrication: FabricationKind,
    #[serde(default)]
    pub framing: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub camera: String,
    #[serde(default)]
    pub motion: String,
    #[serde(default)]
    pub on_screen_text: Vec<String>,
    #[serde(default)]
    pub transition: String,
    #[serde(default)]
    pub sounds: Vec<String>,
    #[serde(default)]
    pub role: String,
    pub evidence: EvidenceKind,
    #[serde(default)]
    pub finding: Option<ShotFinding>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioBreakdown {
    pub voice_pacing_notes: String,
    pub music_cues: Vec<String>,
    pub sfx_cues: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StyleBreakdown {
    pub fonts_impression: String,
    pub palette: Vec<String>,
    pub density: String,
    pub focal_point_discipline: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RetentionBreakdown {
    pub open_loops: Vec<String>,
    pub closed_loops: Vec<String>,
    pub rehooks: Vec<String>,
    pub weak_moments: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurpassMatrixEntry {
    pub mechanism: String,
    pub source_creator: String,
    pub source_video_ref: String,
    pub timecode_sec: u32,
    pub why_it_retains: String,
    pub weakness_to_beat: String,
    pub our_upgrade: String,
    pub local_tool: String,
    pub acceptance: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionCorrectionItem {
    pub start_ms: i64,
    pub end_ms: i64,
    pub severity: FindingSeverity,
    pub observation: String,
    pub reason: String,
    pub exact_change: String,
    pub tool: String,
    pub acceptance: String,
    #[serde(default)]
    pub target_kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnknownDeclaration {
    pub topic: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VerticalShortNotes {
    pub framing_vertical: String,
    pub masked_safe_zones: String,
    pub first_second_hook: String,
    pub ending_loop: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionReportPartPayload {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub mission_id: String,
    pub video_ref: String,
    pub part_key: String,
    pub part_kind: PartKind,
    pub range_start_ms: i64,
    pub range_end_ms: i64,
    #[serde(default)]
    pub project_folder_id: Option<String>,
    #[serde(default)]
    pub source_fingerprint: Option<String>,
    #[serde(default)]
    pub viewing: ViewingMeta,
    #[serde(default)]
    pub narrative: Option<NarrativeSummary>,
    #[serde(default)]
    pub hook_seconds: Vec<HookSecondEntry>,
    #[serde(default)]
    pub shots: Vec<ShotBreakdown>,
    #[serde(default)]
    pub audio: Option<AudioBreakdown>,
    #[serde(default)]
    pub style: Option<StyleBreakdown>,
    #[serde(default)]
    pub retention: Option<RetentionBreakdown>,
    #[serde(default)]
    pub surpass_entries: Vec<SurpassMatrixEntry>,
    #[serde(default)]
    pub corrections: Vec<VisionCorrectionItem>,
    #[serde(default)]
    pub unknowns: Vec<UnknownDeclaration>,
    #[serde(default)]
    pub vertical_notes: Option<VerticalShortNotes>,
}

fn default_schema_version() -> u32 {
    VISION_SCHEMA_VERSION
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssembledVisionReport {
    pub schema_version: u32,
    pub mission_id: String,
    pub video_ref: String,
    pub mission_kind: MissionKind,
    pub assembled_at_ms: i64,
    pub part_keys: Vec<String>,
    pub viewing: ViewingMeta,
    pub narrative: NarrativeSummary,
    pub hook_seconds: Vec<HookSecondEntry>,
    pub shots: Vec<ShotBreakdown>,
    pub audio: AudioBreakdown,
    pub style: StyleBreakdown,
    pub retention: RetentionBreakdown,
    pub surpass_entries: Vec<SurpassMatrixEntry>,
    pub corrections: Vec<VisionCorrectionItem>,
    pub unknowns: Vec<UnknownDeclaration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_notes: Option<VerticalShortNotes>,
}

/// Génère `report.md` de manière 100 % déterministe depuis `AssembledVisionReport` (SSOT unique).
pub fn render_report_markdown(report: &AssembledVisionReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Rapport Vision — {} ({})\n\n",
        report.video_ref,
        report.mission_kind.as_str()
    ));
    out.push_str(&format!(
        "- **Mission :** `{}`\n- **Modèle :** `{}` · **FPS :** {:.1} · **Audio entendu :** {}\n- **Codes de contrôle lus :** {}\n\n",
        report.mission_id,
        report.viewing.model,
        report.viewing.fps_sampled,
        if report.viewing.audio_heard { "oui" } else { "non" },
        if report.viewing.control_codes_seen.is_empty() {
            "aucun".to_owned()
        } else {
            report.viewing.control_codes_seen.join(", ")
        }
    ));

    if !report.narrative.promise.is_empty() || !report.narrative.continuous_summary.is_empty() {
        out.push_str("## Récit\n");
        if !report.narrative.promise.is_empty() {
            out.push_str(&format!("- **Promesse :** {}\n", report.narrative.promise));
        }
        push_list(&mut out, "Actes", &report.narrative.acts);
        if !report.narrative.continuous_summary.is_empty() {
            out.push_str(&format!(
                "- **Résumé :** {}\n",
                report.narrative.continuous_summary
            ));
        }
        out.push('\n');
    }

    if !report.hook_seconds.is_empty() {
        out.push_str("## Hook 0–30 s\n");
        for entry in &report.hook_seconds {
            out.push_str(&format!(
                "- **{:02}s** : {} | texte: `{}` | voix: {} | son: {} | question: {}\n",
                entry.second,
                entry.visual,
                entry.on_screen_text,
                entry.voice,
                entry.sound,
                entry.open_question
            ));
        }
        out.push('\n');
    }

    if !report.shots.is_empty() {
        out.push_str(&format!("## Plans ({})\n", report.shots.len()));
        for shot in &report.shots {
            out.push_str(&format!(
                "- `{}` [{:.1}s–{:.1}s] ({:?}, {:?}) : {} — {}\n",
                shot.id,
                shot.start_ms as f64 / 1_000.0,
                shot.end_ms as f64 / 1_000.0,
                shot.fabrication,
                shot.evidence,
                shot.subject,
                shot.motion
            ));
            out.push_str(&format!(
                "  - cadrage : {} · caméra : {} · rôle : {} · transition : {} · texte : {} · sons : {}\n",
                shot.framing,
                shot.camera,
                shot.role,
                shot.transition,
                shot.on_screen_text.join(" / "),
                shot.sounds.join(" / ")
            ));
            if let Some(finding) = &shot.finding {
                out.push_str(&format!(
                    "  - **[{:?}]** {} → **{}** (`{}`) · critère : {}\n",
                    finding.severity, finding.why, finding.change, finding.tool, finding.acceptance
                ));
            }
        }
        out.push('\n');
    }

    let mut details = String::new();
    push_text(&mut details, "Voix", &report.audio.voice_pacing_notes);
    push_list(&mut details, "Musique", &report.audio.music_cues);
    push_list(&mut details, "Effets sonores", &report.audio.sfx_cues);
    push_text(&mut details, "Polices", &report.style.fonts_impression);
    push_list(&mut details, "Palette", &report.style.palette);
    push_text(&mut details, "Densité", &report.style.density);
    push_text(&mut details, "Point d'attention", &report.style.focal_point_discipline);
    push_list(&mut details, "Boucles ouvertes", &report.retention.open_loops);
    push_list(&mut details, "Boucles refermées", &report.retention.closed_loops);
    push_list(&mut details, "Relances", &report.retention.rehooks);
    push_list(&mut details, "Moments faibles", &report.retention.weak_moments);
    if let Some(notes) = &report.vertical_notes {
        push_text(&mut details, "Cadrage vertical", &notes.framing_vertical);
        push_text(&mut details, "Zones masquées", &notes.masked_safe_zones);
        push_text(&mut details, "Première seconde", &notes.first_second_hook);
        push_text(&mut details, "Boucle de fin", &notes.ending_loop);
    }
    if !details.is_empty() {
        out.push_str(&format!("## Son, style et rétention\n{details}\n"));
    }

    if !report.surpass_entries.is_empty() {
        out.push_str("## Matrice de Surpassement (Inspiration sans clonage)\n");
        for item in &report.surpass_entries {
            out.push_str(&format!(
                "- **{}** ({} @ {}s) : retient car *{}* · faiblesse : *{}* · notre version : **{}** (`{}`)\n",
                item.mechanism,
                item.source_creator,
                item.timecode_sec,
                item.why_it_retains,
                item.weakness_to_beat,
                item.our_upgrade,
                item.local_tool
            ));
        }
        out.push('\n');
    }

    if !report.corrections.is_empty() {
        out.push_str(&format!("## Corrections ({})\n", report.corrections.len()));
        for corr in &report.corrections {
            out.push_str(&format!(
                "- **[{:?}] {:.1}s–{:.1}s** : {} → **{}** (`{}`) · critère : {}\n",
                corr.severity,
                corr.start_ms as f64 / 1_000.0,
                corr.end_ms as f64 / 1_000.0,
                corr.observation,
                corr.exact_change,
                corr.tool,
                corr.acceptance
            ));
        }
        out.push('\n');
    }

    if !report.unknowns.is_empty() {
        out.push_str("## Inconnues déclarées\n");
        for u in &report.unknowns {
            out.push_str(&format!("- **{}** : {}\n", u.topic, u.reason));
        }
        out.push('\n');
    }

    out
}

fn push_text(out: &mut String, label: &str, text: &str) {
    if !text.trim().is_empty() {
        out.push_str(&format!("- **{label} :** {text}\n"));
    }
}

fn push_list(out: &mut String, label: &str, items: &[String]) {
    push_text(out, label, &items.join(" · "));
}
