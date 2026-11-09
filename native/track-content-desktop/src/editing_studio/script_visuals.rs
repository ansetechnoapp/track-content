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
    #[serde(default)]
    pub linked_text_passage_id: Option<String>,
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
        let start = composition.effective_audio_clip_start_us(&voice_clip.clip_id, voice_clip.start_us);
        doc.voice_reference = Some(ScriptVisualVoiceReference {
            composition_id: composition.composition_id.clone(),
            composition_revision: composition.revision,
            audio_clip_id: voice_clip.clip_id.clone(),
            label: composition
                .asset(&voice_clip.asset_id)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Voix off".into()),
            asset_id: voice_clip.asset_id.clone(),
            asset_sha256: String::new(),
            track_id: voice_clip.track_id.clone(),
            source_in_us: voice_clip.source_in_us,
            start_us: start,
            end_us: start + voice_clip.duration_us,
        });
    }

    for text_passage in &composition.text_audio.passages {
        let existing_idx = doc.passages.iter().position(|p| {
            p.linked_text_passage_id.as_deref() == Some(&text_passage.passage_id)
        });

        let mut word_cursor = 0usize;
        let word_cues: Vec<ScriptVisualWordCue> = text_passage
            .tokens
            .iter()
            .map(|token| {
                let start = if word_cursor < text_passage.text.len() {
                    text_passage.text[word_cursor..]
                        .find(&token.text)
                        .map(|offset| word_cursor + offset)
                        .unwrap_or(word_cursor)
                } else {
                    text_passage.text.len()
                };
                let end = (start + token.text.len()).min(text_passage.text.len());
                word_cursor = end;
                ScriptVisualWordCue {
                    start_char: start,
                    end_char: end,
                    text: token.text.clone(),
                    key: false,
                }
            })
            .collect();

        let visual_passage = ScriptVisualPassage {
            passage_id: existing_idx
                .and_then(|i| doc.passages.get(i))
                .map(|p| p.passage_id.clone())
                .unwrap_or_else(|| {
                    format!("sv-{}", uuid::Uuid::new_v4())
                }),
            start_char: text_passage.script_start_char.unwrap_or(0) as usize,
            end_char: text_passage.script_end_char.unwrap_or(0) as usize,
            text: text_passage.text.clone(),
            meaning: existing_idx
                .and_then(|i| doc.passages.get(i))
                .map(|p| p.meaning.clone())
                .unwrap_or_default(),
            intent: text_passage.intent.clone(),
            script_sha256: script_sha256(&composition.text_audio.script),
            word_cues,
            start_us: Some(text_passage.start_us),
            end_us: Some(text_passage.end_us),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: existing_idx
                .and_then(|i| doc.passages.get(i))
                .map(|p| p.decision)
                .unwrap_or_default(),
            needs_review: existing_idx
                .and_then(|i| doc.passages.get(i))
                .map(|p| p.needs_review)
                .unwrap_or(false),
            timing_needs_review: existing_idx
                .and_then(|i| doc.passages.get(i))
                .map(|p| p.timing_needs_review)
                .unwrap_or(false),
            linked_text_passage_id: Some(text_passage.passage_id.clone()),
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
                .map(|cue| super::TextToken {
                    token_id: format!("tok-{}", uuid::Uuid::new_v4()),
                    text: cue.text.clone(),
                    start_us: 0,
                    end_us: 0,
                    timing_source: super::TimingSource::Estimated,
                    group_id: None,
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

    #[test]
    fn test_sync_script_visual_document_with_composition_and_preserve_decisions() {
        let mut comp = Composition::blank("test-proj", "Test Montage");
        comp.text_audio.script = "Premier passage important. Deuxième passage.".into();
        comp.text_audio.passages = vec![
            TextPassage {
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
            },
        ];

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

        assert!(doc.voice_reference.is_some());
        let voice = doc.voice_reference.as_ref().unwrap();
        assert_eq!(voice.audio_clip_id, "voice-1");
        assert_eq!(voice.start_us, 500_000);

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


