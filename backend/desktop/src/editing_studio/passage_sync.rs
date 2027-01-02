//! Dérivation pure et déterministe de la source de vérité unique (SSOT) des
//! passages entre la timeline (`Montage`), `Texte`, `Audio` et `Visuels`.
//!
//! Lorsqu'un projet est assemblé directement sur la timeline sans document
//! `text_audio.passages` pré-rempli, ce module projette les segments de script
//! (`composition.script_timeline_projection()`) en `TextPassage` /
//! `ScriptVisualPassage` en lecture seule, sans jamais muter SQLite.

use super::{
    Composition, PassageReviewState, ScriptVisualDocument, ScriptVisualEdit, ScriptVisualPassage,
    ScriptVisualWordCue, TextAudioEdit, TextPassage, TextToken, TimingSource, VisualBeatRole,
    VisualDecision, VisualTargetMedium, VisualTimingBasis, script_sha256,
};

const MIN_DERIVED_DURATION_US: i64 = 100_000;
const DERIVED_PASSAGE_PREFIX: &str = "derived:";

/// Vrai si l'identifiant désigne un passage dérivé de la timeline (non encore
/// matérialisé dans `text_audio.passages` ou `ScriptVisualDocument.passages`).
pub fn is_derived_passage_id(passage_id: &str) -> bool {
    passage_id.starts_with(DERIVED_PASSAGE_PREFIX)
}

fn text_edit_passage_id(edit: &TextAudioEdit) -> Option<&str> {
    match edit {
        TextAudioEdit::UpsertPassage { passage } => Some(passage.passage_id.as_str()),
        TextAudioEdit::DeletePassage { passage_id }
        | TextAudioEdit::SetReviewState { passage_id, .. } => Some(passage_id.as_str()),
        _ => None,
    }
}

fn visual_edit_passage_id(edit: &ScriptVisualEdit) -> Option<&str> {
    match edit {
        ScriptVisualEdit::CreatePlacementFromPassage { passage_id, .. }
        | ScriptVisualEdit::SetPassageTiming { passage_id, .. }
        | ScriptVisualEdit::ConfirmPassageTiming { passage_id }
        | ScriptVisualEdit::SetPassageVisualSpec { passage_id, .. }
        | ScriptVisualEdit::SplitPassageIntoBeats { passage_id, .. } => Some(passage_id.as_str()),
        _ => None,
    }
}

/// Vrai si au moins une opération texte vise un passage dérivé.
pub fn text_edits_target_derived_passage(edits: &[TextAudioEdit]) -> bool {
    edits
        .iter()
        .filter_map(text_edit_passage_id)
        .any(is_derived_passage_id)
}

/// Vrai si au moins une opération Visuels vise un passage dérivé.
pub fn visual_edits_target_derived_passage(edits: &[ScriptVisualEdit]) -> bool {
    edits
        .iter()
        .filter_map(visual_edit_passage_id)
        .any(is_derived_passage_id)
}

/// Écrit dans `text_audio.passages` la dérivation de `effective_passages` lorsque
/// la liste stockée est vide. Les identifiants `derived:<clip>` restent stables.
/// À appeler dans la mutation, avant l'opération visant un passage dérivé.
pub fn materialize_derived_text_passages(composition: &mut Composition) {
    if composition.text_audio.passages.is_empty() {
        composition.text_audio.passages = effective_passages(composition);
    }
}

/// Équivalent côté Visuels : copie `derive_visual_passages` dans le document
/// lorsque celui-ci n'a encore aucun passage.
pub fn materialize_derived_visual_passages(
    document: &mut ScriptVisualDocument,
    composition: &Composition,
) {
    if document.passages.is_empty() {
        document.passages = derive_visual_passages(composition);
    }
}

fn deterministic_tokens_for_segment(
    clip_id: &str,
    text: &str,
    start_us: i64,
    end_us: i64,
) -> Vec<TextToken> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let duration_us = (end_us - start_us).max(MIN_DERIVED_DURATION_US);
    let total_chars: usize = words.iter().map(|w| w.chars().count().max(1)).sum();
    let mut current = start_us;
    let mut tokens = Vec::with_capacity(words.len());

    for (index, word) in words.iter().enumerate() {
        let char_count = word.chars().count().max(1);
        let word_duration = if index == words.len() - 1 {
            (start_us + duration_us).saturating_sub(current).max(1)
        } else {
            ((duration_us as f64 * (char_count as f64 / total_chars as f64)).round() as i64).max(1)
        };
        let token_end = (current + word_duration).min(start_us + duration_us).max(current);
        tokens.push(TextToken {
            token_id: format!("derived:{clip_id}:t{index}"),
            text: (*word).to_owned(),
            start_us: current,
            end_us: token_end,
            timing_source: TimingSource::Estimated,
            group_id: None,
        });
        current = token_end;
    }
    tokens
}

