use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::animation::{CompositionKeyframe, validate_keyframes};
use super::store::Version;

pub const COMPOSITION_SCHEMA_VERSION: u32 = 11;
pub const MAX_COMPOSITION_DURATION_US: i64 = 6 * 60 * 60 * 1_000_000;
pub const MIN_VIDEO_PLAYBACK_RATE: f64 = 0.25;
pub const MAX_VIDEO_PLAYBACK_RATE: f64 = 4.0;
pub(super) const MAX_CLIPS: usize = 10_000;
pub const MAX_COMPOSITION_TRACKS: usize = 32;
const MAX_COMPOSITION_SEQUENCES: usize = 1_000;
pub const DEFAULT_TRACK_ID: &str = "track-1";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompositionAssetKind {
    Image,
    Video,
    Audio,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompositionTrack {
    pub track_id: String,
    pub name: String,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "track_visible_by_default")]
    pub visible: bool,
    #[serde(default)]
    pub muted: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct TimelineMarker {
    pub marker_id: String,
    pub time_us: i64,
    pub label: String,
}

/// A durable narrative ordering over existing clip occurrences.
///
/// Sequence edits keep this order synchronized with contiguous timeline
/// placement. Existing compositions migrate with no inferred sequences because
/// their clip placement alone cannot establish narrative membership safely.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompositionSequence {
    pub sequence_id: String,
    pub name: String,
    #[serde(default)]
    pub clip_ids: Vec<String>,
}

/// A declarative template remains a normal set of native timeline clips.
/// This record only keeps the macro-level editing state for those clips.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TemplateInstanceMetadata {
    pub instance_id: String,
    pub template_id: String,
    pub template_version: u32,
    pub category: String,
    pub master_clip_id: String,
    pub member_clip_ids: Vec<String>,
    #[serde(default)]
    pub role_clip_ids: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub track_ids: BTreeMap<String, String>,
    #[serde(default)]
    pub parameters: BTreeMap<String, serde_json::Value>,
    pub start_us: i64,
    pub duration_us: i64,
    #[serde(default = "template_instance_collapsed_by_default")]
    pub is_collapsed: bool,
}

fn template_instance_collapsed_by_default() -> bool {
    true
}

