//! Macro native `editing-studio pipeline auto-beats` :
//! Découpe automatiquement les passages longs (> max_beat_sec) sur la ponctuation
//! et les pauses détectées de la voix off, puis répartit de façon équilibrée les
//! spécifications visuelles (plafond Google Flow, anti-monotonie des médiums).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::timeline::find_composition;
use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::{
    Composition, PassageBeatSplitInput, ScriptVisualDocument, ScriptVisualEdit, StudioStore,
    VisualBeatRole, VisualTargetMedium, apply_script_visual_edit, char_slice,
    detect_voice_pause_ends,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutoBeatsRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    #[serde(default)]
    pub expected_document_revision: Option<u64>,
    #[serde(default)]
    pub act_id: Option<String>,
    #[serde(default = "default_max_beat_sec")]
    pub max_beat_sec: f64,
    #[serde(default = "default_min_beat_sec")]
    pub min_beat_sec: f64,
    #[serde(default = "default_true")]
    pub use_voice_pauses: bool,
    #[serde(default = "default_true")]
    pub assign_visual_specs: bool,
    #[serde(default)]
    pub overwrite_specs: bool,
    #[serde(default = "default_max_flow_ratio")]
    pub max_flow_ratio: f64,
    #[serde(default)]
    pub dry_run: bool,
}

fn default_max_beat_sec() -> f64 {
    5.5
}
fn default_min_beat_sec() -> f64 {
    2.5
}
fn default_max_flow_ratio() -> f64 {
    0.25
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
pub struct AutoBeatsOutcome {
    pub dry_run: bool,
    pub previous_document_revision: u64,
    pub saved_document_revision: u64,
    pub split_passage_count: usize,
    pub created_beat_count: usize,
    pub total_passages: usize,
    pub specs_assigned_count: usize,
    pub skipped_with_placements: Vec<String>,
    pub medium_distribution: BTreeMap<String, usize>,
    pub flow_ratio: f64,
    pub voice_pauses_used: usize,
    pub next_recommended_commands: Vec<String>,
}

const EDITORIAL_PATTERNS: [(VisualBeatRole, VisualTargetMedium, &str); 5] = [
    (
        VisualBeatRole::BrollAction,
        VisualTargetMedium::VideoClip,
        "search_stock_video_public",
    ),
    (
        VisualBeatRole::ArchiveProof,
        VisualTargetMedium::LocalImage,
        "search_wikimedia_archives",
    ),
    (
        VisualBeatRole::SchemaMotion,
        VisualTargetMedium::MotionGraphic,
        "search_svg_vectors_icons",
    ),
    (
        VisualBeatRole::KineticTypography,
        VisualTargetMedium::TextGraphic,
        "text_audio",
    ),
    (
        VisualBeatRole::FlowIllustration,
        VisualTargetMedium::FlowImage,
        "google_flow_images",
    ),
];

fn validate_request(req: &AutoBeatsRequest) -> Result<(), String> {
    if !req.max_beat_sec.is_finite() || !(2.0..=15.0).contains(&req.max_beat_sec) {
        return Err("max_beat_sec doit être compris entre 2.0 et 15.0.".to_owned());
    }
    if !req.min_beat_sec.is_finite() || !(1.0..=10.0).contains(&req.min_beat_sec) {
        return Err("min_beat_sec doit être compris entre 1.0 et 10.0.".to_owned());
    }
    if req.min_beat_sec >= req.max_beat_sec {
        return Err("min_beat_sec doit être strictement inférieur à max_beat_sec.".to_owned());
    }
    if !req.max_flow_ratio.is_finite() || !(0.0..=0.5).contains(&req.max_flow_ratio) {
        return Err("max_flow_ratio doit être compris entre 0.0 et 0.5.".to_owned());
    }
    Ok(())
}

fn medium_key(medium: VisualTargetMedium) -> &'static str {
    match medium {
        VisualTargetMedium::Unspecified => "unspecified",
        VisualTargetMedium::VideoClip => "video_clip",
        VisualTargetMedium::LocalImage => "local_image",
        VisualTargetMedium::MotionGraphic => "motion_graphic",
        VisualTargetMedium::FlowImage => "flow_image",
        VisualTargetMedium::AiVideoClip => "ai_video_clip",
        VisualTargetMedium::TextGraphic => "text_graphic",
        VisualTargetMedium::AudioOnly => "audio_only",
    }
}

