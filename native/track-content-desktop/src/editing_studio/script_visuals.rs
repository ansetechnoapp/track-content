use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

use super::MAX_COMPOSITION_DURATION_US;

pub const SCRIPT_VISUALS_SCHEMA_VERSION: u32 = 1;
const MAX_SCRIPT_CHARS: usize = 500_000;
const MAX_PASSAGES: usize = 2_000;
const MAX_CANDIDATES: usize = 2_000;
const MAX_PLACEMENTS: usize = 4_000;
const MAX_WORD_CUES_PER_PASSAGE: usize = 50_000;

fn one() -> u32 {
    1
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualTimingBasis {
    #[default]
    Manual,
    Estimated,
    Imported,
}

impl VisualTimingBasis {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "manuel",
            Self::Estimated => "estimé",
            Self::Imported => "importé",
        }
    }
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

impl VisualCandidateKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idea => "Idée",
            Self::Reference => "Référence",
            Self::Image => "Image locale",
            Self::Video => "Vidéo locale",
        }
    }

    pub fn can_transfer(self) -> bool {
        matches!(self, Self::Image | Self::Video)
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
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualCandidate {
    pub candidate_id: String,
    pub kind: VisualCandidateKind,
    pub title: String,
    #[serde(default)]
    pub description: String,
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
    pub fn new(project_id: &str) -> Self {
        let now = now_ms();
        Self {
            schema_version: SCRIPT_VISUALS_SCHEMA_VERSION,
            document_id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.to_owned(),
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

        if let Some(source) = &self.source {
            if uuid::Uuid::parse_str(&source.composition_id).is_err()
                || !is_sha256(&source.script_sha256)
                || source.script_sha256 != script_sha256(&source.text)
                || source.composition_revision > i64::MAX as u64
                || source.script_revision > i64::MAX as u64
            {
                return Err("La référence de script source est invalide.".into());
            }
        }
        if let Some(voice) = &self.voice_reference {
            if uuid::Uuid::parse_str(&voice.composition_id).is_err()
                || uuid::Uuid::parse_str(&voice.audio_clip_id).is_err()
                || voice.composition_revision > i64::MAX as u64
                || voice.start_us < 0
                || voice.end_us <= voice.start_us
                || voice.end_us > MAX_COMPOSITION_DURATION_US
                || voice.label.chars().count() > 240
            {
                return Err("La référence de voix est invalide ou hors durée.".into());
            }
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
            {
                return Err("Chaque passage doit avoir un identifiant unique.".into());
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
                || candidate.query.chars().count() > 2_000
                || candidate.source_url.chars().count() > 8_000
                || candidate.provider.chars().count() > 240
                || candidate.creator.chars().count() > 500
                || candidate.license.chars().count() > 2_000
                || candidate.credit.chars().count() > 2_000
                || candidate.declared_use.chars().count() > 240
                || candidate.media_path.chars().count() > 32_000
            {
                return Err(
                    "Chaque candidat doit avoir un titre et un identifiant uniques.".into(),
                );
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptVisualToken {
    pub start_char: usize,
    pub end_char: usize,
    pub text: String,
}

/// Split words without normalizing the source, so saved offsets remain reversible.
pub fn tokenize_script(text: &str) -> Vec<ScriptVisualToken> {
    let chars = text.chars().collect::<Vec<_>>();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if !is_word_char(chars[index]) {
            index += 1;
            continue;
        }
        let start = index;
        index += 1;
        while index < chars.len() {
            if is_word_char(chars[index]) {
                index += 1;
                continue;
            }
            let internal_joiner = matches!(chars[index], '\'' | '’' | '-' | '‐' | '‑')
                && index + 1 < chars.len()
                && is_word_char(chars[index - 1])
                && is_word_char(chars[index + 1]);
            if internal_joiner {
                index += 1;
            } else {
                break;
            }
        }
        tokens.push(ScriptVisualToken {
            start_char: start,
            end_char: index,
            text: chars[start..index].iter().collect(),
        });
    }
    tokens
}

pub fn char_slice(text: &str, start_char: usize, end_char: usize) -> Option<String> {
    if start_char >= end_char {
        return None;
    }
    let chars = text.chars().skip(start_char).take(end_char - start_char);
    let result = chars.collect::<String>();
    (result.chars().count() == end_char - start_char).then_some(result)
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character as u32, 0x0300..=0x036F)
}

pub(crate) fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn script_sha256(text: &str) -> String {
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