fn track_visible_by_default() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum CompositionRenderEngine {
    #[default]
    PixiWebcodecs,
    Hyperframes,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum CompositionAspectRatio {
    #[default]
    #[serde(rename = "16:9", alias = "landscape")]
    Landscape16x9,
    #[serde(rename = "9:16", alias = "portrait")]
    Portrait9x16,
}

impl CompositionAspectRatio {
    pub const ALL: [Self; 2] = [Self::Landscape16x9, Self::Portrait9x16];

    pub fn supports_quiz_layout(width: u32, height: u32) -> bool {
        Self::from_dimensions(width, height).is_some()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Landscape16x9 => "16:9 · Paysage",
            Self::Portrait9x16 => "9:16 · Vertical",
        }
    }

    pub fn matches_dimensions(self, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        match self {
            Self::Landscape16x9 => u64::from(width) * 9 == u64::from(height) * 16,
            Self::Portrait9x16 => u64::from(width) * 16 == u64::from(height) * 9,
        }
    }

    pub fn from_dimensions(width: u32, height: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|aspect_ratio| aspect_ratio.matches_dimensions(width, height))
    }

    /// Keeps a matching even resolution. Otherwise, derive exact even dimensions
    /// at the nearest supported long edge and target ratio.
    pub fn dimensions_for(self, width: u32, height: u32) -> (u32, u32) {
        const MIN_LONG_EDGE: u32 = 640;
        const MAX_LONG_EDGE: u32 = 3840;
        if width >= 360
            && height >= 360
            && width <= MAX_LONG_EDGE
            && height <= MAX_LONG_EDGE
            && width % 2 == 0
            && height % 2 == 0
            && self.matches_dimensions(width, height)
        {
            return (width, height);
        }
        let requested_long_edge = width.max(height).clamp(MIN_LONG_EDGE, MAX_LONG_EDGE);
        let ratio_units = ((requested_long_edge + 16) / 32).clamp(20, 120);
        let long_edge = ratio_units * 32;
        let short_edge = ratio_units * 18;
        match self {
            Self::Landscape16x9 => (long_edge, short_edge),
            Self::Portrait9x16 => (short_edge, long_edge),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MediaFitMode {
    #[default]
    Contain,
    Cover,
}

impl MediaFitMode {
    pub const ALL: [Self; 2] = [Self::Contain, Self::Cover];

    pub fn label(self) -> &'static str {
        match self {
            Self::Contain => "Ajuster",
            Self::Cover => "Remplir",
        }
    }
}

impl CompositionRenderEngine {
    pub const ALL: [Self; 2] = [Self::PixiWebcodecs, Self::Hyperframes];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PixiWebcodecs => "pixi_webcodecs",
            Self::Hyperframes => "hyperframes",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PixiWebcodecs => "PixiJS / WebGL 2 / WebCodecs",
            Self::Hyperframes => "HyperFrames",
        }
    }

    #[cfg(test)]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|engine| engine.as_str() == value)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CompositionAsset {
    pub asset_id: String,
    pub kind: CompositionAssetKind,
    pub name: String,
    pub path: String,
    pub sha256: String,
    pub duration_us: i64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps_num: u32,
    #[serde(default = "one")]
    pub fps_den: u32,
    #[serde(default)]
    pub waveform_path: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CompositionAssetMediaMetadata {
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VideoClip {
    pub clip_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub source_in_us: i64,
    pub duration_us: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ImageClip {
    pub clip_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    /// Optional storyboard identity for an image occurrence projected from a design frame.
    #[serde(default)]
    pub design_frame_id: Option<String>,
    /// Optional scene identity, used to group frame timing with its narration.
    #[serde(default)]
    pub scene_id: Option<String>,
    /// True while timing is still owned by the automatic scene layout.
    #[serde(default)]
    pub auto_timing: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CompositionClipEffectKind {
    Grayscale,
    Sepia,
    GaussianBlur,
}

impl CompositionClipEffectKind {
    pub const ALL: [Self; 3] = [Self::Grayscale, Self::Sepia, Self::GaussianBlur];

    pub fn label(self) -> &'static str {
        match self {
            Self::Grayscale => "Noir et blanc",
            Self::Sepia => "Sépia",
            Self::GaussianBlur => "Flou gaussien",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::Grayscale | Self::Sepia => "Couleur",
            Self::GaussianBlur => "Flou",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Grayscale => "Retire la couleur du plan.",
            Self::Sepia => "Applique une teinte chaude au plan.",
            Self::GaussianBlur => "Adoucit l’image avec un flou uniforme.",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CompositionClipEffect {
    pub effect_id: String,
    pub kind: CompositionClipEffectKind,
    pub intensity: f32,
    #[serde(default = "clip_effect_enabled_by_default")]
    pub enabled: bool,
}

fn clip_effect_enabled_by_default() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextClip {
    pub clip_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub text: String,
    pub font_size_px: f32,
    pub color_hex: String,
    pub x_percent: f32,
    pub y_percent: f32,
    pub alignment: TextAlignment,
    pub bold: bool,
    /// Optional card styling for native text layers. Missing values preserve the legacy plain-text appearance.
    #[serde(default)]
    pub box_style: Option<TextClipBoxStyle>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TextClipBoxStyle {
    pub width_percent: Option<f32>,
    pub height_percent: Option<f32>,
    pub background_color_hex: Option<String>,
    pub border_color_hex: Option<String>,
    pub border_width_px: Option<f32>,
    pub corner_radius_px: Option<f32>,
    pub padding_x_px: Option<f32>,
    pub padding_y_px: Option<f32>,
    /// Optional native CSS-style flag primitive used by exploded quiz layers.
    pub procedural_flag_pattern: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
/// Legacy quiz payload kept so existing compositions can still be opened.
/// New template insertion writes ordinary native clips and template metadata.
pub struct QuizClip {
    pub clip_id: String,
    #[serde(default)]
    pub track_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub draft: crate::quiz_video::Draft,
    #[serde(default)]
    pub background_color: String,
    #[serde(default)]
    pub accent_color: String,
    #[serde(default)]
    pub secondary_color: String,
    #[serde(default)]
    pub clue_asset_id: Option<String>,
    #[serde(default)]
    pub cta_text: String,
    #[serde(default)]
    pub customized: bool,
}

impl QuizClip {
    pub fn from_draft(
        clip_id: String,
        track_id: String,
        start_us: i64,
        draft: crate::quiz_video::Draft,
    ) -> Self {
        let template = draft.template();
        let duration_seconds = draft.duration_seconds.clamp(
            crate::quiz_video::MIN_DURATION_SECONDS,
            crate::quiz_video::MAX_DURATION_SECONDS,
        );
        let mut draft = draft;
        draft.duration_seconds = duration_seconds;
        Self {
            clip_id,
            track_id,
            start_us,
            duration_us: i64::from(duration_seconds) * 1_000_000,
            background_color: template.background_color.to_owned(),
            accent_color: template.accent_color.to_owned(),
            secondary_color: template.secondary_color.to_owned(),
            clue_asset_id: None,
            cta_text: "Tu avais bon ? Commente A, B ou C".to_owned(),
            customized: false,
            draft,
        }
    }

    pub fn set_duration_seconds(&mut self, requested_seconds: u32) {
        let seconds = requested_seconds.clamp(
            crate::quiz_video::MIN_DURATION_SECONDS,
            crate::quiz_video::MAX_DURATION_SECONDS,
        );
        self.draft.duration_seconds = seconds;
        self.duration_us = i64::from(seconds) * 1_000_000;
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioClipKind {
    Voiceover,
    Music,
    Effect,
}

impl AudioClipKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Voiceover => "Voix off",
            Self::Music => "Musique",
            Self::Effect => "Effet sonore",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VoiceoverCandidateStatus {
    Candidate,
    Validated,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VoiceoverProvider {
    EdgeTts,
    Gemini,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VoiceoverGenerationMetadata {
    pub status: VoiceoverCandidateStatus,
    pub provider: VoiceoverProvider,
    pub source_text: String,
    pub voice: String,
    #[serde(default)]
    pub language: String,
    pub take: u32,
    pub generation_id: String,
    #[serde(default)]
    pub settings: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioClip {
    pub clip_id: String,
    pub asset_id: String,
    #[serde(default)]
    pub track_id: String,
    pub kind: AudioClipKind,
    pub start_us: i64,
    pub source_in_us: i64,
    pub duration_us: i64,
    pub gain: f32,
    pub fade_in_us: i64,
    pub fade_out_us: i64,
    #[serde(default)]
    pub narration_text: String,
    #[serde(default)]
    pub voiceover_generation: Option<VoiceoverGenerationMetadata>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Composition {
    pub schema_version: u32,
    pub composition_id: String,
    pub project_id: String,
    pub revision: u64,
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub aspect_ratio: Option<CompositionAspectRatio>,
    pub fps_num: u32,
    pub fps_den: u32,
    #[serde(default)]
    pub render_engine: CompositionRenderEngine,
    pub assets: Vec<CompositionAsset>,
    #[serde(default)]
    pub tracks: Vec<CompositionTrack>,
    /// Timeline annotations remain independent from clip selection and persist with the edit.
    #[serde(default)]
    pub timeline_markers: Vec<TimelineMarker>,
    /// Explicit narrative orders; legacy compositions default to none.
    #[serde(default)]
    pub sequences: Vec<CompositionSequence>,
    #[serde(default)]
    pub linked_clip_groups: Vec<Vec<String>>,
    /// Macro metadata for groups that are still represented by native clips.
    #[serde(default)]
    pub template_instances: Vec<TemplateInstanceMetadata>,
    #[serde(default)]
    pub video_playback_rates: BTreeMap<String, f64>,
    /// Per-clip framing overrides; a missing entry keeps the legacy `contain` behavior.
    #[serde(default)]
    pub video_fit_modes: BTreeMap<String, MediaFitMode>,
    /// Video occurrences whose embedded source audio is silenced.
    /// Missing values preserve the legacy behavior (source audio enabled).
    #[serde(default)]
    pub source_audio_muted_clip_ids: BTreeSet<String>,
    /// Non-destructive image effects attached to video and still-image clips.
    #[serde(default)]
    pub clip_effects: BTreeMap<String, Vec<CompositionClipEffect>>,
    pub video_clips: Vec<VideoClip>,
    #[serde(default)]
    pub image_clips: Vec<ImageClip>,
    pub text_clips: Vec<TextClip>,
    #[serde(default)]
    /// Legacy QuizClip occurrences; new templates do not write this collection.
    pub quiz_clips: Vec<QuizClip>,
    pub audio_clips: Vec<AudioClip>,
    #[serde(default)]
    pub keyframes: Vec<CompositionKeyframe>,
    #[serde(default)]
    pub text_audio: super::TextAudioStudio,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl Composition {
    pub fn clip_exists(&self, clip_id: &str) -> bool {
        self.video_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.image_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.text_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.quiz_clips.iter().any(|clip| clip.clip_id == clip_id)
            || self.audio_clips.iter().any(|clip| clip.clip_id == clip_id)
    }

    pub(crate) fn clip_timing_on_track<'a>(&'a self, clip_id: &str) -> Option<(i64, i64, &'a str)> {
        self.video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| (clip.start_us, clip.duration_us, clip.track_id.as_str()))
            .or_else(|| {
                self.image_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, clip.duration_us, clip.track_id.as_str()))
            })
            .or_else(|| {
                self.text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, clip.duration_us, clip.track_id.as_str()))
            })
            .or_else(|| {
                self.audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| {
                        (
                            self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                            clip.duration_us,
                            clip.track_id.as_str(),
                        )
                    })
            })
            .or_else(|| {
                self.quiz_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, clip.duration_us, clip.track_id.as_str()))
            })
    }

    /// Validates sequence identities and their non-owning clip references.
    pub(crate) fn validate_sequences(&self) -> Result<(), String> {
        self.validate_sequences_ignoring_clip(None)
    }

    /// The add operation may ignore the unsequenced clip it is about to append.
    pub(crate) fn validate_sequences_ignoring_clip(
        &self,
        ignored_nonmember_clip_id: Option<&str>,
    ) -> Result<(), String> {
        if self.sequences.len() > MAX_COMPOSITION_SEQUENCES {
            return Err(format!(
                "Une composition ne peut pas dépasser {MAX_COMPOSITION_SEQUENCES} séquences narratives."
            ));
        }

        let mut sequence_ids = HashSet::with_capacity(self.sequences.len());
        let mut member_clip_ids = HashSet::new();
        let mut total_members = 0_usize;
        let mut clip_layouts = HashMap::with_capacity(
            self.video_clips.len()
                + self.image_clips.len()
                + self.text_clips.len()
                + self.quiz_clips.len()
                + self.audio_clips.len(),
        );
        for clip in &self.video_clips {
            clip_layouts.insert(
                clip.clip_id.as_str(),
                (clip.start_us, clip.duration_us, clip.track_id.as_str()),
            );
        }
        for clip in &self.image_clips {
            clip_layouts.insert(
                clip.clip_id.as_str(),
                (clip.start_us, clip.duration_us, clip.track_id.as_str()),
            );
        }
        for clip in &self.text_clips {
            clip_layouts.insert(
                clip.clip_id.as_str(),
                (clip.start_us, clip.duration_us, clip.track_id.as_str()),
            );
        }
        for clip in &self.quiz_clips {
            clip_layouts.insert(
                clip.clip_id.as_str(),
                (clip.start_us, clip.duration_us, clip.track_id.as_str()),
            );
        }
        for clip in &self.audio_clips {
            clip_layouts.insert(
                clip.clip_id.as_str(),
                (
                    self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                    clip.duration_us,
                    clip.track_id.as_str(),
                ),
            );
        }
        for sequence in &self.sequences {
            if sequence.sequence_id.trim().is_empty()
                || !sequence_ids.insert(sequence.sequence_id.as_str())
            {
                return Err("Chaque séquence doit conserver un identifiant unique.".into());
            }
            if sequence.name.trim().is_empty() || sequence.name.len() > 200 {
                return Err("Le nom d’une séquence doit contenir de 1 à 200 caractères.".into());
            }
            if sequence.clip_ids.len() > MAX_CLIPS {
                return Err("Une séquence dépasse la limite de 10 000 clips.".into());
            }
            total_members = total_members.saturating_add(sequence.clip_ids.len());
            if total_members > MAX_CLIPS {
                return Err(
                    "Les séquences dépassent la limite de 10 000 références de clip.".into(),
                );
            }
            let mut local_members = HashSet::with_capacity(sequence.clip_ids.len());
            let mut previous_end_us = None;
            let mut member_intervals_by_track: HashMap<&str, Vec<(i64, i64)>> = HashMap::new();
            for clip_id in &sequence.clip_ids {
                if clip_id.trim().is_empty() {
                    return Err(
                        "Une séquence ne peut pas contenir un identifiant de clip vide.".into(),
                    );
                }
                if !self.clip_exists(clip_id) {
                    return Err("Une séquence référence un clip absent de la composition.".into());
                }
                if self.audio_clips.iter().any(|clip| {
                    clip.clip_id == *clip_id
                        && self.text_audio.audio.iter().any(|treatment| {
                            treatment.clip_id == *clip_id && treatment.anchor.is_some()
                        })
                }) {
                    return Err(
                        "Un clip audio ancré à un passage ou un mot ne peut pas entrer dans une séquence narrative.".into(),
                    );
                }
                let (start_us, duration_us, track_id) = clip_layouts
                    .get(clip_id.as_str())
                    .copied()
                    .ok_or("Une séquence référence un clip absent de la composition.")?;
                if let Some(expected_start_us) = previous_end_us
                    && expected_start_us != start_us
                {
                    return Err("Les clips d’une séquence doivent rester contigus dans leur ordre narratif.".into());
                }
                previous_end_us = Some(start_us.saturating_add(duration_us));
                member_intervals_by_track
                    .entry(track_id)
                    .or_default()
                    .push((start_us, start_us.saturating_add(duration_us)));
                local_members.insert(clip_id.as_str());
                if !member_clip_ids.insert(clip_id.as_str()) {
                    return Err(
                        "Un clip ne peut apparaître qu’une fois dans les séquences narratives."
                            .into(),
                    );
                }
            }
            for (&member_track_id, member_intervals) in &member_intervals_by_track {
                for (other_clip_id, (other_start_us, other_duration_us, other_track_id)) in
                    &clip_layouts
                {
                    if local_members.contains(other_clip_id)
                        || *other_track_id != member_track_id
                        || ignored_nonmember_clip_id
                            .is_some_and(|ignored| ignored == *other_clip_id)
                        || self.linked_clip_groups.iter().any(|group| {
                            group
                                .iter()
                                .any(|member| local_members.contains(member.as_str()))
                                && group.iter().any(|member| member.as_str() == *other_clip_id)
                        })
                    {
                        continue;
                    }
                    let other_end_us = other_start_us.saturating_add(*other_duration_us);
                    if member_intervals.iter().any(|(start_us, end_us)| {
                        *start_us < other_end_us && *end_us > *other_start_us
                    }) {
                        return Err(
                            "Une séquence entre en collision avec un clip extérieur sur le même calque."
                                .into(),
                        );
                    }
                }
            }
        }
        for group in &self.linked_clip_groups {
            let sequence_count = self
                .sequences
                .iter()
                .filter(|sequence| {
                    group
                        .iter()
                        .any(|clip_id| sequence.clip_ids.contains(clip_id))
                })
                .count();
            if sequence_count > 1 {
                return Err(
                    "Un groupe lié ne peut pas relier plusieurs séquences narratives.".into(),
                );
            }
            if sequence_count == 1
                && group.iter().any(|clip_id| {
                    self.audio_clips.iter().any(|clip| {
                        clip.clip_id == *clip_id
                            && self.text_audio.audio.iter().any(|treatment| {
                                treatment.clip_id == *clip_id && treatment.anchor.is_some()
                            })
                    })
                })
            {
                return Err(
                    "Un audio ancré à un passage ne peut pas suivre automatiquement une séquence narrative.".into(),
                );
            }
        }
        Ok(())
    }

    fn validate_template_instances(&self) -> Result<(), String> {
        if self.template_instances.len() > MAX_CLIPS {
            return Err("Une composition dépasse la limite de macros de templates.".into());
        }
        let mut instance_ids = HashSet::with_capacity(self.template_instances.len());
        let mut owned_clips = HashSet::new();
        for instance in &self.template_instances {
            if instance.instance_id.trim().is_empty()
                || instance.instance_id.len() > 120
                || !instance_ids.insert(instance.instance_id.as_str())
                || instance.template_id.trim().is_empty()
                || instance.template_id.len() > 120
                || instance.template_version == 0
                || instance.category.trim().is_empty()
                || instance.category.len() > 80
            {
                return Err("Les métadonnées d’un template sont invalides.".into());
            }
            if instance.member_clip_ids.len() < 2
                || instance.member_clip_ids.len() > MAX_CLIPS
                || !instance.member_clip_ids.contains(&instance.master_clip_id)
                || instance.member_clip_ids.iter().any(|clip_id| {
                    !self.clip_exists(clip_id)
                        || self.quiz_clips.iter().any(|clip| clip.clip_id == *clip_id)
                        || !owned_clips.insert(clip_id)
                })
            {
                return Err(
                    "Un template doit référencer des clips natifs existants et uniques.".into(),
                );
            }
            if instance.start_us < 0
                || instance.duration_us <= 0
                || instance.start_us.saturating_add(instance.duration_us)
                    > MAX_COMPOSITION_DURATION_US
            {
                return Err("Les bornes temporelles d’un template sont invalides.".into());
            }
            let group = self.linked_clip_group(&instance.master_clip_id);
            if !group.is_some_and(|group| {
                instance
                    .member_clip_ids
                    .iter()
                    .all(|member| group.iter().any(|group_member| group_member == member))
            }) {
                return Err(
                    "Les calques d’un template doivent rester dans leur groupe lié.".into(),
                );
            }
            if instance
                .track_ids
                .values()
                .any(|track_id| self.track_index(track_id).is_none())
            {
                return Err("Un template référence une piste qui n’existe plus.".into());
            }
            let mut mapped_clip_ids = HashSet::new();
            if instance.role_clip_ids.is_empty()
                || instance.role_clip_ids.iter().any(|(role, clip_ids)| {
                    role.trim().is_empty()
                        || clip_ids.is_empty()
                        || clip_ids.iter().any(|clip_id| {
                            !instance.member_clip_ids.contains(clip_id)
                                || !mapped_clip_ids.insert(clip_id.as_str())
                        })
                })
                || mapped_clip_ids.len() != instance.member_clip_ids.len()
            {
                return Err("La correspondance des rôles d’un template est invalide.".into());
            }
        }
        Ok(())
    }

    pub fn linked_clip_group(&self, clip_id: &str) -> Option<&[String]> {
        self.linked_clip_groups
            .iter()
            .find(|group| group.iter().any(|member| member == clip_id))
            .map(Vec::as_slice)
    }

    pub fn link_clips(&mut self, first_id: &str, second_id: &str) -> Result<(), String> {
        if first_id == second_id {
            return Err("Choisis deux clips différents pour les lier.".into());
        }
        if !self.clip_exists(first_id) || !self.clip_exists(second_id) {
            return Err("Un des clips à lier n’existe plus dans ce montage.".into());
        }
        let mut combined = HashSet::from([first_id.to_owned(), second_id.to_owned()]);
        loop {
            let previous_len = combined.len();
            for group in &self.linked_clip_groups {
                if group.iter().any(|member| combined.contains(member)) {
                    combined.extend(group.iter().cloned());
                }
            }
            if combined.len() == previous_len {
                break;
            }
        }
        let linked_sequence_count = self
            .sequences
            .iter()
            .filter(|sequence| {
                combined
                    .iter()
                    .any(|clip_id| sequence.clip_ids.contains(clip_id))
            })
            .count();
        if linked_sequence_count > 1 {
            return Err("Un groupe lié ne peut pas relier plusieurs séquences narratives.".into());
        }
        if linked_sequence_count == 1
            && combined.iter().any(|clip_id| {
                self.audio_clips.iter().any(|clip| {
                    clip.clip_id == *clip_id
                        && self.text_audio.audio.iter().any(|treatment| {
                            treatment.clip_id == *clip_id && treatment.anchor.is_some()
                        })
                })
            })
        {
            return Err(
                "Un audio ancré à un passage ne peut pas suivre automatiquement une séquence narrative.".into(),
            );
        }
        self.linked_clip_groups.retain(|group| {
            if group.iter().any(|member| combined.contains(member)) {
                false
            } else {
                true
            }
        });
        let mut group = combined.into_iter().collect::<Vec<_>>();
        group.sort();
        self.linked_clip_groups.push(group);
        self.normalize_linked_clip_groups();
        Ok(())
    }

    pub fn link_clip_group(&mut self, ids: Vec<String>) -> Result<(), String> {
        if ids.len() < 2 {
            return Err("Un groupe lié doit contenir au moins deux clips.".into());
        }
        let unique_ids = ids.iter().collect::<HashSet<_>>();
        if unique_ids.len() != ids.len() {
            return Err("Un groupe lié ne peut pas contenir deux fois le même clip.".into());
        }
        if ids.iter().any(|clip_id| !self.clip_exists(clip_id)) {
            return Err("Un des clips du groupe n’existe plus dans ce montage.".into());
        }
        let mut candidate = self.clone();
        for clip_id in &ids[1..] {
            candidate.link_clips(&ids[0], clip_id)?;
        }
        self.linked_clip_groups = candidate.linked_clip_groups;
        Ok(())
    }

    pub fn unlink_clip(&mut self, clip_id: &str) -> bool {
        let Some(group) = self
            .linked_clip_groups
            .iter_mut()
            .find(|group| group.iter().any(|member| member == clip_id))
        else {
            return false;
        };
        group.retain(|member| member != clip_id);
        self.normalize_linked_clip_groups();
        true
    }

    pub fn attach_split_clip_to_linked_group(&mut self, original_id: &str, split_id: &str) {
        if let Some(group) = self
            .linked_clip_groups
            .iter_mut()
            .find(|group| group.iter().any(|member| member == original_id))
        {
            group.push(split_id.to_owned());
        }
        for instance in &mut self.template_instances {
            if instance.member_clip_ids.contains(&original_id.to_owned())
                && !instance.member_clip_ids.contains(&split_id.to_owned())
                && let Some(member_index) = instance
                    .member_clip_ids
                    .iter()
                    .position(|member| member == original_id)
            {
                instance
                    .member_clip_ids
                    .insert(member_index + 1, split_id.to_owned());
                for role_clip_ids in instance.role_clip_ids.values_mut() {
                    if let Some(role_index) = role_clip_ids
                        .iter()
                        .position(|member| member == original_id)
                    {
                        role_clip_ids.insert(role_index + 1, split_id.to_owned());
                        break;
                    }
                }
            }
        }
        self.normalize_linked_clip_groups();
    }

    pub fn normalize_linked_clip_groups(&mut self) {
        let mut groups: Vec<HashSet<String>> = Vec::new();
        for members in std::mem::take(&mut self.linked_clip_groups) {
            let mut merged = members
                .into_iter()
                .filter(|member| self.clip_exists(member))
                .collect::<HashSet<_>>();
            if merged.len() < 2 {
                continue;
            }
            let mut index = 0;
            while index < groups.len() {
                if groups[index].iter().any(|member| merged.contains(member)) {
                    merged.extend(groups.remove(index));
                } else {
                    index += 1;
                }
            }
            groups.push(merged);
        }
        self.linked_clip_groups = groups
            .into_iter()
            .map(|group| {
                let mut members = group.into_iter().collect::<Vec<_>>();
                members.sort();
                members
            })
            .collect();
        self.linked_clip_groups
            .sort_by(|left, right| left[0].cmp(&right[0]));

        let instances = std::mem::take(&mut self.template_instances);
        let normalized_instances = instances
            .into_iter()
            .filter_map(|mut instance| {
                let members_exist = instance
                    .member_clip_ids
                    .iter()
                    .all(|member| self.clip_exists(member));
                let group_is_intact = self.linked_clip_groups.iter().any(|group| {
                    group
                        .iter()
                        .any(|member| member == &instance.master_clip_id)
                        && instance
                            .member_clip_ids
                            .iter()
                            .all(|member| group.contains(member))
                });
                if !members_exist || !group_is_intact {
                    return None;
                }
                let timing_bounds = instance
                    .member_clip_ids
                    .iter()
                    .filter_map(|member| {
                        self.clip_timing_on_track(member)
                            .map(|(start_us, duration_us, _)| {
                                (start_us, start_us.saturating_add(duration_us))
                            })
                    })
                    .fold(None, |bounds: Option<(i64, i64)>, (start_us, end_us)| {
                        Some(bounds.map_or((start_us, end_us), |(start, end)| {
                            (start.min(start_us), end.max(end_us))
                        }))
                    });
                let (start_us, end_us) = timing_bounds?;
                instance.start_us = start_us;
                instance.duration_us = end_us.saturating_sub(start_us);
                instance
                    .track_ids
                    .retain(|_, track_id| self.track_index(track_id).is_some());
                Some(instance)
            })
            .collect();
        self.template_instances = normalized_instances;
    }

    pub fn blank(project_id: &str, name: &str) -> Self {
        let now = now_ms();
        Self {
            schema_version: COMPOSITION_SCHEMA_VERSION,
            composition_id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
            revision: 0,
            name: name.to_owned(),
            width: 1920,
            height: 1080,
            aspect_ratio: None,
            fps_num: 30,
            fps_den: 1,
            render_engine: CompositionRenderEngine::default(),
            assets: Vec::new(),
            tracks: vec![CompositionTrack {
                track_id: DEFAULT_TRACK_ID.into(),
                name: "Piste 1".into(),
                locked: false,
                visible: true,
                muted: false,
            }],
            timeline_markers: Vec::new(),
            sequences: Vec::new(),
            linked_clip_groups: Vec::new(),
            template_instances: Vec::new(),
            video_playback_rates: BTreeMap::new(),
            video_fit_modes: BTreeMap::new(),
            source_audio_muted_clip_ids: BTreeSet::new(),
            clip_effects: BTreeMap::new(),
            video_clips: Vec::new(),
            image_clips: Vec::new(),
            text_clips: Vec::new(),
            quiz_clips: Vec::new(),
            audio_clips: Vec::new(),
            keyframes: Vec::new(),
            text_audio: super::TextAudioStudio::default(),
            created_at_ms: now,
            updated_at_ms: now,
        }
    }

    pub fn from_version(project_id: &str, version: &Version) -> Self {
        let mut composition = Self::blank(project_id, "Montage principal");
        let (width, height) = composition_canvas_size(version.width, version.height);
        let (fps_num, fps_den) = composition_frame_rate(version.fps_num, version.fps_den);
        let asset_id = uuid::Uuid::new_v4().to_string();
        composition.width = width;
        composition.height = height;
        composition.fps_num = fps_num;
        composition.fps_den = fps_den;
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Video,
            name: format!("Rendu source · v{}", version.version_number),
            path: version.storage_path.clone(),
            sha256: version.sha256.clone(),
            duration_us: version.duration_us,
            width: version.width,
            height: version.height,
            fps_num: version.fps_num,
            fps_den: version.fps_den.max(1),
            waveform_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: uuid::Uuid::new_v4().to_string(),
            asset_id,
            track_id: DEFAULT_TRACK_ID.into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: version.duration_us.max(1),
        });
        composition
    }

    pub fn blank_with_aspect_ratio(
        project_id: &str,
        name: &str,
        aspect_ratio: CompositionAspectRatio,
    ) -> Self {
        let mut composition = Self::blank(project_id, name);
        composition.set_aspect_ratio(aspect_ratio);
        composition
    }

    pub fn from_version_with_aspect_ratio(
        project_id: &str,
        version: &Version,
        aspect_ratio: CompositionAspectRatio,
        fit_mode: MediaFitMode,
    ) -> Self {
        let mut composition = Self::from_version(project_id, version);
        composition.set_aspect_ratio(aspect_ratio);
        if fit_mode != MediaFitMode::Contain
            && let Some(clip_id) = composition
                .video_clips
                .first()
                .map(|clip| clip.clip_id.clone())
        {
            composition.video_fit_modes.insert(clip_id, fit_mode);
        }
        composition
    }

    pub fn set_aspect_ratio(&mut self, aspect_ratio: CompositionAspectRatio) {
        (self.width, self.height) = aspect_ratio.dimensions_for(self.width, self.height);
        self.aspect_ratio = Some(aspect_ratio);
    }

    pub fn should_adopt_first_visual_media_canvas(&self) -> bool {
        self.aspect_ratio.is_none()
            && self.width == 1920
            && self.height == 1080
            && self.video_clips.is_empty()
            && self.image_clips.is_empty()
            && self.quiz_clips.is_empty()
    }

    pub fn video_fit_mode(&self, clip_id: &str) -> MediaFitMode {
        self.video_fit_modes
            .get(clip_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn set_video_fit_mode(
        &mut self,
        clip_id: &str,
        fit_mode: MediaFitMode,
    ) -> Result<(), String> {
        if !self.video_clips.iter().any(|clip| clip.clip_id == clip_id) {
            return Err("Le mode d’adaptation doit cibler un clip vidéo du montage.".into());
        }
        if fit_mode == MediaFitMode::Contain {
            self.video_fit_modes.remove(clip_id);
        } else {
            self.video_fit_modes.insert(clip_id.to_owned(), fit_mode);
        }
        Ok(())
    }

    pub fn migrate_legacy_schema(&mut self) -> Result<(), String> {
        let source_schema_version = self.schema_version;
        match self.schema_version {
            1 => {
                let mut tracks = Vec::new();
                let mut next_track_number = 1_usize;
                let mut add_legacy_track = |has_clips: bool| {
                    if !has_clips {
                        return None;
                    }
                    let track_id = format!("track-{next_track_number}");
                    tracks.push(CompositionTrack {
                        track_id: track_id.clone(),
                        name: format!("Piste {next_track_number}"),
                        locked: false,
                        visible: true,
                        muted: false,
                    });
                    next_track_number += 1;
                    Some(track_id)
                };
                let video_track = add_legacy_track(!self.video_clips.is_empty());
                let text_track = add_legacy_track(!self.text_clips.is_empty());
                let audio_track = add_legacy_track(!self.audio_clips.is_empty());
                drop(add_legacy_track);
                if tracks.is_empty() {
                    tracks.push(CompositionTrack {
                        track_id: DEFAULT_TRACK_ID.into(),
                        name: "Piste 1".into(),
                        locked: false,
                        visible: true,
                        muted: false,
                    });
                }
                if let Some(track_id) = video_track {
                    for clip in &mut self.video_clips {
                        clip.track_id = track_id.clone();
                    }
                }
                if let Some(track_id) = text_track {
                    for clip in &mut self.text_clips {
                        clip.track_id = track_id.clone();
                    }
                }
                if let Some(track_id) = audio_track {
                    for clip in &mut self.audio_clips {
                        clip.track_id = track_id.clone();
                    }
                }
                self.tracks = tracks;
                // No narrative order is inferred from legacy timeline positions.
                self.schema_version = COMPOSITION_SCHEMA_VERSION;
            }
            2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                // `sequences` defaults to empty during serde deserialization. Existing
                // overlaps, linked groups, and passage references are not enough to
                // infer a safe narrative ordering. Newer composition fields default
                // without changing existing dimensions or clip framing.
                self.schema_version = COMPOSITION_SCHEMA_VERSION;
            }
            COMPOSITION_SCHEMA_VERSION => {}
            _ => return Err("La version de cette composition n’est pas prise en charge.".into()),
        }
        if source_schema_version < COMPOSITION_SCHEMA_VERSION && self.aspect_ratio.is_none() {
            self.aspect_ratio = CompositionAspectRatio::from_dimensions(self.width, self.height);
        }
        Ok(())
    }

    pub fn add_track(&mut self) -> Option<String> {
        if self.tracks.len() >= MAX_COMPOSITION_TRACKS {
            return None;
        }
        let track_id = format!("track-{}", uuid::Uuid::new_v4());
        self.tracks.push(CompositionTrack {
            track_id: track_id.clone(),
            name: format!("Piste {}", self.tracks.len() + 1),
            locked: false,
            visible: true,
            muted: false,
        });
        Some(track_id)
    }

    pub fn track_index(&self, track_id: &str) -> Option<usize> {
        self.tracks
            .iter()
            .position(|track| track.track_id == track_id)
    }

    pub fn track_is_locked(&self, track_id: &str) -> bool {
        self.tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .is_some_and(|track| track.locked)
    }

    #[cfg(test)]
    pub fn track_is_visible(&self, track_id: &str) -> bool {
        self.tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .is_none_or(|track| track.visible)
    }

    #[cfg(test)]
    pub fn track_is_muted(&self, track_id: &str) -> bool {
        self.tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .is_some_and(|track| track.muted)
    }

    #[allow(dead_code)]
    pub fn track_has_clips(&self, track_id: &str) -> bool {
        self.video_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
            || self
                .image_clips
                .iter()
                .any(|clip| clip.track_id == track_id)
            || self.text_clips.iter().any(|clip| clip.track_id == track_id)
            || self.quiz_clips.iter().any(|clip| clip.track_id == track_id)
            || self
                .audio_clips
                .iter()
                .any(|clip| clip.track_id == track_id)
    }

    pub fn track_id_for_clip(&self, clip_id: &str) -> Option<&str> {
        self.video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| clip.track_id.as_str())
            .or_else(|| {
                self.image_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                self.text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                self.audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                self.quiz_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| clip.track_id.as_str())
            })
    }

    pub fn duration_us(&self) -> i64 {
        self.video_clips
            .iter()
            .map(|clip| clip.start_us.saturating_add(clip.duration_us))
            .chain(
                self.image_clips
                    .iter()
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                self.text_clips
                    .iter()
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                self.quiz_clips
                    .iter()
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(self.audio_clips.iter().map(|clip| {
                self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
                    .saturating_add(clip.duration_us)
            }))
            .chain(
                self.text_audio
                    .motion_elements
                    .iter()
                    .filter_map(|element| {
                        use super::creative_system::MotionAnchorKind;

                        let anchor = &element.anchor;
                        let anchor_end_us = match anchor.kind {
                            MotionAnchorKind::Clip => {
                                let clip_id = anchor.clip_id.as_deref()?;
                                self.video_clips
                                    .iter()
                                    .find(|clip| clip.clip_id == clip_id)
                                    .map(|clip| clip.start_us.saturating_add(clip.duration_us))
                                    .or_else(|| {
                                        self.image_clips
                                            .iter()
                                            .find(|clip| clip.clip_id == clip_id)
                                            .map(|clip| {
                                                clip.start_us.saturating_add(clip.duration_us)
                                            })
                                    })
                                    .or_else(|| {
                                        self.text_clips
                                            .iter()
                                            .find(|clip| clip.clip_id == clip_id)
                                            .map(|clip| {
                                                clip.start_us.saturating_add(clip.duration_us)
                                            })
                                    })
                                    .or_else(|| {
                                        self.quiz_clips
                                            .iter()
                                            .find(|clip| clip.clip_id == clip_id)
                                            .map(|clip| {
                                                clip.start_us.saturating_add(clip.duration_us)
                                            })
                                    })
                                    .or_else(|| {
                                        self.audio_clips
                                            .iter()
                                            .find(|clip| clip.clip_id == clip_id)
                                            .map(|clip| {
                                                self.effective_audio_clip_start_us(
                                                    &clip.clip_id,
                                                    clip.start_us,
                                                )
                                                .saturating_add(clip.duration_us)
                                            })
                                    })
                            }
                            MotionAnchorKind::Passage => {
                                anchor.passage_id.as_deref().and_then(|id| {
                                    self.text_audio
                                        .passages
                                        .iter()
                                        .find(|passage| passage.passage_id == id)
                                        .map(|passage| passage.end_us)
                                })
                            }
                            MotionAnchorKind::Token => anchor.token_id.as_deref().and_then(|id| {
                                self.text_audio
                                    .passages
                                    .iter()
                                    .flat_map(|passage| passage.tokens.iter())
                                    .find(|token| token.token_id == id)
                                    .map(|token| token.end_us)
                            }),
                            MotionAnchorKind::Time => anchor.end_us,
                        }?;
                        Some(anchor_end_us.saturating_add(anchor.offset_us).max(0))
                    }),
            )
            .max()
            .unwrap_or(0)
    }

    pub fn video_playback_rate(&self, clip_id: &str) -> f64 {
        self.video_playback_rates
            .get(clip_id)
            .copied()
            .unwrap_or(1.0)
    }

    pub fn source_audio_is_muted(&self, clip_id: &str) -> bool {
        self.source_audio_muted_clip_ids.contains(clip_id)
    }

    pub fn asset(&self, asset_id: &str) -> Option<&CompositionAsset> {
        self.assets.iter().find(|asset| asset.asset_id == asset_id)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != COMPOSITION_SCHEMA_VERSION {
            return Err("La version de cette composition n’est pas prise en charge.".into());
        }
        if self.project_id.trim().is_empty() || self.composition_id.trim().is_empty() {
            return Err(
                "L’identifiant du projet et celui de la composition sont obligatoires.".into(),
            );
        }
        if self.name.trim().is_empty() || self.name.len() > 200 {
            return Err("Le nom de composition doit contenir de 1 à 200 caractères.".into());
        }
        if self.width == 0 || self.height == 0 || self.width > 8192 || self.height > 8192 {
            return Err(
                "La composition doit utiliser une résolution comprise entre 1 et 8192 px.".into(),
            );
        }
        if self
            .aspect_ratio
            .is_some_and(|aspect_ratio| !aspect_ratio.matches_dimensions(self.width, self.height))
        {
            return Err(
                "Les dimensions ne correspondent pas au format de sortie sélectionné.".into(),
            );
        }
        if self.fps_num == 0 || self.fps_den == 0 || self.fps_num > self.fps_den.saturating_mul(120)
        {
            return Err("La cadence de la composition est invalide ou dépasse 120 i/s.".into());
        }
        if self.tracks.is_empty() || self.tracks.len() > MAX_COMPOSITION_TRACKS {
            return Err("La composition doit contenir entre une et 32 pistes.".into());
        }
        if self.timeline_markers.len() > MAX_CLIPS {
            return Err("La composition dépasse la limite de 10 000 marqueurs.".into());
        }
        let mut marker_ids = HashSet::with_capacity(self.timeline_markers.len());
        for marker in &self.timeline_markers {
            if marker.marker_id.trim().is_empty() || !marker_ids.insert(marker.marker_id.as_str()) {
                return Err("Chaque marqueur doit conserver un identifiant unique.".into());
            }
            if marker.time_us < 0 || marker.time_us > MAX_COMPOSITION_DURATION_US {
                return Err("La position d’un marqueur est invalide.".into());
            }
            if marker.label.trim().is_empty() || marker.label.len() > 120 {
                return Err("Le libellé d’un marqueur doit contenir de 1 à 120 caractères.".into());
            }
        }
        self.validate_sequences()?;
        self.validate_template_instances()?;
        if self.assets.len() > MAX_CLIPS
            || self.video_clips.len()
                + self.image_clips.len()
                + self.text_clips.len()
                + self.quiz_clips.len()
                + self.audio_clips.len()
                > MAX_CLIPS
        {
            return Err("La composition dépasse la limite de 10 000 éléments.".into());
        }

        let mut track_ids = HashSet::with_capacity(self.tracks.len());
        for track in &self.tracks {
            if track.track_id.trim().is_empty() || !track_ids.insert(track.track_id.as_str()) {
                return Err("Chaque piste doit conserver un identifiant unique.".into());
            }
            if track.name.trim().is_empty() || track.name.len() > 80 {
                return Err("Le nom d’une piste doit contenir de 1 à 80 caractères.".into());
            }
        }

        let mut asset_ids = HashSet::with_capacity(self.assets.len());
        for asset in &self.assets {
            if asset.asset_id.trim().is_empty() || !asset_ids.insert(asset.asset_id.as_str()) {
                return Err(
                    "Chaque média de la composition doit avoir un identifiant unique.".into(),
                );
            }
            if asset.name.trim().is_empty() || asset.path.trim().is_empty() {
                return Err("Chaque média doit conserver son nom et son chemin source.".into());
            }
            if asset.sha256.len() != 64
                || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(format!(
                    "L’empreinte du média « {} » est invalide.",
                    asset.name
                ));
            }
            if asset.duration_us <= 0 || asset.duration_us > MAX_COMPOSITION_DURATION_US {
                return Err(format!(
                    "La durée du média « {} » est invalide.",
                    asset.name
                ));
            }
            if asset.kind == CompositionAssetKind::Video
                && (asset.width == 0
                    || asset.height == 0
                    || asset.fps_num == 0
                    || asset.fps_den == 0)
            {
                return Err(format!(
                    "Les caractéristiques vidéo de « {} » sont incomplètes.",
                    asset.name
                ));
            }
            if asset.kind == CompositionAssetKind::Image && (asset.width == 0 || asset.height == 0)
            {
                return Err(format!(
                    "Les dimensions de l’image « {} » sont incomplètes.",
                    asset.name
                ));
            }
        }

        let mut clip_ids = HashSet::new();
        let mut design_frame_ids = HashSet::new();
        for (clip_id, rate) in &self.video_playback_rates {
            if !self.video_clips.iter().any(|clip| &clip.clip_id == clip_id) {
                return Err("Une vitesse de lecture pointe vers un clip vidéo absent.".into());
            }
            validate_video_playback_rate(*rate)?;
        }
        if self
            .video_fit_modes
            .keys()
            .any(|clip_id| !self.video_clips.iter().any(|clip| &clip.clip_id == clip_id))
        {
            return Err("Un mode d’adaptation pointe vers un clip vidéo absent.".into());
        }
        if self
            .source_audio_muted_clip_ids
            .iter()
            .any(|clip_id| !self.video_clips.iter().any(|clip| &clip.clip_id == clip_id))
        {
            return Err("Une sourdine audio pointe vers un clip vidéo absent.".into());
        }
        let visual_clip_ids = self
            .video_clips
            .iter()
            .map(|clip| clip.clip_id.as_str())
            .chain(self.image_clips.iter().map(|clip| clip.clip_id.as_str()))
            .collect::<HashSet<_>>();
        let mut effect_count = 0_usize;
        for (clip_id, effects) in &self.clip_effects {
            if !visual_clip_ids.contains(clip_id.as_str()) {
                return Err("Un effet pointe vers un clip vidéo ou image absent.".into());
            }
            if effects.len() > 16 {
                return Err("Un clip ne peut pas contenir plus de 16 effets.".into());
            }
            effect_count = effect_count.saturating_add(effects.len());
            if effect_count > MAX_CLIPS {
                return Err("La composition dépasse la limite de 10 000 effets vidéo.".into());
            }
            let mut effect_ids = HashSet::with_capacity(effects.len());
            let mut effect_kinds = HashSet::with_capacity(effects.len());
            for effect in effects {
                if effect.effect_id.trim().is_empty()
                    || !effect_ids.insert(effect.effect_id.as_str())
                {
                    return Err("Chaque effet d’un clip doit avoir un identifiant unique.".into());
                }
                if !effect_kinds.insert(effect.kind) {
                    return Err(
                        "Un clip ne peut pas contenir deux fois le même type d’effet.".into(),
                    );
                }
                if !effect.intensity.is_finite() || !(0.0..=1.0).contains(&effect.intensity) {
                    return Err(
                        "L’intensité d’un effet doit être comprise entre 0 et 100 %.".into(),
                    );
                }
            }
        }
        for clip in &self.video_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            check_range(clip.start_us, clip.source_in_us, clip.duration_us)?;
            let source_duration_us =
                scale_video_time_us(clip.duration_us, self.video_playback_rate(&clip.clip_id));
            check_asset(
                &self.assets,
                &clip.asset_id,
                CompositionAssetKind::Video,
                clip.source_in_us,
                source_duration_us,
            )?;
        }
        for clip in &self.image_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            if let Some(frame_id) = clip.design_frame_id.as_deref() {
                if frame_id.trim().is_empty() || !design_frame_ids.insert(frame_id) {
                    return Err(
                        "Chaque frame de conception ne peut pointer que vers un seul clip image par composition."
                            .into(),
                    );
                }
                if clip.duration_us < 10_000 {
                    return Err(
                        "Une frame liée doit durer au moins 10 ms pour rester synchronisée avec la planche."
                            .into(),
                    );
                }
            }
            if clip
                .scene_id
                .as_deref()
                .is_some_and(|scene_id| scene_id.trim().is_empty())
            {
                return Err("L’identifiant de scène d’un clip image ne peut pas être vide.".into());
            }
            if clip.start_us < 0
                || clip.duration_us <= 0
                || clip.start_us.saturating_add(clip.duration_us) > MAX_COMPOSITION_DURATION_US
            {
                return Err("Les bornes de durée de l’image sont invalides.".into());
            }
            check_asset(
                &self.assets,
                &clip.asset_id,
                CompositionAssetKind::Image,
                0,
                clip.duration_us,
            )?;
        }
        for clip in &self.text_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            if clip.start_us < 0
                || clip.duration_us <= 0
                || clip.start_us.saturating_add(clip.duration_us) > MAX_COMPOSITION_DURATION_US
            {
                return Err("Les bornes de durée du texte sont invalides.".into());
            }
            if clip.text.len() > 20_000 {
                return Err("Un texte de montage ne peut pas dépasser 20 000 caractères.".into());
            }
            if !clip.font_size_px.is_finite() || !(8.0..=512.0).contains(&clip.font_size_px) {
                return Err("La taille du texte doit être comprise entre 8 et 512 px.".into());
            }
            if !parse_color(&clip.color_hex).is_some() {
                return Err("La couleur du texte doit utiliser le format #RRGGBB.".into());
            }
            if !clip.x_percent.is_finite()
                || !clip.y_percent.is_finite()
                || !(0.0..=100.0).contains(&clip.x_percent)
                || !(0.0..=100.0).contains(&clip.y_percent)
            {
                return Err("La position du texte doit rester dans l’image.".into());
            }
            if let Some(style) = &clip.box_style {
                if style.width_percent.is_some_and(|value| {
                    !value.is_finite() || !(0.0..=100.0).contains(&value) || value == 0.0
                }) || style.height_percent.is_some_and(|value| {
                    !value.is_finite() || !(0.0..=100.0).contains(&value) || value == 0.0
                }) {
                    return Err("Les dimensions du cadre texte doivent être comprises entre 0 et 100 % et être positives.".into());
                }
                if style
                    .border_width_px
                    .is_some_and(|value| !value.is_finite() || !(0.0..=64.0).contains(&value))
                    || style
                        .corner_radius_px
                        .is_some_and(|value| !value.is_finite() || !(0.0..=512.0).contains(&value))
                    || style
                        .padding_x_px
                        .is_some_and(|value| !value.is_finite() || !(0.0..=512.0).contains(&value))
                    || style
                        .padding_y_px
                        .is_some_and(|value| !value.is_finite() || !(0.0..=512.0).contains(&value))
                {
                    return Err(
                        "Le cadre texte contient une bordure, un rayon ou un retrait invalide."
                            .into(),
                    );
                }
                for color in [
                    style.background_color_hex.as_deref(),
                    style.border_color_hex.as_deref(),
                ]
                .into_iter()
                .flatten()
                {
                    if parse_color(color).is_none() {
                        return Err(
                            "Les couleurs du cadre texte doivent utiliser le format #RRGGBB."
                                .into(),
                        );
                    }
                }
                if style
                    .procedural_flag_pattern
                    .as_deref()
                    .is_some_and(|pattern| !matches!(pattern, "ghana" | "senegal" | "nigeria"))
                {
                    return Err(
                        "Le motif du drapeau du cadre texte n’est pas pris en charge.".into(),
                    );
                }
            }
        }
        for clip in &self.quiz_clips {
            if !CompositionAspectRatio::supports_quiz_layout(self.width, self.height) {
                return Err(
                    "Un clip Quiz exige une composition au format 9:16 vertical ou 16:9 paysage."
                        .into(),
                );
            }
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            if clip.start_us < 0
                || clip.duration_us <= 0
                || clip.start_us.saturating_add(clip.duration_us) > MAX_COMPOSITION_DURATION_US
            {
                return Err("Les bornes de durée du quiz sont invalides.".into());
            }
            if !(crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS)
                .contains(&clip.draft.duration_seconds)
            {
                return Err("La durée du quiz doit être comprise entre 5 et 15 secondes.".into());
            }
            let expected_duration_us = i64::from(clip.draft.duration_seconds) * 1_000_000;
            if clip.duration_us != expected_duration_us {
                return Err(
                    "La durée du clip quiz doit correspondre à sa durée éditoriale.".into(),
                );
            }
            if clip.cta_text.chars().count() > 300 {
                return Err(
                    "L’appel à l’action du quiz dépasse sa limite de 300 caractères.".into(),
                );
            }
            for color in [
                clip.background_color.as_str(),
                clip.accent_color.as_str(),
                clip.secondary_color.as_str(),
            ] {
                if parse_color(color).is_none() {
                    return Err("Les couleurs du quiz doivent utiliser le format #RRGGBB.".into());
                }
            }
            if let Some(asset_id) = &clip.clue_asset_id {
                check_asset(
                    &self.assets,
                    asset_id,
                    CompositionAssetKind::Image,
                    0,
                    clip.duration_us,
                )?;
            }
        }
        for clip in &self.audio_clips {
            check_clip_id(&mut clip_ids, &clip.clip_id)?;
            check_track(&track_ids, &clip.track_id)?;
            check_range(clip.start_us, clip.source_in_us, clip.duration_us)?;
            check_asset(
                &self.assets,
                &clip.asset_id,
                CompositionAssetKind::Audio,
                clip.source_in_us,
                clip.duration_us,
            )?;
            if !clip.gain.is_finite() || !(0.0..=4.0).contains(&clip.gain) {
                return Err("Le gain audio doit être compris entre 0 et 4.".into());
            }
            if clip.fade_in_us < 0
                || clip.fade_out_us < 0
                || clip.fade_in_us > clip.duration_us
                || clip.fade_out_us > clip.duration_us
            {
                return Err("La durée des fondus audio dépasse celle du clip.".into());
            }
        }
        validate_keyframes(self)?;
        if self.duration_us() > MAX_COMPOSITION_DURATION_US {
            return Err("La durée de la composition dépasse six heures.".into());
        }
        self.validate_text_audio()?;
        Ok(())
    }
}