/// Splits `slice` into `target_segments` contiguous, non-empty Unicode character offsets
/// relative to 0, preferring punctuation then whitespace near proportional targets.
fn split_char_boundaries(slice: &str, target_segments: usize) -> Vec<usize> {
    let chars: Vec<char> = slice.chars().collect();
    let total = chars.len();
    if total < 2 || target_segments < 2 {
        return Vec::new();
    }

    let mut punct_breaks = Vec::new();
    let mut space_breaks = Vec::new();
    for (idx, ch) in chars.iter().enumerate() {
        let next = idx + 1;
        if next == 0 || next >= total {
            continue;
        }
        if matches!(ch, '.' | '!' | '?' | ';' | ':' | ',') {
            let candidate = if chars[next].is_whitespace() {
                (next + 1).min(total - 1)
            } else {
                next
            };
            if candidate > 0 && candidate < total {
                punct_breaks.push(candidate);
            }
        } else if ch.is_whitespace() && !chars[idx.saturating_sub(1)].is_whitespace() {
            space_breaks.push(next);
        }
    }
    punct_breaks.sort_unstable();
    punct_breaks.dedup();
    space_breaks.sort_unstable();
    space_breaks.dedup();

    let mut boundaries = vec![0usize];
    let mut desired = target_segments.min(64);
    while desired >= 2 {
        boundaries.truncate(1);
        let mut valid = true;
        for step in 1..desired {
            let prev = *boundaries.last().unwrap_or(&0);
            let remaining_needed = desired - step;
            let ideal = (total * step) / desired;
            let min_pos = prev + 1;
            let max_pos = total.saturating_sub(remaining_needed);
            if min_pos > max_pos {
                valid = false;
                break;
            }
            let search_radius = (total / desired).max(6);
            let pick = |candidates: &[usize]| -> Option<usize> {
                candidates
                    .iter()
                    .copied()
                    .filter(|&p| p >= min_pos && p <= max_pos && p.abs_diff(ideal) <= search_radius)
                    .min_by_key(|&p| p.abs_diff(ideal))
            };
            let chosen = pick(&punct_breaks)
                .or_else(|| pick(&space_breaks))
                .or_else(|| {
                    space_breaks
                        .iter()
                        .copied()
                        .filter(|&p| p >= min_pos && p <= max_pos)
                        .min_by_key(|&p| p.abs_diff(ideal))
                })
                .unwrap_or_else(|| ideal.clamp(min_pos, max_pos));

            let seg_text: String = chars[prev..chosen].iter().collect();
            if seg_text.trim().is_empty() {
                valid = false;
                break;
            }
            boundaries.push(chosen);
        }
        if valid {
            let tail: String = chars[*boundaries.last().unwrap_or(&0)..total].iter().collect();
            if !tail.trim().is_empty() {
                boundaries.push(total);
                return boundaries;
            }
        }
        desired -= 1;
    }
    Vec::new()
}

fn build_brief_preview(text: &str) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    compact.chars().take(120).collect()
}

