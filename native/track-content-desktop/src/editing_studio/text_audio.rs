use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

use super::composition::{
    AudioClipKind, Composition, CompositionTrack, MAX_COMPOSITION_DURATION_US,
    MAX_COMPOSITION_TRACKS, TextAlignment, TextClip,
};
use super::creative_system::{
    CreativeDirection, MAX_MOTION_ELEMENTS, MotionAnchorKind, MotionElement,
    deserialize_motion_elements, validate_creative_direction, validate_motion_budget_for_profile,
    validate_motion_element, validate_motion_element_against,
};

pub const TEXT_AUDIO_SCHEMA_VERSION: u32 = 4;
pub const ALL_TEXT_TRACKS_SOURCE: &str = "*all*";
pub const MAX_SCRIPT_CHARS: usize = 200_000;
pub const MAX_TEXT_AUDIO_PASSAGES: usize = 10_000;
pub const MAX_TEXT_AUDIO_ITEMS: usize = 50_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[derive(Default)]
pub struct TextAudioStudio {
    #[serde(default)]
    pub script: String,
    #[serde(default)]
    pub script_revision: u64,
    /// Script is a live projection of text clips and narration text on timeline audio clips.
    #[serde(default)]
    pub script_timeline_sync: bool,
    /// Legacy source for deriving passage records from text clips.
    /// The editing UI uses `script_timeline_sync` for the Script projection instead.
    #[serde(default = "default_passage_source_track_id")]
    pub passage_source_track_id: Option<String>,
    #[serde(default)]
    pub passages: Vec<TextPassage>,
    #[serde(default)]
    pub treatments: Vec<TextTreatment>,
    #[serde(default)]
    pub decorations: Vec<TextDecoration>,
    #[serde(default)]
    pub animations: Vec<TextAnimation>,
    #[serde(default)]
    pub audio: Vec<AudioTreatment>,
    /// Gains des bus de la console de mixage.
    #[serde(default)]
    pub buses: AudioBusGains,
    #[serde(default)]
    pub reviews: Vec<ReviewRecord>,
    #[serde(default)]
    pub creative: CreativeDirection,
    #[serde(default, deserialize_with = "deserialize_motion_elements")]
    pub motion_elements: Vec<MotionElement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptTimelineItemKind {
    TextClip,
    AudioNarration,
}


#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PassageReviewState {
    #[default]
    ToPrepare,
    InProgress,
    NeedsReview,
    Reviewed,
}

