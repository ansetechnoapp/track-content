use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

use super::MAX_COMPOSITION_DURATION_US;
use super::voice_image::VoiceImageContract;

pub const SCRIPT_VISUALS_SCHEMA_VERSION: u32 = 1;
const MAX_SCRIPT_CHARS: usize = 500_000;
const MAX_PASSAGES: usize = 2_000;
const MAX_CANDIDATES: usize = 2_000;
const MAX_PLACEMENTS: usize = 4_000;
const MAX_WORD_CUES_PER_PASSAGE: usize = 50_000;
/// Début, fin et durée source sont arrondis chacun à la microseconde : une vidéo rendue
/// exactement à la longueur de sa phrase peut sembler trop courte de 1 ou 2 µs.
pub(crate) const SOURCE_ROUNDING_US: i64 = 2;

fn one() -> u32 {
    1
}

/// Accepte les UUID standards ainsi que les identifiants de clips préfixés natifs
/// du Studio (ex. `vo_2ca0436292854cd0a1b21f90250ec953`, `voice-1`).
fn is_valid_clip_id(id: &str) -> bool {
    let trimmed = id.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualTimingBasis {
    #[default]
    Manual,
    Estimated,
    Imported,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualDecision {
    #[default]
    Unresolved,
    KeepCurrent,
    NoVisual,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualCandidateKind {
    Idea,
    Reference,
    Image,
    Video,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScriptVisualOrigin {
    Agent,
    UserSubmitted,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScriptVisualRecommendationRole {
    #[default]
    Unspecified,
    Recommended,
    Alternative,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScriptVisualPlacementReviewState {
    Proposed,
    #[default]
    Approved,
    Reserved,
}

impl VisualCandidateKind {
    pub fn can_transfer(self) -> bool {
        matches!(self, Self::Image | Self::Video)
    }
}

/// Rôle narratif et visuel d’un beat dans le découpage du script.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualBeatRole {
    #[default]
    Unspecified,
    ARoll,
    BrollAction,
    ArchiveProof,
    SchemaMotion,
    FlowIllustration,
    KineticTypography,
    Breathing,
}

/// Matière de réalisation ciblée pour ce beat visuel.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualTargetMedium {
    #[default]
    Unspecified,
    VideoClip,
    LocalImage,
    MotionGraphic,
    FlowImage,
    AiVideoClip,
    TextGraphic,
    AudioOnly,
}

impl VisualTargetMedium {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unspecified => "Non spécifié",
            Self::VideoClip => "Clip vidéo",
            Self::LocalImage => "Image locale animée",
            Self::MotionGraphic => "Motion design / SVG",
            Self::FlowImage => "Image Google Flow animée",
            Self::AiVideoClip => "Clip vidéo IA",
            Self::TextGraphic => "Typographie graphique",
            Self::AudioOnly => "Audio seul",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualSource {
    pub composition_id: String,
    pub composition_revision: u64,
    pub script_revision: u64,
    pub script_sha256: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualVoiceReference {
    pub composition_id: String,
    pub composition_revision: u64,
    pub audio_clip_id: String,
    pub label: String,
    #[serde(default)]
    pub asset_id: String,
    #[serde(default)]
    pub asset_sha256: String,
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub source_in_us: i64,
    pub start_us: i64,
    pub end_us: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualWordCue {
    pub start_char: usize,
    pub end_char: usize,
    pub text: String,
    #[serde(default)]
    pub start_us: Option<i64>,
    #[serde(default)]
    pub end_us: Option<i64>,
    #[serde(default)]
    pub key: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualPassage {
    pub passage_id: String,
    pub start_char: usize,
    pub end_char: usize,
    pub text: String,
    pub meaning: String,
    pub intent: String,
    #[serde(default)]
    pub act_id: String,
    #[serde(default)]
    pub act_label: String,
    #[serde(default)]
    pub visual_role: VisualBeatRole,
    #[serde(default)]
    pub target_medium: VisualTargetMedium,
    #[serde(default)]
    pub recommended_skill: String,
    #[serde(default)]
    pub visual_brief: String,
    #[serde(default)]
    pub script_sha256: String,
    #[serde(default)]
    pub word_cues: Vec<ScriptVisualWordCue>,
    pub start_us: Option<i64>,
    pub end_us: Option<i64>,
    pub timing_basis: Option<VisualTimingBasis>,
    #[serde(default)]
    pub decision: VisualDecision,
    #[serde(default)]
    pub needs_review: bool,
    #[serde(default)]
    pub timing_needs_review: bool,
    #[serde(default)]
    pub linked_text_passage_id: Option<String>,
    /// Ce que l'écran doit montrer pendant cette phrase.
    #[serde(default, skip_serializing_if = "VoiceImageContract::is_empty")]
    pub contract: VoiceImageContract,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualCandidate {
    pub candidate_id: String,
    pub kind: VisualCandidateKind,
    pub title: String,
    /// Correspondence notes about the source or asset.
    #[serde(default)]
    pub description: String,
    /// Why this candidate is suitable for the associated script passages.
    #[serde(default)]
    pub rationale: Option<String>,
    /// Stable provenance; the default only identifies legacy records without provenance.
    #[serde(default)]
    pub origin: ScriptVisualOrigin,
    /// Mutable agent recommendation, separate from the candidate's stable provenance.
    #[serde(default)]
    pub recommendation_role: ScriptVisualRecommendationRole,
    /// Suggested time on the composition timeline, independent of source media duration.
    #[serde(default)]
    pub display_duration_us: Option<i64>,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub credit: String,
    #[serde(default)]
    pub declared_use: String,
    #[serde(default)]
    pub media_path: String,
    #[serde(default)]
    pub media_sha256: String,
    #[serde(default)]
    pub media_duration_us: i64,
    #[serde(default)]
    pub media_width: u32,
    #[serde(default)]
    pub media_height: u32,
    #[serde(default)]
    pub media_fps_num: u32,
    #[serde(default = "one")]
    pub media_fps_den: u32,
    #[serde(default)]
    pub passage_ids: Vec<String>,
    #[serde(default)]
    pub source_skill: String,
    #[serde(default)]
    pub perceptual_hash: String,
    #[serde(default)]
    pub ai_generated: bool,
    #[serde(default)]
    pub is_working_card: bool,
    #[serde(default)]
    pub linked_clip_id: Option<String>,
}

impl ScriptVisualCandidate {
    pub fn rights_declared(&self) -> bool {
        matches!(
            self.declared_use.as_str(),
            "own_or_licensed" | "permission_confirmed"
        )
    }

    pub fn media_is_fingerprintable(&self) -> bool {
        self.kind.can_transfer()
            && !self.media_path.trim().is_empty()
            && is_sha256(&self.media_sha256)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualPlacement {
    pub placement_id: String,
    pub candidate_id: String,
    #[serde(default)]
    pub review_state: ScriptVisualPlacementReviewState,
    #[serde(default)]
    pub passage_ids: Vec<String>,
    pub start_us: i64,
    pub end_us: i64,
    pub timing_basis: VisualTimingBasis,
    #[serde(default)]
    pub source_in_us: i64,
    #[serde(default)]
    pub timing_needs_review: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualDocument {
    pub schema_version: u32,
    pub document_id: String,
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub revision: u64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    #[serde(default)]
    pub draft_text: Option<String>,
    #[serde(default)]
    pub source: Option<ScriptVisualSource>,
    #[serde(default)]
    pub voice_reference: Option<ScriptVisualVoiceReference>,
    #[serde(default)]
    pub passages: Vec<ScriptVisualPassage>,
    #[serde(default)]
    pub candidates: Vec<ScriptVisualCandidate>,
    #[serde(default)]
    pub placements: Vec<ScriptVisualPlacement>,
}

impl ScriptVisualDocument {
    #[cfg(test)]
    pub fn new(project_id: &str) -> Self {
        Self::new_for_composition(project_id, None)
    }

    pub fn new_for_composition(project_id: &str, composition_id: Option<&str>) -> Self {
        let now = now_ms();
        Self {
            schema_version: SCRIPT_VISUALS_SCHEMA_VERSION,
            document_id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
            composition_id: composition_id
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
            revision: 0,
            created_at_ms: now,
            updated_at_ms: now,
            draft_text: Some(String::new()),
            source: None,
            voice_reference: None,
            passages: Vec::new(),
            candidates: Vec::new(),
            placements: Vec::new(),
        }
    }

    pub fn script_text(&self) -> &str {
        self.draft_text
            .as_deref()
            .or_else(|| self.source.as_ref().map(|source| source.text.as_str()))
            .unwrap_or_default()
    }

    pub fn is_source_read_only(&self) -> bool {
        self.draft_text.is_none() && self.source.is_some()
    }

    pub fn candidate(&self, candidate_id: &str) -> Option<&ScriptVisualCandidate> {
        self.candidates
            .iter()
            .find(|candidate| candidate.candidate_id == candidate_id)
    }

    pub fn passage(&self, passage_id: &str) -> Option<&ScriptVisualPassage> {
        self.passages
            .iter()
            .find(|passage| passage.passage_id == passage_id)
    }

    pub fn placement_matches_timed_passages(&self, placement: &ScriptVisualPlacement) -> bool {
        if placement.passage_ids.is_empty() {
            return false;
        }
        let mut unique_passage_ids = HashSet::with_capacity(placement.passage_ids.len());
        if placement
            .passage_ids
            .iter()
            .any(|passage_id| !unique_passage_ids.insert(passage_id.as_str()))
        {
            return false;
        }
        let linked = placement
            .passage_ids
            .iter()
            .map(|passage_id| self.passage(passage_id))
            .collect::<Option<Vec<_>>>();
        let Some(linked) = linked else {
            return false;
        };
        let ranges = linked
            .iter()
            .map(|passage| passage.start_us.zip(passage.end_us))
            .collect::<Option<Vec<_>>>();
        let Some(ranges) = ranges else {
            return false;
        };
        if ranges
            .iter()
            .any(|(start_us, end_us)| *start_us < 0 || *end_us <= *start_us)
        {
            return false;
        }
        let mut ranges = ranges;
        ranges.sort_unstable();
        let Some((first_start, first_end)) = ranges.first().copied() else {
            return false;
        };
        if first_start != placement.start_us {
            return false;
        }
        let mut covered_end = first_end;
        for (start_us, end_us) in ranges.into_iter().skip(1) {
            if start_us > covered_end {
                return false;
            }
            covered_end = covered_end.max(end_us);
        }
        covered_end == placement.end_us
    }

    pub fn placement_passages_need_review(&self, placement: &ScriptVisualPlacement) -> bool {
        let exact_timed_bounds = self.placement_matches_timed_passages(placement);
        placement.passage_ids.iter().any(|passage_id| {
            self.passage(passage_id).is_none_or(|passage| {
                passage.needs_review
                    || passage.decision != VisualDecision::Unresolved
                    || (passage.timing_needs_review && !exact_timed_bounds)
            })
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCRIPT_VISUALS_SCHEMA_VERSION {
            return Err(
                "La version du document Visuels du script n’est pas prise en charge.".into(),
            );
        }
        if uuid::Uuid::parse_str(&self.document_id).is_err() {
            return Err("L’identifiant du document Visuels du script est invalide.".into());
        }
        if self.project_id.trim().is_empty() || self.project_id.len() > 200 {
            return Err("Le document Visuels du script doit être lié à un projet.".into());
        }
        if self
            .composition_id
            .as_ref()
            .is_some_and(|composition_id| composition_id.trim().is_empty() || composition_id.len() > 200)
        {
            return Err("L’identifiant de chronologie de Visuels du script est invalide.".into());
        }
        if self.revision > i64::MAX as u64 {
            return Err("La révision du document Visuels du script est invalide.".into());
        }
        if self
            .draft_text
            .as_ref()
            .is_some_and(|text| text.chars().count() > MAX_SCRIPT_CHARS)
            || self
                .source
                .as_ref()
                .is_some_and(|source| source.text.chars().count() > MAX_SCRIPT_CHARS)
        {
            return Err("Le script dépasse la limite de 500 000 caractères.".into());
        }
        if self.passages.len() > MAX_PASSAGES
            || self.candidates.len() > MAX_CANDIDATES
            || self.placements.len() > MAX_PLACEMENTS
        {
            return Err("Le document Visuels du script dépasse ses limites d’éléments.".into());
        }

        if let Some(source) = &self.source
            && (uuid::Uuid::parse_str(&source.composition_id).is_err()
                || !is_sha256(&source.script_sha256)
                || source.script_sha256 != script_sha256(&source.text)
                || source.composition_revision > i64::MAX as u64
                || source.script_revision > i64::MAX as u64)
        {
            return Err("La référence de script source est invalide.".into());
        }
        if let Some(voice) = &self.voice_reference
            && (uuid::Uuid::parse_str(&voice.composition_id).is_err()
                || !is_valid_clip_id(&voice.audio_clip_id)
                || voice.composition_revision > i64::MAX as u64
                || voice.start_us < 0
                || voice.end_us <= voice.start_us
                || voice.end_us > MAX_COMPOSITION_DURATION_US
                || voice.label.chars().count() > 240)
        {
            return Err("La référence de voix est invalide ou hors durée.".into());
        }

        let mut passage_ids = HashSet::with_capacity(self.passages.len());
        let script = self.script_text();
        let script_len = script.chars().count();
        let script_sha256 = script_sha256(script);
        for passage in &self.passages {
            if uuid::Uuid::parse_str(&passage.passage_id).is_err()
                || !passage_ids.insert(passage.passage_id.as_str())
                || passage.meaning.chars().count() > 4_000
                || passage.intent.chars().count() > 4_000
                || passage.act_id.chars().count() > 120
                || passage.act_label.chars().count() > 240
                || passage.recommended_skill.chars().count() > 240
                || passage.visual_brief.chars().count() > 4_000
            {
                return Err("Chaque passage doit avoir un identifiant unique et des champs de beat bornés.".into());
            }
            if passage.text.trim().is_empty()
                || passage.text.chars().count() > MAX_SCRIPT_CHARS
                || passage.start_char >= passage.end_char
                || !is_sha256(&passage.script_sha256)
                || (passage.script_sha256 == script_sha256
                    && (passage.end_char > script_len
                        || char_slice(script, passage.start_char, passage.end_char).as_deref()
                            != Some(passage.text.as_str())))
                || (passage.script_sha256 != script_sha256 && !passage.needs_review)
            {
                return Err("Un passage doit conserver son texte et ses bornes Unicode.".into());
            }
            passage.contract.validate_bounds()?;
            validate_time_range(passage.start_us, passage.end_us)?;
            if passage.start_us.is_some() != passage.end_us.is_some()
                || passage.start_us.is_some() != passage.timing_basis.is_some()
                || (passage.timing_needs_review && passage.start_us.is_none())
            {
                return Err(
                    "Le passage doit conserver ensemble ses deux bornes et leur référentiel."
                        .into(),
                );
            }
            if passage.word_cues.len() > MAX_WORD_CUES_PER_PASSAGE {
                return Err("Un passage contient trop d’annotations de mots.".into());
            }
            let mut previous_cue_end = passage.start_char;
            let mut previous_cue_start_us = None;
            for cue in &passage.word_cues {
                if cue.start_char < passage.start_char
                    || cue.end_char > passage.end_char
                    || cue.start_char >= cue.end_char
                    || cue.start_char < previous_cue_end
                    || (passage.script_sha256 == script_sha256
                        && (cue.end_char > script_len
                            || char_slice(script, cue.start_char, cue.end_char).as_deref()
                                != Some(cue.text.as_str())))
                {
                    return Err("Une annotation de mot sort des bornes de son passage.".into());
                }
                if cue.start_us.is_some() != cue.end_us.is_some() {
                    return Err(
                        "Une annotation de mot doit conserver ses deux temps ou aucun.".into(),
                    );
                }
                validate_time_range(cue.start_us, cue.end_us)?;
                if let Some(start_us) = cue.start_us {
                    if previous_cue_start_us.is_some_and(|previous| start_us < previous) {
                        return Err(
                            "Les temps des annotations de mots doivent suivre l’ordre du texte."
                                .into(),
                        );
                    }
                    previous_cue_start_us = Some(start_us);
                }
                if let (Some(start_us), Some(end_us)) = (cue.start_us, cue.end_us)
                    && (passage
                        .start_us
                        .is_some_and(|passage_start| start_us < passage_start)
                        || passage
                            .end_us
                            .is_some_and(|passage_end| end_us > passage_end))
                {
                    return Err(
                        "Le minutage d’un mot sort des limites temporelles du passage.".into(),
                    );
                }
                previous_cue_end = cue.end_char;
            }
        }

        let mut candidate_ids = HashSet::with_capacity(self.candidates.len());
        for candidate in &self.candidates {
            if uuid::Uuid::parse_str(&candidate.candidate_id).is_err()
                || !candidate_ids.insert(candidate.candidate_id.as_str())
                || candidate.title.trim().is_empty()
                || candidate.title.chars().count() > 240
                || candidate.description.chars().count() > 10_000
                || candidate
                    .rationale
                    .as_ref()
                    .is_some_and(|rationale| rationale.chars().count() > 10_000)
                || candidate.query.chars().count() > 2_000
                || candidate.source_url.chars().count() > 8_000
                || candidate.provider.chars().count() > 240
                || candidate.creator.chars().count() > 500
                || candidate.license.chars().count() > 2_000
                || candidate.credit.chars().count() > 2_000
                || candidate.declared_use.chars().count() > 240
                || candidate.media_path.chars().count() > 32_000
                || candidate.source_skill.chars().count() > 240
                || candidate.perceptual_hash.chars().count() > 128
                || candidate
                    .linked_clip_id
                    .as_ref()
                    .is_some_and(|clip_id| clip_id.chars().count() > 200)
            {
                return Err(
                    "Chaque candidat doit avoir un titre et un identifiant uniques.".into(),
                );
            }
            if candidate
                .display_duration_us
                .is_some_and(|duration| duration <= 0 || duration > MAX_COMPOSITION_DURATION_US)
            {
                return Err("La durée d’affichage suggérée du candidat est invalide.".into());
            }
            if !candidate.media_sha256.is_empty() && !is_sha256(&candidate.media_sha256) {
                return Err("L’empreinte du média candidat est invalide.".into());
            }
            if candidate.kind.can_transfer()
                && (candidate.media_path.trim().is_empty()
                    || !is_sha256(&candidate.media_sha256)
                    || candidate.media_duration_us < 0)
            {
                return Err("Un candidat média doit garder son chemin et son empreinte.".into());
            }
            if candidate.kind == VisualCandidateKind::Video && candidate.media_duration_us == 0 {
                return Err("La durée de la vidéo candidate doit être connue.".into());
            }
            if candidate.kind == VisualCandidateKind::Video
                && candidate
                    .display_duration_us
                    .is_some_and(|duration| duration > candidate.media_duration_us)
            {
                return Err(
                    "La durée d’affichage suggérée dépasse la durée de la vidéo source.".into(),
                );
            }
            if candidate
                .passage_ids
                .iter()
                .any(|passage_id| !passage_ids.contains(passage_id.as_str()))
            {
                return Err("Un candidat visuel pointe vers un passage absent.".into());
            }
        }

        let mut placement_ids = HashSet::with_capacity(self.placements.len());
        for placement in &self.placements {
            let candidate = self.candidate(&placement.candidate_id);
            if uuid::Uuid::parse_str(&placement.placement_id).is_err()
                || !placement_ids.insert(placement.placement_id.as_str())
                || candidate.is_none()
                || placement.start_us < 0
                || placement.end_us <= placement.start_us
                || placement.end_us > MAX_COMPOSITION_DURATION_US
                || placement.source_in_us < 0
                || placement.source_in_us > MAX_COMPOSITION_DURATION_US
                || (placement.timing_needs_review
                    && placement.timing_basis == VisualTimingBasis::Manual)
            {
                return Err("Un placement visuel est incomplet ou hors durée.".into());
            }
            if let Some(candidate) = candidate
                && candidate.kind == VisualCandidateKind::Video
                && placement.end_us - placement.start_us
                    > candidate
                        .media_duration_us
                        .saturating_sub(placement.source_in_us)
                        .saturating_add(SOURCE_ROUNDING_US)
            {
                return Err(
                    "La plage du placement dépasse la durée restante de la vidéo source.".into(),
                );
            }
            if placement
                .passage_ids
                .iter()
                .any(|passage_id| !passage_ids.contains(passage_id.as_str()))
            {
                return Err("Un placement pointe vers un passage absent.".into());
            }
        }

        Ok(())
    }
}

pub fn char_slice(text: &str, start_char: usize, end_char: usize) -> Option<String> {
    if start_char >= end_char {
        return None;
    }
    let chars = text.chars().skip(start_char).take(end_char - start_char);
    let result = chars.collect::<String>();
    (result.chars().count() == end_char - start_char).then_some(result)
}

pub(crate) fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn script_sha256(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn validate_time_range(start_us: Option<i64>, end_us: Option<i64>) -> Result<(), String> {
    if let (Some(start), Some(end)) = (start_us, end_us)
        && (start < 0 || end <= start || end > MAX_COMPOSITION_DURATION_US)
    {
        return Err(
            "Une plage temporelle doit avoir une fin positive et respecter la durée maximale."
                .into(),
        );
    }
    Ok(())
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

pub fn build_voice_reference(
    composition: &super::Composition,
    voice_clip: &super::AudioClip,
) -> ScriptVisualVoiceReference {
    let start = composition.effective_audio_clip_start_us(&voice_clip.clip_id, voice_clip.start_us);
    let asset = composition.asset(&voice_clip.asset_id);
    ScriptVisualVoiceReference {
        composition_id: composition.composition_id.clone(),
        composition_revision: composition.revision,
        audio_clip_id: voice_clip.clip_id.clone(),
        label: asset
            .map(|a| a.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Voix off".into()),
        asset_id: voice_clip.asset_id.clone(),
        asset_sha256: asset.map(|a| a.sha256.clone()).unwrap_or_default(),
        track_id: voice_clip.track_id.clone(),
        source_in_us: voice_clip.source_in_us,
        start_us: start,
        end_us: start.saturating_add(voice_clip.duration_us),
    }
}

pub fn mark_voice_dependent_timings_for_review(document: &mut ScriptVisualDocument) -> usize {
    let mut review_count = 0;
    for passage in &mut document.passages {
        if passage.start_us.is_some()
            && passage
                .timing_basis
                .is_some_and(|basis| basis != VisualTimingBasis::Manual)
            && !passage.timing_needs_review
        {
            passage.timing_needs_review = true;
            review_count += 1;
        }
    }
    for placement in &mut document.placements {
        if placement.timing_basis != VisualTimingBasis::Manual && !placement.timing_needs_review {
            placement.timing_needs_review = true;
            review_count += 1;
        }
    }
    review_count
}

fn voice_timing_changed(
    previous: Option<&ScriptVisualVoiceReference>,
    next: Option<&ScriptVisualVoiceReference>,
) -> bool {
    match (previous, next) {
        (None, None) => false,
        (Some(previous), Some(next)) => {
            previous.composition_id != next.composition_id
                || previous.audio_clip_id != next.audio_clip_id
                || previous.asset_id != next.asset_id
                || !previous
                    .asset_sha256
                    .eq_ignore_ascii_case(&next.asset_sha256)
                || previous.track_id != next.track_id
                || previous.source_in_us != next.source_in_us
                || previous.start_us != next.start_us
                || previous.end_us != next.end_us
        }
        _ => true,
    }
}

/// Refreshes `doc.voice_reference` from the selected (or first) voiceover clip
/// of `composition`, flagging non-manual timings if the voice timing changed.
pub fn refresh_voice_reference_in_document(
    doc: &mut ScriptVisualDocument,
    composition: &super::Composition,
    voice_clip_id: Option<&str>,
) -> Result<usize, String> {
    let voice_clip = composition
        .audio_clips
        .iter()
        .find(|clip| {
            clip.kind == super::AudioClipKind::Voiceover
                && voice_clip_id.is_none_or(|id| clip.clip_id == id)
        })
        .ok_or("La composition ne contient aucun clip voix off correspondant.")?;
    let next = build_voice_reference(composition, voice_clip);
    let review_count = if voice_timing_changed(doc.voice_reference.as_ref(), Some(&next)) {
        mark_voice_dependent_timings_for_review(doc)
    } else {
        0
    };
    doc.voice_reference = Some(next);
    doc.updated_at_ms = now_ms();
    Ok(review_count)
}

pub fn sync_script_visual_document_with_composition(
    doc: &mut ScriptVisualDocument,
    composition: &super::Composition,
) {
    let script_text = composition.text_audio.script.clone();
    if !script_text.trim().is_empty() {
        doc.draft_text = Some(script_text.clone());
    }

    if composition.text_audio.script.is_empty() && composition.text_audio.passages.is_empty() {
        return;
    }

    doc.source = Some(ScriptVisualSource {
        composition_id: composition.composition_id.clone(),
        composition_revision: composition.revision,
        script_revision: composition.text_audio.script_revision,
        script_sha256: script_sha256(&composition.text_audio.script),
        text: composition.text_audio.script.clone(),
    });

    if let Some(voice_clip) = composition
        .audio_clips
        .iter()
        .find(|c| c.kind == super::AudioClipKind::Voiceover)
    {
        doc.voice_reference = Some(build_voice_reference(composition, voice_clip));
    }

    let mut script_search_byte_cursor = 0usize;
    for text_passage in &composition.text_audio.passages {
        let existing_idx = doc
            .passages
            .iter()
            .position(|p| p.linked_text_passage_id.as_deref() == Some(&text_passage.passage_id));

        let (passage_start_char, passage_end_char) = match (
            text_passage.script_start_char,
            text_passage.script_end_char,
        ) {
            (Some(s), Some(e)) if e > s => (s as usize, e as usize),
            _ => {
                let tail = &composition.text_audio.script[script_search_byte_cursor.min(composition.text_audio.script.len())..];
                if let Some(rel_byte) = tail.find(&text_passage.text) {
                    let abs_byte = script_search_byte_cursor + rel_byte;
                    let start_c = composition.text_audio.script[..abs_byte].chars().count();
                    let end_c = start_c + text_passage.text.chars().count();
                    script_search_byte_cursor = (abs_byte + text_passage.text.len())
                        .min(composition.text_audio.script.len());
                    (start_c, end_c)
                } else {
                    (0usize, text_passage.text.chars().count())
                }
            }
        };

        let mut word_byte_cursor = 0usize;
        let mut previous_token_start_us: Option<i64> = None;
        let word_cues: Vec<ScriptVisualWordCue> = text_passage
            .tokens
            .iter()
            .filter_map(|token| {
                if token.text.is_empty() || word_byte_cursor >= text_passage.text.len() {
                    return None;
                }
                let offset = text_passage.text[word_byte_cursor..].find(&token.text)?;
                let byte_start = word_byte_cursor + offset;
                let byte_end = byte_start + token.text.len();
                let rel_start_char = text_passage.text[..byte_start].chars().count();
                let rel_end_char = rel_start_char + token.text.chars().count();
                let start_char = passage_start_char + rel_start_char;
                let end_char = passage_start_char + rel_end_char;
                if end_char > passage_end_char {
                    return None;
                }
                word_byte_cursor = byte_end;
                let has_valid_timing = token.start_us >= 0
                    && token.start_us >= text_passage.start_us
                    && token.end_us > token.start_us
                    && token.end_us <= text_passage.end_us
                    && token.end_us <= MAX_COMPOSITION_DURATION_US
                    && previous_token_start_us.is_none_or(|prev| token.start_us >= prev);
                if has_valid_timing {
                    previous_token_start_us = Some(token.start_us);
                }
                Some(ScriptVisualWordCue {
                    start_char,
                    end_char,
                    text: token.text.clone(),
                    start_us: has_valid_timing.then_some(token.start_us),
                    end_us: has_valid_timing.then_some(token.end_us),
                    key: false,
                })
            })
            .collect();

        let existing_passage = existing_idx.and_then(|i| doc.passages.get(i));
        let visual_passage = ScriptVisualPassage {
            passage_id: existing_passage
                .map(|p| p.passage_id.clone())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            start_char: passage_start_char,
            end_char: passage_end_char,
            text: text_passage.text.clone(),
            meaning: existing_passage
                .map(|p| p.meaning.clone())
                .unwrap_or_default(),
            intent: text_passage.intent.clone(),
            act_id: existing_passage
                .map(|p| p.act_id.clone())
                .unwrap_or_default(),
            act_label: existing_passage
                .map(|p| p.act_label.clone())
                .unwrap_or_default(),
            visual_role: existing_passage
                .map(|p| p.visual_role)
                .unwrap_or_default(),
            target_medium: existing_passage
                .map(|p| p.target_medium)
                .unwrap_or_default(),
            recommended_skill: existing_passage
                .map(|p| p.recommended_skill.clone())
                .unwrap_or_default(),
            visual_brief: existing_passage
                .map(|p| p.visual_brief.clone())
                .unwrap_or_default(),
            script_sha256: script_sha256(&composition.text_audio.script),
            word_cues,
            start_us: Some(text_passage.start_us),
            end_us: Some(text_passage.end_us),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: existing_passage
                .map(|p| p.decision)
                .unwrap_or_default(),
            needs_review: existing_passage
                .map(|p| p.needs_review)
                .unwrap_or(false),
            timing_needs_review: existing_passage
                .map(|p| p.timing_needs_review)
                .unwrap_or(false),
            linked_text_passage_id: Some(text_passage.passage_id.clone()),
            contract: existing_passage
                .map(|p| p.contract.clone())
                .unwrap_or_default(),
        };

        if let Some(idx) = existing_idx {
            doc.passages[idx] = visual_passage;
        } else {
            doc.passages.push(visual_passage);
        }
    }

    doc.updated_at_ms = now_ms();
}

#[allow(dead_code)]
pub fn sync_composition_passages_from_script_visuals(
    composition: &mut super::Composition,
    doc: &ScriptVisualDocument,
) {
    composition.text_audio.script = doc.script_text().to_owned();

    for visual_passage in &doc.passages {
        if visual_passage.linked_text_passage_id.is_some() {
            continue;
        }

        let passage_id = format!("tp-{}", uuid::Uuid::new_v4());
        let text_passage = super::TextPassage {
            passage_id: passage_id.clone(),
            text: visual_passage.text.clone(),
            script_start_char: Some(visual_passage.start_char as u32),
            script_end_char: Some(visual_passage.end_char as u32),
            start_us: visual_passage.start_us.unwrap_or(0),
            end_us: visual_passage.end_us.unwrap_or(0),
            timing_source: super::TimingSource::Imported,
            intent: visual_passage.intent.clone(),
            accents: Vec::new(),
            placement_notes: visual_passage.meaning.clone(),
            review_state: super::PassageReviewState::default(),
            linked_clip_ids: Vec::new(),
            source_clip_ids: Vec::new(),
            tokens: visual_passage
                .word_cues
                .iter()
                .map(|cue| {
                    let (start_us, end_us) = match (cue.start_us, cue.end_us) {
                        (Some(start_us), Some(end_us)) => (start_us, end_us),
                        _ => (0, 0),
                    };
                    super::TextToken {
                        token_id: format!("tok-{}", uuid::Uuid::new_v4()),
                        text: cue.text.clone(),
                        start_us,
                        end_us,
                        timing_source: super::TimingSource::Estimated,
                        group_id: None,
                    }
                })
                .collect(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        };

        composition.text_audio.passages.push(text_passage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        AudioClip, AudioClipKind, Composition, TextPassage, TextToken, TimingSource,
    };

    fn valid_document_with_timed_word_cue() -> ScriptVisualDocument {
        let script = "Bonjour";
        let mut document = ScriptVisualDocument::new("test-proj");
        document.document_id = "00000000-0000-0000-0000-000000000003".into();
        document.draft_text = Some(script.into());
        document.passages.push(ScriptVisualPassage {
            passage_id: "00000000-0000-0000-0000-000000000004".into(),
            start_char: 0,
            end_char: script.chars().count(),
            text: script.into(),
            meaning: String::new(),
            intent: String::new(),
            act_id: String::new(),
            act_label: String::new(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::Unspecified,
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: script_sha256(script),
            word_cues: vec![ScriptVisualWordCue {
                start_char: 0,
                end_char: script.chars().count(),
                text: script.into(),
                start_us: Some(1_200),
                end_us: Some(1_800),
                key: false,
            }],
            start_us: Some(1_000),
            end_us: Some(2_000),
            timing_basis: Some(VisualTimingBasis::Manual),
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
            contract: Default::default(),
        });
        document
    }

    #[test]
    fn validate_accepts_prefixed_voiceover_clip_ids_like_vo_hex() {
        let mut document = valid_document_with_timed_word_cue();
        document.voice_reference = Some(ScriptVisualVoiceReference {
            composition_id: "00000000-0000-0000-0000-000000000010".into(),
            composition_revision: 1,
            audio_clip_id: "vo_2ca0436292854cd0a1b21f90250ec953".into(),
            label: "Voix Duo Kore/Fenrir".into(),
            asset_id: "asset_vo_1".into(),
            asset_sha256: String::new(),
            track_id: "track-audio".into(),
            source_in_us: 0,
            start_us: 0,
            end_us: 558_860_000,
        });
        assert!(document.validate().is_ok());

        document.voice_reference.as_mut().unwrap().audio_clip_id = "../escape".into();
        assert!(document.validate().is_err());

        document.voice_reference.as_mut().unwrap().audio_clip_id = String::new();
        assert!(document.validate().is_err());
    }

    #[test]
    fn validate_rejects_word_cue_with_incomplete_timing() {
        let mut document = valid_document_with_timed_word_cue();
        assert!(document.validate().is_ok());

        document.passages[0].word_cues[0].end_us = None;

        assert!(document.validate().is_err());
    }

    #[test]
    fn validate_rejects_word_cue_outside_passage_timing() {
        let mut document = valid_document_with_timed_word_cue();
        assert!(document.validate().is_ok());

        document.passages[0].word_cues[0].start_us = Some(1_900);
        document.passages[0].word_cues[0].end_us = Some(2_100);

        assert!(document.validate().is_err());
    }

    #[test]
    fn validate_rejects_word_cues_that_run_backwards_in_time() {
        let mut document = valid_document_with_timed_word_cue();
        document.passages[0].word_cues = vec![
            ScriptVisualWordCue {
                start_char: 0,
                end_char: 3,
                text: "Bon".into(),
                start_us: Some(1_200),
                end_us: Some(1_500),
                key: false,
            },
            ScriptVisualWordCue {
                start_char: 3,
                end_char: 7,
                text: "jour".into(),
                start_us: Some(1_100),
                end_us: Some(1_700),
                key: false,
            },
        ];

        assert!(document.validate().is_err());
    }

    #[test]
    fn legacy_candidate_defaults_new_metadata_fields() {
        let candidate: ScriptVisualCandidate = serde_json::from_value(serde_json::json!({
            "candidate_id": "00000000-0000-0000-0000-000000000001",
            "kind": "idea",
            "title": "Legacy idea"
        }))
        .unwrap();

        assert_eq!(candidate.rationale, None);
        assert_eq!(candidate.origin, ScriptVisualOrigin::Unknown);
        assert_eq!(candidate.recommendation_role, ScriptVisualRecommendationRole::Unspecified);
        assert_eq!(candidate.display_duration_us, None);
        assert_eq!(candidate.source_skill, "");
        assert_eq!(candidate.perceptual_hash, "");
        assert!(!candidate.ai_generated);
        assert_eq!(candidate.linked_clip_id, None);
    }

    #[test]
    fn legacy_passage_defaults_visual_beat_spec_fields() {
        let passage: ScriptVisualPassage = serde_json::from_value(serde_json::json!({
            "passage_id": "00000000-0000-0000-0000-000000000010",
            "start_char": 0,
            "end_char": 7,
            "text": "Bonjour",
            "meaning": "Ouverture",
            "intent": "Poser le décor",
            "start_us": 0,
            "end_us": 2000000,
            "timing_basis": "imported"
        }))
        .unwrap();

        assert_eq!(passage.act_id, "");
        assert_eq!(passage.act_label, "");
        assert_eq!(passage.visual_role, VisualBeatRole::Unspecified);
        assert_eq!(passage.target_medium, VisualTargetMedium::Unspecified);
        assert_eq!(passage.recommended_skill, "");
        assert_eq!(passage.visual_brief, "");
    }

    #[test]
    fn legacy_word_cue_deserializes_without_timing() {
        let cue: ScriptVisualWordCue = serde_json::from_value(serde_json::json!({
            "start_char": 0,
            "end_char": 5,
            "text": "Parle"
        }))
        .unwrap();

        assert_eq!(cue.start_us, None);
        assert_eq!(cue.end_us, None);
    }

    #[test]
    fn legacy_placement_defaults_review_state_to_approved() {
        let placement: ScriptVisualPlacement = serde_json::from_value(serde_json::json!({
            "placement_id": "00000000-0000-0000-0000-000000000002",
            "candidate_id": "00000000-0000-0000-0000-000000000001",
            "start_us": 0,
            "end_us": 1,
            "timing_basis": "manual"
        }))
        .unwrap();

        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Approved
        );
    }

    #[test]
    fn a_video_rendered_to_the_exact_sentence_length_is_accepted() {
        // 181 images à 30 i/s : 6 033 333 µs de source, 6 033 334 µs entre deux bornes arrondies.
        for (end_us, accepted) in [(9_800_000, true), (9_833_333, false)] {
            let mut document = ScriptVisualDocument::new("test-proj");
            document.document_id = "00000000-0000-0000-0000-000000000003".into();
            document.candidates.push(
                serde_json::from_value(serde_json::json!({
                    "candidate_id": "00000000-0000-0000-0000-000000000001",
                    "kind": "video", "title": "Camion", "media_path": "C:\\m\\camion.mp4",
                    "media_sha256": "a".repeat(64), "media_duration_us": 6_033_333,
                    "media_fps_num": 30, "media_fps_den": 1
                }))
                .unwrap(),
            );
            document.placements.push(
                serde_json::from_value(serde_json::json!({
                    "placement_id": "00000000-0000-0000-0000-000000000002",
                    "candidate_id": "00000000-0000-0000-0000-000000000001",
                    "start_us": 3_766_666, "end_us": end_us, "timing_basis": "manual"
                }))
                .unwrap(),
            );
            assert_eq!(document.validate().is_ok(), accepted, "{:?}", document.validate());
        }
    }

    #[test]
    fn validate_rejects_out_of_range_display_duration() {
        for duration in [0, -1, MAX_COMPOSITION_DURATION_US + 1] {
            let mut document = ScriptVisualDocument::new("test-proj");
            document.document_id = "00000000-0000-0000-0000-000000000003".into();
            document.candidates.push(
                serde_json::from_value(serde_json::json!({
                    "candidate_id": "00000000-0000-0000-0000-000000000001",
                    "kind": "idea",
                    "title": "Suggested visual",
                    "display_duration_us": duration
                }))
                .unwrap(),
            );

            assert!(
                document.validate().is_err(),
                "duration {duration} should fail"
            );
        }
    }

    #[test]
    fn test_sync_script_visual_document_with_composition_and_preserve_decisions() {
        let mut comp = Composition::blank("test-proj", "Test Montage");
        comp.text_audio.script = "Premier passage important. Deuxième passage.".into();
        comp.text_audio.passages = vec![TextPassage {
            passage_id: "tp-1".into(),
            text: "Premier passage important.".into(),
            script_start_char: Some(0),
            script_end_char: Some(26),
            start_us: 1_000_000,
            end_us: 4_000_000,
            timing_source: TimingSource::Imported,
            intent: "Présenter le lieu".into(),
            accents: vec![],
            placement_notes: "Bas d'écran".into(),
            review_state: Default::default(),
            linked_clip_ids: vec![],
            source_clip_ids: vec![],
            tokens: vec![
                TextToken {
                    token_id: "tok-1".into(),
                    text: "Premier".into(),
                    start_us: 1_000_000,
                    end_us: 1_800_000,
                    timing_source: TimingSource::Estimated,
                    group_id: None,
                },
                TextToken {
                    token_id: "tok-2".into(),
                    text: "passage".into(),
                    start_us: 1_800_000,
                    end_us: 2_600_000,
                    timing_source: TimingSource::Estimated,
                    group_id: None,
                },
            ],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        }];

        comp.audio_clips.push(AudioClip {
            clip_id: "voice-1".into(),
            track_id: "track-voice".into(),
            asset_id: "asset-1".into(),
            source_in_us: 0,
            duration_us: 10_000_000,
            start_us: 500_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
            kind: AudioClipKind::Voiceover,
        });

        let mut doc = ScriptVisualDocument::new("test-proj");

        // First synchronization
        sync_script_visual_document_with_composition(&mut doc, &comp);

        assert_eq!(doc.passages.len(), 1);
        let p = &doc.passages[0];
        assert_eq!(p.text, "Premier passage important.");
        assert_eq!(p.intent, "Présenter le lieu");
        assert_eq!(p.start_us, Some(1_000_000));
        assert_eq!(p.end_us, Some(4_000_000));
        assert_eq!(p.linked_text_passage_id, Some("tp-1".into()));
        assert_eq!(p.word_cues.len(), 2);
        assert_eq!(p.word_cues[0].text, "Premier");
        assert_eq!(p.word_cues[0].start_char, 0);
        assert_eq!(p.word_cues[0].end_char, 7);
        assert_eq!(p.word_cues[1].text, "passage");
        assert_eq!(p.word_cues[1].start_char, 8);
        assert_eq!(p.word_cues[1].end_char, 15);
        assert_eq!(p.word_cues[0].start_us, Some(1_000_000));
        assert_eq!(p.word_cues[0].end_us, Some(1_800_000));
        assert_eq!(p.word_cues[1].start_us, Some(1_800_000));
        assert_eq!(p.word_cues[1].end_us, Some(2_600_000));

        assert!(doc.voice_reference.is_some());
        let voice = doc.voice_reference.as_ref().unwrap();
        assert_eq!(voice.audio_clip_id, "voice-1");
        assert_eq!(voice.start_us, 500_000);
        assert!(doc.validate().is_ok());

        // User makes a visual decision in Visuels du script
        doc.passages[0].decision = VisualDecision::KeepCurrent;
        doc.passages[0].meaning = "Sens important vérifié".into();

        // Second synchronization (e.g. text or timecode edited in Texte)
        comp.text_audio.passages[0].start_us = 1_200_000;
        comp.text_audio.passages[0].intent = "Intention affinée".into();
        sync_script_visual_document_with_composition(&mut doc, &comp);

        assert_eq!(doc.passages.len(), 1);
        let p2 = &doc.passages[0];
        assert_eq!(p2.start_us, Some(1_200_000));
        assert_eq!(p2.intent, "Intention affinée");
        // Decision and meaning preserved!
        assert_eq!(p2.decision, VisualDecision::KeepCurrent);
        assert_eq!(p2.meaning, "Sens important vérifié");
    }
}