/// Retourne les passages effectifs d'une composition :
/// - `composition.text_audio.passages` si déjà renseigné ;
/// - sinon une dérivation déterministe depuis `composition.script_timeline_projection()`.
pub fn effective_passages(composition: &Composition) -> Vec<TextPassage> {
    if !composition.text_audio.passages.is_empty() {
        return composition.text_audio.passages.clone();
    }

    let projection = composition.script_timeline_projection();
    let mut segments = projection.segments;
    segments.sort_by_key(|seg| (seg.start_us, seg.end_us));

    let mut out = Vec::with_capacity(segments.len());
    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let start_us = seg.start_us.max(0);
        let end_us = seg.end_us.max(start_us + MIN_DERIVED_DURATION_US);
        let tokens = deterministic_tokens_for_segment(&seg.clip_id, text, start_us, end_us);
        out.push(TextPassage {
            passage_id: format!("derived:{}", seg.clip_id),
            text: text.to_owned(),
            script_start_char: Some(seg.char_start as u32),
            script_end_char: Some(seg.char_end as u32),
            start_us,
            end_us,
            timing_source: TimingSource::Estimated,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::ToPrepare,
            linked_clip_ids: vec![seg.clip_id.clone()],
            source_clip_ids: vec![seg.clip_id],
            tokens,
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });
    }
    out
}