fn choose_editorial_spec(
    idx: usize,
    prev_two: (Option<VisualTargetMedium>, Option<VisualTargetMedium>),
    flow_count: usize,
    total_passages: usize,
    max_flow_ratio: f64,
) -> (VisualBeatRole, VisualTargetMedium, &'static str) {
    let candidate = EDITORIAL_PATTERNS[idx % EDITORIAL_PATTERNS.len()];
    let flow_allowed = total_passages > 0
        && ((flow_count + 1) as f64 / total_passages as f64) <= max_flow_ratio;
    let same_as_prev_two = |m: VisualTargetMedium| {
        prev_two.0 == Some(m) && prev_two.1 == Some(m)
    };
    let same_as_prev = |m: VisualTargetMedium| prev_two.1 == Some(m);

    if candidate.1 == VisualTargetMedium::FlowImage && !flow_allowed {
        for fallback in &EDITORIAL_PATTERNS[..3] {
            if !same_as_prev(fallback.1) && !same_as_prev_two(fallback.1) {
                return *fallback;
            }
        }
        return EDITORIAL_PATTERNS[0];
    }

    if same_as_prev_two(candidate.1) {
        for fallback in &EDITORIAL_PATTERNS[..4] {
            if fallback.1 != candidate.1 {
                return *fallback;
            }
        }
    }
    candidate
}