pub fn validate_video_playback_rate(rate: f64) -> Result<(), String> {
    if !rate.is_finite() || !(MIN_VIDEO_PLAYBACK_RATE..=MAX_VIDEO_PLAYBACK_RATE).contains(&rate) {
        return Err(format!(
            "La vitesse vidéo doit être comprise entre {MIN_VIDEO_PLAYBACK_RATE} et {MAX_VIDEO_PLAYBACK_RATE}×."
        ));
    }
    Ok(())
}

pub fn scale_video_time_us(timeline_us: i64, rate: f64) -> i64 {
    (timeline_us as f64 * rate).round() as i64
}

pub fn composition_canvas_size(source_width: u32, source_height: u32) -> (u32, u32) {
    const MIN_DIMENSION: u32 = 360;
    const MAX_DIMENSION: u32 = 3840;

    let width = source_width.max(1) as f64;
    let height = source_height.max(1) as f64;
    let minimum_scale = (f64::from(MIN_DIMENSION) / width).max(f64::from(MIN_DIMENSION) / height);
    let maximum_scale = (f64::from(MAX_DIMENSION) / width).min(f64::from(MAX_DIMENSION) / height);
    let (width, height) = if minimum_scale <= maximum_scale {
        let scale = 1.0_f64.clamp(minimum_scale, maximum_scale);
        (width * scale, height * scale)
    } else {
        (
            width.clamp(f64::from(MIN_DIMENSION), f64::from(MAX_DIMENSION)),
            height.clamp(f64::from(MIN_DIMENSION), f64::from(MAX_DIMENSION)),
        )
    };

    let even_dimension = |value: f64| {
        let rounded = value
            .round()
            .clamp(f64::from(MIN_DIMENSION), f64::from(MAX_DIMENSION)) as u32;
        (rounded & !1).max(MIN_DIMENSION)
    };
    (even_dimension(width), even_dimension(height))
}