impl PassageReviewState {
    pub fn label(self) -> &'static str {
        match self {
            Self::ToPrepare => "À préparer",
            Self::InProgress => "En travail",
            Self::NeedsReview => "À revoir",
            Self::Reviewed => "Revu",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TimingSource {
    Imported,
    #[default]
    Estimated,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextPassage {
    pub passage_id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub script_start_char: Option<u32>,
    #[serde(default)]
    pub script_end_char: Option<u32>,
    #[serde(default)]
    pub start_us: i64,
    #[serde(default)]
    pub end_us: i64,
    #[serde(default)]
    pub timing_source: TimingSource,
    #[serde(default)]
    pub intent: String,
    #[serde(default)]
    pub accents: Vec<TextAccent>,
    #[serde(default)]
    pub placement_notes: String,
    #[serde(default)]
    pub review_state: PassageReviewState,
    #[serde(default)]
    pub linked_clip_ids: Vec<String>,
    /// Text clips on the designated source track that generated this passage.
    #[serde(default)]
    pub source_clip_ids: Vec<String>,
    #[serde(default)]
    pub tokens: Vec<TextToken>,
    #[serde(default)]
    pub source_outdated: bool,
    /// Set when a linked clip is moved, trimmed, split, rippled, or deleted.
    /// The passage keeps its authored timing until an agent rechecks it.
    #[serde(default)]
    pub timeline_outdated: bool,
    #[serde(default)]
    pub timeline_changed_clip_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TextAccent {
    pub token_ids: Vec<String>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextToken {
    pub token_id: String,
    pub text: String,
    pub start_us: i64,
    pub end_us: i64,
    #[serde(default)]
    pub timing_source: TimingSource,
    #[serde(default)]
    pub group_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptTimelineSegment {
    pub clip_id: String,
    pub track_id: String,
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
    pub char_start: usize,
    pub char_end: usize,
    pub kind: ScriptTimelineItemKind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptTimelineProjection {
    pub text: String,
    pub segments: Vec<ScriptTimelineSegment>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextRole {
    Narration,
    Subtitle,
    #[default]
    Graphic,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextTreatment {
    pub clip_id: String,
    #[serde(default)]
    pub role: TextRole,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default = "default_font_weight")]
    pub font_weight: u16,
    #[serde(default = "one_f32")]
    pub line_height: f32,
    #[serde(default)]
    pub letter_spacing_px: f32,
    #[serde(default = "default_text_width")]
    pub max_width_percent: f32,
    #[serde(default = "default_true")]
    pub wrap: bool,
    #[serde(default)]
    pub outline: Option<OutlineStyle>,
    #[serde(default)]
    pub shadow: Option<ShadowStyle>,
    #[serde(default)]
    pub background: Option<BackgroundStyle>,
    #[serde(default)]
    pub frame: Option<FrameStyle>,
}

impl TextTreatment {
    pub fn neutral_for_clip(clip_id: impl Into<String>) -> Self {
        Self {
            clip_id: clip_id.into(),
            role: TextRole::Graphic,
            font_family: None,
            font_weight: 700,
            line_height: 1.08,
            letter_spacing_px: 0.0,
            max_width_percent: 84.0,
            wrap: true,
            outline: None,
            shadow: Some(ShadowStyle {
                color_hex: "#000000".into(),
                blur_px: 5.0,
                offset_x_px: 2.0,
                offset_y_px: 2.0,
            }),
            background: None,
            frame: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OutlineStyle {
    pub color_hex: String,
    pub width_px: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShadowStyle {
    pub color_hex: String,
    pub blur_px: f32,
    pub offset_x_px: f32,
    pub offset_y_px: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BackgroundStyle {
    pub color_hex: String,
    pub padding_x_px: f32,
    pub padding_y_px: f32,
    #[serde(default)]
    pub radius_px: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FrameStyle {
    pub color_hex: String,
    pub width_px: f32,
    pub padding_px: f32,
    #[serde(default)]
    pub radius_px: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextDecorationKind {
    Underline,
    Arrow,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextDecoration {
    pub decoration_id: String,
    pub clip_id: String,
    pub kind: TextDecorationKind,
    #[serde(default)]
    pub token_ids: Vec<String>,
    pub color_hex: String,
    pub thickness_px: f32,
    #[serde(default)]
    pub offset_px: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAnimationTarget {
    Block,
    Group,
    Token,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TextAnimationProperty {
    PositionX,
    PositionY,
    ScaleX,
    ScaleY,
    RotationDegrees,
    Opacity,
    RevealProgress,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextRecipe {
    Fade,
    Slide,
    GroupReveal,
    WordReveal,
    WordEmphasis,
    FrameReveal,
}

impl TextRecipe {
    pub fn all() -> [Self; 6] {
        [
            Self::Fade,
            Self::Slide,
            Self::GroupReveal,
            Self::WordReveal,
            Self::WordEmphasis,
            Self::FrameReveal,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fade => "Fondu",
            Self::Slide => "Glissement",
            Self::GroupReveal => "Par groupe",
            Self::WordReveal => "Mot à mot",
            Self::WordEmphasis => "Emphase mot",
            Self::FrameReveal => "Cadre",
        }
    }

    pub fn category_label(self) -> &'static str {
        match self {
            Self::Fade | Self::Slide => "Entrée",
            Self::GroupReveal | Self::WordReveal | Self::WordEmphasis => "Mot / Groupe",
            Self::FrameReveal => "Cadre",
        }
    }
}

/// Construit les animations d'une recette texte pour les cibles demandées.
/// Fonction pure : aucun accès UI, aucun état global, durée d'entrée en images.
pub fn build_recipe_animations(
    clip_id: &str,
    clip_duration_us: i64,
    fps: f64,
    intro_frames: u32,
    targets: Vec<(TextAnimationTarget, Option<String>)>,
    recipe: TextRecipe,
) -> Vec<TextAnimation> {
    let fps = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        30.0
    };
    let clip_frames = ((clip_duration_us.max(1) as f64 / 1_000_000.0 * fps).round() as u32).max(2);
    let intro = intro_frames.max(1).min((clip_frames / 3).max(1));
    let outro = clip_frames
        .saturating_sub(intro)
        .max(intro.saturating_add(1));
    let mut animations = Vec::with_capacity(targets.len());
    for (target, target_id) in targets {
        let mut keys = Vec::new();
        let push =
            |keys: &mut Vec<TextAnimationKey>, property, frame, value, interpolation: &str| {
                keys.push(TextAnimationKey {
                    property,
                    frame,
                    value,
                    interpolation: interpolation.into(),
                });
            };
        match recipe {
            TextRecipe::Fade => {
                push(
                    &mut keys,
                    TextAnimationProperty::Opacity,
                    0,
                    0.0,
                    "cubic_bezier",
                );
                push(
                    &mut keys,
                    TextAnimationProperty::Opacity,
                    intro,
                    1.0,
                    "cubic_bezier",
                );
                if outro < clip_frames {
                    push(
                        &mut keys,
                        TextAnimationProperty::Opacity,
                        outro,
                        1.0,
                        "hold",
                    );
                }
                push(
                    &mut keys,
                    TextAnimationProperty::Opacity,
                    clip_frames,
                    0.0,
                    "cubic_bezier",
                );
            }
            TextRecipe::Slide => {
                push(
                    &mut keys,
                    TextAnimationProperty::PositionY,
                    0,
                    -90.0,
                    "cubic_bezier",
                );
                push(
                    &mut keys,
                    TextAnimationProperty::PositionY,
                    intro,
                    0.0,
                    "cubic_bezier",
                );
                if outro < clip_frames {
                    push(
                        &mut keys,
                        TextAnimationProperty::PositionY,
                        outro,
                        0.0,
                        "hold",
                    );
                }
                push(
                    &mut keys,
                    TextAnimationProperty::PositionY,
                    clip_frames,
                    90.0,
                    "cubic_bezier",
                );
            }
            TextRecipe::WordEmphasis => {
                for property in [TextAnimationProperty::ScaleX, TextAnimationProperty::ScaleY] {
                    push(&mut keys, property, 0, 1.0, "cubic_bezier");
                    let peak = (intro / 3).max(1);
                    let recover = intro.max(peak.saturating_add(1));
                    push(&mut keys, property, peak, 1.12, "cubic_bezier");
                    push(&mut keys, property, recover, 1.0, "cubic_bezier");
                    if recover < clip_frames {
                        push(&mut keys, property, clip_frames, 1.0, "hold");
                    }
                }
            }
            TextRecipe::WordReveal | TextRecipe::GroupReveal | TextRecipe::FrameReveal => {
                push(
                    &mut keys,
                    TextAnimationProperty::RevealProgress,
                    0,
                    0.0,
                    "cubic_bezier",
                );
                push(
                    &mut keys,
                    TextAnimationProperty::RevealProgress,
                    intro,
                    1.0,
                    "cubic_bezier",
                );
                if outro < clip_frames {
                    push(
                        &mut keys,
                        TextAnimationProperty::RevealProgress,
                        outro,
                        1.0,
                        "hold",
                    );
                }
                push(
                    &mut keys,
                    TextAnimationProperty::RevealProgress,
                    clip_frames,
                    0.0,
                    "cubic_bezier",
                );
            }
        }
        animations.push(TextAnimation {
            animation_id: uuid::Uuid::new_v4().to_string(),
            clip_id: clip_id.to_owned(),
            target,
            target_id,
            recipe: Some(recipe),
            keys,
        });
    }
    animations
}

/// Prépare les opérations d'édition d'une recette texte. `FrameReveal` ajoute
/// d'abord un cadre au traitement du clip, exactement comme l'éditeur texte.
pub fn build_recipe_edits(
    composition: &Composition,
    clip_id: &str,
    clip_duration_us: i64,
    intro_frames: u32,
    targets: Vec<(TextAnimationTarget, Option<String>)>,
    recipe: TextRecipe,
) -> Vec<TextAudioEdit> {
    let fps = f64::from(composition.fps_num) / f64::from(composition.fps_den.max(1));
    let animations = build_recipe_animations(
        clip_id,
        clip_duration_us,
        fps,
        intro_frames,
        targets,
        recipe,
    );
    let mut operations = Vec::with_capacity(2);
    if recipe == TextRecipe::FrameReveal {
        let mut treatment = composition
            .text_audio
            .treatments
            .iter()
            .find(|item| item.clip_id == clip_id)
            .cloned()
            .unwrap_or_else(|| TextTreatment::neutral_for_clip(clip_id));
        treatment.frame.get_or_insert(FrameStyle {
            color_hex: "#FFFFFF".into(),
            width_px: 2.0,
            padding_px: 18.0,
            radius_px: 10.0,
        });
        operations.push(TextAudioEdit::SetTreatment { treatment });
    }
    operations.push(TextAudioEdit::SetAnimations { animations });
    operations
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextAnimation {
    pub animation_id: String,
    pub clip_id: String,
    pub target: TextAnimationTarget,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub recipe: Option<TextRecipe>,
    #[serde(default)]
    pub keys: Vec<TextAnimationKey>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TextAnimationKey {
    pub property: TextAnimationProperty,
    pub frame: u32,
    pub value: f32,
    #[serde(default)]
    pub interpolation: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioAnchorKind {
    Passage,
    Token,
    Time,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioAnchor {
    pub kind: AudioAnchorKind,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub token_id: Option<String>,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub time_us: Option<i64>,
    /// Offset from the passage, word, or explicit time anchor.
    #[serde(default)]
    pub offset_us: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GainPoint {
    pub time_us: i64,
    pub gain: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DuckingSettings {
    pub voice_clip_ids: Vec<String>,
    pub target_gain: f32,
    pub attack_us: i64,
    pub release_us: i64,
}

/// Bus de la console de mixage : les trois familles de clips audio, plus le bus
/// Master qui les somme. Ce sont des familles sémantiques, pas les pistes du
/// plan de montage.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioBus {
    Voice,
    Music,
    Effects,
    Master,
}

/// Course de fader : -60 dB à +6 dB, soit 0 à 2 en amplitude linéaire.
pub const MAX_AUDIO_BUS_GAIN: f32 = 2.0;

/// Gains linéaires des quatre bus. `Default` vaut 1 partout, jamais 0 : un bus
/// absent du fichier doit rester au niveau normal, pas réduire le mix au silence.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioBusGains {
    pub voice: f32,
    pub music: f32,
    pub effects: f32,
    pub master: f32,
}

impl Default for AudioBusGains {
    fn default() -> Self {
        Self {
            voice: 1.0,
            music: 1.0,
            effects: 1.0,
            master: 1.0,
        }
    }
}

impl AudioBusGains {
    pub fn set_gain(&mut self, bus: AudioBus, gain: f32) {
        match bus {
            AudioBus::Voice => self.voice = gain,
            AudioBus::Music => self.music = gain,
            AudioBus::Effects => self.effects = gain,
            AudioBus::Master => self.master = gain,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioTreatment {
    pub clip_id: String,
    #[serde(default)]
    pub envelope: Vec<GainPoint>,
    #[serde(default)]
    pub anchor: Option<AudioAnchor>,
    #[serde(default)]
    pub ducking: Option<DuckingSettings>,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub locked: bool,
}

/// Règle unique du ducking : la musique s’efface à −11 dB sous la voix, en
/// 120 ms d’attaque et 350 ms de relâchement. La pilule de piste, la barre
/// d’outils, l’inspecteur et le pont UI v2 écrivent tous ces trois nombres.
pub const DUCK_ATTACK_US: i64 = 120_000;
pub const DUCK_RELEASE_US: i64 = 350_000;

fn default_audio_treatment(clip_id: &str) -> AudioTreatment {
    AudioTreatment {
        clip_id: clip_id.to_owned(),
        envelope: Vec::new(),
        anchor: None,
        ducking: None,
        muted: false,
        solo: false,
        locked: false,
    }
}

/// Construit le lot atomique de traitements qui active ou coupe l’auto-ducking
/// de tous les clips d’une piste. Une piste sans voix à se mettre sous la dent
/// ne peut rien promettre : le ducking reste alors `None`.
pub fn build_track_ducking_edits(
    composition: &Composition,
    kind: AudioClipKind,
    enabled: bool,
    target_gain: f32,
) -> Vec<TextAudioEdit> {
    let voice_clip_ids: Vec<String> = composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == AudioClipKind::Voiceover)
        .map(|clip| clip.clip_id.clone())
        .collect();
    composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == kind)
        .map(|clip| {
            let mut treatment = composition
                .text_audio
                .audio
                .iter()
                .find(|treatment| treatment.clip_id == clip.clip_id)
                .cloned()
                .unwrap_or_else(|| default_audio_treatment(&clip.clip_id));
            treatment.ducking = (enabled && !voice_clip_ids.is_empty()).then(|| DuckingSettings {
                voice_clip_ids: voice_clip_ids.clone(),
                target_gain,
                attack_us: DUCK_ATTACK_US,
                release_us: DUCK_RELEASE_US,
            });
            TextAudioEdit::SetAudioTreatment { treatment }
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ReviewRecord {
    pub review_id: String,
    pub revision: u64,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub observation: String,
    #[serde(default)]
    pub issues: Vec<ReviewIssue>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewIssue {
    pub issue_id: String,
    pub text: String,
    #[serde(default)]
    pub resolved: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
#[allow(clippy::large_enum_variant)]
pub enum TextAudioEdit {
    SetScript {
        text: String,
    },
    SetVoiceoverScript {
        clip_id: String,
        text: String,
    },
    SetPassageSourceTrack {
        #[serde(default)]
        track_id: Option<String>,
    },
    SetScriptTimelineSync {
        enabled: bool,
    },
    GenerateClipsFromManualScript {
        #[serde(default)]
        track_id: Option<String>,
        #[serde(default)]
        start_us: Option<i64>,
        #[serde(default)]
        replace_existing: Option<bool>,
    },
    ClearTextTrack {
        #[serde(default)]
        track_id: Option<String>,
    },
    ReconcileScriptLive {
        text: String,
        #[serde(default)]
        auto_ripple: Option<bool>,
    },
    AddTextClip {
        clip: TextClip,
        #[serde(default)]
        treatment: Option<TextTreatment>,
    },
    UpdateTextClip {
        clip: TextClip,
    },
    RemoveTextClip {
        clip_id: String,
    },
    ApplyMotionTemplate {
        template_id: String,
        #[serde(default)]
        instance_id: Option<String>,
        #[serde(default)]
        parameters: Value,
    },
    AddMotionElement {
        element: MotionElement,
    },
    UpdateMotionElement {
        element: MotionElement,
    },
    RemoveMotionElement {
        element_id: String,
    },
    SetCreativeDirection {
        direction: CreativeDirection,
    },
    UpsertPassage {
        passage: TextPassage,
    },
    DeletePassage {
        passage_id: String,
    },
    SetReviewState {
        passage_id: String,
        state: PassageReviewState,
    },
    SetTreatment {
        treatment: TextTreatment,
    },
    RemoveTreatment {
        clip_id: String,
    },
    SetDecoration {
        decoration: TextDecoration,
    },
    RemoveDecoration {
        decoration_id: String,
    },
    SetAnimation {
        animation: TextAnimation,
    },
    SetAnimations {
        animations: Vec<TextAnimation>,
    },
    RemoveAnimation {
        animation_id: String,
    },
    SetAudioTreatment {
        treatment: AudioTreatment,
    },
    RemoveAudioTreatment {
        clip_id: String,
    },
    SetAudioBusGain {
        bus: AudioBus,
        gain: f32,
    },
    AddReview {
        record: ReviewRecord,
    },
    ResolveIssue {
        review_id: String,
        issue_id: String,
        resolved: bool,
    },
}

pub fn split_script_into_segments(script: &str) -> Vec<String> {
    let mut segments = Vec::new();
    for raw_line in script.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let word_count = line.split_whitespace().count();
        if word_count > 18 || line.chars().count() > 120 {
            let mut current_sentence = String::new();
            for ch in line.chars() {
                current_sentence.push(ch);
                if (ch == '.' || ch == '!' || ch == '?' || ch == ';')
                    && current_sentence.split_whitespace().count() >= 3
                {
                    let trimmed = current_sentence.trim().to_string();
                    if !trimmed.is_empty() {
                        segments.push(trimmed);
                    }
                    current_sentence.clear();
                }
            }
            let remaining = current_sentence.trim().to_string();
            if !remaining.is_empty() {
                segments.push(remaining);
            }
        } else {
            segments.push(line.to_string());
        }
    }
    segments
}

fn estimated_script_clip_duration_us(text: &str) -> i64 {
    ((text.split_whitespace().count().max(1) as i64 * 300_000) + 700_000)
        .clamp(1_500_000, 6_000_000)
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end_matches(|character: char| {
        character.is_whitespace() || matches!(character, '\"' | '\'' | '»' | '”' | ')' | ']')
    })
    .chars()
    .last()
    .is_some_and(|character| matches!(character, '.' | '!' | '?' | ';' | ':'))
}

pub fn generate_estimated_tokens_for_segment(
    segment: &str,
    start_us: i64,
    duration_us: i64,
) -> Vec<TextToken> {
    let words = segment.split_whitespace().collect::<Vec<_>>();
    if words.is_empty() {
        return Vec::new();
    }
    let total_chars: usize = words.iter().map(|w| w.chars().count().max(1)).sum();
    let mut current_time = start_us;
    let mut tokens = Vec::new();

    for (i, word) in words.iter().enumerate() {
        let char_count = word.chars().count().max(1);
        let word_duration = if i == words.len() - 1 {
            (start_us + duration_us)
                .saturating_sub(current_time)
                .max(100_000)
        } else {
            ((duration_us as f64 * (char_count as f64 / total_chars as f64)).round() as i64)
                .max(150_000)
        };
        let end_time = (current_time + word_duration).min(start_us + duration_us);
        tokens.push(TextToken {
            token_id: format!("token-{}", uuid::Uuid::new_v4()),
            text: word.to_string(),
            start_us: current_time,
            end_us: end_time,
            timing_source: TimingSource::Estimated,
            group_id: None,
        });
        current_time = end_time;
    }
    tokens
}

pub fn segment_word_similarity(a: &str, b: &str) -> f64 {
    let a_trim = a.trim();
    let b_trim = b.trim();
    if a_trim.eq_ignore_ascii_case(b_trim) {
        return 1.0;
    }
    let words_a: HashSet<String> = a_trim
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    let words_b: HashSet<String> = b_trim
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();

    if words_a.is_empty() && words_b.is_empty() {
        return 1.0;
    }
    if words_a.is_empty() || words_b.is_empty() {
        return 0.0;
    }
    let intersection = words_a.intersection(&words_b).count();
    let union = words_a.union(&words_b).count();
    if union == 0 {
        return 0.0;
    }
    intersection as f64 / union as f64
}

impl Composition {
    /// Generates text clips and synchronized passages sequentially from the manual script.
    /// When `replace_existing` is true (default), any existing text clips on the target track
    /// are cleanly replaced to prevent duplicate clips on the timeline.
    pub fn generate_clips_from_manual_script(
        &mut self,
        target_track_id: Option<String>,
        start_us: Option<i64>,
        replace_existing: Option<bool>,
    ) -> Result<serde_json::Value, String> {
        let script = self.text_audio.script.trim();
        if script.is_empty() {
            return Err(
                "Le script est vide. Écris ou colle du texte avant de générer les clips.".into(),
            );
        }

        let segments = split_script_into_segments(script);
        if segments.is_empty() {
            return Err("Aucun segment de texte n'a pu être extrait du script.".into());
        }

        let track_id = if let Some(id) = target_track_id {
            if !self.tracks.iter().any(|t| t.track_id == id) {
                return Err(format!("La piste cible « {id} » n'existe pas."));
            }
            id
        } else if let Some(existing_track) = self.tracks.iter().find(|t| {
            let lower = t.name.to_lowercase();
            lower.contains("texte") || lower.contains("sous-titre") || lower.contains("piste 1")
        }) {
            existing_track.track_id.clone()
        } else if let Some(first_track) = self.tracks.first() {
            first_track.track_id.clone()
        } else {
            let new_track_id = "track-text-1".to_string();
            self.tracks.push(CompositionTrack {
                track_id: new_track_id.clone(),
                name: "Piste texte".to_string(),
                locked: false,
                visible: true,
                muted: false,
            });
            new_track_id
        };

        let should_replace = replace_existing.unwrap_or(true);
        if should_replace {
            let existing_clip_ids: Vec<String> = self
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .map(|clip| clip.clip_id.clone())
                .collect();

            for clip_id in &existing_clip_ids {
                self.text_clips.retain(|c| c.clip_id != *clip_id);
                self.text_audio.treatments.retain(|t| t.clip_id != *clip_id);
                self.text_audio
                    .decorations
                    .retain(|d| d.clip_id != *clip_id);
                self.text_audio.animations.retain(|a| a.clip_id != *clip_id);
                self.text_audio.motion_elements.retain(|element| {
                    element.anchor.kind != MotionAnchorKind::Clip
                        || element.anchor.clip_id.as_deref() != Some(clip_id.as_str())
                });
                self.keyframes.retain(|key| key.clip_id != *clip_id);
            }
        }

        let mut current_start_us = start_us.unwrap_or(0).max(0);
        let mut created_clip_ids = Vec::new();
        let mut created_passage_ids = Vec::new();
        let mut new_clips = Vec::new();
        let mut new_passages = Vec::new();
        let mut script_char_offset = 0u32;

        for segment in &segments {
            let word_count = segment.split_whitespace().count().max(1);
            let duration_us = ((word_count as i64 * 300_000) + 700_000).clamp(1_500_000, 6_000_000);
            let clip_id = format!("text-clip-{}", uuid::Uuid::new_v4());
            let passage_id = format!("passage-{}", clip_id);

            let clip = TextClip {
                clip_id: clip_id.clone(),
                track_id: track_id.clone(),
                start_us: current_start_us,
                duration_us,
                text: segment.clone(),
                font_size_px: 54.0,
                color_hex: "#FFFFFF".to_string(),
                x_percent: 50.0,
                y_percent: 85.0,
                alignment: TextAlignment::Center,
                bold: true,
                box_style: None,
            };

            let tokens =
                generate_estimated_tokens_for_segment(segment, current_start_us, duration_us);
            let seg_char_count = segment.chars().count() as u32;

            let passage = TextPassage {
                passage_id: passage_id.clone(),
                text: segment.clone(),
                script_start_char: Some(script_char_offset),
                script_end_char: Some(script_char_offset + seg_char_count),
                start_us: current_start_us,
                end_us: current_start_us + duration_us,
                timing_source: TimingSource::Estimated,
                intent: String::new(),
                accents: Vec::new(),
                placement_notes: String::new(),
                review_state: PassageReviewState::InProgress,
                linked_clip_ids: vec![clip_id.clone()],
                source_clip_ids: vec![clip_id.clone()],
                tokens,
                source_outdated: false,
                timeline_outdated: false,
                timeline_changed_clip_ids: Vec::new(),
            };

            created_clip_ids.push(clip_id);
            created_passage_ids.push(passage_id);
            new_clips.push(clip);
            new_passages.push(passage);

            current_start_us += duration_us;
            script_char_offset += seg_char_count + 1;
        }

        for clip in new_clips {
            self.upsert_text_clip(&clip, false)?;
        }

        if should_replace {
            self.text_audio.passages = new_passages;
        } else {
            self.text_audio.passages.extend(new_passages);
        }
        self.text_audio.passage_source_track_id = Some(track_id.clone());
        self.text_audio.script_timeline_sync = false;

        Ok(serde_json::json!({
            "generated_clips_count": created_clip_ids.len(),
            "replaced_existing": should_replace,
            "track_id": track_id,
            "clips": created_clip_ids,
            "passages": created_passage_ids,
        }))
    }

    /// Clears all text clips on the target track (or text tracks if None) and removes associated passages.
    pub fn clear_text_track(
        &mut self,
        target_track_id: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let target_id = if let Some(id) = target_track_id {
            if !self.tracks.iter().any(|t| t.track_id == id) {
                return Err(format!("La piste cible « {id} » n'existe pas."));
            }
            Some(id.to_string())
        } else {
            self.tracks
                .iter()
                .find(|t| {
                    let lower = t.name.to_lowercase();
                    lower.contains("texte")
                        || lower.contains("sous-titre")
                        || lower.contains("piste 1")
                })
                .map(|t| t.track_id.clone())
        };

        let clip_ids_to_remove: Vec<String> = self
            .text_clips
            .iter()
            .filter(|clip| match &target_id {
                Some(tid) => clip.track_id == *tid,
                None => true,
            })
            .map(|clip| clip.clip_id.clone())
            .collect();

        let removed_count = clip_ids_to_remove.len();
        for clip_id in &clip_ids_to_remove {
            self.text_clips.retain(|c| c.clip_id != *clip_id);
            self.text_audio.treatments.retain(|t| t.clip_id != *clip_id);
            self.text_audio
                .decorations
                .retain(|d| d.clip_id != *clip_id);
            self.text_audio.animations.retain(|a| a.clip_id != *clip_id);
            self.text_audio.motion_elements.retain(|element| {
                element.anchor.kind != MotionAnchorKind::Clip
                    || element.anchor.clip_id.as_deref() != Some(clip_id.as_str())
            });
            self.keyframes.retain(|key| key.clip_id != *clip_id);
        }

        self.text_audio.passages.retain(|passage| {
            !passage
                .source_clip_ids
                .iter()
                .any(|id| clip_ids_to_remove.contains(id))
                && !passage
                    .linked_clip_ids
                    .iter()
                    .any(|id| clip_ids_to_remove.contains(id))
        });

        Ok(serde_json::json!({
            "removed_clips_count": removed_count,
            "target_track_id": target_id,
        }))
    }

    /// Reconciles the script with timeline text clips and passages in real time.
    /// Uses sequence alignment to update matched clips in-place (preserving styles,
    /// clip IDs, and manually adjusted timings) while inserting new segments and
    /// removing deleted ones cleanly without duplication.
    pub fn reconcile_script_live(
        &mut self,
        new_script: &str,
        auto_ripple: Option<bool>,
    ) -> Result<serde_json::Value, String> {
        check_text_length(new_script, MAX_SCRIPT_CHARS, "Le script")?;
        let trimmed_script = new_script.trim();
        let new_segments = split_script_into_segments(trimmed_script);

        // Determine or create default text track
        let track_id = if let Some(id) = self.text_audio.passage_source_track_id.clone() {
            if id != ALL_TEXT_TRACKS_SOURCE && self.tracks.iter().any(|t| t.track_id == id) {
                id
            } else if let Some(existing_track) = self.tracks.iter().find(|t| {
                let lower = t.name.to_lowercase();
                lower.contains("texte") || lower.contains("sous-titre") || lower.contains("piste 1")
            }) {
                existing_track.track_id.clone()
            } else if let Some(first_track) = self.tracks.first() {
                first_track.track_id.clone()
            } else {
                let new_track_id = "track-text-1".to_string();
                self.tracks.push(CompositionTrack {
                    track_id: new_track_id.clone(),
                    name: "Piste texte".to_string(),
                    locked: false,
                    visible: true,
                    muted: false,
                });
                new_track_id
            }
        } else if let Some(existing_track) = self.tracks.iter().find(|t| {
            let lower = t.name.to_lowercase();
            lower.contains("texte") || lower.contains("sous-titre") || lower.contains("piste 1")
        }) {
            existing_track.track_id.clone()
        } else if let Some(first_track) = self.tracks.first() {
            first_track.track_id.clone()
        } else {
            let new_track_id = "track-text-1".to_string();
            self.tracks.push(CompositionTrack {
                track_id: new_track_id.clone(),
                name: "Piste texte".to_string(),
                locked: false,
                visible: true,
                muted: false,
            });
            new_track_id
        };

        if new_segments.is_empty() {
            let _ = self.clear_text_track(Some(&track_id));
            self.text_audio.script = new_script.to_string();
            self.text_audio.script_revision = self.text_audio.script_revision.saturating_add(1);
            return Ok(serde_json::json!({
                "reconciled": true,
                "segments_count": 0,
            }));
        }

        // If no existing passages, generate sequentially
        if self.text_audio.passages.is_empty() {
            self.text_audio.script = new_script.to_string();
            let mut gen_res =
                self.generate_clips_from_manual_script(Some(track_id), Some(0), Some(true))?;
            if let Some(obj) = gen_res.as_object_mut() {
                obj.insert("reconciled".to_string(), serde_json::Value::Bool(true));
            }
            return Ok(gen_res);
        }

        let existing_passages = self.text_audio.passages.clone();
        let m = existing_passages.len();
        let n = new_segments.len();

        // Needleman-Wunsch sequence alignment based on word-overlap similarity
        let mut dp = vec![vec![0.0f64; n + 1]; m + 1];
        for i in 0..=m {
            dp[i][0] = -(i as f64) * 0.5;
        }
        for j in 0..=n {
            dp[0][j] = -(j as f64) * 0.5;
        }
        for i in 1..=m {
            for j in 1..=n {
                let sim =
                    segment_word_similarity(&existing_passages[i - 1].text, &new_segments[j - 1]);
                let match_score = if sim >= 0.25 { sim * 2.5 } else { -0.5 };
                let score_diag = dp[i - 1][j - 1] + match_score;
                let score_del = dp[i - 1][j] - 0.5;
                let score_ins = dp[i][j - 1] - 0.5;
                dp[i][j] = score_diag.max(score_del).max(score_ins);
            }
        }

        #[derive(Debug)]
        enum AlignOp {
            Match(usize, usize),
            Insert(usize),
            Delete(usize),
        }

        let mut ops = Vec::new();
        let mut curr_i = m;
        let mut curr_j = n;

        while curr_i > 0 || curr_j > 0 {
            let mut matched = false;
            if curr_i > 0 && curr_j > 0 {
                let sim = segment_word_similarity(
                    &existing_passages[curr_i - 1].text,
                    &new_segments[curr_j - 1],
                );
                let match_score = if sim >= 0.25 { sim * 2.5 } else { -0.5 };
                if (dp[curr_i][curr_j] - (dp[curr_i - 1][curr_j - 1] + match_score)).abs() < 1e-5 {
                    ops.push(AlignOp::Match(curr_i - 1, curr_j - 1));
                    curr_i -= 1;
                    curr_j -= 1;
                    matched = true;
                }
            }
            if !matched {
                if curr_i > 0 && (dp[curr_i][curr_j] - (dp[curr_i - 1][curr_j] - 0.5)).abs() < 1e-5
                {
                    ops.push(AlignOp::Delete(curr_i - 1));
                    curr_i -= 1;
                } else if curr_j > 0 {
                    ops.push(AlignOp::Insert(curr_j - 1));
                    curr_j -= 1;
                } else {
                    break;
                }
            }
        }
        ops.reverse();

        let mut reconciled_passages = Vec::with_capacity(n);
        let mut deleted_clip_ids = Vec::new();

        for op in ops {
            match op {
                AlignOp::Delete(old_idx) => {
                    let passage = &existing_passages[old_idx];
                    for clip_id in &passage.linked_clip_ids {
                        deleted_clip_ids.push(clip_id.clone());
                    }
                    for clip_id in &passage.source_clip_ids {
                        deleted_clip_ids.push(clip_id.clone());
                    }
                }
                AlignOp::Match(old_idx, new_idx) => {
                    let mut passage = existing_passages[old_idx].clone();
                    let new_text = &new_segments[new_idx];
                    if passage.text != *new_text {
                        passage.text = new_text.clone();
                        let word_count = new_text.split_whitespace().count().max(1);
                        let is_estimated = passage.timing_source == TimingSource::Estimated;
                        let new_dur = if is_estimated {
                            ((word_count as i64 * 300_000) + 700_000).clamp(1_500_000, 6_000_000)
                        } else {
                            (passage.end_us - passage.start_us).max(500_000)
                        };
                        passage.end_us = passage.start_us + new_dur;

                        for clip_id in &passage.linked_clip_ids {
                            if let Some(clip) =
                                self.text_clips.iter_mut().find(|c| &c.clip_id == clip_id)
                            {
                                clip.text = new_text.clone();
                                if is_estimated {
                                    clip.duration_us = new_dur;
                                }
                            }
                        }
                        passage.tokens = generate_estimated_tokens_for_segment(
                            new_text,
                            passage.start_us,
                            passage.end_us - passage.start_us,
                        );
                    }
                    reconciled_passages.push(passage);
                }
                AlignOp::Insert(new_idx) => {
                    let new_text = &new_segments[new_idx];
                    let clip_id = format!("text-clip-{}", uuid::Uuid::new_v4());
                    let passage_id = format!("passage-{}", clip_id);
                    let word_count = new_text.split_whitespace().count().max(1);
                    let duration_us =
                        ((word_count as i64 * 300_000) + 700_000).clamp(1_500_000, 6_000_000);

                    let clip = TextClip {
                        clip_id: clip_id.clone(),
                        track_id: track_id.clone(),
                        start_us: 0,
                        duration_us,
                        text: new_text.clone(),
                        font_size_px: 54.0,
                        color_hex: "#FFFFFF".to_string(),
                        x_percent: 50.0,
                        y_percent: 85.0,
                        alignment: TextAlignment::Center,
                        bold: true,
                        box_style: None,
                    };
                    self.text_clips.push(clip);

                    let tokens = generate_estimated_tokens_for_segment(new_text, 0, duration_us);
                    let passage = TextPassage {
                        passage_id: passage_id.clone(),
                        text: new_text.clone(),
                        script_start_char: None,
                        script_end_char: None,
                        start_us: 0,
                        end_us: duration_us,
                        timing_source: TimingSource::Estimated,
                        intent: String::new(),
                        accents: Vec::new(),
                        placement_notes: String::new(),
                        review_state: PassageReviewState::InProgress,
                        linked_clip_ids: vec![clip_id.clone()],
                        source_clip_ids: vec![clip_id.clone()],
                        tokens,
                        source_outdated: false,
                        timeline_outdated: false,
                        timeline_changed_clip_ids: Vec::new(),
                    };
                    reconciled_passages.push(passage);
                }
            }
        }

        for clip_id in &deleted_clip_ids {
            self.text_clips.retain(|c| c.clip_id != *clip_id);
            self.text_audio.treatments.retain(|t| t.clip_id != *clip_id);
            self.text_audio
                .decorations
                .retain(|d| d.clip_id != *clip_id);
            self.text_audio.animations.retain(|a| a.clip_id != *clip_id);
            self.text_audio.motion_elements.retain(|element| {
                element.anchor.kind != MotionAnchorKind::Clip
                    || element.anchor.clip_id.as_deref() != Some(clip_id.as_str())
            });
            self.keyframes.retain(|key| key.clip_id != *clip_id);
        }

        if auto_ripple.unwrap_or(true) {
            let mut current_cursor_us = 0i64;
            for passage in &mut reconciled_passages {
                let duration_us = (passage.end_us - passage.start_us).max(500_000);
                if passage.timing_source == TimingSource::Imported {
                    current_cursor_us = passage.end_us;
                } else {
                    passage.start_us = current_cursor_us;
                    passage.end_us = current_cursor_us + duration_us;
                    for clip_id in &passage.linked_clip_ids {
                        if let Some(clip) =
                            self.text_clips.iter_mut().find(|c| &c.clip_id == clip_id)
                        {
                            clip.start_us = passage.start_us;
                            clip.duration_us = duration_us;
                        }
                    }
                    passage.tokens = generate_estimated_tokens_for_segment(
                        &passage.text,
                        passage.start_us,
                        duration_us,
                    );
                    current_cursor_us = passage.end_us;
                }
            }
        }

        let mut script_char_offset = 0u32;
        for passage in &mut reconciled_passages {
            let seg_char_count = passage.text.chars().count() as u32;
            passage.script_start_char = Some(script_char_offset);
            passage.script_end_char = Some(script_char_offset + seg_char_count);
            script_char_offset += seg_char_count + 1;
        }

        self.text_clips
            .sort_by_key(|c| (c.start_us, c.clip_id.clone()));
        self.text_audio.passages = reconciled_passages;
        self.text_audio.script = new_script.to_string();
        self.text_audio.script_revision = self.text_audio.script_revision.saturating_add(1);
        self.text_audio.passage_source_track_id = Some(track_id.clone());
        self.text_audio.script_timeline_sync = false;

        Ok(serde_json::json!({
            "reconciled": true,
            "segments_count": n,
            "passages_count": self.text_audio.passages.len(),
            "track_id": track_id,
        }))
    }

    /// Synchronizes legacy source-linked passages, then refreshes the global
    /// Script projection from every text-bearing timeline clip.
    /// Existing passage IDs and editorial annotations are kept when their source
    /// clip IDs still exist; missing source clips remain visible for review.
    pub fn sync_text_audio_from_source_track(&mut self) -> Result<bool, String> {
        #[derive(Clone)]
        struct SourcePassageDraft {
            text: String,
            source_clip_ids: Vec<String>,
            start_us: i64,
            end_us: i64,
        }

        let Some(source_track_id) = self.text_audio.passage_source_track_id.clone() else {
            if self.text_audio.script_timeline_sync || self.has_populated_script_timeline_sources()
            {
                return self.sync_script_from_timeline_sources();
            }
            return Ok(false);
        };
        let is_all_tracks = source_track_id == ALL_TEXT_TRACKS_SOURCE;
        if !is_all_tracks
            && !self
                .tracks
                .iter()
                .any(|track| track.track_id == source_track_id)
        {
            return self.sync_script_from_timeline_sources();
        }

        let mut clips = self
            .text_clips
            .iter()
            .filter(|clip| {
                (is_all_tracks || clip.track_id == source_track_id) && !clip.text.trim().is_empty()
            })
            .collect::<Vec<_>>();
        clips.sort_by(|left, right| {
            left.start_us
                .cmp(&right.start_us)
                .then_with(|| left.clip_id.cmp(&right.clip_id))
        });

        if clips.is_empty() {
            // Older compositions can contain a hand-authored script without
            // source clip metadata. Preserve that legacy text until a source
            // passage proves the selected track previously owned the script.
            let source_was_materialized = self
                .text_audio
                .passages
                .iter()
                .any(|passage| !passage.source_clip_ids.is_empty());
            let script_changed = source_was_materialized && !self.text_audio.script.is_empty();
            if script_changed {
                self.text_audio.script.clear();
                self.text_audio.script_revision = self.text_audio.script_revision.saturating_add(1);
            }
            let mut changed = script_changed;
            for passage in &mut self.text_audio.passages {
                let before = passage.clone();
                if !passage.source_clip_ids.is_empty() {
                    passage.source_outdated = true;
                    passage.timeline_outdated = true;
                    passage.review_state = PassageReviewState::NeedsReview;
                } else if script_changed {
                    passage.source_outdated = true;
                    passage.review_state = PassageReviewState::NeedsReview;
                }
                changed |= *passage != before;
            }
            if self.text_audio.script_timeline_sync || self.has_populated_script_timeline_sources()
            {
                changed |= self.sync_script_from_timeline_sources()?;
            }
            return Ok(changed);
        }

        let mut drafts = Vec::<SourcePassageDraft>::new();
        for clip in clips {
            let can_extend_previous = drafts.last().is_some_and(|draft| {
                draft.text == clip.text
                    && draft.end_us == clip.start_us
                    && draft.source_clip_ids.last().is_some_and(|previous_id| {
                        self.linked_clip_groups.iter().any(|group| {
                            group.contains(previous_id) && group.contains(&clip.clip_id)
                        })
                    })
            });
            if can_extend_previous {
                if let Some(draft) = drafts.last_mut() {
                    draft.source_clip_ids.push(clip.clip_id.clone());
                    draft.end_us = clip.start_us.saturating_add(clip.duration_us);
                }
            } else {
                drafts.push(SourcePassageDraft {
                    text: clip.text.clone(),
                    source_clip_ids: vec![clip.clip_id.clone()],
                    start_us: clip.start_us,
                    end_us: clip.start_us.saturating_add(clip.duration_us),
                });
            }
        }

        let script = drafts
            .iter()
            .map(|draft| draft.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if script.chars().count() > MAX_SCRIPT_CHARS {
            return Err(format!(
                "Le texte de la piste source dépasse la limite de {MAX_SCRIPT_CHARS} caractères; la synchronisation est suspendue."
            ));
        }
        let new_passage_count = drafts
            .iter()
            .filter(|draft| {
                !self.text_audio.passages.iter().any(|passage| {
                    passage.source_clip_ids.iter().any(|clip_id| {
                        draft
                            .source_clip_ids
                            .iter()
                            .any(|source_id| source_id == clip_id)
                    })
                })
            })
            .count();
        if self
            .text_audio
            .passages
            .len()
            .saturating_add(new_passage_count)
            > MAX_TEXT_AUDIO_PASSAGES
        {
            return Err(format!(
                "La piste source dépasserait la limite de {MAX_TEXT_AUDIO_PASSAGES} passages; la synchronisation est suspendue."
            ));
        }

        let old_script = self.text_audio.script.clone();
        let script_changed = old_script != script;
        let mut changed = false;
        if script_changed {
            for passage in &mut self.text_audio.passages {
                if !passage.source_clip_ids.is_empty() {
                    continue;
                }
                let before = passage.clone();
                let old_range = unique_script_range(&old_script, &passage.text);
                let new_range = unique_script_range(&script, &passage.text);
                if let (Some(_), Some((start, end))) = (old_range, new_range) {
                    passage.script_start_char = Some(start);
                    passage.script_end_char = Some(end);
                    passage.source_outdated = false;
                } else {
                    passage.source_outdated = true;
                    passage.review_state = PassageReviewState::NeedsReview;
                }
                changed |= *passage != before;
            }
            self.text_audio.script = script;
            self.text_audio.script_revision = self.text_audio.script_revision.saturating_add(1);
            changed = true;
        }

        let mut script_offset = 0usize;
        let active_source_clip_ids = drafts
            .iter()
            .flat_map(|draft| draft.source_clip_ids.iter().cloned())
            .collect::<HashSet<_>>();
        let passage_order_before = self
            .text_audio
            .passages
            .iter()
            .map(|passage| passage.passage_id.clone())
            .collect::<Vec<_>>();
        for draft in &drafts {
            let text_length = draft.text.chars().count();
            let script_start_char = u32::try_from(script_offset)
                .map_err(|_| "Le décalage du script dépasse la limite interne.".to_owned())?;
            let script_end_char = u32::try_from(script_offset.saturating_add(text_length))
                .map_err(|_| "Le décalage du script dépasse la limite interne.".to_owned())?;

            let existing_index = self.text_audio.passages.iter().position(|passage| {
                passage.source_clip_ids.iter().any(|clip_id| {
                    draft
                        .source_clip_ids
                        .iter()
                        .any(|source_id| source_id == clip_id)
                })
            });
            if let Some(index) = existing_index {
                let passage = &mut self.text_audio.passages[index];
                let before = passage.clone();
                let text_changed = passage.text != draft.text;
                let bounds_changed =
                    passage.start_us != draft.start_us || passage.end_us != draft.end_us;

                passage.text.clone_from(&draft.text);
                passage.script_start_char = Some(script_start_char);
                passage.script_end_char = Some(script_end_char);
                passage.source_clip_ids.clone_from(&draft.source_clip_ids);
                passage.source_outdated = false;

                let mut bounds_synchronized = true;
                if bounds_changed {
                    let delta_us = draft.start_us.saturating_sub(passage.start_us);
                    let shifted_tokens_fit = passage.tokens.iter().all(|token| {
                        let start_us = token.start_us.saturating_add(delta_us);
                        let end_us = token.end_us.saturating_add(delta_us);
                        start_us >= draft.start_us && end_us > start_us && end_us <= draft.end_us
                    });
                    if shifted_tokens_fit {
                        for token in &mut passage.tokens {
                            token.start_us = token.start_us.saturating_add(delta_us);
                            token.end_us = token.end_us.saturating_add(delta_us);
                        }
                        passage.start_us = draft.start_us;
                        passage.end_us = draft.end_us;
                        passage.timing_source = TimingSource::Imported;
                    } else {
                        bounds_synchronized = false;
                        passage.timeline_outdated = true;
                        passage.review_state = PassageReviewState::NeedsReview;
                        for clip_id in &draft.source_clip_ids {
                            if !passage.timeline_changed_clip_ids.contains(clip_id) {
                                passage.timeline_changed_clip_ids.push(clip_id.clone());
                            }
                        }
                    }
                }

                if bounds_synchronized {
                    passage
                        .timeline_changed_clip_ids
                        .retain(|clip_id| !draft.source_clip_ids.contains(clip_id));
                    passage.timeline_outdated = !passage.timeline_changed_clip_ids.is_empty();
                }
                if text_changed {
                    passage.review_state = PassageReviewState::NeedsReview;
                }
                changed |= *passage != before;
            } else {
                let passage_id = format!("passage-{}", draft.source_clip_ids.join("-"));
                self.text_audio.passages.push(TextPassage {
                    passage_id,
                    text: draft.text.clone(),
                    script_start_char: Some(script_start_char),
                    script_end_char: Some(script_end_char),
                    start_us: draft.start_us,
                    end_us: draft.end_us,
                    timing_source: TimingSource::Imported,
                    intent: String::new(),
                    accents: Vec::new(),
                    placement_notes: String::new(),
                    review_state: PassageReviewState::InProgress,
                    linked_clip_ids: Vec::new(),
                    source_clip_ids: draft.source_clip_ids.clone(),
                    tokens: Vec::new(),
                    source_outdated: false,
                    timeline_outdated: false,
                    timeline_changed_clip_ids: Vec::new(),
                });
                changed = true;
            }
            script_offset = script_offset.saturating_add(text_length + 1);
        }

        for passage in &mut self.text_audio.passages {
            if passage.source_clip_ids.is_empty()
                || passage
                    .source_clip_ids
                    .iter()
                    .any(|clip_id| active_source_clip_ids.contains(clip_id))
            {
                continue;
            }
            let before = passage.clone();
            passage.source_outdated = true;
            passage.timeline_outdated = true;
            passage.review_state = PassageReviewState::NeedsReview;
            changed |= *passage != before;
        }

        self.text_audio
            .passages
            .sort_by_key(|passage| (passage.start_us, passage.passage_id.clone()));
        changed |= passage_order_before
            != self
                .text_audio
                .passages
                .iter()
                .map(|passage| passage.passage_id.clone())
                .collect::<Vec<_>>();

        self.reconcile_text_audio_timeline_bounds();
        if self.text_audio.script_timeline_sync || self.has_populated_script_timeline_sources() {
            changed |= self.sync_script_from_timeline_sources()?;
        }
        Ok(changed)
    }

    pub fn script_timeline_projection(&self) -> ScriptTimelineProjection {
        let track_order = self
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| (track.track_id.as_str(), index))
            .collect::<HashMap<_, _>>();
        let mut segments = self
            .text_clips
            .iter()
            .filter(|clip| !clip.text.trim().is_empty())
            .map(|clip| ScriptTimelineSegment {
                clip_id: clip.clip_id.clone(),
                track_id: clip.track_id.clone(),
                start_us: clip.start_us,
                end_us: clip.start_us.saturating_add(clip.duration_us),
                text: clip.text.clone(),
                char_start: 0,
                char_end: 0,
                kind: ScriptTimelineItemKind::TextClip,
            })
            .chain(
                self.audio_clips
                    .iter()
                    .filter(|clip| {
                        clip.kind == AudioClipKind::Voiceover
                            && !clip.narration_text.trim().is_empty()
                    })
                    .map(|clip| {
                        let start_us =
                            self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                        ScriptTimelineSegment {
                            clip_id: clip.clip_id.clone(),
                            track_id: clip.track_id.clone(),
                            start_us,
                            end_us: start_us.saturating_add(clip.duration_us),
                            text: clip.narration_text.clone(),
                            char_start: 0,
                            char_end: 0,
                            kind: ScriptTimelineItemKind::AudioNarration,
                        }
                    }),
            )
            .collect::<Vec<_>>();
        let compare_segments = |left: &ScriptTimelineSegment, right: &ScriptTimelineSegment| {
            left.start_us
                .cmp(&right.start_us)
                .then_with(|| {
                    track_order
                        .get(left.track_id.as_str())
                        .copied()
                        .unwrap_or(usize::MAX)
                        .cmp(
                            &track_order
                                .get(right.track_id.as_str())
                                .copied()
                                .unwrap_or(usize::MAX),
                        )
                })
                .then_with(|| left.clip_id.cmp(&right.clip_id))
        };
        segments.sort_by(&compare_segments);
        if segments.is_empty() {
            let mut empty_sources = self
                .text_clips
                .iter()
                .map(|clip| ScriptTimelineSegment {
                    clip_id: clip.clip_id.clone(),
                    track_id: clip.track_id.clone(),
                    start_us: clip.start_us,
                    end_us: clip.start_us.saturating_add(clip.duration_us),
                    text: String::new(),
                    char_start: 0,
                    char_end: 0,
                    kind: ScriptTimelineItemKind::TextClip,
                })
                .chain(
                    self.audio_clips
                        .iter()
                        .filter(|clip| clip.kind == AudioClipKind::Voiceover)
                        .map(|clip| {
                            let start_us =
                                self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                            ScriptTimelineSegment {
                                clip_id: clip.clip_id.clone(),
                                track_id: clip.track_id.clone(),
                                start_us,
                                end_us: start_us.saturating_add(clip.duration_us),
                                text: String::new(),
                                char_start: 0,
                                char_end: 0,
                                kind: ScriptTimelineItemKind::AudioNarration,
                            }
                        }),
                )
                .collect::<Vec<_>>();
            if let Some(anchor) = empty_sources
                .drain(..)
                .min_by(compare_segments)
            {
                segments.push(anchor);
            }
        }
        let mut projection = ScriptTimelineProjection::default();
        let mut char_offset = 0usize;
        for mut segment in segments {
            if !projection.text.is_empty() {
                projection.text.push('\n');
                char_offset = char_offset.saturating_add(1);
            }
            segment.char_start = char_offset;
            char_offset = char_offset.saturating_add(segment.text.chars().count());
            segment.char_end = char_offset;
            projection.text.push_str(&segment.text);
            projection.segments.push(segment);
        }
        projection
    }

    pub fn has_script_timeline_slots(&self) -> bool {
        !self.text_clips.is_empty()
            || self
                .audio_clips
                .iter()
                .any(|clip| clip.kind == AudioClipKind::Voiceover)
    }

    fn has_populated_script_timeline_sources(&self) -> bool {
        self.text_clips
            .iter()
            .any(|clip| !clip.text.trim().is_empty())
            || self.audio_clips.iter().any(|clip| {
                clip.kind == AudioClipKind::Voiceover && !clip.narration_text.trim().is_empty()
            })
    }

    fn append_script_text_clips(
        &mut self,
        text: &str,
        start_us: i64,
    ) -> Result<Vec<String>, String> {
        let segments = split_script_into_segments(text);
        if segments.is_empty() {
            return Ok(Vec::new());
        }

        let durations = segments
            .iter()
            .map(|segment| estimated_script_clip_duration_us(segment))
            .collect::<Vec<_>>();
        let start_us = start_us.max(0);
        let end_us = start_us.saturating_add(durations.iter().sum::<i64>());
        if end_us > MAX_COMPOSITION_DURATION_US {
            return Err(
                "Les nouveaux clips Script dépassent la durée maximale de la composition.".into(),
            );
        }

        let track_is_available = |track_id: &str| {
            !self.text_clips.iter().any(|clip| {
                if clip.track_id != track_id {
                    return false;
                }
                let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
                clip.start_us < end_us && start_us < clip_end_us
            })
        };
        let track_id = self
            .tracks
            .iter()
            .find(|track| {
                !track.locked
                    && track.name.to_lowercase().contains("script")
                    && track_is_available(&track.track_id)
            })
            .or_else(|| {
                self.tracks.iter().find(|track| {
                    !track.locked
                        && self
                            .text_clips
                            .iter()
                            .any(|clip| clip.track_id == track.track_id)
                        && track_is_available(&track.track_id)
                })
            })
            .map(|track| track.track_id.clone());
        let track_id = if let Some(track_id) = track_id {
            track_id
        } else {
            if self.tracks.len() >= MAX_COMPOSITION_TRACKS {
                return Err(format!(
                    "Aucune piste texte modifiable n’est disponible et la composition a atteint sa limite de {MAX_COMPOSITION_TRACKS} pistes."
                ));
            }
            let track_id = format!("script-text-{}", uuid::Uuid::new_v4());
            self.tracks.push(CompositionTrack {
                track_id: track_id.clone(),
                name: "Script".into(),
                locked: false,
                visible: true,
                muted: false,
            });
            track_id
        };

        let mut current_start_us = start_us;
        let mut created_clip_ids = Vec::with_capacity(segments.len());
        for (segment, duration_us) in segments.iter().zip(durations) {
            check_text_length(segment, 20_000, "Le texte du clip Script")?;
            let clip_id = format!("script-text-{}", uuid::Uuid::new_v4());
            self.upsert_text_clip(
                &TextClip {
                    clip_id: clip_id.clone(),
                    track_id: track_id.clone(),
                    start_us: current_start_us,
                    duration_us,
                    text: segment.clone(),
                    font_size_px: 54.0,
                    color_hex: "#FFFFFF".into(),
                    x_percent: 50.0,
                    y_percent: 85.0,
                    alignment: TextAlignment::Center,
                    bold: true,
                    box_style: None,
                },
                false,
            )?;
            current_start_us = current_start_us.saturating_add(duration_us);
            created_clip_ids.push(clip_id);
        }
        Ok(created_clip_ids)
    }

    fn sync_script_from_timeline_sources(&mut self) -> Result<bool, String> {
        let projection = self.script_timeline_projection();
        let has_text = projection
            .segments
            .iter()
            .any(|segment| !segment.text.trim().is_empty());
        let keep_sync =
            has_text || (self.text_audio.script_timeline_sync && self.has_script_timeline_slots());
        let source_text_by_clip = self
            .text_clips
            .iter()
            .map(|clip| (clip.clip_id.as_str(), clip.text.as_str()))
            .chain(
                self.audio_clips
                    .iter()
                    .map(|clip| (clip.clip_id.as_str(), clip.narration_text.as_str())),
            )
            .collect::<HashMap<_, _>>();
        let mut changed = false;
        for passage in &mut self.text_audio.passages {
            let source_text_differs = passage
                .source_clip_ids
                .iter()
                .filter_map(|clip_id| source_text_by_clip.get(clip_id.as_str()))
                .any(|source_text| *source_text != passage.text);
            if source_text_differs
                && (!passage.source_outdated
                    || passage.review_state != PassageReviewState::NeedsReview)
                {
                    passage.source_outdated = true;
                    passage.review_state = PassageReviewState::NeedsReview;
                    changed = true;
                }
        }
        if !keep_sync && !self.text_audio.script_timeline_sync {
            return Ok(changed);
        }
        let script = projection.text;
        let draft_script = self.text_audio.script.replace("\r\n", "\n");
        if let Some(pending_suffix) = draft_script.strip_prefix(&script)
            && !pending_suffix.is_empty()
            && pending_suffix.chars().all(char::is_whitespace)
        {
            // Keep a trailing separator in the editor until it has content.
            // The next keystroke will materialize it as a timeline TextClip.
            return Ok(changed);
        }
        if script.chars().count() > MAX_SCRIPT_CHARS {
            return Err(format!(
                "Les textes de la timeline dépassent la limite de {MAX_SCRIPT_CHARS} caractères du champ Script."
            ));
        }

        if self.text_audio.script != script {
            self.text_audio.script = script;
            self.text_audio.script_revision = self.text_audio.script_revision.saturating_add(1);
            changed = true;
        }
        if self.text_audio.script_timeline_sync != keep_sync {
            self.text_audio.script_timeline_sync = keep_sync;
            changed = true;
        }
        if !keep_sync {
            return Ok(changed);
        }
        Ok(changed)
    }

    fn update_timeline_sources_from_script(
        &mut self,
        text: &str,
    ) -> Result<serde_json::Value, String> {
        check_text_length(text, MAX_SCRIPT_CHARS, "Le script")?;
        let projection = self.script_timeline_projection();
        if projection.segments.is_empty() {
            return Err(
                "Aucun texte de clip ou de narration audio n’est disponible à synchroniser.".into(),
            );
        }

        let normalized = text.replace("\r\n", "\n");
        let has_populated_source = projection
            .segments
            .iter()
            .any(|segment| !segment.text.trim().is_empty());
        if has_populated_source
            && let Some(appended) = normalized.strip_prefix(&projection.text)
            && !appended.is_empty()
        {
            if appended.chars().all(char::is_whitespace) {
                if self.text_audio.script != normalized {
                    self.text_audio.script = normalized;
                    self.text_audio.script_revision =
                        self.text_audio.script_revision.saturating_add(1);
                }
                return Ok(serde_json::json!({"pending_script_separator": true}));
            }

            let newline_offset = appended.find('\n');
            let new_paragraph = newline_offset
                .filter(|offset| appended[..*offset].chars().all(char::is_whitespace))
                .map(|offset| appended[offset + 1..].trim_start_matches('\n'));
            let last_segment = projection.segments.last().expect("populated source exists");
            let sentence_boundary = ends_sentence(&last_segment.text)
                && (appended.chars().next().is_some_and(char::is_whitespace)
                    || last_segment
                        .text
                        .chars()
                        .last()
                        .is_some_and(char::is_whitespace));
            let new_text = new_paragraph.or_else(|| sentence_boundary.then_some(appended.trim()));
            if let Some(new_text) = new_text
                && new_text.chars().any(char::is_alphanumeric)
            {
                let start_us = projection
                    .segments
                    .iter()
                    .map(|segment| segment.end_us)
                    .max()
                    .unwrap_or(0)
                    .max(0);
                if sentence_boundary && new_paragraph.is_none() {
                    match last_segment.kind {
                        ScriptTimelineItemKind::TextClip => {
                            let track_id = self
                                .text_clips
                                .iter()
                                .find(|clip| clip.clip_id == last_segment.clip_id)
                                .map(|clip| clip.track_id.clone());
                            if let Some(_track_id) =
                                track_id.filter(|track_id| !self.track_is_locked(track_id))
                                && let Some(clip) = self
                                    .text_clips
                                    .iter_mut()
                                    .find(|clip| clip.clip_id == last_segment.clip_id)
                            {
                                let trimmed = clip.text.trim_end().to_owned();
                                if clip.text != trimmed {
                                    clip.text = trimmed;
                                }
                            }
                        }
                        ScriptTimelineItemKind::AudioNarration => {
                            let track_id = self
                                .audio_clips
                                .iter()
                                .find(|clip| clip.clip_id == last_segment.clip_id)
                                .map(|clip| clip.track_id.clone());
                            if let Some(_track_id) =
                                track_id.filter(|track_id| !self.track_is_locked(track_id))
                                && let Some(clip) = self
                                    .audio_clips
                                    .iter_mut()
                                    .find(|clip| clip.clip_id == last_segment.clip_id)
                            {
                                let trimmed = clip.narration_text.trim_end().to_owned();
                                if clip.narration_text != trimmed {
                                    clip.narration_text = trimmed;
                                }
                            }
                        }
                    }
                }
                let created_clip_ids = self.append_script_text_clips(new_text, start_us)?;
                if !created_clip_ids.is_empty() {
                    self.text_audio.passage_source_track_id = None;
                    self.text_audio.script_timeline_sync = true;
                    self.sync_script_from_timeline_sources()?;
                    return Ok(serde_json::json!({
                        "updated_text_clips": 0,
                        "updated_audio_narrations": 0,
                        "generated_text_clips": created_clip_ids,
                        "preserved_existing_sources": true,
                        "chronological_append": true
                    }));
                }
            }
        }

        let old_chars = projection.text.chars().collect::<Vec<_>>();
        let new_chars = normalized.chars().collect::<Vec<_>>();
        if old_chars != new_chars {
            let prefix_len = old_chars
                .iter()
                .zip(&new_chars)
                .take_while(|(old, new)| old == new)
                .count();
            let mut suffix_len = old_chars
                .iter()
                .rev()
                .zip(new_chars.iter().rev())
                .take_while(|(old, new)| old == new)
                .count();
            suffix_len = suffix_len.min(old_chars.len().saturating_sub(prefix_len));
            suffix_len = suffix_len.min(new_chars.len().saturating_sub(prefix_len));
            let old_change_end = old_chars.len().saturating_sub(suffix_len);
            let replacement = new_chars[prefix_len..new_chars.len().saturating_sub(suffix_len)]
                .iter()
                .collect::<String>();

            let mut updated_texts = projection
                .segments
                .iter()
                .map(|segment| (segment.clone(), segment.text.clone()))
                .collect::<Vec<_>>();
            let source_line_counts = projection
                .segments
                .iter()
                .map(|segment| segment.text.split('\n').count())
                .collect::<Vec<_>>();
            let existing_line_count = source_line_counts.iter().sum::<usize>();
            let replacement_lines = normalized.split('\n').collect::<Vec<_>>();
            let replace_all_with_matching_lines = prefix_len == 0
                && old_change_end == old_chars.len()
                && replacement_lines.len() == existing_line_count;
            let replace_all_with_additional_lines = prefix_len == 0
                && old_change_end == old_chars.len()
                && replacement_lines.len() > existing_line_count
                && replacement_lines[existing_line_count..]
                    .iter()
                    .any(|line| !line.trim().is_empty());
            let additional_script_text = replace_all_with_additional_lines
                .then(|| replacement_lines[existing_line_count..].join("\n"));

            if replace_all_with_matching_lines || replace_all_with_additional_lines {
                let mut next_line = 0usize;
                for ((_, current_text), line_count) in
                    updated_texts.iter_mut().zip(source_line_counts)
                {
                    *current_text = replacement_lines[next_line..next_line + line_count].join("\n");
                    next_line += line_count;
                }
            } else {
                let target_index = projection
                    .segments
                    .iter()
                    .position(|segment| {
                        prefix_len >= segment.char_start && prefix_len <= segment.char_end
                    })
                    .or_else(|| {
                        projection
                            .segments
                            .iter()
                            .position(|segment| prefix_len < segment.char_start)
                    })
                    .unwrap_or(projection.segments.len() - 1);
                let target_segment = &projection.segments[target_index];
                let target_local_index = prefix_len
                    .saturating_sub(target_segment.char_start)
                    .min(target_segment.text.chars().count());

                for (index, segment) in projection.segments.iter().enumerate() {
                    let overlap_start = prefix_len.max(segment.char_start);
                    let overlap_end = old_change_end.min(segment.char_end);
                    if overlap_start >= overlap_end {
                        continue;
                    }
                    let local_start = overlap_start - segment.char_start;
                    let local_end = overlap_end - segment.char_start;
                    let chars = updated_texts[index].1.chars().collect::<Vec<_>>();
                    let mut next_chars = Vec::with_capacity(chars.len());
                    next_chars.extend_from_slice(&chars[..local_start.min(chars.len())]);
                    next_chars.extend_from_slice(&chars[local_end.min(chars.len())..]);
                    updated_texts[index].1 = next_chars.into_iter().collect();
                }

                if !replacement.is_empty() {
                    let target_chars = updated_texts[target_index].1.chars().collect::<Vec<_>>();
                    let insertion_index = target_local_index.min(target_chars.len());
                    let mut next_chars =
                        Vec::with_capacity(target_chars.len() + replacement.chars().count());
                    next_chars.extend_from_slice(&target_chars[..insertion_index]);
                    next_chars.extend(replacement.chars());
                    next_chars.extend_from_slice(&target_chars[insertion_index..]);
                    updated_texts[target_index].1 = next_chars.into_iter().collect();
                }
            }

            let mut duration_changes = Vec::new();
            for (segment, next_text) in &updated_texts {
                if next_text == &segment.text {
                    continue;
                }
                if self.track_is_locked(&segment.track_id) {
                    return Err(format!(
                        "Le Script ne peut pas modifier l’élément « {} » sur la piste verrouillée. Déverrouille la piste ou ajoute le texte après les sources existantes.",
                        segment.clip_id
                    ));
                }
                if segment.kind == ScriptTimelineItemKind::TextClip
                    && segment.clip_id.starts_with("script-text-")
                    && let Some(clip) = self
                        .text_clips
                        .iter()
                        .find(|clip| clip.clip_id == segment.clip_id)
                {
                    let next_duration_us = estimated_script_clip_duration_us(next_text);
                    if clip.duration_us != next_duration_us {
                        duration_changes.push((
                            clip.clip_id.clone(),
                            clip.start_us,
                            clip.duration_us,
                            next_duration_us,
                        ));
                    }
                }
            }

            let mut generated_clip_starts = HashMap::new();
            for clip in self
                .text_clips
                .iter()
                .filter(|clip| clip.clip_id.starts_with("script-text-"))
            {
                let shift_us = duration_changes
                    .iter()
                    .filter(|(changed_id, changed_start_us, _, _)| {
                        *changed_start_us < clip.start_us
                            || (*changed_start_us == clip.start_us && changed_id < &clip.clip_id)
                    })
                    .map(|(_, _, old_duration_us, next_duration_us)| {
                        next_duration_us.saturating_sub(*old_duration_us)
                    })
                    .sum::<i64>();
                let next_start_us = clip.start_us.saturating_add(shift_us);
                if next_start_us != clip.start_us && self.track_is_locked(&clip.track_id) {
                    return Err(format!(
                        "La durée du script déplacerait l’élément « {} » sur une piste verrouillée. Déverrouille la piste ou garde la durée actuelle.",
                        clip.clip_id
                    ));
                }
                let next_duration_us = duration_changes
                    .iter()
                    .find(|(clip_id, _, _, _)| clip_id == &clip.clip_id)
                    .map(|(_, _, _, duration_us)| *duration_us)
                    .unwrap_or(clip.duration_us);
                if next_start_us < 0
                    || next_start_us.saturating_add(next_duration_us) > MAX_COMPOSITION_DURATION_US
                {
                    return Err(
                        "La nouvelle durée des clips Script dépasserait la durée maximale de la composition.".into(),
                    );
                }
                generated_clip_starts.insert(clip.clip_id.clone(), next_start_us);
            }

            let mut updated_text_clips = 0usize;
            let mut updated_audio_narrations = 0usize;
            for (segment, next_text) in updated_texts {
                check_text_length(&next_text, 20_000, "Le texte de l’élément")?;
                match segment.kind {
                    ScriptTimelineItemKind::TextClip => {
                        if let Some(clip) = self
                            .text_clips
                            .iter_mut()
                            .find(|clip| clip.clip_id == segment.clip_id)
                            && clip.text != next_text
                        {
                            clip.text = next_text;
                            if let Some((_, _, _, duration_us)) = duration_changes
                                .iter()
                                .find(|(clip_id, _, _, _)| clip_id == &segment.clip_id)
                            {
                                clip.duration_us = *duration_us;
                            }
                            updated_text_clips = updated_text_clips.saturating_add(1);
                        }
                    }
                    ScriptTimelineItemKind::AudioNarration => {
                        if let Some(clip) = self
                            .audio_clips
                            .iter_mut()
                            .find(|clip| clip.clip_id == segment.clip_id)
                            && clip.narration_text != next_text
                        {
                            clip.narration_text = next_text;
                            updated_audio_narrations = updated_audio_narrations.saturating_add(1);
                        }
                    }
                }
            }
            for clip in &mut self.text_clips {
                if let Some(start_us) = generated_clip_starts.get(&clip.clip_id) {
                    clip.start_us = *start_us;
                }
            }
            let mut generated_text_clips = Vec::new();
            if let Some(additional_script_text) = additional_script_text {
                let start_us = self
                    .script_timeline_projection()
                    .segments
                    .iter()
                    .map(|segment| segment.end_us)
                    .max()
                    .unwrap_or(0)
                    .max(0);
                generated_text_clips =
                    self.append_script_text_clips(&additional_script_text, start_us)?;
            }
            let next_projection = self.script_timeline_projection();
            if next_projection.text.chars().count() > MAX_SCRIPT_CHARS {
                return Err(format!(
                    "Les textes de la timeline dépassent la limite de {MAX_SCRIPT_CHARS} caractères du champ Script."
                ));
            }
            if self.text_audio.script != next_projection.text {
                self.text_audio.script = next_projection.text;
                self.text_audio.script_revision = self.text_audio.script_revision.saturating_add(1);
            }

            self.sync_script_from_timeline_sources()?;

            return Ok(serde_json::json!({
                "updated_text_clips": updated_text_clips,
                "updated_audio_narrations": updated_audio_narrations,
                "updated_sources": updated_text_clips + updated_audio_narrations,
                "generated_text_clips": generated_text_clips,
                "preserved_tracks": true,
                "preserved_timecodes": true
            }));
        }

        Ok(serde_json::json!({
            "updated_text_clips": 0,
            "updated_audio_narrations": 0,
            "updated_sources": 0,
            "preserved_tracks": true,
            "preserved_timecodes": true
        }))
    }

    /// Prunes text-audio references for deleted clips:
    /// - Removes treatments, decorations, animations, and audio tied to deleted clips.
    /// - Removes clip-anchored motion elements for deleted clips.
    /// - Removes deleted clip IDs from passage linked_clip_ids and timeline_changed_clip_ids.
    /// - For passages with source_clip_ids: removes deleted clips from source_clip_ids.
    ///   If all source clips for a passage were deleted, removes that passage and any elements anchored to it.
    pub fn prune_text_audio_for_deleted_clips(&mut self, deleted_clip_ids: &[String]) {
        if deleted_clip_ids.is_empty() {
            return;
        }
        let deleted_set: HashSet<&str> = deleted_clip_ids.iter().map(|id| id.as_str()).collect();

        self.text_audio
            .treatments
            .retain(|t| !deleted_set.contains(t.clip_id.as_str()));
        self.text_audio
            .decorations
            .retain(|d| !deleted_set.contains(d.clip_id.as_str()));
        self.text_audio
            .animations
            .retain(|a| !deleted_set.contains(a.clip_id.as_str()));
        self.text_audio
            .audio
            .retain(|a| !deleted_set.contains(a.clip_id.as_str()));
        self.text_audio.motion_elements.retain(|element| {
            element.anchor.kind != MotionAnchorKind::Clip
                || element
                    .anchor
                    .clip_id
                    .as_deref()
                    .is_none_or(|id| !deleted_set.contains(id))
        });

        let mut removed_passage_ids = HashSet::new();
        self.text_audio.passages.retain_mut(|passage| {
            passage
                .linked_clip_ids
                .retain(|id| !deleted_set.contains(id.as_str()));
            passage
                .timeline_changed_clip_ids
                .retain(|id| !deleted_set.contains(id.as_str()));

            if !passage.source_clip_ids.is_empty() {
                passage
                    .source_clip_ids
                    .retain(|id| !deleted_set.contains(id.as_str()));
                if passage.source_clip_ids.is_empty() {
                    removed_passage_ids.insert(passage.passage_id.clone());
                    return false;
                }
            }
            true
        });

        if !removed_passage_ids.is_empty() {
            self.text_audio.motion_elements.retain(|element| {
                (element.anchor.kind != MotionAnchorKind::Passage
                    && element.anchor.kind != MotionAnchorKind::Token)
                    || element
                        .anchor
                        .passage_id
                        .as_deref()
                        .is_none_or(|id| !removed_passage_ids.contains(id))
            });
            self.text_audio.reviews.retain(|r| {
                r.passage_id
                    .as_deref()
                    .is_none_or(|id| !removed_passage_ids.contains(id))
            });
            self.text_audio.audio.retain(|a| {
                a.anchor.as_ref().is_none_or(|anchor| {
                    anchor
                        .passage_id
                        .as_deref()
                        .is_none_or(|id| !removed_passage_ids.contains(id))
                })
            });
        }
    }

    /// Reconciles passage and token timings against the current composition duration:
    /// - If duration > 0, removes passages starting at or beyond duration.
    /// - Clamps passages and tokens ending past duration to duration.
    /// - Removes any orphaned motion elements, reviews, or audio anchors.
    pub fn reconcile_text_audio_timeline_bounds(&mut self) {
        let duration = self.duration_us();
        if duration <= 0 {
            return;
        }

        let mut removed_passage_ids = HashSet::new();
        self.text_audio.passages.retain_mut(|passage| {
            if passage.start_us >= duration {
                removed_passage_ids.insert(passage.passage_id.clone());
                return false;
            }
            if passage.end_us > duration {
                passage.end_us = duration;
                passage.tokens.retain(|tok| tok.start_us < duration);
                for token in &mut passage.tokens {
                    if token.end_us > duration {
                        token.end_us = duration;
                    }
                }
                passage.tokens.retain(|tok| tok.end_us > tok.start_us);
                passage.timeline_outdated = true;
                passage.review_state = PassageReviewState::NeedsReview;
            }
            true
        });

        if !removed_passage_ids.is_empty() {
            self.text_audio.motion_elements.retain(|element| {
                (element.anchor.kind != MotionAnchorKind::Passage
                    && element.anchor.kind != MotionAnchorKind::Token)
                    || element
                        .anchor
                        .passage_id
                        .as_deref()
                        .is_none_or(|id| !removed_passage_ids.contains(id))
            });
            self.text_audio.reviews.retain(|r| {
                r.passage_id
                    .as_deref()
                    .is_none_or(|id| !removed_passage_ids.contains(id))
            });
            self.text_audio.audio.retain(|a| {
                a.anchor.as_ref().is_none_or(|anchor| {
                    anchor
                        .passage_id
                        .as_deref()
                        .is_none_or(|id| !removed_passage_ids.contains(id))
                })
            });
        }
    }

    pub fn effective_audio_clip_start_us(&self, clip_id: &str, fallback_us: i64) -> i64 {
        let Some(anchor) = self
            .text_audio
            .audio
            .iter()
            .find(|treatment| treatment.clip_id == clip_id)
            .and_then(|treatment| treatment.anchor.as_ref())
        else {
            return fallback_us;
        };
        let anchored_time = match anchor.kind {
            AudioAnchorKind::Passage => anchor.passage_id.as_deref().and_then(|id| {
                self.text_audio
                    .passages
                    .iter()
                    .find(|passage| passage.passage_id == id)
                    .map(|passage| passage.start_us)
            }),
            AudioAnchorKind::Token => anchor.token_id.as_deref().and_then(|id| {
                self.text_audio
                    .passages
                    .iter()
                    .flat_map(|passage| passage.tokens.iter())
                    .find(|token| token.token_id == id)
                    .map(|token| token.start_us)
            }),
            AudioAnchorKind::Time => anchor.time_us,
        };
        anchored_time.map_or(fallback_us, |time| {
            time.saturating_add(anchor.offset_us).max(0)
        })
    }

    fn upsert_text_clip(&mut self, clip: &TextClip, require_existing: bool) -> Result<(), String> {
        if clip.clip_id.trim().is_empty() || clip.clip_id.len() > 160 {
            return Err(
                "L’identifiant du clip texte est obligatoire (160 caractères maximum).".into(),
            );
        }
        if self
            .video_clips
            .iter()
            .any(|item| item.clip_id == clip.clip_id)
            || self
                .image_clips
                .iter()
                .any(|item| item.clip_id == clip.clip_id)
            || self
                .audio_clips
                .iter()
                .any(|item| item.clip_id == clip.clip_id)
        {
            return Err(format!(
                "L’identifiant « {} » est déjà utilisé par un autre type de clip.",
                clip.clip_id
            ));
        }
        if !self
            .tracks
            .iter()
            .any(|track| track.track_id == clip.track_id)
        {
            return Err("Le clip texte pointe vers une piste absente de la composition.".into());
        }
        if clip.start_us < 0
            || clip.duration_us <= 0
            || clip.start_us.saturating_add(clip.duration_us) > MAX_COMPOSITION_DURATION_US
        {
            return Err("Les bornes de durée du clip texte sont invalides.".into());
        }
        check_text_length(&clip.text, 20_000, "Le texte du clip")?;
        let existing_text_clip = self
            .text_clips
            .iter()
            .any(|item| item.clip_id == clip.clip_id);
        if require_existing && !existing_text_clip {
            return Err(format!(
                "Le clip texte « {} » n’existe pas; utilisez add_text_clip.",
                clip.clip_id
            ));
        }
        if !require_existing && existing_text_clip {
            return Err(format!(
                "Le clip texte « {} » existe déjà; utilisez update_text_clip pour le modifier.",
                clip.clip_id
            ));
        }
        if let Some(existing) = self
            .text_clips
            .iter_mut()
            .find(|item| item.clip_id == clip.clip_id)
        {
            *existing = clip.clone();
        } else {
            self.text_clips.push(clip.clone());
        }
        Ok(())
    }

    fn remove_text_clip(&mut self, clip_id: &str) -> Result<serde_json::Value, String> {
        if !self.text_clips.iter().any(|clip| clip.clip_id == clip_id) {
            return Err("Ce clip texte n’existe pas.".into());
        }
        if self
            .sequences
            .iter()
            .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
        {
            return Err(
                "Ce clip texte appartient à une séquence narrative; retirez-le d’abord de la séquence.".into(),
            );
        }
        self.text_clips.retain(|clip| clip.clip_id != clip_id);
        self.text_audio
            .treatments
            .retain(|treatment| treatment.clip_id != clip_id);
        self.text_audio
            .decorations
            .retain(|decoration| decoration.clip_id != clip_id);
        self.text_audio
            .animations
            .retain(|animation| animation.clip_id != clip_id);
        self.text_audio.motion_elements.retain(|element| {
            element.anchor.kind != MotionAnchorKind::Clip
                || element.anchor.clip_id.as_deref() != Some(clip_id)
        });
        self.keyframes.retain(|key| key.clip_id != clip_id);
        for passage in &mut self.text_audio.passages {
            let linked = passage
                .linked_clip_ids
                .iter()
                .any(|linked| linked == clip_id);
            let source = passage
                .source_clip_ids
                .iter()
                .any(|source| source == clip_id);
            if linked || source {
                passage.linked_clip_ids.retain(|linked| linked != clip_id);
                passage.timeline_outdated = true;
                if !passage
                    .timeline_changed_clip_ids
                    .iter()
                    .any(|changed| changed == clip_id)
                {
                    passage.timeline_changed_clip_ids.push(clip_id.to_owned());
                }
                if passage.review_state == PassageReviewState::Reviewed {
                    passage.review_state = PassageReviewState::NeedsReview;
                }
            }
        }
        self.normalize_linked_clip_groups();
        Ok(serde_json::json!({"deleted": clip_id}))
    }

    pub fn apply_text_audio_edits(
        &mut self,
        edits: &[TextAudioEdit],
    ) -> Result<Vec<serde_json::Value>, String> {
        if edits.is_empty() || edits.len() > 1_000 {
            return Err("Le lot texte & audio doit contenir de 1 à 1 000 opérations.".into());
        }
        let mut candidate = self.clone();
        let mut results = Vec::with_capacity(edits.len());
        for (index, edit) in edits.iter().enumerate() {
            results.push(candidate.apply_text_audio_edit(edit).map_err(|error| {
                format!("Opération texte & audio {} refusée : {error}", index + 1)
            })?);
        }
        candidate.sync_text_audio_from_source_track()?;
        candidate.validate()?;
        *self = candidate;
        Ok(results)
    }

    pub fn apply_text_audio_edit(
        &mut self,
        edit: &TextAudioEdit,
    ) -> Result<serde_json::Value, String> {
        match edit {
            TextAudioEdit::SetVoiceoverScript { clip_id, text } => {
                check_text_length(text, MAX_SCRIPT_CHARS, "Le texte de narration")?;
                let Some(index) = self
                    .audio_clips
                    .iter()
                    .position(|clip| clip.clip_id == *clip_id)
                else {
                    return Err(
                        "Le clip voix off demandé n’existe pas dans cette composition.".into(),
                    );
                };
                let clip = &self.audio_clips[index];
                if clip.kind != AudioClipKind::Voiceover {
                    return Err("Le texte ne peut être associé qu’à un clip voix off.".into());
                }
                if self
                    .tracks
                    .iter()
                    .any(|track| track.track_id == clip.track_id && track.locked)
                {
                    return Err("La piste de la voix off est verrouillée.".into());
                }
                let changed = clip.narration_text != *text;
                self.audio_clips[index].narration_text.clone_from(text);
                self.text_audio.passage_source_track_id = None;
                self.text_audio.script_timeline_sync = true;
                self.sync_script_from_timeline_sources()?;
                Ok(serde_json::json!({
                    "clip_id": clip_id,
                    "narration_characters": text.chars().count(),
                    "changed": changed,
                    "script_revision": self.text_audio.script_revision
                }))
            }
            TextAudioEdit::SetScript { text } => {
                if !self.script_timeline_projection().segments.is_empty() {
                    self.text_audio.script_timeline_sync = true;
                    self.text_audio.passage_source_track_id = None;
                    return self.update_timeline_sources_from_script(text);
                }
                if let Some(source_track) = self.text_audio.passage_source_track_id.as_deref() {
                    let has_source_clips = self.text_clips.iter().any(|clip| {
                        !clip.text.trim().is_empty()
                            && (source_track == ALL_TEXT_TRACKS_SOURCE
                                || clip.track_id == source_track)
                    });
                    if has_source_clips {
                        return Err(
                            "Le script est synchronisé depuis la piste source. Choisis Script manuel avant de le modifier directement.".into(),
                        );
                    }
                    self.text_audio.passage_source_track_id = None;
                }
                check_text_length(text, MAX_SCRIPT_CHARS, "Le script")?;
                if self.text_audio.script != *text {
                    let old_script = self.text_audio.script.clone();
                    self.text_audio.script = text.clone();
                    self.text_audio.script_revision =
                        self.text_audio.script_revision.saturating_add(1);
                    for passage in &mut self.text_audio.passages {
                        let old_range = unique_script_range(&old_script, &passage.text);
                        let new_range = unique_script_range(text, &passage.text);
                        if let (Some(_), Some((start, end))) = (old_range, new_range) {
                            passage.script_start_char = Some(start);
                            passage.script_end_char = Some(end);
                            passage.source_outdated = false;
                            if passage.review_state == PassageReviewState::NeedsReview
                                && !passage.timeline_outdated
                            {
                                passage.review_state = PassageReviewState::InProgress;
                            }
                        } else {
                            passage.source_outdated = true;
                            passage.review_state = PassageReviewState::NeedsReview;
                        }
                    }
                }
                if !text.trim().is_empty() {
                    let created_clip_ids = self.append_script_text_clips(text, 0)?;
                    if !created_clip_ids.is_empty() {
                        self.text_audio.passage_source_track_id = None;
                        self.text_audio.script_timeline_sync = true;
                        self.sync_script_from_timeline_sources()?;
                        return Ok(serde_json::json!({
                            "script_revision": self.text_audio.script_revision,
                            "generated_text_clips": created_clip_ids,
                            "chronological_append": true
                        }));
                    }
                }
                Ok(serde_json::json!({"script_revision": self.text_audio.script_revision}))
            }
            TextAudioEdit::SetPassageSourceTrack { track_id } => {
                if let Some(track_id) = track_id
                    && track_id != ALL_TEXT_TRACKS_SOURCE
                        && !self.tracks.iter().any(|track| track.track_id == *track_id)
                    {
                        return Err(
                            "La piste source choisie n’existe pas dans cette composition.".into(),
                        );
                    }
                self.text_audio.passage_source_track_id.clone_from(track_id);
                self.sync_text_audio_from_source_track()?;
                Ok(serde_json::json!({"passage_source_track_id": track_id}))
            }
            TextAudioEdit::SetScriptTimelineSync { enabled } => {
                let projection = self.script_timeline_projection();
                if *enabled && projection.segments.is_empty() {
                    return Err(
                        "Ajoute d’abord du texte sur la timeline pour activer sa projection dans Script.".into(),
                    );
                }
                if *enabled
                    && !self.has_populated_script_timeline_sources()
                    && !self.text_audio.script.trim().is_empty()
                {
                    let script = self.text_audio.script.clone();
                    self.update_timeline_sources_from_script(&script)?;
                }
                self.text_audio.passage_source_track_id = None;
                self.text_audio.script_timeline_sync = *enabled;
                if *enabled {
                    self.sync_script_from_timeline_sources()?;
                }
                Ok(serde_json::json!({"script_timeline_sync": enabled}))
            }
            TextAudioEdit::GenerateClipsFromManualScript {
                track_id,
                start_us,
                replace_existing,
            } => self.generate_clips_from_manual_script(
                track_id.clone(),
                *start_us,
                *replace_existing,
            ),
            TextAudioEdit::ClearTextTrack { track_id } => {
                self.clear_text_track(track_id.as_deref())
            }
            TextAudioEdit::ReconcileScriptLive { text, auto_ripple } => {
                self.reconcile_script_live(text, *auto_ripple)
            }
            TextAudioEdit::AddTextClip { clip, treatment } => {
                let mut candidate = self.clone();
                candidate.upsert_text_clip(clip, false)?;
                if let Some(treatment) = treatment {
                    if treatment.clip_id != clip.clip_id {
                        return Err(
                            "Le traitement textuel doit viser le clip texte qu’il accompagne."
                                .into(),
                        );
                    }
                    upsert_by(
                        &mut candidate.text_audio.treatments,
                        treatment.clone(),
                        |item| item.clip_id.clone(),
                        MAX_TEXT_AUDIO_ITEMS,
                        "traitements texte",
                    )?;
                }
                *self = candidate;
                Ok(serde_json::json!({"clip_id": clip.clip_id, "created": true}))
            }
            TextAudioEdit::UpdateTextClip { clip } => {
                self.upsert_text_clip(clip, true)?;
                Ok(serde_json::json!({"clip_id": clip.clip_id, "updated": true}))
            }
            TextAudioEdit::RemoveTextClip { clip_id } => self.remove_text_clip(clip_id),
            TextAudioEdit::ApplyMotionTemplate {
                template_id,
                instance_id,
                parameters,
            } => super::text_motion_templates::apply_motion_template(
                self,
                template_id,
                parameters,
                instance_id.as_deref(),
            ),
            TextAudioEdit::AddMotionElement { element } => {
                validate_motion_element(element)?;
                validate_motion_element_against(self, element)?;
                if self.text_audio.motion_elements.len() >= MAX_MOTION_ELEMENTS {
                    return Err(format!(
                        "L’atelier atteint la limite de {MAX_MOTION_ELEMENTS} éléments de motion design."
                    ));
                }
                if self
                    .text_audio
                    .motion_elements
                    .iter()
                    .any(|existing| existing.element_id == element.element_id)
                {
                    return Err(format!(
                        "L’élément de motion design « {} » existe déjà.",
                        element.element_id
                    ));
                }
                self.text_audio.motion_elements.push(element.clone());
                if let Err(error) = validate_motion_budget_for_profile(
                    &self.text_audio.motion_elements,
                    self.text_audio.creative.cost_profile,
                ) {
                    self.text_audio.motion_elements.pop();
                    return Err(error);
                }
                Ok(serde_json::json!({"element_id": element.element_id, "created": true}))
            }
            TextAudioEdit::UpdateMotionElement { element } => {
                validate_motion_element(element)?;
                validate_motion_element_against(self, element)?;
                let index = self
                    .text_audio
                    .motion_elements
                    .iter()
                    .position(|existing| existing.element_id == element.element_id)
                    .ok_or_else(|| {
                        format!(
                            "L’élément de motion design « {} » n’existe pas; utilisez add_motion_element.",
                            element.element_id
                        )
                    })?;
                let previous =
                    std::mem::replace(&mut self.text_audio.motion_elements[index], element.clone());
                if let Err(error) = validate_motion_budget_for_profile(
                    &self.text_audio.motion_elements,
                    self.text_audio.creative.cost_profile,
                ) {
                    self.text_audio.motion_elements[index] = previous;
                    return Err(error);
                }
                Ok(serde_json::json!({"element_id": element.element_id, "updated": true}))
            }
            TextAudioEdit::RemoveMotionElement { element_id } => {
                let before = self.text_audio.motion_elements.len();
                self.text_audio
                    .motion_elements
                    .retain(|existing| existing.element_id != *element_id);
                if before == self.text_audio.motion_elements.len() {
                    return Err("Cet élément de motion design n’existe pas.".into());
                }
                Ok(serde_json::json!({"deleted": element_id}))
            }
            TextAudioEdit::SetCreativeDirection { direction } => {
                validate_creative_direction(direction)?;
                validate_motion_budget_for_profile(
                    &self.text_audio.motion_elements,
                    direction.cost_profile,
                )?;
                self.text_audio.creative = direction.clone();
                Ok(serde_json::json!({"creative_direction_updated": true}))
            }
            TextAudioEdit::UpsertPassage { passage } => {
                validate_passage(passage)?;
                if let Some(existing) = self
                    .text_audio
                    .passages
                    .iter_mut()
                    .find(|item| item.passage_id == passage.passage_id)
                {
                    let changed = existing != passage;
                    let mut updated = passage.clone();
                    if existing.timeline_outdated {
                        updated.timeline_outdated = true;
                        for clip_id in &existing.timeline_changed_clip_ids {
                            if !updated.timeline_changed_clip_ids.contains(clip_id) {
                                updated.timeline_changed_clip_ids.push(clip_id.clone());
                            }
                        }
                    }
                    // Provenance is owned by source-track synchronization, not
                    // by an annotation edit supplied by the UI or an agent.
                    let text_changed = existing.text != passage.text;
                    updated
                        .source_clip_ids
                        .clone_from(&existing.source_clip_ids);
                    *existing = updated;
                    if text_changed {
                        for clip_id in existing
                            .source_clip_ids
                            .iter()
                            .chain(existing.linked_clip_ids.iter())
                        {
                            if let Some(clip) =
                                self.text_clips.iter_mut().find(|c| &c.clip_id == clip_id)
                            {
                                clip.text = passage.text.clone();
                            }
                        }
                    }
                    if changed {
                        existing.review_state = if existing.timeline_outdated
                            || passage.review_state == PassageReviewState::Reviewed
                        {
                            PassageReviewState::NeedsReview
                        } else {
                            PassageReviewState::InProgress
                        };
                    }
                } else {
                    if self.text_audio.passages.len() >= MAX_TEXT_AUDIO_PASSAGES {
                        return Err("Trop de passages dans l’atelier.".into());
                    }
                    let mut manual_passage = passage.clone();
                    manual_passage.source_clip_ids.clear();
                    self.text_audio.passages.push(manual_passage);
                }
                self.text_audio
                    .passages
                    .sort_by_key(|item| (item.start_us, item.passage_id.clone()));
                Ok(serde_json::json!({"passage_id": passage.passage_id}))
            }
            TextAudioEdit::DeletePassage { passage_id } => {
                if self.text_audio.passage_source_track_id.is_some()
                    && self.text_audio.passages.iter().any(|item| {
                        item.passage_id == *passage_id && !item.source_clip_ids.is_empty()
                    })
                {
                    return Err(
                        "Ce passage suit les clips de la piste source. Passe en Script manuel avant de le supprimer.".into(),
                    );
                }
                let before = self.text_audio.passages.len();
                self.text_audio
                    .passages
                    .retain(|item| item.passage_id != *passage_id);
                if before == self.text_audio.passages.len() {
                    return Err("Ce passage n’existe pas.".into());
                }
                Ok(serde_json::json!({"deleted": passage_id}))
            }
            TextAudioEdit::SetReviewState { passage_id, state } => {
                let passage = self
                    .text_audio
                    .passages
                    .iter_mut()
                    .find(|item| item.passage_id == *passage_id)
                    .ok_or("Ce passage n’existe pas.")?;
                passage.review_state = *state;
                if *state == PassageReviewState::Reviewed {
                    passage.source_outdated = false;
                    passage.timeline_outdated = false;
                    passage.timeline_changed_clip_ids.clear();
                }
                Ok(serde_json::json!({"passage_id": passage_id, "state": state}))
            }
            TextAudioEdit::SetTreatment { treatment } => upsert_by(
                &mut self.text_audio.treatments,
                treatment.clone(),
                |item| item.clip_id.clone(),
                MAX_TEXT_AUDIO_ITEMS,
                "traitements texte",
            ),
            TextAudioEdit::RemoveTreatment { clip_id } => {
                remove_by(&mut self.text_audio.treatments, clip_id, |item| {
                    item.clip_id.clone()
                })
            }
            TextAudioEdit::SetDecoration { decoration } => upsert_by(
                &mut self.text_audio.decorations,
                decoration.clone(),
                |item| item.decoration_id.clone(),
                MAX_TEXT_AUDIO_ITEMS,
                "décorations",
            ),
            TextAudioEdit::RemoveDecoration { decoration_id } => {
                remove_by(&mut self.text_audio.decorations, decoration_id, |item| {
                    item.decoration_id.clone()
                })
            }
            TextAudioEdit::SetAnimation { animation } => {
                validate_animation(animation)?;
                upsert_by(
                    &mut self.text_audio.animations,
                    animation.clone(),
                    |item| item.animation_id.clone(),
                    MAX_TEXT_AUDIO_ITEMS,
                    "animations texte",
                )
            }
            TextAudioEdit::SetAnimations { animations } => {
                if animations.is_empty() || animations.len() > MAX_TEXT_AUDIO_ITEMS {
                    return Err("SetAnimations doit contenir de 1 à 50 000 animations.".into());
                }
                let mut candidate = self.text_audio.animations.clone();
                let mut ids = HashSet::new();
                for animation in animations {
                    if animation.animation_id.trim().is_empty()
                        || !ids.insert(animation.animation_id.as_str())
                    {
                        return Err(
                            "Les identifiants du lot d’animations doivent être uniques.".into()
                        );
                    }
                    validate_animation(animation)?;
                    candidate.retain(|existing| {
                        !(existing.clip_id == animation.clip_id
                            && existing.target == animation.target
                            && existing.target_id == animation.target_id
                            && existing.recipe == animation.recipe)
                    });
                    upsert_by(
                        &mut candidate,
                        animation.clone(),
                        |item| item.animation_id.clone(),
                        MAX_TEXT_AUDIO_ITEMS,
                        "animations texte",
                    )?;
                }
                self.text_audio.animations = candidate;
                Ok(serde_json::json!({"saved": animations.len()}))
            }
            TextAudioEdit::RemoveAnimation { animation_id } => {
                remove_by(&mut self.text_audio.animations, animation_id, |item| {
                    item.animation_id.clone()
                })
            }
            TextAudioEdit::SetAudioTreatment { treatment } => upsert_by(
                &mut self.text_audio.audio,
                treatment.clone(),
                |item| item.clip_id.clone(),
                MAX_TEXT_AUDIO_ITEMS,
                "traitements audio",
            ),
            TextAudioEdit::RemoveAudioTreatment { clip_id } => {
                remove_by(&mut self.text_audio.audio, clip_id, |item| {
                    item.clip_id.clone()
                })
            }
            TextAudioEdit::SetAudioBusGain { bus, gain } => {
                if !gain.is_finite() || !(0.0..=MAX_AUDIO_BUS_GAIN).contains(gain) {
                    return Err(format!(
                        "Le gain du bus doit rester entre 0 et {MAX_AUDIO_BUS_GAIN}."
                    ));
                }
                self.text_audio.buses.set_gain(*bus, *gain);
                Ok(serde_json::json!({"bus": bus, "gain": gain}))
            }
            TextAudioEdit::AddReview { record } => {
                if record.review_id.trim().is_empty() || record.observation.len() > 20_000 {
                    return Err("Cette observation de revue est invalide.".into());
                }
                if self.revision == 0 || record.revision != self.revision {
                    return Err(
                        "La revue doit viser la révision enregistrée exactement examinée.".into(),
                    );
                }
                if self
                    .text_audio
                    .reviews
                    .iter()
                    .any(|item| item.review_id == record.review_id)
                {
                    return Err("Cet identifiant de revue existe déjà.".into());
                }
                self.text_audio.reviews.push(record.clone());
                if let Some(passage_id) = record.passage_id.as_deref()
                    && let Some(passage) = self
                        .text_audio
                        .passages
                        .iter_mut()
                        .find(|passage| passage.passage_id == passage_id)
                        && passage.review_state == PassageReviewState::Reviewed {
                            passage.review_state = PassageReviewState::NeedsReview;
                        }
                Ok(serde_json::json!({"review_id": record.review_id}))
            }
            TextAudioEdit::ResolveIssue {
                review_id,
                issue_id,
                resolved,
            } => {
                let record = self
                    .text_audio
                    .reviews
                    .iter_mut()
                    .find(|item| item.review_id == *review_id)
                    .ok_or("Cette revue n’existe pas.")?;
                let issue = record
                    .issues
                    .iter_mut()
                    .find(|item| item.issue_id == *issue_id)
                    .ok_or("Ce problème n’existe pas dans cette revue.")?;
                issue.resolved = *resolved;
                Ok(
                    serde_json::json!({"review_id": review_id, "issue_id": issue_id, "resolved": resolved}),
                )
            }
        }
    }

    pub fn text_audio_diagnostics(&self) -> Vec<serde_json::Value> {
        let mut diagnostics = Vec::new();
        let clip_exists = |id: &str| self.clip_exists(id);
        let token_ids = self
            .text_audio
            .passages
            .iter()
            .flat_map(|p| p.tokens.iter().map(|t| t.token_id.as_str()))
            .collect::<HashSet<_>>();
        let duration = self.duration_us();
        if let Some(track_id) = self.text_audio.passage_source_track_id.as_deref()
            && track_id != ALL_TEXT_TRACKS_SOURCE
            && !self.tracks.iter().any(|track| track.track_id == track_id)
        {
            diagnostic(
                &mut diagnostics,
                "passage_source_track_missing",
                "error",
                track_id,
                0,
                0,
                "La piste qui alimente le script n’existe plus. Choisir une nouvelle piste source ou Script manuel.",
            );
        }
        for passage in &self.text_audio.passages {
            if passage.source_outdated {
                diagnostic(
                    &mut diagnostics,
                    "script_source_changed",
                    "warning",
                    &passage.passage_id,
                    passage.start_us,
                    passage.end_us,
                    "Le script a changé depuis la préparation de ce passage.",
                );
            }
            if passage.timeline_outdated {
                let changed = if passage.timeline_changed_clip_ids.is_empty() {
                    "un clip lié".to_owned()
                } else {
                    passage.timeline_changed_clip_ids.join(", ")
                };
                diagnostic(
                    &mut diagnostics,
                    "linked_clip_timeline_changed",
                    "warning",
                    &passage.passage_id,
                    passage.start_us,
                    passage.end_us,
                    &format!(
                        "Le clip lié {changed} a changé dans la timeline. Vérifier et resynchroniser ce passage, même si ses bornes se recouvrent encore."
                    ),
                );
            }
            if passage.start_us < 0
                || passage.end_us <= passage.start_us
                || (duration > 0 && passage.end_us > duration)
            {
                diagnostic(
                    &mut diagnostics,
                    "passage_timing_invalid",
                    "error",
                    &passage.passage_id,
                    passage.start_us,
                    passage.end_us,
                    "Les bornes du passage ne correspondent pas à la durée de la composition.",
                );
            }
            if passage.timing_source == TimingSource::Estimated {
                diagnostic(
                    &mut diagnostics,
                    "estimated_timing",
                    "warning",
                    &passage.passage_id,
                    passage.start_us,
                    passage.end_us,
                    "Le minutage de ce passage est estimé et doit être vérifié à l’écoute.",
                );
            }
            for clip_id in &passage.linked_clip_ids {
                if !clip_exists(clip_id) {
                    diagnostic(
                        &mut diagnostics,
                        "linked_clip_missing",
                        "warning",
                        &passage.passage_id,
                        passage.start_us,
                        passage.end_us,
                        &format!("Le clip lié « {clip_id} » n’existe plus."),
                    );
                } else if let Some((clip_start, clip_end)) = self.clip_time_bounds(clip_id)
                    && (passage.start_us < clip_start || passage.end_us > clip_end)
                {
                    diagnostic(
                        &mut diagnostics,
                        "linked_clip_timing_drift",
                        "warning",
                        &passage.passage_id,
                        passage.start_us,
                        passage.end_us,
                        &format!(
                            "Le clip lié « {clip_id} » a été déplacé ou raccourci; vérifier la synchronisation du passage."
                        ),
                    );
                }
            }
            let mut ordered = passage.tokens.iter().collect::<Vec<_>>();
            ordered.sort_by_key(|token| (token.start_us, token.end_us));
            for token in &ordered {
                if token.start_us < passage.start_us
                    || token.end_us <= token.start_us
                    || token.end_us > passage.end_us
                {
                    diagnostic(
                        &mut diagnostics,
                        "token_timing_invalid",
                        "error",
                        &token.token_id,
                        token.start_us,
                        token.end_us,
                        "Le minutage du mot ou groupe sort des limites du passage.",
                    );
                }
                if token.timing_source == TimingSource::Estimated {
                    diagnostic(
                        &mut diagnostics,
                        "estimated_token_timing",
                        "warning",
                        &token.token_id,
                        token.start_us,
                        token.end_us,
                        "Le minutage de ce mot est estimé.",
                    );
                }
            }
            for pair in ordered.windows(2) {
                if pair[0].end_us > pair[1].start_us {
                    diagnostic(
                        &mut diagnostics,
                        "token_overlap",
                        "warning",
                        &pair[1].token_id,
                        pair[1].start_us,
                        pair[1].end_us,
                        "Les minutages de deux mots se chevauchent.",
                    );
                }
            }
        }
        for treatment in &self.text_audio.treatments {
            if !clip_exists(&treatment.clip_id) {
                diagnostic(
                    &mut diagnostics,
                    "treatment_clip_missing",
                    "warning",
                    &treatment.clip_id,
                    0,
                    0,
                    "Le traitement texte référence un clip absent.",
                );
            }
        }
        for decoration in &self.text_audio.decorations {
            if !clip_exists(&decoration.clip_id)
                || decoration
                    .token_ids
                    .iter()
                    .any(|id| !token_ids.contains(id.as_str()))
            {
                diagnostic(
                    &mut diagnostics,
                    "decoration_anchor_missing",
                    "warning",
                    &decoration.decoration_id,
                    0,
                    0,
                    "Le soulignement ou la flèche ne peut pas retrouver son clip ou ses mots ancrés.",
                );
            }
        }
        for animation in &self.text_audio.animations {
            if !clip_exists(&animation.clip_id) {
                diagnostic(
                    &mut diagnostics,
                    "animation_clip_missing",
                    "warning",
                    &animation.animation_id,
                    0,
                    0,
                    "L’animation référence un clip absent.",
                );
            }
            if animation.target == TextAnimationTarget::Group
                && animation.target_id.as_deref().is_some_and(|id| {
                    !self
                        .text_audio
                        .passages
                        .iter()
                        .flat_map(|p| p.tokens.iter())
                        .any(|token| token.group_id.as_deref() == Some(id))
                })
            {
                diagnostic(
                    &mut diagnostics,
                    "animation_group_missing",
                    "warning",
                    &animation.animation_id,
                    0,
                    0,
                    "Le groupe ciblé par l’animation n’existe plus.",
                );
            }
            if animation.target == TextAnimationTarget::Token
                && animation
                    .target_id
                    .as_deref()
                    .is_some_and(|id| !token_ids.contains(id))
            {
                diagnostic(
                    &mut diagnostics,
                    "animation_token_missing",
                    "warning",
                    &animation.animation_id,
                    0,
                    0,
                    "Le mot ciblé par l’animation n’existe plus.",
                );
            }
        }
        for audio in &self.text_audio.audio {
            if !clip_exists(&audio.clip_id) {
                diagnostic(
                    &mut diagnostics,
                    "audio_clip_missing",
                    "warning",
                    &audio.clip_id,
                    0,
                    0,
                    "Le traitement audio référence un clip absent.",
                );
            }
            let mut points = audio.envelope.iter().collect::<Vec<_>>();
            points.sort_by_key(|p| p.time_us);
            for point in &points {
                if point.time_us < 0
                    || point.time_us > duration
                    || !point.gain.is_finite()
                    || !(0.0..=4.0).contains(&point.gain)
                {
                    diagnostic(
                        &mut diagnostics,
                        "audio_envelope_invalid",
                        "error",
                        &audio.clip_id,
                        point.time_us,
                        point.time_us,
                        "Un point d’enveloppe audio est hors durée ou son gain est invalide.",
                    );
                } else if let Some(clip) = self
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == audio.clip_id)
                {
                    let clip_start =
                        self.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                    let clip_end = clip_start.saturating_add(clip.duration_us);
                    if point.time_us < clip_start || point.time_us >= clip_end {
                        diagnostic(
                            &mut diagnostics,
                            "audio_envelope_outside_clip",
                            "warning",
                            &audio.clip_id,
                            point.time_us,
                            point.time_us,
                            "Un point d’enveloppe audio est en dehors de la plage audible de ce clip.",
                        );
                    }
                }
            }
            for pair in points.windows(2) {
                if pair[0].time_us == pair[1].time_us {
                    diagnostic(
                        &mut diagnostics,
                        "audio_envelope_duplicate_time",
                        "error",
                        &audio.clip_id,
                        pair[0].time_us,
                        pair[1].time_us,
                        "Une enveloppe audio ne peut pas définir deux gains au même instant.",
                    );
                }
            }
            if let Some(anchor) = &audio.anchor {
                let anchor_time = match anchor.kind {
                    AudioAnchorKind::Passage => anchor.passage_id.as_deref().and_then(|id| {
                        self.text_audio
                            .passages
                            .iter()
                            .find(|passage| passage.passage_id == id)
                            .map(|passage| passage.start_us)
                    }),
                    AudioAnchorKind::Token => anchor.token_id.as_deref().and_then(|id| {
                        self.text_audio
                            .passages
                            .iter()
                            .flat_map(|passage| passage.tokens.iter())
                            .find(|token| token.token_id == id)
                            .map(|token| token.start_us)
                    }),
                    AudioAnchorKind::Time => anchor.time_us,
                };
                let effective_time = anchor_time.map(|time| time.saturating_add(anchor.offset_us));
                if effective_time.is_none() {
                    diagnostic(
                        &mut diagnostics,
                        "audio_anchor_missing",
                        "warning",
                        &audio.clip_id,
                        anchor.time_us.unwrap_or(0),
                        anchor.time_us.unwrap_or(0),
                        "L’ancrage de cet effet sonore ne peut plus être résolu.",
                    );
                } else if let Some(time) =
                    effective_time.filter(|time| *time < 0 || *time > duration)
                {
                    diagnostic(
                        &mut diagnostics,
                        "audio_anchor_out_of_range",
                        "warning",
                        &audio.clip_id,
                        time,
                        time,
                        "L’ancrage sonore suit un passage ou un mot dont le minutage sort de la composition.",
                    );
                }
            }
            if let Some(ducking) = &audio.ducking
                && (!ducking.target_gain.is_finite()
                    || !(0.0..=1.0).contains(&ducking.target_gain)
                    || ducking.attack_us < 0
                    || ducking.release_us < 0
                    || ducking
                        .voice_clip_ids
                        .iter()
                        .any(|id| !self.audio_clips.iter().any(|clip| clip.clip_id == *id)))
                {
                    diagnostic(
                        &mut diagnostics,
                        "ducking_invalid",
                        "warning",
                        &audio.clip_id,
                        0,
                        duration,
                        "L’atténuation référence une voix absente ou des paramètres hors limites.",
                    );
                }
        }
        for element in &self.text_audio.motion_elements {
            let anchored_passage = match element.anchor.kind {
                MotionAnchorKind::Passage => {
                    element.anchor.passage_id.as_deref().and_then(|passage_id| {
                        self.text_audio
                            .passages
                            .iter()
                            .find(|passage| passage.passage_id == passage_id)
                    })
                }
                MotionAnchorKind::Token => {
                    element.anchor.token_id.as_deref().and_then(|token_id| {
                        self.text_audio.passages.iter().find(|passage| {
                            passage
                                .tokens
                                .iter()
                                .any(|token| token.token_id == token_id)
                        })
                    })
                }
                _ => None,
            };
            if let Some(passage) = anchored_passage
                && (passage.source_outdated || passage.timeline_outdated)
            {
                diagnostic(
                    &mut diagnostics,
                    "motion_element_anchor_outdated",
                    "warning",
                    &element.element_id,
                    passage.start_us,
                    passage.end_us,
                    "L’élément suit un passage dont la synchronisation doit être revue.",
                );
            }
            if element.anchor.kind == MotionAnchorKind::Clip
                && element
                    .anchor
                    .clip_id
                    .as_deref()
                    .is_some_and(|clip_id| !clip_exists(clip_id))
            {
                diagnostic(
                    &mut diagnostics,
                    "motion_element_clip_missing",
                    "warning",
                    &element.element_id,
                    0,
                    0,
                    "Le clip ancré à cet élément de motion design n’existe plus.",
                );
            }
        }
        diagnostics.extend(text_layout_diagnostics(self));
        diagnostics
    }

    fn clip_time_bounds(&self, clip_id: &str) -> Option<(i64, i64)> {
        self.video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            })
            .or_else(|| {
                self.image_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| {
                        (
                            clip.start_us,
                            clip.start_us.saturating_add(clip.duration_us),
                        )
                    })
            })
            .or_else(|| {
                self.text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| {
                        (
                            clip.start_us,
                            clip.start_us.saturating_add(clip.duration_us),
                        )
                    })
            })
            .or_else(|| {
                self.audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| {
                        (
                            clip.start_us,
                            clip.start_us.saturating_add(clip.duration_us),
                        )
                    })
            })
    }

    pub fn validate_text_audio(&self) -> Result<(), String> {
        check_text_length(&self.text_audio.script, MAX_SCRIPT_CHARS, "Le script")?;
        validate_creative_direction(&self.text_audio.creative)?;
        validate_motion_budget_for_profile(
            &self.text_audio.motion_elements,
            self.text_audio.creative.cost_profile,
        )?;
        let mut motion_element_ids = HashSet::new();
        for element in &self.text_audio.motion_elements {
            if !motion_element_ids.insert(element.element_id.as_str()) {
                return Err(
                    "Chaque élément de motion design doit conserver un identifiant unique.".into(),
                );
            }
            validate_motion_element(element)?;
            validate_motion_element_against(self, element)?;
        }
        if self.text_audio.passages.len() > MAX_TEXT_AUDIO_PASSAGES
            || self.text_audio.treatments.len() > MAX_TEXT_AUDIO_ITEMS
            || self.text_audio.decorations.len() > MAX_TEXT_AUDIO_ITEMS
            || self.text_audio.animations.len() > MAX_TEXT_AUDIO_ITEMS
            || self.text_audio.audio.len() > MAX_TEXT_AUDIO_ITEMS
            || self.text_audio.reviews.len() > MAX_TEXT_AUDIO_ITEMS
        {
            return Err("L’atelier dépasse le nombre maximal d’éléments autorisé.".into());
        }
        let duration = self.duration_us();
        let mut passage_ids = HashSet::new();
        let mut token_ids = HashSet::new();
        for passage in &self.text_audio.passages {
            validate_passage(passage)?;
            if !passage_ids.insert(passage.passage_id.as_str())
                || (duration > 0 && passage.end_us > duration)
            {
                return Err(format!(
                    "Les identifiants ou le minutage du passage « {} » sont invalides.",
                    passage.passage_id
                ));
            }
            for token in &passage.tokens {
                if !token_ids.insert(token.token_id.as_str()) {
                    return Err(
                        "Chaque mot doit conserver un identifiant unique dans l’atelier.".into(),
                    );
                }
            }
        }
        let mut treatment_ids = HashSet::new();
        for treatment in &self.text_audio.treatments {
            if treatment.clip_id.trim().is_empty()
                || !treatment_ids.insert(treatment.clip_id.as_str())
                || !(100..=900).contains(&treatment.font_weight)
                || !treatment.line_height.is_finite()
                || !(0.5..=3.0).contains(&treatment.line_height)
                || !treatment.letter_spacing_px.is_finite()
                || !(-100.0..=100.0).contains(&treatment.letter_spacing_px)
                || !treatment.max_width_percent.is_finite()
                || !(10.0..=100.0).contains(&treatment.max_width_percent)
                || treatment.font_family.as_ref().is_some_and(|family| {
                    family.len() > 128 || family.chars().any(char::is_control)
                })
            {
                return Err(
                    "Un traitement typographique contient des paramètres invalides.".into(),
                );
            }
            let outline_invalid = treatment.outline.as_ref().is_some_and(|style| {
                !valid_text_color(&style.color_hex)
                    || !style.width_px.is_finite()
                    || !(0.0..=64.0).contains(&style.width_px)
            });
            let shadow_invalid = treatment.shadow.as_ref().is_some_and(|style| {
                !valid_text_color(&style.color_hex)
                    || !style.blur_px.is_finite()
                    || !(0.0..=128.0).contains(&style.blur_px)
                    || !style.offset_x_px.is_finite()
                    || !style.offset_y_px.is_finite()
                    || style.offset_x_px.abs() > 512.0
                    || style.offset_y_px.abs() > 512.0
            });
            let background_invalid = treatment.background.as_ref().is_some_and(|style| {
                !valid_text_color(&style.color_hex)
                    || !style.padding_x_px.is_finite()
                    || !style.padding_y_px.is_finite()
                    || !(0.0..=512.0).contains(&style.padding_x_px)
                    || !(0.0..=512.0).contains(&style.padding_y_px)
                    || !style.radius_px.is_finite()
                    || !(0.0..=256.0).contains(&style.radius_px)
            });
            let frame_invalid = treatment.frame.as_ref().is_some_and(|style| {
                !valid_text_color(&style.color_hex)
                    || !style.width_px.is_finite()
                    || !(0.0..=64.0).contains(&style.width_px)
                    || !style.padding_px.is_finite()
                    || !(0.0..=512.0).contains(&style.padding_px)
                    || !style.radius_px.is_finite()
                    || !(0.0..=256.0).contains(&style.radius_px)
            });
            if outline_invalid || shadow_invalid || background_invalid || frame_invalid {
                return Err(
                    "Un effet typographique contient une couleur ou une dimension invalide.".into(),
                );
            }
        }
        let mut decoration_ids = HashSet::new();
        for decoration in &self.text_audio.decorations {
            if decoration.decoration_id.trim().is_empty()
                || !decoration_ids.insert(decoration.decoration_id.as_str())
                || decoration.clip_id.trim().is_empty()
                || !valid_text_color(&decoration.color_hex)
                || !decoration.thickness_px.is_finite()
                || !(0.1..=128.0).contains(&decoration.thickness_px)
                || !decoration.offset_px.is_finite()
                || decoration.offset_px.abs() > 1024.0
                || decoration.token_ids.is_empty()
            {
                return Err(
                    "Une décoration de texte (soulignement ou flèche) est invalide.".into(),
                );
            }
        }
        let mut animation_ids = HashSet::new();
        for animation in &self.text_audio.animations {
            if !animation_ids.insert(animation.animation_id.as_str()) {
                return Err("Chaque animation texte doit conserver un identifiant unique.".into());
            }
            validate_animation(animation)?;
        }
        let mut audio_ids = HashSet::new();
        for treatment in &self.text_audio.audio {
            if treatment.clip_id.trim().is_empty()
                || !audio_ids.insert(treatment.clip_id.as_str())
                || treatment.envelope.len() > 10_000
            {
                return Err("Un traitement audio ou son enveloppe dépasse les limites.".into());
            }
            if treatment
                .anchor
                .as_ref()
                .is_some_and(|anchor| !(-30_000_000..=30_000_000).contains(&anchor.offset_us))
            {
                return Err(format!(
                    "Le décalage de l’ancrage audio « {} » doit rester entre −30 et 30 secondes.",
                    treatment.clip_id
                ));
            }
            let mut times = HashSet::new();
            for point in &treatment.envelope {
                if point.time_us < 0
                    || point.time_us > duration
                    || !point.gain.is_finite()
                    || !(0.0..=4.0).contains(&point.gain)
                    || !times.insert(point.time_us)
                {
                    return Err(format!(
                        "L’enveloppe de gain du clip « {} » est invalide.",
                        treatment.clip_id
                    ));
                }
            }
            if let Some(ducking) = &treatment.ducking
                && (!ducking.target_gain.is_finite()
                    || !(0.0..=1.0).contains(&ducking.target_gain)
                    || ducking.attack_us < 0
                    || ducking.release_us < 0
                    || ducking.attack_us > 10_000_000
                    || ducking.release_us > 10_000_000
                    || ducking.voice_clip_ids.len() > 100)
                {
                    return Err(format!(
                        "L’atténuation du clip « {} » est invalide.",
                        treatment.clip_id
                    ));
                }
        }
        for review in &self.text_audio.reviews {
            if review.review_id.trim().is_empty()
                || review.observation.chars().count() > 20_000
                || review.issues.len() > 10_000
                || review.issues.iter().any(|issue| {
                    issue.issue_id.trim().is_empty() || issue.text.chars().count() > 4_000
                })
            {
                return Err("Une note de revue ou un problème associé est invalide.".into());
            }
        }
        Ok(())
    }
}

const MAX_TEXT_LAYOUT_PAIR_CHECKS: usize = 50_000;
const MAX_TEXT_LAYOUT_OVERLAP_WARNINGS: usize = 250;

#[derive(Clone, Copy)]
struct EstimatedTextBounds {
    clip_index: usize,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    start_us: i64,
    end_us: i64,
}

fn text_layout_diagnostics(composition: &Composition) -> Vec<Value> {
    let mut diagnostics = Vec::new();
    let mut bounds = composition
        .text_clips
        .iter()
        .enumerate()
        .filter_map(|(clip_index, clip)| {
            estimated_text_bounds(composition, clip_index, clip, &mut diagnostics)
        })
        .collect::<Vec<_>>();
    bounds.sort_by_key(|bounds| (bounds.start_us, bounds.clip_index));

    let mut pair_checks = 0usize;
    let mut overlap_warnings = 0usize;
    let mut truncated = false;
    'pairs: for (index, first) in bounds.iter().enumerate() {
        for second in &bounds[index + 1..] {
            if second.start_us >= first.end_us {
                break;
            }
            pair_checks += 1;
            if pair_checks > MAX_TEXT_LAYOUT_PAIR_CHECKS
                || overlap_warnings >= MAX_TEXT_LAYOUT_OVERLAP_WARNINGS
            {
                truncated = true;
                break 'pairs;
            }
            if first.left < second.right
                && second.left < first.right
                && first.top < second.bottom
                && second.top < first.bottom
            {
                let first_clip = &composition.text_clips[first.clip_index];
                let second_clip = &composition.text_clips[second.clip_index];
                diagnostics.push(json!({
                    "code": "text_visual_overlap_estimate",
                    "severity": "warning",
                    "item_id": first_clip.clip_id,
                    "clip_ids": [first_clip.clip_id, second_clip.clip_id],
                    "start_us": first.start_us.max(second.start_us),
                    "end_us": first.end_us.min(second.end_us),
                    "estimate": true,
                    "method": "static_text_bounds_using_0_62_em_average_glyph_width",
                    "message": format!("Les zones estimées des textes « {} » et « {} » se recouvrent pendant la lecture; confirmer sur une frame rendue.", first_clip.clip_id, second_clip.clip_id),
                }));
                overlap_warnings += 1;
            }
        }
    }
    if truncated {
        diagnostics.push(json!({
            "code": "text_visual_overlap_check_truncated",
            "severity": "review",
            "estimate": true,
            "pair_checks": pair_checks.min(MAX_TEXT_LAYOUT_PAIR_CHECKS),
            "overlap_warnings": overlap_warnings,
            "message": "Le contrôle rapide des zones texte a atteint sa limite; terminer la revue avec des frames ciblées du preview.",
        }));
    }
    diagnostics
}

fn estimated_text_bounds(
    composition: &Composition,
    clip_index: usize,
    clip: &TextClip,
    diagnostics: &mut Vec<Value>,
) -> Option<EstimatedTextBounds> {
    if clip.text.is_empty() || composition.width == 0 || composition.height == 0 {
        return None;
    }
    let finite_or = |value: f64, fallback: f64| {
        if value.is_finite() { value } else { fallback }
    };
    let font_size = finite_or(clip.font_size_px as f64, 56.0).max(1.0);
    let treatment = composition
        .text_audio
        .treatments
        .iter()
        .find(|item| item.clip_id == clip.clip_id);
    let width_percent = treatment
        .map(|item| finite_or(item.max_width_percent as f64, 84.0))
        .unwrap_or(84.0)
        .clamp(20.0, 100.0);
    let max_width = composition.width as f64 * width_percent / 100.0;
    let letter_spacing = treatment
        .map(|item| finite_or(item.letter_spacing_px as f64, 0.0))
        .unwrap_or(0.0);
    let char_advance = (font_size * 0.62 + letter_spacing).max(font_size * 0.2);
    let wrap = treatment.is_none_or(|item| item.wrap);
    let mut lines = 0usize;
    let mut rendered_width = 0.0f64;
    for paragraph in clip.text.lines() {
        let paragraph_width = paragraph.chars().count() as f64 * char_advance;
        let paragraph_lines = if wrap && paragraph_width > 0.0 {
            (paragraph_width / max_width).ceil().max(1.0) as usize
        } else {
            1
        };
        lines = lines.saturating_add(paragraph_lines);
        rendered_width = rendered_width.max(if wrap {
            paragraph_width.min(max_width)
        } else {
            paragraph_width
        });
    }
    lines = lines.max(1);
    let line_height = treatment
        .map(|item| finite_or(item.line_height as f64, 1.08))
        .unwrap_or(1.08)
        .max(0.2)
        * font_size;
    let mut width = rendered_width.max(font_size * 0.2);
    let mut height = line_height.max(font_size) * lines as f64;
    if let Some(style) = treatment {
        if let Some(background) = &style.background {
            width += finite_or(background.padding_x_px as f64, 0.0).max(0.0) * 2.0;
            height += finite_or(background.padding_y_px as f64, 0.0).max(0.0) * 2.0;
        } else if let Some(frame) = &style.frame {
            width += finite_or(frame.padding_px as f64, 0.0).max(0.0) * 2.0;
            height += finite_or(frame.padding_px as f64, 0.0).max(0.0) * 2.0;
        }
        if let Some(outline) = &style.outline {
            let padding = finite_or(outline.width_px as f64, 0.0).max(0.0);
            width += padding;
            height += padding;
        }
    }
    let anchor_x = finite_or(clip.x_percent as f64, 50.0) * composition.width as f64 / 100.0;
    let anchor_y = finite_or(clip.y_percent as f64, 50.0) * composition.height as f64 / 100.0;
    let (left, right) = match clip.alignment {
        TextAlignment::Left => (anchor_x, anchor_x + width),
        TextAlignment::Center => (anchor_x - width / 2.0, anchor_x + width / 2.0),
        TextAlignment::Right => (anchor_x - width, anchor_x),
    };
    let top = anchor_y - height / 2.0;
    let bottom = anchor_y + height / 2.0;

    if left < 0.0
        || top < 0.0
        || right > composition.width as f64
        || bottom > composition.height as f64
    {
        diagnostics.push(json!({
            "code": "text_layout_overflow_estimate",
            "severity": "warning",
            "item_id": clip.clip_id,
            "start_us": clip.start_us,
            "end_us": clip.start_us.saturating_add(clip.duration_us),
            "estimate": true,
            "method": "static_text_bounds_using_0_62_em_average_glyph_width",
            "bounds_px": {"left":left,"top":top,"right":right,"bottom":bottom},
            "frame_px": {"width":composition.width,"height":composition.height},
            "message": format!("Le bloc texte « {} » risque de sortir du cadre selon une estimation statique; vérifier sur une frame rendue.", clip.clip_id),
        }));
    }
    Some(EstimatedTextBounds {
        clip_index,
        left,
        top,
        right,
        bottom,
        start_us: clip.start_us,
        end_us: clip.start_us.saturating_add(clip.duration_us),
    })
}

fn validate_animation(animation: &TextAnimation) -> Result<(), String> {
    if animation.animation_id.trim().is_empty()
        || animation.clip_id.trim().is_empty()
        || animation.keys.is_empty()
        || animation.keys.len() > 10_000
        || (animation.target != TextAnimationTarget::Block
            && animation.target_id.as_deref().is_none_or(str::is_empty))
    {
        return Err("La cible ou les clés d’une animation texte sont invalides.".into());
    }
    let mut keys = HashSet::new();
    for key in &animation.keys {
        if !key.value.is_finite()
            || !keys.insert((key.property, key.frame))
            || !matches!(
                key.interpolation.as_str(),
                "linear" | "hold" | "cubic_bezier"
            )
            || (key.property == TextAnimationProperty::Opacity && !(0.0..=1.0).contains(&key.value))
            || (key.property == TextAnimationProperty::RevealProgress
                && !(0.0..=1.0).contains(&key.value))
            || (matches!(
                key.property,
                TextAnimationProperty::ScaleX | TextAnimationProperty::ScaleY
            ) && !(0.0..=20.0).contains(&key.value))
            || key.frame > 1_000_000
        {
            return Err(format!(
                "Une clé de l’animation « {} » est invalide.",
                animation.animation_id
            ));
        }
    }
    Ok(())
}

pub(crate) fn valid_text_color(color: &str) -> bool {
    let value = color.strip_prefix('#').unwrap_or(color);
    matches!(value.len(), 6 | 8) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_passage(passage: &TextPassage) -> Result<(), String> {
    if passage.passage_id.trim().is_empty() {
        return Err("L’identifiant du passage est obligatoire.".into());
    }
    check_text_length(&passage.text, 20_000, "Le texte du passage")?;
    check_text_length(&passage.intent, 2_000, "L’intention")?;
    check_text_length(&passage.placement_notes, 4_000, "Les notes de placement")?;
    if passage.start_us < 0 || passage.end_us <= passage.start_us {
        return Err("Les bornes temporelles du passage sont invalides.".into());
    }
    if passage.tokens.len() > MAX_TEXT_AUDIO_ITEMS {
        return Err("Trop de mots ou groupes dans ce passage.".into());
    }
    let mut ids = HashSet::new();
    for token in &passage.tokens {
        if token.token_id.trim().is_empty() || !ids.insert(token.token_id.as_str()) {
            return Err("Chaque mot ou groupe doit garder un identifiant stable et unique.".into());
        }
        check_text_length(&token.text, 2_000, "Un segment de texte")?;
        if token.start_us < passage.start_us
            || token.end_us <= token.start_us
            || token.end_us > passage.end_us
        {
            return Err(format!(
                "Le minutage du segment « {} » est hors limites.",
                token.text
            ));
        }
    }
    Ok(())
}

fn check_text_length(text: &str, limit: usize, label: &str) -> Result<(), String> {
    if text.chars().count() > limit {
        Err(format!("{label} dépasse la limite de {limit} caractères."))
    } else {
        Ok(())
    }
}

fn upsert_by<T>(
    items: &mut Vec<T>,
    item: T,
    key: impl Fn(&T) -> String,
    limit: usize,
    label: &str,
) -> Result<serde_json::Value, String> {
    let id = key(&item);
    if id.trim().is_empty() {
        return Err("L’identifiant de l’élément est obligatoire.".into());
    }
    if let Some(existing) = items.iter_mut().find(|value| key(value) == id) {
        *existing = item;
    } else {
        if items.len() >= limit {
            return Err(format!("Trop de {label} dans l’atelier."));
        }
        items.push(item);
    }
    Ok(serde_json::json!({"id": id}))
}

fn remove_by<T>(
    items: &mut Vec<T>,
    id: &str,
    key: impl Fn(&T) -> String,
) -> Result<serde_json::Value, String> {
    let before = items.len();
    items.retain(|item| key(item) != id);
    if items.len() == before {
        return Err("L’élément demandé n’existe pas.".into());
    }
    Ok(serde_json::json!({"deleted": id}))
}

fn unique_script_range(script: &str, text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let chars = script.chars().collect::<Vec<_>>();
    let needle = text.chars().collect::<Vec<_>>();
    if needle.len() > chars.len() {
        return None;
    }
    let matches = chars
        .windows(needle.len())
        .enumerate()
        .filter_map(|(index, window)| (window == needle).then_some(index))
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return None;
    }
    let start = u32::try_from(matches[0]).ok()?;
    let end = u32::try_from(matches[0].checked_add(needle.len())?).ok()?;
    Some((start, end))
}

fn diagnostic(
    out: &mut Vec<serde_json::Value>,
    code: &str,
    severity: &str,
    item_id: &str,
    start_us: i64,
    end_us: i64,
    message: &str,
) {
    out.push(serde_json::json!({"code": code, "severity": severity, "item_id": item_id, "start_us": start_us, "end_us": end_us, "message": message}));
}

fn default_font_weight() -> u16 {
    700
}
fn default_text_width() -> f32 {
    100.0
}
fn default_true() -> bool {
    true
}
fn default_passage_source_track_id() -> Option<String> {
    None
}
fn one_f32() -> f32 {
    1.0
}

/// Scinde un passage à `playhead_us` en deux passages consécutifs.
///
/// Implémentation unique partagée par l’atelier `egui`
/// (`app/editing_studio_text_audio_ui.rs`) et le pont UI v2
/// (`ui_bridge::studio_text_audio`) : les clips liés qui chevauchent le curseur sont
/// scindés via `TimelineEdit::Split`, les jetons sont répartis de part et d’autre et le
/// second passage reçoit un identifiant neuf. Le second identifiant est retourné.
pub fn split_passage_in_composition(
    composition: &mut Composition,
    passage_id: &str,
    playhead_us: i64,
) -> Result<String, String> {
    let mut updated = composition.clone();
    let Some(index) = updated
        .text_audio
        .passages
        .iter()
        .position(|passage| passage.passage_id == passage_id)
    else {
        return Err(format!(
            "Le passage « {passage_id} » est introuvable dans ce montage."
        ));
    };
    let passage = updated.text_audio.passages[index].clone();
    if playhead_us <= passage.start_us || playhead_us >= passage.end_us {
        return Err(
            "Place le curseur strictement à l’intérieur du passage pour le scinder."
                .to_owned(),
        );
    }

    let mut first_linked_clips = Vec::new();
    let mut second_linked_clips = Vec::new();
    for clip_id in passage.linked_clip_ids.clone() {
        let Some((start, duration)) = updated
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| (clip.start_us, clip.duration_us))
        else {
            continue;
        };
        let end = start + duration;
        if playhead_us > start && playhead_us < end {
            match updated.apply_timeline_edit(&crate::editing_studio::TimelineEdit::Split {
                clip_id: clip_id.clone(),
                at_us: playhead_us,
            }) {
                Ok(Some(new_clip_id)) => {
                    first_linked_clips.push(clip_id);
                    second_linked_clips.push(new_clip_id);
                }
                _ => first_linked_clips.push(clip_id),
            }
        } else if end <= playhead_us {
            first_linked_clips.push(clip_id);
        } else {
            second_linked_clips.push(clip_id);
        }
    }

    let mut first = passage.clone();
    first.end_us = playhead_us;
    if !first_linked_clips.is_empty() {
        first.linked_clip_ids = first_linked_clips.clone();
        first.source_clip_ids = first_linked_clips;
    }

    let second_id = format!("passage-{}", uuid::Uuid::new_v4());
    let mut second = passage.clone();
    second.passage_id = second_id.clone();
    second.start_us = playhead_us;
    if !second_linked_clips.is_empty() {
        second.linked_clip_ids = second_linked_clips.clone();
        second.source_clip_ids = second_linked_clips;
    }

    if !passage.tokens.is_empty() {
        let (tokens_first, tokens_second): (Vec<_>, Vec<_>) = passage
            .tokens
            .into_iter()
            .partition(|token| token.start_us < playhead_us);
        first.tokens = tokens_first;
        second.tokens = tokens_second;
        if !first.tokens.is_empty() {
            first.text = first
                .tokens
                .iter()
                .map(|token| token.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
        }
        if !second.tokens.is_empty() {
            second.text = second
                .tokens
                .iter()
                .map(|token| token.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
        }
    } else {
        let total_duration = (passage.end_us - passage.start_us).max(1);
        let ratio = (playhead_us - passage.start_us) as f64 / total_duration as f64;
        let words = passage.text.split_whitespace().collect::<Vec<_>>();
        if words.len() > 1 {
            let split_at =
                ((words.len() as f64 * ratio).round() as usize).clamp(1, words.len() - 1);
            first.text = words[..split_at].join(" ");
            second.text = words[split_at..].join(" ");
        }
    }

    updated.text_audio.passages[index] = first;
    updated.text_audio.passages.insert(index + 1, second);
    *composition = updated;
    Ok(second_id)
}

/// Supprime un passage et tous ses clips liés (`Delete { ripple: false }`).
///
/// Les clips sont supprimés sur une copie : si l’un d’eux ne peut pas l’être, la
/// composition d’origine reste intacte. Les identifiants de clips supprimés sont
/// retournés.
pub fn delete_passage_in_composition(
    composition: &mut Composition,
    passage_id: &str,
) -> Result<Vec<String>, String> {
    let mut updated = composition.clone();
    let Some(index) = updated
        .text_audio
        .passages
        .iter()
        .position(|passage| passage.passage_id == passage_id)
    else {
        return Err(format!(
            "Le passage « {passage_id} » est introuvable dans ce montage."
        ));
    };
    let passage = updated.text_audio.passages.remove(index);
    for clip_id in &passage.linked_clip_ids {
        updated
            .apply_timeline_edit(&crate::editing_studio::TimelineEdit::Delete {
                clip_id: clip_id.clone(),
                ripple: false,
            })
            .map_err(|error| {
                format!(
                    "Le passage n’a pas été supprimé car un clip lié n’a pas pu l’être : {error}"
                )
            })?;
    }
    *composition = updated;
    Ok(passage.linked_clip_ids)
}

#[cfg(test)]
mod tests;