pub fn plan_and_apply_auto_beats(
    doc: &mut ScriptVisualDocument,
    comp: Option<&Composition>,
    voice_pauses_us: &[i64],
    request: &AutoBeatsRequest,
) -> Result<AutoBeatsOutcome, String> {
    validate_request(request)?;
    let previous_rev = doc.revision;
    let max_beat_us = (request.max_beat_sec * 1_000_000.0).round() as i64;
    let min_beat_us = (request.min_beat_sec * 1_000_000.0).round() as i64;
    let target_us = ((request.min_beat_sec + request.max_beat_sec) * 0.5 * 1_000_000.0).max(1.0);

    let mut working = doc.clone();
    let script = working.script_text().to_owned();
    let placed_ids: HashSet<String> = working
        .placements
        .iter()
        .flat_map(|pl| pl.passage_ids.iter().cloned())
        .collect();

    let mut skipped_with_placements = Vec::new();
    let mut split_passage_count = 0usize;
    let mut created_beat_count = 0usize;
    let mut voice_pauses_used = 0usize;

    let passage_ids: Vec<String> = working
        .passages
        .iter()
        .filter(|p| {
            request
                .act_id
                .as_deref()
                .is_none_or(|act| p.act_id.trim() == act.trim())
        })
        .map(|p| p.passage_id.clone())
        .collect();

    for pid in passage_ids {
        let Some(parent) = working.passages.iter().find(|p| p.passage_id == pid).cloned() else {
            continue;
        };
        let (Some(start_us), Some(end_us)) = (parent.start_us, parent.end_us) else {
            continue;
        };
        let duration_us = end_us.saturating_sub(start_us);
        if duration_us <= max_beat_us {
            continue;
        }
        if placed_ids.contains(&parent.passage_id) {
            skipped_with_placements.push(parent.passage_id);
            continue;
        }
        let Some(slice) = char_slice(&script, parent.start_char, parent.end_char) else {
            continue;
        };
        let mut target_n = ((duration_us as f64 / target_us).ceil() as usize).clamp(2, 64);
        while target_n > 2 && (duration_us / target_n as i64) < min_beat_us {
            target_n -= 1;
        }
        let rel_bounds = split_char_boundaries(&slice, target_n);
        if rel_bounds.len() < 3 {
            continue;
        }
        let seg_count = rel_bounds.len() - 1;
        let total_chars = rel_bounds[seg_count].max(1) as i128;
        let mut times = vec![start_us];
        for i in 1..seg_count {
            let prev_t = *times.last().unwrap_or(&start_us);
            let remaining_segs = (seg_count - i) as i64;
            let ideal_t = start_us
                + ((i128::from(duration_us) * rel_bounds[i] as i128) / total_chars) as i64;
            let min_allowed = prev_t + min_beat_us.min(duration_us / seg_count as i64).max(1);
            let max_allowed =
                end_us - (remaining_segs * min_beat_us.min(duration_us / seg_count as i64).max(1));
            let lo = min_allowed.min(max_allowed);
            let hi = max_allowed.max(min_allowed);
            let snap_radius = ((duration_us / seg_count as i64) as f64 * 0.35).round() as i64;
            let snapped = voice_pauses_us
                .iter()
                .copied()
                .filter(|&p| p >= lo && p <= hi && (p - ideal_t).abs() <= snap_radius)
                .min_by_key(|&p| (p - ideal_t).abs());
            let chosen_t = if let Some(p) = snapped {
                voice_pauses_used += 1;
                p
            } else {
                ideal_t.clamp(lo, hi)
            };
            times.push(chosen_t);
        }
        times.push(end_us);

        let splits: Vec<PassageBeatSplitInput> = (0..seg_count)
            .map(|i| PassageBeatSplitInput {
                passage_id: Uuid::new_v4().to_string(),
                start_char: parent.start_char + rel_bounds[i],
                end_char: parent.start_char + rel_bounds[i + 1],
                start_us: times[i],
                end_us: times[i + 1],
                meaning: parent.meaning.clone(),
                intent: parent.intent.clone(),
                act_id: parent.act_id.clone(),
                act_label: parent.act_label.clone(),
                visual_role: parent.visual_role,
                target_medium: parent.target_medium,
                recommended_skill: parent.recommended_skill.clone(),
                visual_brief: String::new(),
            })
            .collect();

        apply_script_visual_edit(
            &mut working,
            &ScriptVisualEdit::SplitPassageIntoBeats {
                passage_id: parent.passage_id,
                splits,
            },
            comp,
        )?;
        split_passage_count += 1;
        created_beat_count += seg_count;
    }

    let mut specs_assigned_count = 0usize;
    let total_passages = working.passages.len();
    if request.assign_visual_specs {
        let mut flow_count = working
            .passages
            .iter()
            .filter(|p| p.target_medium == VisualTargetMedium::FlowImage)
            .count();
        let mut prev_two: (Option<VisualTargetMedium>, Option<VisualTargetMedium>) = (None, None);
        let mut rotation_idx = 0usize;

        let ids: Vec<String> = working
            .passages
            .iter()
            .map(|p| p.passage_id.clone())
            .collect();

        for pid in ids {
            let Some(p) = working.passages.iter().find(|x| x.passage_id == pid).cloned() else {
                continue;
            };
            let in_scope = request
                .act_id
                .as_deref()
                .is_none_or(|act| p.act_id.trim() == act.trim());
            let needs_spec = request.overwrite_specs
                || (p.visual_role == VisualBeatRole::Unspecified
                    && p.target_medium == VisualTargetMedium::Unspecified);
            if !in_scope || !needs_spec {
                prev_two = (prev_two.1, Some(p.target_medium));
                continue;
            }
            if request.overwrite_specs && p.target_medium == VisualTargetMedium::FlowImage {
                flow_count = flow_count.saturating_sub(1);
            }
            let (role, medium, skill) = choose_editorial_spec(
                rotation_idx,
                prev_two,
                flow_count,
                total_passages,
                request.max_flow_ratio,
            );
            rotation_idx += 1;
            if medium == VisualTargetMedium::FlowImage {
                flow_count += 1;
            }
            let brief = if p.visual_brief.trim().is_empty() {
                Some(build_brief_preview(&p.text))
            } else {
                None
            };
            apply_script_visual_edit(
                &mut working,
                &ScriptVisualEdit::SetPassageVisualSpec {
                    passage_id: p.passage_id,
                    act_id: None,
                    act_label: None,
                    visual_role: Some(role),
                    target_medium: Some(medium),
                    recommended_skill: Some(skill.to_owned()),
                    visual_brief: brief,
                },
                comp,
            )?;
            specs_assigned_count += 1;
            prev_two = (prev_two.1, Some(medium));
        }
    }

    let mut medium_distribution: BTreeMap<String, usize> = BTreeMap::new();
    let mut final_flow = 0usize;
    for p in &working.passages {
        *medium_distribution
            .entry(medium_key(p.target_medium).to_owned())
            .or_insert(0) += 1;
        if p.target_medium == VisualTargetMedium::FlowImage {
            final_flow += 1;
        }
    }
    let flow_ratio = if total_passages > 0 {
        final_flow as f64 / total_passages as f64
    } else {
        0.0
    };

    if !request.dry_run {
        *doc = working;
    }

    let next_recommended_commands = vec![
        format!(
            "editing-studio script-visuals show {} > show.json",
            request.project_id
        ),
        "node tools/script-visuals-orchestrator.mjs execute-route --show-json show.json --folder-id <folderId> --download".to_owned(),
    ];

    Ok(AutoBeatsOutcome {
        dry_run: request.dry_run,
        previous_document_revision: previous_rev,
        saved_document_revision: previous_rev,
        split_passage_count,
        created_beat_count,
        total_passages,
        specs_assigned_count,
        skipped_with_placements,
        medium_distribution,
        flow_ratio,
        voice_pauses_used,
        next_recommended_commands,
    })
}