pub fn composition_frame_rate(source_num: u32, source_den: u32) -> (u32, u32) {
    if source_num == 0 || source_den == 0 {
        return (30, 1);
    }
    let frame_rate = f64::from(source_num) / f64::from(source_den);
    if frame_rate < 1.0 {
        (1, 1)
    } else if frame_rate > 60.0 {
        (60, 1)
    } else {
        (source_num, source_den)
    }
}

#[derive(Deserialize)]
struct AssetProbe {
    streams: Vec<AssetProbeStream>,
    format: AssetProbeFormat,
}

#[derive(Deserialize)]
struct AssetProbeStream {
    codec_type: String,
    codec_name: Option<String>,
    tags: Option<BTreeMap<String, String>>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    sample_rate: Option<String>,
}

#[derive(Deserialize)]
struct AssetProbeFormat {
    format_name: Option<String>,
    duration: Option<String>,
}

pub fn import_composition_asset(
    project_id: &str,
    composition_id: &str,
    source_path: &Path,
    kind: CompositionAssetKind,
) -> Result<CompositionAsset, String> {
    import_composition_asset_with_id(
        project_id,
        composition_id,
        source_path,
        kind,
        &uuid::Uuid::new_v4().to_string(),
    )
}

pub(crate) fn import_composition_asset_with_id(
    project_id: &str,
    composition_id: &str,
    source_path: &Path,
    kind: CompositionAssetKind,
    requested_asset_id: &str,
) -> Result<CompositionAsset, String> {
    if uuid::Uuid::parse_str(composition_id).is_err() {
        return Err("L’identifiant du montage est invalide.".into());
    }
    if uuid::Uuid::parse_str(requested_asset_id).is_err() {
        return Err("L’identifiant du média importé est invalide.".into());
    }
    let store = super::StudioStore::open()?;
    let project = store.active_project(project_id)?;
    if project.archived {
        return Err("Un média ne peut pas être ajouté à un projet archivé.".into());
    }
    let source_path = source_path
        .canonicalize()
        .map_err(|error| format!("Le média sélectionné est inaccessible : {error}"))?;
    if !source_path.is_file() {
        return Err("Le média sélectionné doit être un fichier.".into());
    }
    let metadata = std::fs::metadata(&source_path)
        .map_err(|error| format!("Impossible de lire la taille du média : {error}"))?;
    if metadata.len() == 0 || metadata.len() > 8 * 1024 * 1024 * 1024 {
        return Err("La taille du média doit être comprise entre 1 octet et 8 Gio.".into());
    }

    let extension = source_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let inspected = inspect_composition_asset_media(&source_path, kind)?;
    let CompositionAssetMediaMetadata {
        duration_us,
        width,
        height,
        fps_num,
        fps_den,
    } = inspected;

    let desktop_root = store.desktop_root.join("editing-studio");
    let project_dir = desktop_root.join(safe_path_component(project_id)?);
    let composition_dir = project_dir
        .join("compositions")
        .join(safe_path_component(composition_id)?);
    let assets_dir = composition_dir.join("assets");
    std::fs::create_dir_all(&assets_dir)
        .map_err(|error| format!("Impossible de préparer la bibliothèque du montage : {error}"))?;

    let asset_id = requested_asset_id.to_owned();
    let file_name = source_path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("media")
        .to_owned();
    let destination = assets_dir.join(format!("{asset_id}.{extension}"));
    let staging = assets_dir.join(format!(".{asset_id}.{}.staging", uuid::Uuid::new_v4()));
    let source_hash = super::media::hash_file(&source_path)?;
    let copy_hash = if destination.is_file() {
        let existing_hash = super::media::hash_file(&destination)?;
        if !existing_hash.eq_ignore_ascii_case(&source_hash) {
            return Err(
                "Un média portant cet identifiant existe déjà avec une autre empreinte.".into(),
            );
        }
        existing_hash
    } else {
        std::fs::copy(&source_path, &staging)
            .map_err(|error| format!("Impossible de copier le média dans le montage : {error}"))?;
        let staged_hash = super::media::hash_file(&staging)?;
        if !staged_hash.eq_ignore_ascii_case(&source_hash)
            || !super::media::hash_file(&source_path)?.eq_ignore_ascii_case(&source_hash)
        {
            let _ = std::fs::remove_file(&staging);
            return Err(
                "Le média source a changé pendant son import; la copie a été annulée.".into(),
            );
        }
        match std::fs::rename(&staging, &destination) {
            Ok(()) => staged_hash,
            Err(_error) if destination.is_file() => {
                let existing_hash = super::media::hash_file(&destination)?;
                let _ = std::fs::remove_file(&staging);
                if !existing_hash.eq_ignore_ascii_case(&source_hash) {
                    return Err(
                        "Un média portant cet identifiant existe déjà avec une autre empreinte."
                            .into(),
                    );
                }
                existing_hash
            }
            Err(error) => {
                let _ = std::fs::remove_file(&staging);
                return Err(format!(
                    "Impossible de finaliser la copie du média : {error}"
                ));
            }
        }
    };

    let waveform_path = if kind == CompositionAssetKind::Audio {
        generate_waveform(&destination, &assets_dir, &asset_id).ok()
    } else {
        None
    };
    Ok(CompositionAsset {
        asset_id,
        kind,
        name: file_name,
        path: destination.to_string_lossy().into_owned(),
        sha256: copy_hash,
        duration_us,
        width,
        height,
        fps_num,
        fps_den,
        waveform_path,
    })
}

