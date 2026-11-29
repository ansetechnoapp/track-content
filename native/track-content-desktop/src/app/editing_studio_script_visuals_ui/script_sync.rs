use crate::editing_studio::{
    Composition, ScriptVisualDocument, ScriptVisualPassage, ScriptVisualToken, ScriptVisualWordCue,
    TimingSource, VisualDecision, VisualTimingBasis, char_slice, script_sha256,
};

const MAX_PASSAGE_DURATION_US: i64 = 21_600_000_000;
const MIN_PASSAGE_DURATION_US: i64 = 100_000;
const ESTIMATED_WORD_DURATION_US: i64 = 400_000;
const MAX_WORD_CUES_PER_PASSAGE: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScriptCharTarget {
    pub(super) time_us: i64,
    pub(super) passage_id: Option<String>,
    pub(super) word_index_one_based: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ActiveScriptWord {
    pub(super) word_index_one_based: u32,
    pub(super) text: String,
    pub(super) passage_id: Option<String>,
}

pub(super) fn word_index_at_char(tokens: &[ScriptVisualToken], char_index: usize) -> Option<usize> {
    if tokens.is_empty() {
        return None;
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| char_index >= token.start_char && char_index < token.end_char)
    {
        return Some(index);
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| char_index == token.end_char)
    {
        return Some(index);
    }
    if let Some(index) = tokens.iter().position(|token| token.start_char > char_index) {
        return Some(index.saturating_sub(1));
    }
    Some(tokens.len() - 1)
}

pub(super) fn word_range_for_char_selection(
    tokens: &[ScriptVisualToken],
    min_char: usize,
    max_char: usize,
) -> Option<(u32, u32)> {
    if tokens.is_empty() {
        return None;
    }
    if min_char < max_char {
        let mut first = None;
        let mut last = None;
        for (index, token) in tokens.iter().enumerate() {
            if token.start_char < max_char && token.end_char > min_char {
                if first.is_none() {
                    first = Some(index);
                }
                last = Some(index);
            }
        }
        if let (Some(first), Some(last)) = (first, last) {
            return Some((first as u32 + 1, last as u32 + 1));
        }
    }
    let idx = word_index_at_char(tokens, min_char)?;
    let one_based = idx as u32 + 1;
    Some((one_based, one_based))
}

fn normalize_word(raw: &str) -> String {
    raw.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn composition_time_for_char(
    document: &ScriptVisualDocument,
    composition: &Composition,
    char_index: usize,
) -> Option<(i64, VisualTimingBasis)> {
    let projection = composition.script_timeline_projection();
    if projection.segments.is_empty() {
        return None;
    }
    let doc_script = document.script_text();
    if projection.text != doc_script {
        return None;
    }
    let segment = projection
        .segments
        .iter()
        .find(|segment| char_index >= segment.char_start && char_index <= segment.char_end)?;
    let local_offset = char_index.saturating_sub(segment.char_start);
    let preceding_words = segment
        .text
        .chars()
        .take(local_offset)
        .collect::<String>()
        .split_whitespace()
        .map(normalize_word)
        .filter(|word| !word.is_empty())
        .count();
    let segment_words = segment
        .text
        .split_whitespace()
        .map(normalize_word)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();

    let mut imported_tokens = composition
        .text_audio
        .passages
        .iter()
        .filter(|passage| {
            !passage.source_outdated
                && !passage.timeline_outdated
                && (passage.source_clip_ids.contains(&segment.clip_id)
                    || passage.linked_clip_ids.contains(&segment.clip_id))
        })
        .flat_map(|passage| passage.tokens.iter())
        .filter(|token| {
            token.timing_source == TimingSource::Imported
                && token.start_us >= segment.start_us
                && token.start_us < segment.end_us
        })
        .map(|token| (token.start_us, normalize_word(&token.text)))
        .filter(|(_, word)| !word.is_empty())
        .collect::<Vec<_>>();
    imported_tokens.sort_by_key(|(start_us, _)| *start_us);

    if !segment_words.is_empty()
        && let Some(offset) = imported_tokens.windows(segment_words.len()).position(|w| {
            w.iter()
                .map(|(_, word)| word.as_str())
                .eq(segment_words.iter().map(String::as_str))
        })
        && let Some((start_us, _)) = imported_tokens.get(offset.saturating_add(preceding_words))
    {
        return Some((*start_us, VisualTimingBasis::Imported));
    }

    let duration = segment.end_us.saturating_sub(segment.start_us).max(0);
    let total_words = segment_words.len().max(1);
    let clamped_word = preceding_words.min(total_words.saturating_sub(1));
    let interpolated =
        segment.start_us + (duration as f64 * clamped_word as f64 / total_words as f64).round() as i64;
    Some((interpolated, VisualTimingBasis::Estimated))
}

fn reference_time_bounds(
    document: &ScriptVisualDocument,
    composition: Option<&Composition>,
) -> Option<(i64, i64)> {
    if let Some(voice) = &document.voice_reference
        && voice.end_us > voice.start_us
    {
        return Some((voice.start_us.max(0), voice.end_us.min(MAX_PASSAGE_DURATION_US)));
    }
    if let Some(comp) = composition {
        let duration = comp.duration_us();
        if duration > 0 {
            return Some((0, duration.min(MAX_PASSAGE_DURATION_US)));
        }
    }
    None
}

fn interpolate_token_range(
    total_tokens: usize,
    first_zero_based: usize,
    last_zero_based: usize,
    ref_start_us: i64,
    ref_end_us: i64,
) -> (i64, i64) {
    let count = total_tokens.max(1) as f64;
    let span = ref_end_us.saturating_sub(ref_start_us).max(MIN_PASSAGE_DURATION_US) as f64;
    let start_frac = (first_zero_based as f64 / count).clamp(0.0, 1.0);
    let end_frac = (((last_zero_based + 1) as f64) / count).clamp(start_frac, 1.0);
    let start_us = ref_start_us + (span * start_frac).round() as i64;
    let mut end_us = ref_start_us + (span * end_frac).round() as i64;
    if end_us <= start_us {
        end_us = start_us.saturating_add(MIN_PASSAGE_DURATION_US);
    }
    (
        start_us.clamp(0, MAX_PASSAGE_DURATION_US - 1),
        end_us.clamp(start_us + 1, MAX_PASSAGE_DURATION_US),
    )
}

pub(super) fn resolve_script_char_target(
    document: &ScriptVisualDocument,
    tokens: &[ScriptVisualToken],
    composition: Option<&Composition>,
    char_index: usize,
) -> Option<ScriptCharTarget> {
    let token_idx = word_index_at_char(tokens, char_index)?;
    let token = &tokens[token_idx];
    let word_index_one_based = token_idx as u32 + 1;

    // 1. Exact or interpolated timing inside an existing timed passage.
    if let Some(passage) = document
        .passages
        .iter()
        .find(|passage| token.start_char >= passage.start_char && token.start_char < passage.end_char)
    {
        if let Some(cue) = passage.word_cues.iter().find(|cue| {
            token.start_char >= cue.start_char && token.start_char < cue.end_char && cue.start_us.is_some()
        }) && let Some(start_us) = cue.start_us
        {
            return Some(ScriptCharTarget {
                time_us: start_us.max(0),
                passage_id: Some(passage.passage_id.clone()),
                word_index_one_based,
            });
        }
        if let (Some(start_us), Some(end_us)) = (passage.start_us, passage.end_us)
            && end_us > start_us
        {
            let span_chars = passage.end_char.saturating_sub(passage.start_char).max(1) as f64;
            let rel_chars = token.start_char.saturating_sub(passage.start_char) as f64;
            let frac = (rel_chars / span_chars).clamp(0.0, 1.0);
            let time_us = start_us + ((end_us - start_us) as f64 * frac).round() as i64;
            return Some(ScriptCharTarget {
                time_us: time_us.clamp(start_us, end_us),
                passage_id: Some(passage.passage_id.clone()),
                word_index_one_based,
            });
        }
    }

    // 2. Active composition projection + imported word tokens.
    if let Some(comp) = composition
        && let Some((time_us, _)) = composition_time_for_char(document, comp, token.start_char)
    {
        let passage_id = document
            .passages
            .iter()
            .find(|p| token.start_char >= p.start_char && token.start_char < p.end_char)
            .map(|p| p.passage_id.clone());
        return Some(ScriptCharTarget {
            time_us: time_us.max(0),
            passage_id,
            word_index_one_based,
        });
    }

    // 3. Proportional position across voice reference or composition duration.
    let (ref_start, ref_end) = reference_time_bounds(document, composition).unwrap_or_else(|| {
        let est_end = (tokens.len() as i64 * ESTIMATED_WORD_DURATION_US).max(MIN_PASSAGE_DURATION_US);
        (0, est_end.min(MAX_PASSAGE_DURATION_US))
    });
    let (time_us, _) = interpolate_token_range(tokens.len(), token_idx, token_idx, ref_start, ref_end);
    let passage_id = document
        .passages
        .iter()
        .find(|p| token.start_char >= p.start_char && token.start_char < p.end_char)
        .map(|p| p.passage_id.clone());
    Some(ScriptCharTarget {
        time_us,
        passage_id,
        word_index_one_based,
    })
}

pub(super) fn resolve_word_range_timing(
    document: &ScriptVisualDocument,
    tokens: &[ScriptVisualToken],
    composition: Option<&Composition>,
    start_one_based: u32,
    end_one_based: u32,
) -> Option<(i64, i64, VisualTimingBasis)> {
    let first = usize::try_from(start_one_based.checked_sub(1)?).ok()?;
    let last = usize::try_from(end_one_based.checked_sub(1)?).ok()?;
    if first > last || last >= tokens.len() {
        return None;
    }

    if let Some(comp) = composition {
        let first_char = tokens[first].start_char;
        let last_char = tokens[last].start_char;
        if let (Some((start_us, start_basis)), Some((last_word_start_us, end_basis))) = (
            composition_time_for_char(document, comp, first_char),
            composition_time_for_char(document, comp, last_char),
        ) {
            let next_word_us = tokens
                .get(last + 1)
                .and_then(|next| composition_time_for_char(document, comp, next.start_char))
                .map(|(t, _)| t)
                .filter(|&t| t > last_word_start_us);
            let end_us = next_word_us
                .unwrap_or_else(|| last_word_start_us.saturating_add(ESTIMATED_WORD_DURATION_US))
                .max(start_us.saturating_add(MIN_PASSAGE_DURATION_US))
                .min(MAX_PASSAGE_DURATION_US);
            let basis = if start_basis == VisualTimingBasis::Imported
                && end_basis == VisualTimingBasis::Imported
            {
                VisualTimingBasis::Imported
            } else {
                VisualTimingBasis::Estimated
            };
            return Some((start_us.max(0), end_us, basis));
        }
    }

    if let Some((ref_start, ref_end)) = reference_time_bounds(document, composition) {
        let (start_us, end_us) =
            interpolate_token_range(tokens.len(), first, last, ref_start, ref_end);
        return Some((start_us, end_us, VisualTimingBasis::Estimated));
    }

    let start_us = (first as i64 * ESTIMATED_WORD_DURATION_US).clamp(0, MAX_PASSAGE_DURATION_US - 1);
    let end_us = ((last + 1) as i64 * ESTIMATED_WORD_DURATION_US)
        .max(start_us.saturating_add(1_000_000))
        .min(MAX_PASSAGE_DURATION_US);
    Some((start_us, end_us, VisualTimingBasis::Estimated))
}

fn build_timed_word_cues(
    slice: &[ScriptVisualToken],
    passage_start_us: i64,
    passage_end_us: i64,
) -> Vec<ScriptVisualWordCue> {
    if slice.len() > MAX_WORD_CUES_PER_PASSAGE {
        return Vec::new();
    }
    let count = slice.len().max(1);
    let span = passage_end_us.saturating_sub(passage_start_us).max(1);
    let mut cues = Vec::with_capacity(slice.len());
    let mut prev_start = passage_start_us;
    for (idx, token) in slice.iter().enumerate() {
        let raw_start = passage_start_us + (span as f64 * idx as f64 / count as f64).round() as i64;
        let raw_end =
            passage_start_us + (span as f64 * (idx + 1) as f64 / count as f64).round() as i64;
        let start_us = raw_start.max(prev_start).min(passage_end_us - 1);
        let end_us = raw_end.max(start_us + 1).min(passage_end_us);
        prev_start = start_us;
        cues.push(ScriptVisualWordCue {
            start_char: token.start_char,
            end_char: token.end_char,
            text: token.text.clone(),
            start_us: Some(start_us),
            end_us: Some(end_us),
            key: false,
        });
    }
    cues
}

pub(super) fn build_timed_passage_from_word_range(
    document: &ScriptVisualDocument,
    tokens: &[ScriptVisualToken],
    composition: Option<&Composition>,
    start_one_based: u32,
    end_one_based: u32,
) -> Option<ScriptVisualPassage> {
    let first = usize::try_from(start_one_based.checked_sub(1)?).ok()?;
    let last = usize::try_from(end_one_based.checked_sub(1)?).ok()?;
    let start_char = tokens.get(first)?.start_char;
    let end_char = tokens.get(last)?.end_char;
    let text = char_slice(document.script_text(), start_char, end_char)?;
    let (start_us, end_us, timing_basis) =
        resolve_word_range_timing(document, tokens, composition, start_one_based, end_one_based)?;
    let word_cues = build_timed_word_cues(&tokens[first..=last], start_us, end_us);
    Some(ScriptVisualPassage {
        passage_id: uuid::Uuid::new_v4().to_string(),
        start_char,
        end_char,
        text,
        meaning: String::new(),
        intent: String::new(),
        act_id: String::new(),
        act_label: String::new(),
        visual_role: Default::default(),
        target_medium: Default::default(),
        recommended_skill: String::new(),
        visual_brief: String::new(),
        script_sha256: script_sha256(document.script_text()),
        word_cues,
        start_us: Some(start_us),
        end_us: Some(end_us),
        timing_basis: Some(timing_basis),
        decision: VisualDecision::Unresolved,
        needs_review: false,
        timing_needs_review: false,
        linked_text_passage_id: None,
    })
}

pub(super) fn split_passage_at_char(
    document: &mut ScriptVisualDocument,
    tokens: &[ScriptVisualToken],
    composition: Option<&Composition>,
    passage_id: &str,
    char_index: usize,
) -> Option<String> {
    let passage_idx = document
        .passages
        .iter()
        .position(|p| p.passage_id == passage_id)?;
    let passage = document.passages[passage_idx].clone();
    let covered_tokens: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| t.start_char >= passage.start_char && t.end_char <= passage.end_char)
        .map(|(idx, _)| idx)
        .collect();
    if covered_tokens.len() < 2 {
        return None;
    }
    let split_pos = covered_tokens
        .iter()
        .position(|&tok_idx| tokens[tok_idx].start_char >= char_index)
        .unwrap_or(covered_tokens.len() - 1)
        .clamp(1, covered_tokens.len() - 1);

    let first_start_tok = covered_tokens[0];
    let first_end_tok = covered_tokens[split_pos - 1];
    let second_start_tok = covered_tokens[split_pos];
    let second_end_tok = *covered_tokens.last()?;

    let script = document.script_text().to_owned();
    let left_start_char = tokens[first_start_tok].start_char;
    let left_end_char = tokens[first_end_tok].end_char;
    let right_start_char = tokens[second_start_tok].start_char;
    let right_end_char = tokens[second_end_tok].end_char;
    let left_text = char_slice(&script, left_start_char, left_end_char)?;
    let right_text = char_slice(&script, right_start_char, right_end_char)?;

    let (left_start_us, split_us, right_end_us, basis) =
        if let (Some(start_us), Some(end_us)) = (passage.start_us, passage.end_us)
            && end_us > start_us + 1
        {
            let cue_split = passage
                .word_cues
                .iter()
                .find(|cue| cue.start_char == right_start_char)
                .and_then(|cue| cue.start_us)
                .filter(|&t| t > start_us && t < end_us);
            let split_us = cue_split.unwrap_or_else(|| {
                let ratio = split_pos as f64 / covered_tokens.len() as f64;
                (start_us + ((end_us - start_us) as f64 * ratio).round() as i64)
                    .clamp(start_us + 1, end_us - 1)
            });
            (
                start_us,
                split_us,
                end_us,
                passage.timing_basis.unwrap_or(VisualTimingBasis::Estimated),
            )
        } else {
            let (ls, le, b1) = resolve_word_range_timing(
                document,
                tokens,
                composition,
                first_start_tok as u32 + 1,
                first_end_tok as u32 + 1,
            )?;
            let (_, re, _) = resolve_word_range_timing(
                document,
                tokens,
                composition,
                second_start_tok as u32 + 1,
                second_end_tok as u32 + 1,
            )?;
            let right_end = re.max(le + 1).min(MAX_PASSAGE_DURATION_US);
            (ls, le.min(right_end - 1), right_end, b1)
        };

    let sha = script_sha256(&script);
    let left_cues =
        build_timed_word_cues(&tokens[first_start_tok..=first_end_tok], left_start_us, split_us);
    let right_cues = build_timed_word_cues(
        &tokens[second_start_tok..=second_end_tok],
        split_us,
        right_end_us,
    );

    let new_passage_id = uuid::Uuid::new_v4().to_string();
    let second = ScriptVisualPassage {
        passage_id: new_passage_id.clone(),
        start_char: right_start_char,
        end_char: right_end_char,
        text: right_text,
        meaning: String::new(),
        intent: passage.intent.clone(),
        act_id: passage.act_id.clone(),
        act_label: passage.act_label.clone(),
        visual_role: passage.visual_role,
        target_medium: passage.target_medium,
        recommended_skill: passage.recommended_skill.clone(),
        visual_brief: passage.visual_brief.clone(),
        script_sha256: sha.clone(),
        word_cues: right_cues,
        start_us: Some(split_us),
        end_us: Some(right_end_us),
        timing_basis: Some(basis),
        decision: VisualDecision::Unresolved,
        needs_review: false,
        timing_needs_review: false,
        linked_text_passage_id: None,
    };

    let first = &mut document.passages[passage_idx];
    first.start_char = left_start_char;
    first.end_char = left_end_char;
    first.text = left_text;
    first.script_sha256 = sha;
    first.word_cues = left_cues;
    first.start_us = Some(left_start_us);
    first.end_us = Some(split_us);
    first.timing_basis = Some(basis);
    first.needs_review = false;

    document.passages.insert(passage_idx + 1, second);
    Some(new_passage_id)
}

pub(super) fn active_word_at_playhead(
    document: &ScriptVisualDocument,
    tokens: &[ScriptVisualToken],
    composition: Option<&Composition>,
    playhead_us: i64,
) -> Option<ActiveScriptWord> {
    if tokens.is_empty() || playhead_us < 0 {
        return None;
    }

    for passage in &document.passages {
        if let (Some(start), Some(end)) = (passage.start_us, passage.end_us)
            && playhead_us >= start
            && playhead_us < end
        {
            if let Some(cue) = passage.word_cues.iter().find(|cue| {
                cue.start_us
                    .zip(cue.end_us)
                    .is_some_and(|(cs, ce)| playhead_us >= cs && playhead_us < ce)
            }) && let Some(tok_idx) = word_index_at_char(tokens, cue.start_char)
            {
                return Some(ActiveScriptWord {
                    word_index_one_based: tok_idx as u32 + 1,
                    text: cue.text.clone(),
                    passage_id: Some(passage.passage_id.clone()),
                });
            }
            let covered: Vec<usize> = tokens
                .iter()
                .enumerate()
                .filter(|(_, t)| t.start_char >= passage.start_char && t.end_char <= passage.end_char)
                .map(|(i, _)| i)
                .collect();
            if !covered.is_empty() {
                let frac = ((playhead_us - start) as f64 / (end - start).max(1) as f64).clamp(0.0, 0.9999);
                let local = (frac * covered.len() as f64).floor() as usize;
                let tok_idx = covered[local.min(covered.len() - 1)];
                return Some(ActiveScriptWord {
                    word_index_one_based: tok_idx as u32 + 1,
                    text: tokens[tok_idx].text.clone(),
                    passage_id: Some(passage.passage_id.clone()),
                });
            }
        }
    }

    let (ref_start, ref_end) = reference_time_bounds(document, composition)?;
    if playhead_us < ref_start || playhead_us > ref_end || ref_end <= ref_start {
        return None;
    }
    let frac = ((playhead_us - ref_start) as f64 / (ref_end - ref_start) as f64).clamp(0.0, 0.9999);
    let tok_idx = ((frac * tokens.len() as f64).floor() as usize).min(tokens.len() - 1);
    Some(ActiveScriptWord {
        word_index_one_based: tok_idx as u32 + 1,
        text: tokens[tok_idx].text.clone(),
        passage_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{ScriptVisualVoiceReference, tokenize_script};

    fn sample_document(script: &str, voice_end_us: i64) -> ScriptVisualDocument {
        let mut doc = ScriptVisualDocument::new("project-test");
        doc.draft_text = Some(script.to_owned());
        doc.voice_reference = Some(ScriptVisualVoiceReference {
            composition_id: uuid::Uuid::new_v4().to_string(),
            composition_revision: 1,
            audio_clip_id: uuid::Uuid::new_v4().to_string(),
            label: "narration.mp3".into(),
            asset_id: "asset-1".into(),
            asset_sha256: String::new(),
            track_id: "track-a1".into(),
            source_in_us: 0,
            start_us: 0,
            end_us: voice_end_us,
        });
        doc
    }

    #[test]
    fn clicking_a_word_resolves_proportional_timeline_target_without_passages() {
        let script = "Chevaline cinq septembre deux mille douze";
        let doc = sample_document(script, 6_000_000);
        let tokens = tokenize_script(script);

        // Word 4 ("deux") out of 6 words over 6s -> 3.0s
        let target = resolve_script_char_target(&doc, &tokens, None, tokens[3].start_char)
            .expect("target should resolve from voice reference");
        assert_eq!(target.word_index_one_based, 4);
        assert_eq!(target.time_us, 3_000_000);
        assert_eq!(target.passage_id, None);
    }

    #[test]
    fn drag_selecting_words_builds_valid_timed_passage() {
        let script = "Chevaline cinq septembre deux mille douze";
        let mut doc = sample_document(script, 6_000_000);
        let tokens = tokenize_script(script);

        let (start_word, end_word) =
            word_range_for_char_selection(&tokens, tokens[1].start_char, tokens[3].end_char)
                .expect("selection should map to word range");
        assert_eq!((start_word, end_word), (2, 4));

        let passage =
            build_timed_passage_from_word_range(&doc, &tokens, None, start_word, end_word)
                .expect("timed passage should be built");
        assert_eq!(passage.text, "cinq septembre deux");
        assert_eq!(passage.start_us, Some(1_000_000));
        assert_eq!(passage.end_us, Some(4_000_000));
        assert_eq!(passage.timing_basis, Some(VisualTimingBasis::Estimated));
        assert_eq!(passage.word_cues.len(), 3);

        doc.passages.push(passage);
        assert_eq!(doc.validate(), Ok(()));
    }

    #[test]
    fn splitting_passage_at_cursor_creates_two_contiguous_valid_passages() {
        let script = "Chevaline cinq septembre deux mille douze";
        let mut doc = sample_document(script, 6_000_000);
        let tokens = tokenize_script(script);
        let passage = build_timed_passage_from_word_range(&doc, &tokens, None, 1, 6).unwrap();
        let original_id = passage.passage_id.clone();
        doc.passages.push(passage);

        let new_id = split_passage_at_char(&mut doc, &tokens, None, &original_id, tokens[3].start_char)
            .expect("split should succeed at word 4");
        assert_eq!(doc.passages.len(), 2);
        assert_eq!(doc.passages[0].text, "Chevaline cinq septembre");
        assert_eq!(doc.passages[1].text, "deux mille douze");
        assert_eq!(doc.passages[1].passage_id, new_id);
        assert_eq!(doc.passages[0].end_us, doc.passages[1].start_us);
        assert_eq!(doc.validate(), Ok(()));
    }

    #[test]
    fn active_word_tracks_playhead_during_playback() {
        let script = "Chevaline cinq septembre deux mille douze";
        let doc = sample_document(script, 6_000_000);
        let tokens = tokenize_script(script);

        let active = active_word_at_playhead(&doc, &tokens, None, 2_500_000)
            .expect("active word should resolve at 2.5s");
        assert_eq!(active.word_index_one_based, 3);
        assert_eq!(active.text, "septembre");
    }
}
