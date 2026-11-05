use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

use super::composition::{Composition, MAX_COMPOSITION_DURATION_US, TextAlignment, TextClip};
use super::creative_system::{
    CreativeDirection, MAX_MOTION_ELEMENTS, MotionAnchorKind, MotionElement,
    deserialize_motion_elements, validate_creative_direction, validate_motion_budget_for_profile,
    validate_motion_element, validate_motion_element_against,
};

pub const TEXT_AUDIO_SCHEMA_VERSION: u32 = 2;
pub const MAX_SCRIPT_CHARS: usize = 200_000;
pub const MAX_TEXT_AUDIO_PASSAGES: usize = 10_000;
pub const MAX_TEXT_AUDIO_ITEMS: usize = 50_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TextAudioStudio {
    #[serde(default)]
    pub script: String,
    #[serde(default)]
    pub script_revision: u64,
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
    #[serde(default)]
    pub reviews: Vec<ReviewRecord>,
    #[serde(default)]
    pub creative: CreativeDirection,
    #[serde(default, deserialize_with = "deserialize_motion_elements")]
    pub motion_elements: Vec<MotionElement>,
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

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioTreatment {
    pub clip_id: String,
    #[serde(default)]
    pub envelope: Vec<GainPoint>,
    #[serde(default)]
    pub anchor: Option<AudioAnchor>,
    #[serde(default)]
    pub ducking: Option<DuckingSettings>,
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
pub enum TextAudioEdit {
    SetScript {
        text: String,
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
    AddReview {
        record: ReviewRecord,
    },
    ResolveIssue {
        review_id: String,
        issue_id: String,
        resolved: bool,
    },
}

impl Composition {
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
            if passage
                .linked_clip_ids
                .iter()
                .any(|linked| linked == clip_id)
            {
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
        candidate.validate()?;
        *self = candidate;
        Ok(results)
    }

    pub fn apply_text_audio_edit(
        &mut self,
        edit: &TextAudioEdit,
    ) -> Result<serde_json::Value, String> {
        match edit {
            TextAudioEdit::SetScript { text } => {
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
                Ok(serde_json::json!({"script_revision": self.text_audio.script_revision}))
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
                    *existing = updated;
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
                    self.text_audio.passages.push(passage.clone());
                }
                self.text_audio
                    .passages
                    .sort_by_key(|item| (item.start_us, item.passage_id.clone()));
                Ok(serde_json::json!({"passage_id": passage.passage_id}))
            }
            TextAudioEdit::DeletePassage { passage_id } => {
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
                if let Some(passage_id) = record.passage_id.as_deref() {
                    if let Some(passage) = self
                        .text_audio
                        .passages
                        .iter_mut()
                        .find(|passage| passage.passage_id == passage_id)
                    {
                        if passage.review_state == PassageReviewState::Reviewed {
                            passage.review_state = PassageReviewState::NeedsReview;
                        }
                    }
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
            if let Some(ducking) = &audio.ducking {
                if !ducking.target_gain.is_finite()
                    || !(0.0..=1.0).contains(&ducking.target_gain)
                    || ducking.attack_us < 0
                    || ducking.release_us < 0
                    || ducking
                        .voice_clip_ids
                        .iter()
                        .any(|id| !self.audio_clips.iter().any(|clip| clip.clip_id == *id))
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
            if let Some(ducking) = &treatment.ducking {
                if !ducking.target_gain.is_finite()
                    || !(0.0..=1.0).contains(&ducking.target_gain)
                    || ducking.attack_us < 0
                    || ducking.release_us < 0
                    || ducking.attack_us > 10_000_000
                    || ducking.release_us > 10_000_000
                    || ducking.voice_clip_ids.len() > 100
                {
                    return Err(format!(
                        "L’atténuation du clip « {} » est invalide.",
                        treatment.clip_id
                    ));
                }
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
    items.retain(|item| key(item) != id.to_owned());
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
fn one_f32() -> f32 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_multiline_script_round_trips_and_preserves_unchanged_passages() {
        let mut composition = Composition::blank("project", "Texte français");
        composition.text_audio.script = "Écoutez…\nça change !".into();
        let passage = TextPassage {
            passage_id: "p1".into(),
            text: "Écoutez…
ça change !"
                .into(),
            script_start_char: Some(0),
            script_end_char: Some(20),
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Imported,
            intent: "Créer une attente".into(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec![],
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        };
        composition.text_audio.passages.push(passage);
        composition
            .apply_text_audio_edit(&TextAudioEdit::SetScript {
                text: "Écoutez…\nça change ! Vraiment.".into(),
            })
            .unwrap();
        assert!(!composition.text_audio.passages[0].source_outdated);
        assert_eq!(
            composition.text_audio.passages[0].review_state,
            PassageReviewState::Reviewed
        );
        let encoded = serde_json::to_string(&composition).unwrap();
        let decoded: Composition = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.text_audio.passages[0].text, "Écoutez…\nça change !");
    }

    #[test]
    fn older_passage_documents_default_timeline_review_fields() {
        let composition = Composition::blank("project", "Migration de passage");
        let mut json = serde_json::to_value(composition).unwrap();
        let passage = serde_json::json!({
            "passage_id": "old-passage",
            "text": "Un passage existant",
            "start_us": 0,
            "end_us": 1000000,
            "timing_source": "imported",
            "intent": "",
            "accents": [],
            "placement_notes": "",
            "review_state": "reviewed",
            "linked_clip_ids": [],
            "tokens": [],
            "source_outdated": false
        });
        json["text_audio"]["passages"] = serde_json::json!([passage]);

        let decoded: Composition = serde_json::from_value(json).unwrap();
        let passage = &decoded.text_audio.passages[0];
        assert!(!passage.timeline_outdated);
        assert!(passage.timeline_changed_clip_ids.is_empty());
    }

    #[test]
    fn audio_envelope_points_outside_the_audible_clip_range_are_reported() {
        let mut composition = Composition::blank("project", "Enveloppe hors clip");
        composition
            .audio_clips
            .push(crate::editing_studio::AudioClip {
                clip_id: "sfx".into(),
                asset_id: "asset-sfx".into(),
                track_id: "track-1".into(),
                kind: crate::editing_studio::AudioClipKind::Effect,
                start_us: 1_000_000,
                source_in_us: 0,
                duration_us: 1_000_000,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: String::new(),
            });
        composition.text_audio.audio.push(AudioTreatment {
            clip_id: "sfx".into(),
            envelope: vec![GainPoint {
                time_us: 2_000_000,
                gain: 1.0,
            }],
            anchor: None,
            ducking: None,
        });

        let diagnostics = composition.text_audio_diagnostics();

        assert!(diagnostics.iter().any(|item| {
            item["code"] == "audio_envelope_outside_clip" && item["item_id"] == "sfx"
        }));
    }

    #[test]
    fn changed_passage_source_requires_review() {
        let mut composition = Composition::blank("project", "Source change");
        composition.text_audio.script = "Le message est clair.".into();
        composition.text_audio.passages.push(TextPassage {
            passage_id: "p1".into(),
            text: "Le message est clair.".into(),
            script_start_char: Some(0),
            script_end_char: Some(21),
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Imported,
            intent: String::new(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec![],
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });
        composition
            .apply_text_audio_edit(&TextAudioEdit::SetScript {
                text: "Le message est très clair.".into(),
            })
            .unwrap();
        assert!(composition.text_audio.passages[0].source_outdated);
        assert_eq!(
            composition.text_audio.passages[0].review_state,
            PassageReviewState::NeedsReview
        );
    }

    #[test]
    fn passage_upsert_keeps_pending_timeline_dependencies_until_explicit_review() {
        let mut composition = Composition::blank("project", "Dépendance timeline");
        let mut passage = TextPassage {
            passage_id: "p1".into(),
            text: "Le titre reste lié".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Imported,
            intent: String::new(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::NeedsReview,
            linked_clip_ids: vec!["text-a".into()],
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: true,
            timeline_changed_clip_ids: vec!["text-a".into()],
        };
        composition.text_audio.passages.push(passage.clone());
        passage.text = "Le titre a été retouché".into();
        passage.timeline_outdated = false;
        passage.timeline_changed_clip_ids.clear();

        composition
            .apply_text_audio_edit(&TextAudioEdit::UpsertPassage { passage })
            .unwrap();

        let updated = &composition.text_audio.passages[0];
        assert!(updated.timeline_outdated);
        assert_eq!(updated.review_state, PassageReviewState::NeedsReview);
        assert_eq!(updated.timeline_changed_clip_ids, ["text-a"]);
    }

    #[test]
    fn diagnostics_report_estimated_and_dangling_references() {
        let mut composition = Composition::blank("project", "Diagnostique");
        composition.text_audio.passages.push(TextPassage {
            passage_id: "p1".into(),
            text: "Mot".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Estimated,
            intent: String::new(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::ToPrepare,
            linked_clip_ids: vec!["deleted-clip".into()],
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });
        let diagnostics = composition.text_audio_diagnostics();
        assert!(
            diagnostics
                .iter()
                .any(|item| item["code"] == "estimated_timing")
        );
        assert!(
            diagnostics
                .iter()
                .any(|item| item["code"] == "linked_clip_missing")
        );
    }

    #[test]
    fn animation_batch_is_atomic_when_one_animation_is_invalid() {
        let mut composition = Composition::blank("project", "Atomicité");
        let valid = TextAnimation {
            animation_id: "valid".into(),
            clip_id: "title".into(),
            target: TextAnimationTarget::Block,
            target_id: None,
            recipe: Some(TextRecipe::Fade),
            keys: vec![TextAnimationKey {
                property: TextAnimationProperty::Opacity,
                frame: 0,
                value: 0.0,
                interpolation: "linear".into(),
            }],
        };
        let mut invalid = valid.clone();
        invalid.animation_id = "invalid".into();
        invalid.keys[0].value = f32::NAN;
        assert!(
            composition
                .apply_text_audio_edit(&TextAudioEdit::SetAnimations {
                    animations: vec![valid, invalid],
                })
                .is_err()
        );
        assert!(composition.text_audio.animations.is_empty());
    }

    #[test]
    fn operation_batches_roll_back_prior_script_changes_when_a_later_edit_fails() {
        let mut composition = Composition::blank("project", "Atomicité du script");
        let invalid = TextAudioEdit::SetAnimation {
            animation: TextAnimation {
                animation_id: "bad".into(),
                clip_id: "title".into(),
                target: TextAnimationTarget::Block,
                target_id: None,
                recipe: Some(TextRecipe::Fade),
                keys: vec![],
            },
        };
        let result = composition.apply_text_audio_edits(&[
            TextAudioEdit::SetScript {
                text: "Écoutez… le détail.".into(),
            },
            invalid,
        ]);
        assert!(result.is_err());
        assert!(composition.text_audio.script.is_empty());
        assert!(composition.text_audio.animations.is_empty());
    }

    #[test]
    fn review_records_require_the_examined_saved_revision_and_reopen_reviewed_passages() {
        let mut composition = Composition::blank("project", "Revue");
        composition.revision = 7;
        let passage_text = "Écoutez le détail.";
        composition.text_audio.script = passage_text.into();
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-1".into(),
            text: passage_text.into(),
            script_start_char: Some(0),
            script_end_char: Some(passage_text.chars().count() as u32),
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Imported,
            intent: "Faire attendre la révélation".into(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });
        let record = ReviewRecord {
            review_id: "review-1".into(),
            revision: 6,
            passage_id: Some("passage-1".into()),
            author: "agent".into(),
            observation: "La transition semble trop brusque.".into(),
            issues: Vec::new(),
        };
        assert!(
            composition
                .apply_text_audio_edits(&[TextAudioEdit::AddReview { record }])
                .is_err()
        );
        assert!(composition.text_audio.reviews.is_empty());
        assert_eq!(
            composition.text_audio.passages[0].review_state,
            PassageReviewState::Reviewed
        );

        let record = ReviewRecord {
            review_id: "review-2".into(),
            revision: 7,
            passage_id: Some("passage-1".into()),
            author: "agent".into(),
            observation: "La transition semble trop brusque.".into(),
            issues: Vec::new(),
        };
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddReview { record }])
            .unwrap();
        assert_eq!(
            composition.text_audio.passages[0].review_state,
            PassageReviewState::NeedsReview
        );
    }

    fn sample_text_clip(clip_id: &str, start_us: i64) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: "track-1".into(),
            start_us,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 20.0,
            alignment: TextAlignment::Center,
            bold: true,
        }
    }

    #[test]
    fn add_text_clip_creates_clip_and_treatment_atomically() {
        let mut composition = Composition::blank("project", "Création texte");
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: Some(TextTreatment::neutral_for_clip("title-1")),
            }])
            .unwrap();
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "title-1")
        );
        assert!(
            composition
                .text_audio
                .treatments
                .iter()
                .any(|treatment| treatment.clip_id == "title-1")
        );
        assert!(composition.validate().is_ok());

        let before = composition.text_clips.len();
        assert!(
            composition
                .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                    clip: sample_text_clip("title-2", 2_000_000),
                    treatment: Some(TextTreatment::neutral_for_clip("autre-clip")),
                }])
                .is_err()
        );
        assert_eq!(composition.text_clips.len(), before);
        assert!(
            !composition
                .text_audio
                .treatments
                .iter()
                .any(|treatment| treatment.clip_id == "title-2")
        );
    }

    #[test]
    fn add_text_clip_refuses_same_id_without_overwriting() {
        let mut composition = Composition::blank("project", "Ajout texte sans écrasement");
        composition
            .apply_text_audio_edit(&TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: None,
            })
            .unwrap();

        let mut duplicate = sample_text_clip("title-1", 0);
        duplicate.text = "Texte de remplacement".into();
        let error = composition
            .apply_text_audio_edit(&TextAudioEdit::AddTextClip {
                clip: duplicate,
                treatment: None,
            })
            .unwrap_err();

        assert!(error.contains("update_text_clip"));
        assert_eq!(composition.text_clips.len(), 1);
        assert_eq!(composition.text_clips[0].text, "Titre");
    }

    #[test]
    fn add_text_clip_with_mismatched_treatment_is_atomic_for_single_edits() {
        let mut composition = Composition::blank("project", "Ajout texte atomique");
        let before = composition.clone();

        let error = composition
            .apply_text_audio_edit(&TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: Some(TextTreatment::neutral_for_clip("other-clip")),
            })
            .unwrap_err();

        assert!(error.contains("doit viser le clip"));
        assert_eq!(composition, before);
    }

    #[test]
    fn update_text_clip_requires_an_existing_clip() {
        let mut composition = Composition::blank("project", "Mise à jour texte");
        assert!(
            composition
                .apply_text_audio_edits(&[TextAudioEdit::UpdateTextClip {
                    clip: sample_text_clip("absent", 0),
                }])
                .is_err()
        );
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: None,
            }])
            .unwrap();
        let mut updated = sample_text_clip("title-1", 0);
        updated.text = "Nouveau titre".into();
        composition
            .apply_text_audio_edits(&[TextAudioEdit::UpdateTextClip { clip: updated }])
            .unwrap();
        assert_eq!(composition.text_clips[0].text, "Nouveau titre");
    }

    #[test]
    fn set_creative_direction_is_validated_and_saved_atomically() {
        let mut composition = Composition::blank("project", "Direction créative");
        let direction = CreativeDirection {
            intention: "Faire ressortir une seule idée.".into(),
            pack_id: Some("epuree-lecture".into()),
            constraints: vec!["Laisser respirer le sujet.".into()],
            ..CreativeDirection::default()
        };
        composition
            .apply_text_audio_edits(&[TextAudioEdit::SetCreativeDirection {
                direction: direction.clone(),
            }])
            .unwrap();
        assert_eq!(composition.text_audio.creative, direction);

        let invalid = CreativeDirection {
            constraints: vec!["contrainte".into(); 11],
            ..CreativeDirection::default()
        };
        assert!(
            composition
                .apply_text_audio_edits(&[TextAudioEdit::SetCreativeDirection {
                    direction: invalid,
                }])
                .is_err()
        );
        assert_eq!(composition.text_audio.creative, direction);
    }

    #[test]
    fn remove_text_clip_cleans_dependents_and_flags_linked_passages() {
        use super::super::creative_system::{MotionAnchor, MotionElementStyle};
        use super::super::{AnimationProperty, CompositionKeyframe, KeyframeInterpolation};
        let mut composition = Composition::blank("project", "Suppression texte");
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: Some(TextTreatment::neutral_for_clip("title-1")),
            }])
            .unwrap();
        composition.text_audio.animations.push(TextAnimation {
            animation_id: "anim-1".into(),
            clip_id: "title-1".into(),
            target: TextAnimationTarget::Block,
            target_id: None,
            recipe: Some(TextRecipe::Fade),
            keys: vec![TextAnimationKey {
                property: TextAnimationProperty::Opacity,
                frame: 0,
                value: 0.0,
                interpolation: "linear".into(),
            }],
        });
        composition.text_audio.decorations.push(TextDecoration {
            decoration_id: "deco-1".into(),
            clip_id: "title-1".into(),
            kind: TextDecorationKind::Underline,
            token_ids: vec!["token-1".into()],
            color_hex: "#FFFFFF".into(),
            thickness_px: 2.0,
            offset_px: 0.0,
        });
        composition.text_audio.passages.push(TextPassage {
            passage_id: "p1".into(),
            text: "Passage".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Imported,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["title-1".into()],
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });
        composition.text_audio.motion_elements.push(MotionElement {
            element_id: "element-1".into(),
            label: "Cadre".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Clip,
                clip_id: Some("title-1".into()),
                passage_id: None,
                token_id: None,
                start_us: None,
                end_us: None,
                offset_us: 0,
            },
            style: MotionElementStyle::Frame {
                color_hex: "#101014".into(),
                width_px: 4.0,
                padding_px: 24.0,
                radius_px: 12.0,
                fill_color_hex: None,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        });
        composition.keyframes.push(CompositionKeyframe {
            keyframe_id: "key-1".into(),
            clip_id: "title-1".into(),
            property: AnimationProperty::Opacity,
            frame: 0,
            value: 1.0,
            interpolation: KeyframeInterpolation::Linear,
        });

        composition
            .apply_text_audio_edit(&TextAudioEdit::RemoveTextClip {
                clip_id: "title-1".into(),
            })
            .unwrap();

        assert!(composition.text_clips.is_empty());
        assert!(composition.text_audio.treatments.is_empty());
        assert!(composition.text_audio.animations.is_empty());
        assert!(composition.text_audio.decorations.is_empty());
        assert!(composition.text_audio.motion_elements.is_empty());
        assert!(composition.keyframes.is_empty());
        let passage = &composition.text_audio.passages[0];
        assert!(passage.linked_clip_ids.is_empty());
        assert!(passage.timeline_outdated);
        assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
        assert_eq!(passage.timeline_changed_clip_ids, ["title-1"]);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn remove_text_clip_refuses_sequence_members() {
        let mut composition = Composition::blank("project", "Séquence texte");
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: None,
            }])
            .unwrap();
        composition
            .sequences
            .push(super::super::CompositionSequence {
                sequence_id: "sequence-1".into(),
                name: "Séquence".into(),
                clip_ids: vec!["title-1".into()],
            });
        assert!(
            composition
                .apply_text_audio_edit(&TextAudioEdit::RemoveTextClip {
                    clip_id: "title-1".into(),
                })
                .is_err()
        );
        assert_eq!(composition.text_clips.len(), 1);
    }

    #[test]
    fn text_audio_v2_defaults_creative_and_motion_fields_for_older_documents() {
        let mut composition = Composition::blank("project", "Migration atelier");
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: None,
            }])
            .unwrap();
        let mut value = serde_json::to_value(&composition).unwrap();
        value["text_audio"]
            .as_object_mut()
            .unwrap()
            .remove("creative");
        value["text_audio"]
            .as_object_mut()
            .unwrap()
            .remove("motion_elements");
        let decoded: Composition = serde_json::from_value(value).unwrap();
        assert_eq!(
            decoded.text_audio.creative,
            super::super::creative_system::CreativeDirection::default()
        );
        assert!(decoded.text_audio.motion_elements.is_empty());
        assert!(decoded.validate().is_ok());
    }

    #[test]
    fn composition_deserialization_rejects_aggregate_motion_overages_early() {
        let element = |element_id: String, keys: Vec<Value>| {
            json!({
                "element_id": element_id,
                "label": "Accent",
                "anchor": { "kind": "time", "start_us": 0, "end_us": 1_000_000, "offset_us": 0 },
                "style": { "kind": "accent", "shape": "line", "color_hex": "#FFFFFF", "thickness_px": 2.0, "length_percent": 20.0 },
                "x_percent": 50.0,
                "y_percent": 50.0,
                "keys": keys,
                "note": ""
            })
        };
        let key =
            json!({ "property": "opacity", "frame": 0, "value": 1.0, "interpolation": "linear" });
        let mut with_too_many_keys =
            serde_json::to_value(Composition::blank("project", "Trop de clés")).unwrap();
        with_too_many_keys["text_audio"]["motion_elements"] = Value::Array(vec![
            element(
                "key-heavy-a".into(),
                vec![key.clone(); super::super::creative_system::MAX_TOTAL_MOTION_KEYS / 2 + 1],
            ),
            element(
                "key-heavy-b".into(),
                vec![key; super::super::creative_system::MAX_TOTAL_MOTION_KEYS / 2],
            ),
        ]);
        let error = serde_json::from_value::<Composition>(with_too_many_keys).unwrap_err();
        assert!(error.to_string().contains("images clés au total"));

        let mut with_too_many_elements =
            serde_json::to_value(Composition::blank("project", "Trop d’éléments")).unwrap();
        with_too_many_elements["text_audio"]["motion_elements"] = Value::Array(
            (0..=super::super::creative_system::MAX_MOTION_ELEMENTS)
                .map(|index| element(format!("accent-{index}"), Vec::new()))
                .collect(),
        );
        let error = serde_json::from_value::<Composition>(with_too_many_elements).unwrap_err();
        assert!(error.to_string().contains("éléments motion"));

        let mut with_too_many_checklist_items =
            serde_json::to_value(Composition::blank("project", "Trop de lignes")).unwrap();
        let mut checklist = element("list-heavy".into(), Vec::new());
        checklist["style"] = json!({
            "kind": "checklist",
            "items": (0..=super::super::creative_system::MAX_CHECKLIST_ITEMS)
                .map(|index| json!({ "text": format!("Ligne {index}"), "done": false }))
                .collect::<Vec<_>>(),
            "marker": "check",
            "text_color_hex": "#FFFFFF",
            "font_size_px": 24.0,
            "row_gap_px": 4.0
        });
        with_too_many_checklist_items["text_audio"]["motion_elements"] =
            Value::Array(vec![checklist]);
        let error =
            serde_json::from_value::<Composition>(with_too_many_checklist_items).unwrap_err();
        assert!(error.to_string().contains("dépasse 24 lignes"));
    }

    #[test]
    fn motion_elements_and_creative_direction_round_trip_and_validate() {
        use super::super::creative_system::{MotionAnchor, MotionElementStyle};
        let mut composition = Composition::blank("project", "Système créatif");
        composition
            .apply_text_audio_edits(&[TextAudioEdit::AddTextClip {
                clip: sample_text_clip("title-1", 0),
                treatment: None,
            }])
            .unwrap();
        composition.text_audio.creative = CreativeDirection {
            intention: "Accroche dynamique".into(),
            pack_id: Some("dynamique-titres-listes".into()),
            constraints: vec!["Rester lisible à 540p".into()],
            ..CreativeDirection::default()
        };
        composition.text_audio.motion_elements.push(MotionElement {
            element_id: "element-1".into(),
            label: "Badge".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Clip,
                clip_id: Some("title-1".into()),
                passage_id: None,
                token_id: None,
                start_us: None,
                end_us: None,
                offset_us: 0,
            },
            style: MotionElementStyle::Badge {
                text: "Nouveau".into(),
                color_hex: "#FF6B6B".into(),
                text_color_hex: "#101014".into(),
                font_size_px: 48.0,
                padding_px: 12.0,
                radius_px: 8.0,
                corner: super::super::creative_system::BadgeCorner::TopRight,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: "Apparaît avec le mot accentué".into(),
        });
        assert!(composition.validate().is_ok());
        let encoded = serde_json::to_string(&composition).unwrap();
        let decoded: Composition = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.text_audio, composition.text_audio);

        composition.text_audio.motion_elements[0].anchor.clip_id = Some("absent".into());
        assert!(composition.validate().is_err());
    }
}