fn probe_asset(path: &Path) -> Result<AssetProbe, String> {
    const MAX_PROBE_BYTES: usize = 2 * 1024 * 1024;
    let args = vec![
        "-v".to_owned(),
        "error".to_owned(),
        "-show_streams".to_owned(),
        "-show_format".to_owned(),
        "-of".to_owned(),
        "json".to_owned(),
        path.to_string_lossy().into_owned(),
    ];
    let output = crate::worker::run_scheduled_media_command("ffprobe", &args, MAX_PROBE_BYTES)?;
    if output.status != 0 {
        return Err(format!(
            "FFprobe n’a pas pu lire le média : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Les caractéristiques du média sont illisibles : {error}"))
}

fn generate_waveform(path: &Path, directory: &Path, asset_id: &str) -> Result<String, String> {
    let output_path: PathBuf = directory.join(format!("{asset_id}-waveform.png"));
    let filter = "showwavespic=s=1400x96:colors=#a98bee";
    let args = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-y".to_owned(),
        "-i".to_owned(),
        path.to_string_lossy().into_owned(),
        "-filter_complex".to_owned(),
        filter.to_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        output_path.to_string_lossy().into_owned(),
    ];
    let output = crate::worker::run_scheduled_media_command("ffmpeg", &args, 256 * 1024)?;
    if output.status != 0 || !output_path.is_file() {
        let _ = std::fs::remove_file(&output_path);
        return Err(format!(
            "Impossible de calculer la forme d’onde : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output_path.to_string_lossy().into_owned())
}

pub(super) fn safe_path_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

fn parse_ratio(value: Option<&str>) -> Option<(u32, u32)> {
    let (num, den) = value?.split_once('/')?;
    Some((num.parse().ok()?, den.parse().ok()?))
}

pub(crate) fn inspect_composition_asset_media(
    path: &Path,
    kind: CompositionAssetKind,
) -> Result<CompositionAssetMediaMetadata, String> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match kind {
        CompositionAssetKind::Image if super::media::image_media_format(&extension).is_none() => {
            return Err("Formats d’image pris en charge : JPG/JPEG, PNG et WEBP.".into());
        }
        CompositionAssetKind::Video if !matches!(extension.as_str(), "mp4" | "webm") => {
            return Err("Formats vidéo pris en charge : MP4 H.264 et WebM VP9 avec alpha.".into());
        }
        CompositionAssetKind::Audio
            if !matches!(
                extension.as_str(),
                "aac" | "flac" | "m4a" | "mp3" | "ogg" | "opus" | "wav"
            ) =>
        {
            return Err(
                "Formats audio pris en charge : AAC, FLAC, M4A, MP3, OGG, OPUS et WAV.".into(),
            );
        }
        _ => {}
    }

    let probe = probe_asset(path)?;
    composition_asset_metadata_from_probe(&extension, kind, &probe)
}

fn composition_asset_metadata_from_probe(
    extension: &str,
    kind: CompositionAssetKind,
    probe: &AssetProbe,
) -> Result<CompositionAssetMediaMetadata, String> {
    let image_format = super::media::image_media_format(extension);
    let duration_us = if kind == CompositionAssetKind::Image {
        1_000_000
    } else {
        probe
            .format
            .duration
            .as_deref()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|duration| duration.is_finite() && *duration > 0.0)
            .map(|duration| (duration * 1_000_000.0).round() as i64)
            .ok_or("FFprobe n’a pas fourni de durée exploitable pour ce média.")?
    };
    if duration_us > MAX_COMPOSITION_DURATION_US {
        return Err("Le média dépasse la limite de six heures par élément.".into());
    }

    let (width, height, fps_num, fps_den) = match kind {
        CompositionAssetKind::Image => {
            let image = probe
                .streams
                .iter()
                .find(|stream| stream.codec_type == "video")
                .ok_or("Le fichier sélectionné ne contient pas d’image exploitable.")?;
            let supported_codec = image_format.is_some_and(|format| {
                format
                    .ffprobe_codecs
                    .contains(&image.codec_name.as_deref().unwrap_or_default())
            });
            if !supported_codec {
                return Err(format!(
                    "Le codec image {} n’est pas pris en charge.",
                    image.codec_name.as_deref().unwrap_or("inconnu")
                ));
            }
            let width = image
                .width
                .filter(|value| *value > 0)
                .ok_or("La largeur de l’image est absente.")?;
            let height = image
                .height
                .filter(|value| *value > 0)
                .ok_or("La hauteur de l’image est absente.")?;
            (width, height, 0, 1)
        }
        CompositionAssetKind::Video => {
            let video = probe
                .streams
                .iter()
                .find(|stream| stream.codec_type == "video")
                .ok_or("Le média sélectionné ne contient pas de piste vidéo.")?;
            let format_names = probe.format.format_name.as_deref().unwrap_or_default();
            let audio_streams = probe
                .streams
                .iter()
                .filter(|stream| stream.codec_type == "audio")
                .collect::<Vec<_>>();
            if extension == "webm" {
                if video.codec_name.as_deref() != Some("vp9") {
                    return Err("Une animation WebM doit utiliser VP9.".into());
                }
                if !format_names.split(',').any(|name| name == "webm") {
                    return Err("La source d’animation doit utiliser le conteneur WebM.".into());
                }
                let has_alpha = video.tags.as_ref().is_some_and(|tags| {
                    tags.iter()
                        .any(|(key, value)| key.eq_ignore_ascii_case("alpha_mode") && value == "1")
                });
                if !has_alpha {
                    return Err("Le WebM VP9 ne déclare pas de canal alpha.".into());
                }
                if !audio_streams.is_empty() {
                    return Err(
                        "Le rendu OpenToonz WebM ne doit pas contenir de piste audio.".into(),
                    );
                }
            } else {
                if video.codec_name.as_deref() != Some("h264") {
                    return Err(
                        "La source MP4 doit utiliser H.264 pour la prévisualisation du Studio."
                            .into(),
                    );
                }
                if audio_streams
                    .iter()
                    .any(|stream| stream.codec_name.as_deref() != Some("aac"))
                {
                    return Err("La piste son intégrée à la vidéo MP4 doit utiliser AAC.".into());
                }
                if !format_names.split(',').any(|name| name == "mp4") {
                    return Err("La source vidéo doit utiliser le conteneur MP4.".into());
                }
            }
            let width = video
                .width
                .filter(|value| *value > 0)
                .ok_or("La largeur vidéo est absente.")?;
            let height = video
                .height
                .filter(|value| *value > 0)
                .ok_or("La hauteur vidéo est absente.")?;
            let (fps_num, fps_den) = parse_ratio(video.avg_frame_rate.as_deref())
                .filter(|(num, den)| *num > 0 && *den > 0)
                .ok_or("La cadence de la source vidéo est absente.")?;
            if extension == "webm" && f64::from(fps_num) / f64::from(fps_den) > 60.0 {
                return Err("Le WebM du Studio ne peut pas dépasser 60 images par seconde.".into());
            }
            (width, height, fps_num, fps_den)
        }
        CompositionAssetKind::Audio => {
            let audio = probe
                .streams
                .iter()
                .find(|stream| stream.codec_type == "audio")
                .ok_or("Le média sélectionné ne contient pas de piste audio.")?;
            let supported = matches!(
                audio.codec_name.as_deref(),
                Some(
                    "aac"
                        | "mp3"
                        | "flac"
                        | "opus"
                        | "vorbis"
                        | "pcm_s16le"
                        | "pcm_s24le"
                        | "pcm_f32le"
                )
            );
            if !supported {
                return Err(format!(
                    "Le codec audio {} n’est pas pris en charge.",
                    audio.codec_name.as_deref().unwrap_or("inconnu")
                ));
            }
            if audio
                .sample_rate
                .as_deref()
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0)
                == 0
            {
                return Err(
                    "La fréquence d’échantillonnage de la source audio est absente.".into(),
                );
            }
            (0, 0, 0, 1)
        }
    };

    Ok(CompositionAssetMediaMetadata {
        duration_us,
        width,
        height,
        fps_num,
        fps_den,
    })
}