/// Convertit `effective_passages(composition)` en passages compatibles avec
/// `ScriptVisualDocument`.
pub fn derive_visual_passages(composition: &Composition) -> Vec<ScriptVisualPassage> {
    let passages = effective_passages(composition);
    let mut cursor = 0usize;
    let mut result = Vec::with_capacity(passages.len());

    for passage in passages {
        let char_len = passage.text.chars().count();
        let start_char = cursor;
        let end_char = start_char + char_len;
        cursor = end_char + 1;

        let mut word_cursor = 0usize;
        let word_cues = passage
            .tokens
            .iter()
            .map(|token| {
                let token_chars = token.text.chars().count();
                let (token_start_char, token_end_char) = if let Some(rel) = passage
                    .text
                    .chars()
                    .skip(word_cursor)
                    .collect::<String>()
                    .find(&token.text)
                {
                    let rel_chars = passage.text.chars().skip(word_cursor).collect::<String>()[..rel]
                        .chars()
                        .count();
                    let s = word_cursor + rel_chars;
                    let e = s + token_chars;
                    word_cursor = e;
                    (s, e)
                } else {
                    let s = word_cursor.min(char_len);
                    let e = (s + token_chars).min(char_len);
                    word_cursor = e;
                    (s, e)
                };
                ScriptVisualWordCue {
                    start_char: token_start_char,
                    end_char: token_end_char,
                    text: token.text.clone(),
                    start_us: Some(token.start_us),
                    end_us: Some(token.end_us),
                    key: false,
                }
            })
            .collect();

        result.push(ScriptVisualPassage {
            passage_id: passage.passage_id.clone(),
            start_char,
            end_char,
            text: passage.text.clone(),
            meaning: String::new(),
            intent: passage.intent,
            act_id: String::new(),
            act_label: String::new(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::default(),
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: script_sha256(&passage.text),
            word_cues,
            start_us: Some(passage.start_us),
            end_us: Some(passage.end_us),
            timing_basis: Some(VisualTimingBasis::Estimated),
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: Some(passage.passage_id),
            contract: Default::default(),
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{
        derive_visual_passages, effective_passages, materialize_derived_text_passages,
        materialize_derived_visual_passages, visual_edits_target_derived_passage,
    };
    use crate::editing_studio::{
        Composition, PassageReviewState, ScriptVisualDocument, ScriptVisualEdit, TextPassage,
        TimingSource,
    };
    use serde_json::json;

    fn base_composition() -> Composition {
        serde_json::from_value(json!({
            "schema_version": 13,
            "composition_id": "comp-1",
            "project_id": "proj-1",
            "name": "EP01",
            "revision": 1,
            "width": 1920,
            "height": 1080,
            "fps_num": 30,
            "fps_den": 1,
            "tracks": [
                { "track_id": "t-script", "name": "Script", "visible": true, "muted": false, "locked": false }
            ],
            "assets": [],
            "video_clips": [],
            "image_clips": [],
            "text_clips": [],
            "graphic_clips": [],
            "quiz_clips": [],
            "audio_clips": [],
            "created_at_ms": 0,
            "updated_at_ms": 0
        }))
        .expect("composition valide")
    }

    #[test]
    fn returns_existing_text_audio_passages_untouched() {
        let mut comp = base_composition();
        let existing = TextPassage {
            passage_id: "p-authored".to_owned(),
            text: "Texte auteur".to_owned(),
            script_start_char: Some(0),
            script_end_char: Some(12),
            start_us: 1_000_000,
            end_us: 3_000_000,
            timing_source: TimingSource::Imported,
            intent: "accroche".to_owned(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["clip-a".to_owned()],
            source_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        };
        comp.text_audio.passages.push(existing.clone());

        let effective = effective_passages(&comp);
        assert_eq!(effective, vec![existing]);
    }

    #[test]
    fn derives_ordered_passages_from_script_timeline_clips() {
        let mut comp = base_composition();
        comp.text_clips = serde_json::from_value(json!([
            {
                "clip_id": "c-2",
                "track_id": "t-script",
                "start_us": 4_000_000,
                "duration_us": 2_000_000,
                "text": "Deuxième phrase du script",
                "font_size_px": 42,
                "color_hex": "#ffffff",
                "x_percent": 50.0,
                "y_percent": 85.0,
                "alignment": "center",
                "bold": false
            },
            {
                "clip_id": "c-1",
                "track_id": "t-script",
                "start_us": 500_000,
                "duration_us": 0,
                "text": "Première phrase",
                "font_size_px": 42,
                "color_hex": "#ffffff",
                "x_percent": 50.0,
                "y_percent": 85.0,
                "alignment": "center",
                "bold": false
            },
            {
                "clip_id": "c-empty",
                "track_id": "t-script",
                "start_us": 9_000_000,
                "duration_us": 1_000_000,
                "text": "   ",
                "font_size_px": 42,
                "color_hex": "#ffffff",
                "x_percent": 50.0,
                "y_percent": 85.0,
                "alignment": "center",
                "bold": false
            }
        ]))
        .expect("text clips valides");

        let effective = effective_passages(&comp);
        assert_eq!(effective.len(), 2);
        assert_eq!(effective[0].passage_id, "derived:c-1");
        assert_eq!(effective[0].linked_clip_ids, vec!["c-1".to_owned()]);
        assert!(effective[0].start_us < effective[0].end_us);
        assert_eq!(effective[0].tokens.len(), 2);
        assert_eq!(effective[1].passage_id, "derived:c-2");
        assert!(effective[1].start_us > effective[0].start_us);
        assert_eq!(effective[1].tokens.len(), 4);

        let visual = derive_visual_passages(&comp);
        assert_eq!(visual.len(), 2);
        assert_eq!(visual[0].linked_text_passage_id.as_deref(), Some("derived:c-1"));
        assert_eq!(visual[0].word_cues.len(), 2);
        assert!(visual[1].start_char > visual[0].end_char);
    }

    #[test]
    fn returns_empty_for_empty_composition() {
        let comp = base_composition();
        assert!(effective_passages(&comp).is_empty());
        assert!(derive_visual_passages(&comp).is_empty());
    }

    fn composition_with_two_script_clips() -> Composition {
        let mut comp = base_composition();
        comp.text_clips = serde_json::from_value(json!([
            {
                "clip_id": "c-1", "track_id": "t-script", "start_us": 500_000,
                "duration_us": 2_000_000, "text": "Première phrase", "font_size_px": 42,
                "color_hex": "#ffffff", "x_percent": 50.0, "y_percent": 85.0,
                "alignment": "center", "bold": false
            },
            {
                "clip_id": "c-2", "track_id": "t-script", "start_us": 4_000_000,
                "duration_us": 2_000_000, "text": "Deuxième phrase du script", "font_size_px": 42,
                "color_hex": "#ffffff", "x_percent": 50.0, "y_percent": 85.0,
                "alignment": "center", "bold": false
            }
        ]))
        .expect("text clips valides");
        comp
    }

    #[test]
    fn split_and_delete_on_derived_passage_materialize_it_first() {
        use crate::editing_studio::{delete_passage_in_composition, split_passage_in_composition};

        let mut comp = composition_with_two_script_clips();
        assert!(comp.text_audio.passages.is_empty());
        // Sans matérialisation, le passage dérivé est introuvable dans la mutation.
        assert!(split_passage_in_composition(&mut comp.clone(), "derived:c-2", 5_000_000).is_err());

        materialize_derived_text_passages(&mut comp);
        assert_eq!(comp.text_audio.passages.len(), 2);

        split_passage_in_composition(&mut comp, "derived:c-2", 5_000_000)
            .expect("le passage dérivé matérialisé se scinde");
        assert_eq!(comp.text_audio.passages.len(), 3);
        // Le clip lié doit réellement être scindé (les erreurs de Split sont absorbées
        // par `split_passage_in_composition`, il faut donc vérifier le résultat).
        assert_eq!(comp.text_clips.len(), 3);

        let deleted = delete_passage_in_composition(&mut comp, "derived:c-1")
            .expect("le passage dérivé matérialisé se supprime");
        assert_eq!(deleted, vec!["c-1".to_owned()]);
        assert_eq!(comp.text_audio.passages.len(), 2);
        assert_eq!(comp.text_clips.len(), 2);

        // Visuels : même matérialisation, puis une opération sur le passage dérivé passe.
        let mut document = ScriptVisualDocument::new("project-1");
        materialize_derived_visual_passages(&mut document, &comp);
        assert!(!document.passages.is_empty());
        // Après suppression de `derived:c-1`, le premier passage restant est `derived:c-2`.
        assert_eq!(document.passages.len(), 2);
        assert_eq!(document.passages[0].passage_id, "derived:c-2");
        assert!(visual_edits_target_derived_passage(&[ScriptVisualEdit::ConfirmPassageTiming {
            passage_id: "derived:c-2".to_owned(),
        }]));
        crate::editing_studio::apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::ConfirmPassageTiming {
                passage_id: "derived:c-2".to_owned(),
            },
            None,
        )
        .expect("l'opération Visuels sur le passage dérivé matérialisé passe");
    }
}