pub fn cmd_auto_beats(args: &[String]) -> Result<(), String> {
    let request_path = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline auto-beats <request.json> [--dry-run]")?;
    let mut force_dry_run = false;
    for arg in &args[1..] {
        if arg == "--dry-run" {
            force_dry_run = true;
        } else {
            return Err(format!("Option inconnue pour pipeline auto-beats : {arg}"));
        }
    }

    let mut request: AutoBeatsRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if force_dry_run {
        request.dry_run = true;
    }
    validate_request(&request)?;

    let mut store = StudioStore::open()?;
    store.active_project(&request.project_id)?;
    let comp = match request.composition_id.as_deref() {
        Some(cid) => Some(find_composition(&store, &request.project_id, cid)?),
        None => store.list_compositions(&request.project_id)?.into_iter().next(),
    };
    let comp_id = comp.as_ref().map(|c| c.composition_id.as_str());
    let mut doc = store
        .load_script_visual_document_for_composition(&request.project_id, comp_id)?
        .ok_or("Aucun document Visuels du script trouvé. Lance d'abord editing-studio pipeline radio-cut.")?;
    if let Some(expected) = request.expected_document_revision
        && doc.revision != expected
    {
        return Err(format!(
            "Révision document Visuels périmée : attendue {expected}, actuelle {}.",
            doc.revision
        ));
    }

    let voice_pauses_us = if request.use_voice_pauses
        && let Some(ref c) = comp
    {
        detect_voice_pause_ends(c, 0, c.duration_us().max(1)).unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut outcome =
        plan_and_apply_auto_beats(&mut doc, comp.as_ref(), &voice_pauses_us, &request)?;
    if !outcome.dry_run {
        let saved = store.save_script_visual_document(&doc)?;
        outcome.saved_document_revision = saved.revision;
    }

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "document_id": doc.document_id,
        "outcome": outcome,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualRecommendationRole,
        ScriptVisualSource, VisualCandidateKind, VisualDecision, VisualTimingBasis,
        ScriptVisualCandidate, ScriptVisualOrigin, ScriptVisualPlacementReviewState,
        script_sha256,
    };

    fn sample_doc_with_long_passage() -> ScriptVisualDocument {
        let text = "Voici une première phrase assez longue pour décrire la situation. Ensuite nous voyons un chiffre clé, puis une seconde explication claire. Enfin la conclusion résume l'impact pour le spectateur.";
        let sha = script_sha256(text);
        let mut doc = ScriptVisualDocument::new_for_composition("proj-1", Some("comp-1"));
        doc.draft_text = Some(text.to_owned());
        doc.source = Some(ScriptVisualSource {
            composition_id: "comp-1".to_owned(),
            composition_revision: 1,
            script_revision: 1,
            script_sha256: sha.clone(),
            text: text.to_owned(),
        });
        doc.passages.push(ScriptVisualPassage {
            passage_id: Uuid::new_v4().to_string(),
            start_char: 0,
            end_char: text.chars().count(),
            text: text.to_owned(),
            meaning: "Intro".to_owned(),
            intent: "Accroche".to_owned(),
            act_id: "acte-01".to_owned(),
            act_label: "Acte 1".to_owned(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::Unspecified,
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: sha,
            word_cues: Vec::new(),
            start_us: Some(0),
            end_us: Some(15_000_000),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: VisualDecision::default(),
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
        });
        doc
    }

    fn base_req(dry_run: bool) -> AutoBeatsRequest {
        AutoBeatsRequest {
            project_id: "proj-1".to_owned(),
            composition_id: Some("comp-1".to_owned()),
            expected_document_revision: None,
            act_id: None,
            max_beat_sec: 5.5,
            min_beat_sec: 2.5,
            use_voice_pauses: true,
            assign_visual_specs: true,
            overwrite_specs: false,
            max_flow_ratio: 0.25,
            dry_run,
        }
    }

    #[test]
    fn splits_long_passage_using_voice_pauses_and_validates_with_edit_engine() {
        let mut doc = sample_doc_with_long_passage();
        let pauses = vec![3_800_000, 7_600_000, 11_400_000];
        let out = plan_and_apply_auto_beats(&mut doc, None, &pauses, &base_req(false))
            .expect("auto-beats should succeed");
        assert_eq!(out.split_passage_count, 1);
        assert!(out.total_passages >= 3);
        assert!(out.voice_pauses_used >= 1);
        assert!(out.flow_ratio <= 0.25 + f64::EPSILON);
        let mut cursor = 0i64;
        for p in &doc.passages {
            assert_eq!(p.start_us, Some(cursor));
            cursor = p.end_us.unwrap();
            assert_ne!(p.target_medium, VisualTargetMedium::Unspecified);
        }
        assert_eq!(cursor, 15_000_000);
    }

    #[test]
    fn assigns_balanced_mediums_respecting_flow_cap_and_skipping_placed_passages() {
        let mut doc = sample_doc_with_long_passage();
        let pid = doc.passages[0].passage_id.clone();
        doc.candidates.push(ScriptVisualCandidate {
            candidate_id: "cand-1".to_owned(),
            kind: VisualCandidateKind::Image,
            title: "Img".to_owned(),
            description: String::new(),
            rationale: None,
            origin: ScriptVisualOrigin::Agent,
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: "a.png".to_owned(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 1920,
            media_height: 1080,
            media_fps_num: 30,
            media_fps_den: 1,
            passage_ids: vec![pid.clone()],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        });
        doc.placements.push(ScriptVisualPlacement {
            placement_id: "pl-1".to_owned(),
            candidate_id: "cand-1".to_owned(),
            review_state: ScriptVisualPlacementReviewState::Approved,
            passage_ids: vec![pid.clone()],
            start_us: 0,
            end_us: 5_000_000,
            timing_basis: VisualTimingBasis::Imported,
            source_in_us: 0,
            timing_needs_review: false,
        });
        let out = plan_and_apply_auto_beats(&mut doc, None, &[], &base_req(false))
            .expect("should skip placed passage cleanly");
        assert_eq!(out.split_passage_count, 0);
        assert_eq!(out.skipped_with_placements, vec![pid]);
        assert!(out.flow_ratio <= 0.25 + f64::EPSILON);
    }

    #[test]
    fn dry_run_reports_plan_without_mutating_document() {
        let mut doc = sample_doc_with_long_passage();
        let before_count = doc.passages.len();
        let out = plan_and_apply_auto_beats(&mut doc, None, &[], &base_req(true))
            .expect("dry-run should succeed");
        assert!(out.dry_run);
        assert_eq!(out.split_passage_count, 1);
        assert_eq!(doc.passages.len(), before_count);
    }
}