#[cfg(test)]
mod composition_asset_metadata_tests {
    use super::*;

    fn synthetic_video_probe(codec_name: &str, format_name: &str) -> AssetProbe {
        AssetProbe {
            streams: vec![AssetProbeStream {
                codec_type: "video".into(),
                codec_name: Some(codec_name.into()),
                tags: None,
                width: Some(1_080),
                height: Some(1_920),
                avg_frame_rate: Some("30000/1001".into()),
                sample_rate: None,
            }],
            format: AssetProbeFormat {
                format_name: Some(format_name.into()),
                duration: Some("2.5".into()),
            },
        }
    }

    #[test]
    fn inspected_video_metadata_keeps_rational_fps_and_portrait_dimensions() {
        let probe = synthetic_video_probe("h264", "mov,mp4,m4a,3gp,3g2,mj2");

        let metadata =
            composition_asset_metadata_from_probe("mp4", CompositionAssetKind::Video, &probe)
                .unwrap();

        assert_eq!(metadata.duration_us, 2_500_000);
        assert_eq!((metadata.width, metadata.height), (1_080, 1_920));
        assert_eq!((metadata.fps_num, metadata.fps_den), (30_000, 1_001));
    }

    #[test]
    fn inspected_video_metadata_rejects_a_codec_the_editor_cannot_transfer() {
        let probe = synthetic_video_probe("hevc", "mov,mp4,m4a,3gp,3g2,mj2");

        assert!(
            composition_asset_metadata_from_probe("mp4", CompositionAssetKind::Video, &probe,)
                .unwrap_err()
                .contains("H.264")
        );
    }

    #[test]
    fn inspected_image_metadata_reads_dimensions_from_the_file_probe() {
        let probe = AssetProbe {
            streams: vec![AssetProbeStream {
                codec_type: "video".into(),
                codec_name: Some("png".into()),
                tags: None,
                width: Some(7),
                height: Some(5),
                avg_frame_rate: None,
                sample_rate: None,
            }],
            format: AssetProbeFormat {
                format_name: Some("png_pipe".into()),
                duration: None,
            },
        };

        let metadata =
            composition_asset_metadata_from_probe("png", CompositionAssetKind::Image, &probe)
                .unwrap();

        assert_eq!((metadata.width, metadata.height), (7, 5));
        assert_eq!(metadata.duration_us, 1_000_000);
    }
}

fn one() -> u32 {
    1
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn check_clip_id(ids: &mut HashSet<String>, id: &str) -> Result<(), String> {
    if id.trim().is_empty() || !ids.insert(id.to_owned()) {
        return Err("Chaque clip de la composition doit avoir un identifiant unique.".into());
    }
    Ok(())
}

fn check_range(start_us: i64, source_in_us: i64, duration_us: i64) -> Result<(), String> {
    if start_us < 0
        || source_in_us < 0
        || duration_us <= 0
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Les bornes temporelles d’un clip sont invalides.".into());
    }
    Ok(())
}

fn check_asset(
    assets: &[CompositionAsset],
    asset_id: &str,
    expected_kind: CompositionAssetKind,
    source_in_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    let asset = assets
        .iter()
        .find(|asset| asset.asset_id == asset_id)
        .ok_or("Un clip pointe vers un média absent de la composition.")?;
    if asset.kind != expected_kind {
        return Err("Le type de média ne correspond pas à la piste du clip.".into());
    }
    if expected_kind != CompositionAssetKind::Image
        && source_in_us.saturating_add(duration_us) > asset.duration_us
    {
        return Err(format!(
            "Un clip dépasse la durée de sa source « {} ».",
            asset.name
        ));
    }
    Ok(())
}

fn check_track(track_ids: &HashSet<&str>, track_id: &str) -> Result<(), String> {
    if track_id.trim().is_empty() || !track_ids.contains(track_id) {
        return Err("Un clip pointe vers une piste absente de la composition.".into());
    }
    Ok(())
}

pub fn parse_color(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

#[cfg(test)]
mod tests {
    use super::super::creative_system::{
        MotionAnchor, MotionAnchorKind, MotionElement, MotionElementStyle,
    };
    use super::{
        AudioClip, AudioClipKind, Composition, CompositionAspectRatio, CompositionAsset,
        CompositionAssetKind, CompositionSequence, ImageClip, QuizClip, TextAlignment, TextClip,
        VideoClip, composition_canvas_size, composition_frame_rate,
    };

    #[test]
    fn aspect_ratio_rejects_empty_dimensions_and_produces_even_exact_canvases() {
        assert!(!CompositionAspectRatio::Landscape16x9.matches_dimensions(0, 0));
        assert!(!CompositionAspectRatio::Portrait9x16.matches_dimensions(0, 0));
        assert_eq!(CompositionAspectRatio::from_dimensions(0, 0), None);

        let landscape = CompositionAspectRatio::Landscape16x9.dimensions_for(2160, 1215);
        assert_eq!(landscape, (2176, 1224));
        assert!(CompositionAspectRatio::Landscape16x9.matches_dimensions(landscape.0, landscape.1));
        assert_eq!(landscape.0 % 2, 0);
        assert_eq!(landscape.1 % 2, 0);

        let portrait = CompositionAspectRatio::Portrait9x16.dimensions_for(1215, 2160);
        assert_eq!(portrait, (1224, 2176));
        assert!(CompositionAspectRatio::Portrait9x16.matches_dimensions(portrait.0, portrait.1));
        assert_eq!(portrait.0 % 2, 0);
        assert_eq!(portrait.1 % 2, 0);
    }

    #[test]
    fn first_visual_media_only_adopts_the_default_unconfigured_canvas() {
        assert!(Composition::blank("project", "Nouveau").should_adopt_first_visual_media_canvas());

        let mut fixed_format = Composition::blank("project", "Format choisi");
        fixed_format.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
        assert!(!fixed_format.should_adopt_first_visual_media_canvas());

        let mut custom = Composition::blank("project", "Format personnalisé");
        custom.width = 1400;
        custom.height = 1000;
        assert!(!custom.should_adopt_first_visual_media_canvas());
    }

    #[test]
    fn canvas_size_downscales_dci_4k_with_even_dimensions() {
        assert_eq!(composition_canvas_size(4096, 2160), (3840, 2024));
    }

    #[test]
    fn canvas_size_upscales_small_sources_to_renderable_dimensions() {
        assert_eq!(composition_canvas_size(320, 240), (480, 360));
    }

    #[test]
    fn composition_frame_rate_caps_unsupported_source_rates() {
        assert_eq!(composition_frame_rate(120, 1), (60, 1));
        assert_eq!(composition_frame_rate(60000, 1001), (60000, 1001));
        assert_eq!(composition_frame_rate(0, 0), (30, 1));
    }

    #[test]
    fn composition_duration_includes_time_anchored_motion_endpoints() {
        let mut composition = Composition::blank("project", "Motion seul");
        composition.text_audio.motion_elements.push(MotionElement {
            element_id: "motion-1".into(),
            label: "Bandeau".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Time,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(0),
                end_us: Some(12_000_000),
                offset_us: 2_000_000,
            },
            style: MotionElementStyle::Frame {
                color_hex: "#ffffff".into(),
                width_px: 2.0,
                padding_px: 0.0,
                radius_px: 0.0,
                fill_color_hex: None,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        });

        assert_eq!(composition.duration_us(), 14_000_000);
    }

    #[test]
    fn a_generic_track_accepts_video_image_text_and_audio_clips() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        let asset = |asset_id: &str, kind, duration_us| CompositionAsset {
            asset_id: asset_id.into(),
            kind,
            name: format!("{asset_id}.media"),
            path: format!("C:/fixture/{asset_id}.media"),
            sha256: "a".repeat(64),
            duration_us,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        composition.assets = vec![
            asset("video", CompositionAssetKind::Video, 3_000_000),
            asset("image", CompositionAssetKind::Image, 1_000_000),
            asset("audio", CompositionAssetKind::Audio, 3_000_000),
        ];
        composition.video_clips.push(VideoClip {
            clip_id: "video-clip".into(),
            asset_id: "video".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 3_000_000,
        });
        composition.image_clips.push(ImageClip {
            clip_id: "image-clip".into(),
            asset_id: "image".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            duration_us: 3_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-clip".into(),
            track_id: "track-1".into(),
            start_us: 6_000_000,
            duration_us: 3_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-clip".into(),
            asset_id: "audio".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 9_000_000,
            source_in_us: 0,
            duration_us: 3_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });

        assert!(composition.validate().is_ok());
        assert_eq!(composition.tracks.len(), 1);
        assert_eq!(composition.video_clips[0].track_id, "track-1");
        assert_eq!(composition.image_clips[0].track_id, "track-1");
        assert_eq!(composition.text_clips[0].track_id, "track-1");
        assert_eq!(composition.audio_clips[0].track_id, "track-1");
    }

    #[test]
    fn quiz_clips_support_exact_portrait_and_landscape_dimensions() {
        let mut composition = Composition::blank("quiz-format", "Quiz");
        composition.quiz_clips.push(QuizClip::from_draft(
            "quiz-clip".into(),
            "track-1".into(),
            0,
            crate::quiz_video::Draft::default(),
        ));

        assert!(composition.validate().is_ok());
        composition.width = 1080;
        composition.height = 1920;
        composition.aspect_ratio = Some(CompositionAspectRatio::Portrait9x16);
        assert!(composition.validate().is_ok());
        composition.width = 1080;
        composition.height = 1080;
        composition.aspect_ratio = None;
        assert!(
            composition
                .validate()
                .unwrap_err()
                .contains("9:16 vertical ou 16:9 paysage")
        );

        composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn linked_groups_merge_mixed_clip_types_and_unlink_members() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.video_clips.push(VideoClip {
            clip_id: "video".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 2_000_000,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });

        composition.link_clips("video", "title").unwrap();
        assert_eq!(composition.linked_clip_group("video").unwrap().len(), 2);
        assert!(composition.unlink_clip("video"));
        assert!(composition.linked_clip_group("title").is_none());
    }

    #[test]
    fn narrative_sequences_reject_duplicate_ids_members_and_missing_clips() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.video_clips.push(VideoClip {
            clip_id: "video-a".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        });

        composition.sequences = vec![
            CompositionSequence {
                sequence_id: "sequence-a".into(),
                name: "Séquence A".into(),
                clip_ids: vec!["video-a".into()],
            },
            CompositionSequence {
                sequence_id: "sequence-a".into(),
                name: "Séquence B".into(),
                clip_ids: Vec::new(),
            },
        ];
        assert!(
            composition
                .validate_sequences()
                .unwrap_err()
                .contains("identifiant unique")
        );

        composition.sequences[1].sequence_id = "sequence-b".into();
        composition.sequences[1].clip_ids = vec!["video-a".into()];
        assert!(
            composition
                .validate_sequences()
                .unwrap_err()
                .contains("qu’une fois")
        );

        composition.sequences[1].clip_ids = vec!["missing-clip".into()];
        assert!(
            composition
                .validate_sequences()
                .unwrap_err()
                .contains("absent")
        );
    }

    #[test]
    fn older_composition_json_defaults_to_no_linked_groups_or_inferred_sequences() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.text_clips = vec![
            TextClip {
                clip_id: "title-a".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Premier titre".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
            TextClip {
                clip_id: "title-b".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Deuxième titre".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
        ];
        let mut value = serde_json::to_value(composition).unwrap();
        value.as_object_mut().unwrap().remove("sequences");
        value.as_object_mut().unwrap().remove("linked_clip_groups");
        value.as_object_mut().unwrap().remove("text_audio");
        value["tracks"][0].as_object_mut().unwrap().remove("locked");
        value["tracks"][0]
            .as_object_mut()
            .unwrap()
            .remove("visible");
        value["tracks"][0].as_object_mut().unwrap().remove("muted");

        let mut restored: Composition = serde_json::from_value(value).unwrap();
        assert!(restored.sequences.is_empty());
        assert!(restored.linked_clip_groups.is_empty());
        assert!(restored.text_audio.script.is_empty());
        restored.schema_version = 6;
        restored.migrate_legacy_schema().unwrap();
        assert_eq!(restored.schema_version, super::COMPOSITION_SCHEMA_VERSION);
        assert_eq!(
            restored.aspect_ratio,
            Some(CompositionAspectRatio::Landscape16x9)
        );
        assert!(!restored.tracks[0].locked);
        assert!(restored.tracks[0].visible);
        assert!(!restored.tracks[0].muted);
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn schema7_composition_migrates_to_current_with_pixi_default_engine() {
        let composition = Composition::blank("project", "Migration moteur");
        let mut value = serde_json::to_value(&composition).unwrap();
        value["schema_version"] = serde_json::json!(7);
        value.as_object_mut().unwrap().remove("render_engine");
        let mut restored: Composition = serde_json::from_value(value).unwrap();
        assert_eq!(
            restored.render_engine,
            super::CompositionRenderEngine::PixiWebcodecs
        );
        restored.migrate_legacy_schema().unwrap();
        assert_eq!(restored.schema_version, super::COMPOSITION_SCHEMA_VERSION);
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn schema8_composition_migration_persists_an_existing_standard_ratio() {
        let mut composition = Composition::blank("project", "Ancien format vertical");
        composition.width = 1080;
        composition.height = 1920;
        let mut value = serde_json::to_value(composition).unwrap();
        value["schema_version"] = serde_json::json!(8);
        value.as_object_mut().unwrap().remove("aspect_ratio");
        value.as_object_mut().unwrap().remove("video_fit_modes");

        let mut restored: Composition = serde_json::from_value(value).unwrap();
        restored.migrate_legacy_schema().unwrap();

        assert_eq!(restored.width, 1080);
        assert_eq!(restored.height, 1920);
        assert_eq!(
            restored.aspect_ratio,
            Some(CompositionAspectRatio::Portrait9x16)
        );
        assert!(restored.video_fit_modes.is_empty());
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn schema8_custom_canvas_remains_custom_and_is_not_replaced_by_first_media() {
        let mut composition = Composition::blank("project", "Ancien format personnalisé");
        composition.width = 1400;
        composition.height = 1000;
        let mut value = serde_json::to_value(composition).unwrap();
        value["schema_version"] = serde_json::json!(8);
        value.as_object_mut().unwrap().remove("aspect_ratio");

        let mut restored: Composition = serde_json::from_value(value).unwrap();
        restored.migrate_legacy_schema().unwrap();

        assert_eq!(restored.width, 1400);
        assert_eq!(restored.height, 1000);
        assert_eq!(restored.aspect_ratio, None);
        assert!(!restored.should_adopt_first_visual_media_canvas());
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn render_engine_round_trips_and_accepts_hyperframes() {
        let mut composition = Composition::blank("project", "Moteur HyperFrames");
        composition.render_engine = super::CompositionRenderEngine::Hyperframes;
        assert!(composition.validate().is_ok());
        let encoded = serde_json::to_string(&composition).unwrap();
        let decoded: Composition = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.render_engine,
            super::CompositionRenderEngine::Hyperframes
        );
        assert_eq!(
            super::CompositionRenderEngine::parse("hyperframes"),
            Some(super::CompositionRenderEngine::Hyperframes)
        );
        assert_eq!(
            super::CompositionRenderEngine::parse("pixi_webcodecs"),
            Some(super::CompositionRenderEngine::PixiWebcodecs)
        );
        assert_eq!(super::CompositionRenderEngine::parse("canvas2d"), None);
    }

    #[test]
    fn source_audio_mute_ids_default_for_legacy_compositions_and_round_trip() {
        let mut composition = Composition::blank("project", "Audio source");
        composition.assets.push(CompositionAsset {
            asset_id: "video-asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "C:/fixture/source.mp4".into(),
            sha256: "0".repeat(64),
            duration_us: 5_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "video-1".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 3_000_000,
        });

        let mut legacy_value = serde_json::to_value(&composition).unwrap();
        legacy_value
            .as_object_mut()
            .unwrap()
            .remove("source_audio_muted_clip_ids");
        let mut restored: Composition = serde_json::from_value(legacy_value).unwrap();
        assert!(!restored.source_audio_is_muted("video-1"));

        restored
            .source_audio_muted_clip_ids
            .insert("video-1".into());
        let encoded = serde_json::to_string(&restored).unwrap();
        let round_trip: Composition = serde_json::from_str(&encoded).unwrap();
        assert!(round_trip.source_audio_is_muted("video-1"));
        assert!(round_trip.validate().is_ok());
    }
}
