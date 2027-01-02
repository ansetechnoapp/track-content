use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::{
    AudioClipKind, Composition, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualPassage,
    ScriptVisualPlacement, ScriptVisualPlacementReviewState, ScriptVisualTransferReceipt,
    VisualBeatRole, VisualCandidateKind, VisualDecision, VisualTargetMedium,
};

pub const MAX_IMAGE_HOLD_US: i64 = 6_000_000;
pub const MAX_ASSET_REUSES: usize = 2;
pub const MIN_DISTINCT_ASSETS_PER_MIN: f64 = 4.0;
pub const MIN_DURATION_FOR_DIVERSITY_US: i64 = 15_000_000;
pub const MAX_UNCOVERED_VOICE_RATIO: f64 = 0.05;
const MIN_OVERLAP_FOR_MOTION_OVERLAY_US: i64 = 250_000;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualDiagnostic {
    pub code: String,
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub passage_ids: Vec<String>,
    #[serde(default)]
    pub placement_ids: Vec<String>,
    #[serde(default)]
    pub candidate_ids: Vec<String>,
    #[serde(default)]
    pub clip_ids: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct ScriptVisualCheckMetrics {
    pub evaluated_duration_us: i64,
    pub distinct_visual_assets: usize,
    pub distinct_assets_per_min: f64,
    pub max_asset_reuses: usize,
    pub total_placements: usize,
    pub ghost_candidates: usize,
    pub long_unsplit_images: usize,
    pub static_image_clips: usize,
    pub uncovered_voice_us: i64,
    pub uncovered_voice_ratio: f64,
    pub medium_violations: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ScriptVisualCheckReport {
    pub schema_version: u32,
    pub project_id: String,
    pub composition_id: Option<String>,
    pub scope_act_id: Option<String>,
    pub strict: bool,
    pub passed: bool,
    pub errors: Vec<ScriptVisualDiagnostic>,
    pub warnings: Vec<ScriptVisualDiagnostic>,
    pub metrics: ScriptVisualCheckMetrics,
}

pub fn evaluate_script_visuals(
    document: &ScriptVisualDocument,
    composition: Option<&Composition>,
    transfer_receipts: &[ScriptVisualTransferReceipt],
    scope_act_id: Option<&str>,
    strict: bool,
) -> ScriptVisualCheckReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let scope_act = scope_act_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let scoped_passages: Vec<&ScriptVisualPassage> = match scope_act.as_deref() {
        Some(act_id) => document
            .passages
            .iter()
            .filter(|passage| passage.act_id == act_id)
            .collect(),
        None => document.passages.iter().collect(),
    };

    if let Some(act_id) = scope_act.as_deref()
        && scoped_passages.is_empty()
    {
        errors.push(diag(
            "SCOPE_ACT_NOT_FOUND",
            "error",
            format!("Aucun passage ne correspond à l’acte « {act_id} »."),
        ));
    }

    let scoped_passage_ids: HashSet<&str> = scoped_passages
        .iter()
        .map(|passage| passage.passage_id.as_str())
        .collect();

    let active_placements: Vec<&ScriptVisualPlacement> = document
        .placements
        .iter()
        .filter(|placement| placement.review_state != ScriptVisualPlacementReviewState::Reserved)
        .filter(|placement| match scope_act.as_deref() {
            Some(_) => placement
                .passage_ids
                .iter()
                .any(|id| scoped_passage_ids.contains(id.as_str())),
            None => true,
        })
        .collect();

    // 1. Voice sync completeness
    let comp_has_voiceover = composition.is_some_and(|comp| {
        comp.audio_clips
            .iter()
            .any(|clip| clip.kind == AudioClipKind::Voiceover && !comp.clip_is_disabled(&clip.clip_id))
    });
    if document.voice_reference.is_none() && comp_has_voiceover {
        errors.push(diag(
            "VOICE_SYNC_MISSING",
            "error",
            "Une piste voix off existe dans la composition mais `voice_reference` est absent : exécute `refresh_voice_reference`.".into(),
        ));
    }
    if document.voice_reference.is_some()
        && !scoped_passages.is_empty()
        && scoped_passages.iter().all(|p| p.start_us.is_none())
    {
        errors.push(ScriptVisualDiagnostic {
            code: "PASSAGES_UNTIMED".into(),
            severity: "error".into(),
            message: "Les passages du script n’ont pas de bornes temporelles alignées sur la voix off.".into(),
            passage_ids: scoped_passages.iter().map(|p| p.passage_id.clone()).collect(),
            ..Default::default()
        });
    }

    // Determine evaluated temporal span & uncovered intervals
    let timed_passages: Vec<(i64, i64, &ScriptVisualPassage)> = scoped_passages
        .iter()
        .filter_map(|passage| {
            passage
                .start_us
                .zip(passage.end_us)
                .filter(|(s, e)| *e > *s)
                .map(|(s, e)| (s, e, *passage))
        })
        .collect();

    let mut scope_start_us = timed_passages
        .iter()
        .map(|(s, _, _)| *s)
        .min()
        .unwrap_or(0);
    let mut scope_end_us = timed_passages
        .iter()
        .map(|(_, e, _)| *e)
        .max()
        .unwrap_or(0);

    if scope_act.is_none()
        && let Some(voice) = &document.voice_reference
        && voice.end_us > voice.start_us
    {
        if timed_passages.is_empty() {
            scope_start_us = voice.start_us;
            scope_end_us = voice.end_us;
        } else {
            scope_start_us = scope_start_us.min(voice.start_us);
            scope_end_us = scope_end_us.max(voice.end_us);
        }
    }

    let placement_sum_us: i64 = active_placements
        .iter()
        .map(|p| p.end_us.saturating_sub(p.start_us).max(0))
        .sum();

    let evaluated_duration_us = if !timed_passages.is_empty() {
        merge_intervals(
            &timed_passages
                .iter()
                .map(|(s, e, _)| (*s, *e))
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(|(s, e)| e - s)
        .sum()
    } else if scope_end_us > scope_start_us {
        scope_end_us - scope_start_us
    } else {
        placement_sum_us
    };

    // 2. Ghost deliveries (idea/reference or missing SHA-256)
    let mut ghost_candidates = 0usize;
    let placed_candidate_ids: HashSet<&str> = active_placements
        .iter()
        .map(|p| p.candidate_id.as_str())
        .collect();

    for candidate in &document.candidates {
        let candidate_in_scope = match scope_act.as_deref() {
            Some(_) => candidate
                .passage_ids
                .iter()
                .any(|id| scoped_passage_ids.contains(id.as_str())),
            None => true,
        };
        if !candidate_in_scope {
            continue;
        }
        let is_placed = placed_candidate_ids.contains(candidate.candidate_id.as_str());
        if candidate.is_working_card && (is_placed || strict) {
            ghost_candidates += 1;
            errors.push(ScriptVisualDiagnostic {
                code: "WORKING_CARD_BLOCKED".into(),
                severity: "error".into(),
                message: format!(
                    "Le candidat « {} » est une carte de travail provisoire (interdit au montage et à l’export final).",
                    candidate.title
                ),
                candidate_ids: vec![candidate.candidate_id.clone()],
                placement_ids: active_placements
                    .iter()
                    .filter(|p| p.candidate_id == candidate.candidate_id)
                    .map(|p| p.placement_id.clone())
                    .collect(),
                passage_ids: candidate.passage_ids.clone(),
                ..Default::default()
            });
        }
        if !candidate.kind.can_transfer() {
            if is_placed {
                ghost_candidates += 1;
                errors.push(ScriptVisualDiagnostic {
                    code: "GHOST_DELIVERY".into(),
                    severity: "error".into(),
                    message: format!(
                        "Le candidat « {} » est de type `{:?}` (non transférable) mais utilisé dans un placement actif.",
                        candidate.title, candidate.kind
                    ),
                    candidate_ids: vec![candidate.candidate_id.clone()],
                    placement_ids: active_placements
                        .iter()
                        .filter(|p| p.candidate_id == candidate.candidate_id)
                        .map(|p| p.placement_id.clone())
                        .collect(),
                    ..Default::default()
                });
            } else if strict && !candidate.passage_ids.is_empty() {
                ghost_candidates += 1;
                errors.push(ScriptVisualDiagnostic {
                    code: "GHOST_DELIVERY".into(),
                    severity: "error".into(),
                    message: format!(
                        "Le candidat « {} » reste au stade `idea`/`reference` sans fichier local vérifié.",
                        candidate.title
                    ),
                    candidate_ids: vec![candidate.candidate_id.clone()],
                    passage_ids: candidate.passage_ids.clone(),
                    ..Default::default()
                });
            }
        } else if is_placed && !candidate.media_is_fingerprintable() {
            ghost_candidates += 1;
            errors.push(ScriptVisualDiagnostic {
                code: "GHOST_DELIVERY".into(),
                severity: "error".into(),
                message: format!(
                    "Le candidat placé « {} » n’a pas de chemin local ou d’empreinte SHA-256 valide.",
                    candidate.title
                ),
                candidate_ids: vec![candidate.candidate_id.clone()],
                ..Default::default()
            });
        }
    }

    if !document.candidates.is_empty()
        && ghost_candidates == 0
        && scoped_candidates_all_ghost(document, scope_act.as_deref(), &scoped_passage_ids)
    {
        ghost_candidates = document
            .candidates
            .iter()
            .filter(|c| !c.kind.can_transfer())
            .count();
        errors.push(ScriptVisualDiagnostic {
            code: "GHOST_DELIVERY".into(),
            severity: "error".into(),
            message: format!(
                "Tous les candidats du périmètre ({ghost_candidates}) sont des fiches `idea`/`reference` sans aucun média local transférable."
            ),
            ..Default::default()
        });
    }

    // Empty placements check when timed passages exist that need visuals
    let passages_requiring_visuals: Vec<&ScriptVisualPassage> = timed_passages
        .iter()
        .filter(|(_, _, passage)| {
            passage.decision != VisualDecision::NoVisual
                && passage.visual_role != VisualBeatRole::Breathing
                && passage.target_medium != VisualTargetMedium::AudioOnly
        })
        .map(|(_, _, p)| *p)
        .collect();

    if !passages_requiring_visuals.is_empty()
        && active_placements.is_empty()
        && composition.is_none_or(|c| {
            !comp_has_visual_clips_in_range(c, scope_start_us, scope_end_us)
        })
    {
        errors.push(ScriptVisualDiagnostic {
            code: "GHOST_DELIVERY".into(),
            severity: "error".into(),
            message: "Des passages chronométrés existent sans aucun placement visuel actif ni clip visuel sur la timeline.".into(),
            passage_ids: passages_requiring_visuals
                .iter()
                .map(|p| p.passage_id.clone())
                .collect(),
            ..Default::default()
        });
    }

    // 3. Asset reuse limit & diversity
    let mut placements_by_media_key: BTreeMap<String, Vec<&ScriptVisualPlacement>> = BTreeMap::new();
    let mut distinct_keys: BTreeSet<String> = BTreeSet::new();

    for placement in &active_placements {
        let key = document
            .candidate(&placement.candidate_id)
            .map(canonical_candidate_media_key)
            .unwrap_or_else(|| format!("candidate:{}", placement.candidate_id));
        distinct_keys.insert(key.clone());
        placements_by_media_key
            .entry(key)
            .or_default()
            .push(placement);
    }

    // Also include active non-receipted composition visual clips in scope for reuse/diversity
    let receipted_clip_ids: HashSet<&str> = transfer_receipts
        .iter()
        .map(|receipt| receipt.clip_id.as_str())
        .collect();

    if let Some(comp) = composition {
        let range_hi = if scope_end_us > scope_start_us {
            scope_end_us
        } else {
            comp.duration_us().max(1)
        };
        let range_lo = if scope_end_us > scope_start_us {
            scope_start_us
        } else {
            0
        };
        for clip in &comp.video_clips {
            if comp.clip_is_disabled(&clip.clip_id)
                || !track_is_visible(comp, &clip.track_id)
                || !intervals_overlap(clip.start_us, clip.start_us + clip.duration_us, range_lo, range_hi)
                || receipted_clip_ids.contains(clip.clip_id.as_str())
            {
                continue;
            }
            let key = comp
                .asset(&clip.asset_id)
                .map(|asset| {
                    if !asset.sha256.is_empty() {
                        format!("sha:{}", asset.sha256.to_ascii_lowercase())
                    } else {
                        format!("asset:{}", asset.asset_id)
                    }
                })
                .unwrap_or_else(|| format!("asset:{}", clip.asset_id));
            distinct_keys.insert(key);
        }
        for clip in &comp.image_clips {
            if comp.clip_is_disabled(&clip.clip_id)
                || !track_is_visible(comp, &clip.track_id)
                || !intervals_overlap(clip.start_us, clip.start_us + clip.duration_us, range_lo, range_hi)
                || receipted_clip_ids.contains(clip.clip_id.as_str())
            {
                continue;
            }
            let key = comp
                .asset(&clip.asset_id)
                .map(|asset| {
                    if !asset.sha256.is_empty() {
                        format!("sha:{}", asset.sha256.to_ascii_lowercase())
                    } else {
                        format!("asset:{}", asset.asset_id)
                    }
                })
                .unwrap_or_else(|| format!("asset:{}", clip.asset_id));
            distinct_keys.insert(key);
        }
        for clip in &comp.graphic_clips {
            if comp.clip_is_disabled(&clip.clip_id)
                || !track_is_visible(comp, &clip.track_id)
                || !intervals_overlap(clip.start_us, clip.start_us + clip.duration_us, range_lo, range_hi)
            {
                continue;
            }
            distinct_keys.insert(format!("graphic:{}", clip.clip_id));
        }
    }

    let mut max_asset_reuses = 0usize;
    for (key, group) in &placements_by_media_key {
        max_asset_reuses = max_asset_reuses.max(group.len());
        if group.len() > MAX_ASSET_REUSES {
            errors.push(ScriptVisualDiagnostic {
                code: "MEDIA_LOOP_OVER_LIMIT".into(),
                severity: "error".into(),
                message: format!(
                    "Le média « {key} » est réutilisé {} fois dans le périmètre (maximum autorisé : {MAX_ASSET_REUSES}).",
                    group.len()
                ),
                placement_ids: group.iter().map(|p| p.placement_id.clone()).collect(),
                candidate_ids: group
                    .iter()
                    .map(|p| p.candidate_id.clone())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                ..Default::default()
            });
        }
    }

    // Check unreceipted asset reuse directly on Composition as well
    if let Some(comp) = composition {
        let range_lo = if scope_end_us > scope_start_us { scope_start_us } else { 0 };
        let range_hi = if scope_end_us > scope_start_us {
            scope_end_us
        } else {
            comp.duration_us().max(1)
        };
        let mut comp_counts: HashMap<String, Vec<String>> = HashMap::new();
        for clip in &comp.image_clips {
            if !comp.clip_is_disabled(&clip.clip_id)
                && track_is_visible(comp, &clip.track_id)
                && intervals_overlap(clip.start_us, clip.start_us + clip.duration_us, range_lo, range_hi)
            {
                let key = comp
                    .asset(&clip.asset_id)
                    .filter(|a| !a.sha256.is_empty())
                    .map(|a| format!("sha:{}", a.sha256.to_ascii_lowercase()))
                    .unwrap_or_else(|| format!("asset:{}", clip.asset_id));
                comp_counts.entry(key).or_default().push(clip.clip_id.clone());
            }
        }
        // Regroupe les segments contigus d'un même rush vidéo découpé sur place (`split`)
        // afin qu'une découpe continue (`source_in_us` enchaîné) compte pour 1 seul usage logique,
        // tout en continuant de bloquer les vraies boucles (`source_in_us` redémarré).
        let mut video_by_key_track: HashMap<(String, String), Vec<&super::VideoClip>> = HashMap::new();
        for clip in &comp.video_clips {
            if !comp.clip_is_disabled(&clip.clip_id)
                && track_is_visible(comp, &clip.track_id)
                && intervals_overlap(clip.start_us, clip.start_us + clip.duration_us, range_lo, range_hi)
            {
                let key = comp
                    .asset(&clip.asset_id)
                    .filter(|a| !a.sha256.is_empty())
                    .map(|a| format!("sha:{}", a.sha256.to_ascii_lowercase()))
                    .unwrap_or_else(|| format!("asset:{}", clip.asset_id));
                video_by_key_track
                    .entry((key, clip.track_id.clone()))
                    .or_default()
                    .push(clip);
            }
        }
        for ((key, _track), mut clips) in video_by_key_track {
            clips.sort_by_key(|c| c.start_us);
            let mut prev_end_us: Option<i64> = None;
            let mut prev_src_end_us: Option<i64> = None;
            for clip in clips {
                let is_contiguous_split = prev_end_us.is_some_and(|pe| {
                    let gap = clip.start_us.saturating_sub(pe);
                    (-50_000..=50_000).contains(&gap)
                }) && prev_src_end_us.is_some_and(|pse| {
                    (clip.source_in_us - pse).abs() <= 100_000
                });
                if !is_contiguous_split {
                    comp_counts.entry(key.clone()).or_default().push(clip.clip_id.clone());
                }
                prev_end_us = Some(clip.start_us.saturating_add(clip.duration_us));
                prev_src_end_us = Some(clip.source_in_us.saturating_add(clip.duration_us));
            }
        }
        for (key, clip_ids) in comp_counts {
            max_asset_reuses = max_asset_reuses.max(clip_ids.len());
            if clip_ids.len() > MAX_ASSET_REUSES && !placements_by_media_key.contains_key(&key) {
                errors.push(ScriptVisualDiagnostic {
                    code: "MEDIA_LOOP_OVER_LIMIT".into(),
                    severity: "error".into(),
                    message: format!(
                        "Le média timeline « {key} » est réutilisé {} fois sur le montage (maximum autorisé : {MAX_ASSET_REUSES}).",
                        clip_ids.len()
                    ),
                    clip_ids,
                    ..Default::default()
                });
            }
        }
    }

    let distinct_visual_assets = distinct_keys.len();
    let distinct_assets_per_min = if evaluated_duration_us > 0 {
        distinct_visual_assets as f64 / (evaluated_duration_us as f64 / 60_000_000.0)
    } else {
        0.0
    };
    if evaluated_duration_us >= MIN_DURATION_FOR_DIVERSITY_US
        && (document.voice_reference.is_some()
            || !active_placements.is_empty()
            || !passages_requiring_visuals.is_empty())
        && distinct_assets_per_min + 1e-6 < MIN_DISTINCT_ASSETS_PER_MIN
    {
        errors.push(diag(
            "LOW_VISUAL_DIVERSITY",
            "error",
            format!(
                "Diversité visuelle insuffisante : {:.2} actifs distincts/min ({distinct_visual_assets} sur {:.1} s ; minimum requis : {MIN_DISTINCT_ASSETS_PER_MIN:.1}/min).",
                distinct_assets_per_min,
                evaluated_duration_us as f64 / 1_000_000.0
            ),
        ));
    }

    // 4. Zero static image rule (Rule #1)
    let mut long_unsplit_images = 0usize;
    let mut static_image_clips = 0usize;

    let animated_overlays: Vec<(i64, i64)> = composition
        .map(collect_animated_overlay_intervals)
        .unwrap_or_default();

    for placement in &active_placements {
        let Some(candidate) = document.candidate(&placement.candidate_id) else {
            continue;
        };
        if candidate.kind != VisualCandidateKind::Image {
            continue;
        }
        let duration_us = placement.end_us.saturating_sub(placement.start_us);
        let has_overlay = has_overlapping_overlay(&animated_overlays, placement.start_us, placement.end_us);
        if duration_us > MAX_IMAGE_HOLD_US && !has_overlay {
            long_unsplit_images += 1;
            errors.push(ScriptVisualDiagnostic {
                code: "STATIC_IMAGE_FORBIDDEN".into(),
                severity: "error".into(),
                message: format!(
                    "Le placement image « {} » dure {:.1} s (> 6.0 s max) sans découpe ni surcouche animée.",
                    candidate.title,
                    duration_us as f64 / 1_000_000.0
                ),
                placement_ids: vec![placement.placement_id.clone()],
                candidate_ids: vec![candidate.candidate_id.clone()],
                passage_ids: placement.passage_ids.clone(),
                ..Default::default()
            });
        }

        let receipt = transfer_receipts
            .iter()
            .find(|r| r.placement_id == placement.placement_id);
        if receipt.is_none() && duration_us <= MAX_IMAGE_HOLD_US {
            warnings.push(ScriptVisualDiagnostic {
                code: "IMAGE_ANIMATION_PENDING".into(),
                severity: "warning".into(),
                message: format!(
                    "Placement image « {} » prêt au transfert : ajoute ensuite une animation (`keyframes`, `slow_zoom` ou `GraphicClip`) via `timeline edit`.",
                    candidate.title
                ),
                placement_ids: vec![placement.placement_id.clone()],
                ..Default::default()
            });
        }
    }

    if let Some(comp) = composition {
        let range_lo = if scope_end_us > scope_start_us { scope_start_us } else { 0 };
        let range_hi = if scope_end_us > scope_start_us {
            scope_end_us
        } else {
            comp.duration_us().max(1)
        };

        for clip in &comp.image_clips {
            if comp.clip_is_disabled(&clip.clip_id) || !track_is_visible(comp, &clip.track_id) {
                continue;
            }
            let clip_end = clip.start_us.saturating_add(clip.duration_us);
            if !intervals_overlap(clip.start_us, clip_end, range_lo, range_hi) {
                continue;
            }
            let has_motion = image_clip_has_real_motion(comp, clip, &animated_overlays);
            if !has_motion {
                static_image_clips += 1;
                let reason = if clip.duration_us > MAX_IMAGE_HOLD_US {
                    format!(
                        "L’ImageClip `{}` dure {:.1} s (> 6.0 s) sans mouvement/surcouche suffisante.",
                        clip.clip_id,
                        clip.duration_us as f64 / 1_000_000.0
                    )
                } else {
                    format!(
                        "L’ImageClip `{}` est une image fixe sans keyframes distincts, ni variation `slow_zoom`/`reframe_crop`, ni calque motion superposé.",
                        clip.clip_id
                    )
                };
                errors.push(ScriptVisualDiagnostic {
                    code: "STATIC_IMAGE_FORBIDDEN".into(),
                    severity: "error".into(),
                    message: reason,
                    clip_ids: vec![clip.clip_id.clone()],
                    ..Default::default()
                });
            }
        }
    }

    // 5. Medium strategy adherence
    let mut medium_violations = 0usize;
    for passage in &scoped_passages {
        if passage.target_medium == VisualTargetMedium::Unspecified {
            continue;
        }
        let covering: Vec<&ScriptVisualPlacement> = active_placements
            .iter()
            .copied()
            .filter(|p| p.passage_ids.contains(&passage.passage_id))
            .collect();
        if covering.is_empty() {
            continue;
        }
        let ok_for_medium = match passage.target_medium {
            VisualTargetMedium::Unspecified | VisualTargetMedium::LocalImage => true,
            VisualTargetMedium::FlowImage => covering.iter().any(|p| {
                document.candidate(&p.candidate_id).is_some_and(|c| {
                    c.ai_generated || c.source_skill.contains("google-flow")
                })
            }),
            VisualTargetMedium::VideoClip => covering.iter().any(|p| {
                document
                    .candidate(&p.candidate_id)
                    .is_some_and(|c| c.kind == VisualCandidateKind::Video)
            }),
            VisualTargetMedium::AiVideoClip => {
                let has_comp_motion = composition.is_some_and(|comp| {
                    if let (Some(ps), Some(pe)) = (passage.start_us, passage.end_us) {
                        has_overlapping_overlay(&animated_overlays, ps, pe)
                    } else {
                        !comp.graphic_clips.is_empty()
                    }
                });
                has_comp_motion
                    || covering.iter().any(|p| {
                        document.candidate(&p.candidate_id).is_some_and(|c| {
                            c.kind == VisualCandidateKind::Video
                                || c.ai_generated
                                || c.source_skill.contains("google-flow")
                                || c.source_skill.contains("motion")
                                || c.source_skill.contains("svg")
                                || c.source_skill.contains("vector")
                        })
                    })
            }
            VisualTargetMedium::MotionGraphic | VisualTargetMedium::TextGraphic => {
                let has_comp_motion = composition.is_some_and(|comp| {
                    if let (Some(ps), Some(pe)) = (passage.start_us, passage.end_us) {
                        has_overlapping_overlay(&animated_overlays, ps, pe)
                    } else {
                        !comp.graphic_clips.is_empty()
                    }
                });
                let has_motion_skill = covering.iter().any(|p| {
                    document.candidate(&p.candidate_id).is_some_and(|c| {
                        c.source_skill.contains("motion")
                            || c.source_skill.contains("svg")
                            || c.source_skill.contains("vector")
                    })
                });
                has_comp_motion || has_motion_skill
            }
            VisualTargetMedium::AudioOnly => false,
        };
        if !ok_for_medium {
            medium_violations += 1;
            errors.push(ScriptVisualDiagnostic {
                code: "MEDIUM_STRATEGY_VIOLATION".into(),
                severity: "error".into(),
                message: format!(
                    "Le passage `{}` exige le médium `{}` mais les médias placés ne respectent pas cette stratégie.",
                    passage.passage_id,
                    passage.target_medium.label()
                ),
                passage_ids: vec![passage.passage_id.clone()],
                placement_ids: covering.iter().map(|p| p.placement_id.clone()).collect(),
                ..Default::default()
            });
        }
    }

    // 6. Uncovered voice intervals
    let required_intervals: Vec<(i64, i64)> = if !passages_requiring_visuals.is_empty() {
        passages_requiring_visuals
            .iter()
            .filter_map(|p| p.start_us.zip(p.end_us))
            .filter(|(s, e)| *e > *s)
            .collect()
    } else if scope_act.is_none()
        && let Some(voice) = &document.voice_reference
        && voice.end_us > voice.start_us
    {
        vec![(voice.start_us, voice.end_us)]
    } else {
        Vec::new()
    };
    let merged_required = merge_intervals(&required_intervals);
    let required_total_us: i64 = merged_required.iter().map(|(s, e)| e - s).sum();

    let mut covered_intervals: Vec<(i64, i64)> = active_placements
        .iter()
        .filter(|p| p.end_us > p.start_us)
        .map(|p| (p.start_us, p.end_us))
        .collect();
    if let Some(comp) = composition {
        for clip in &comp.video_clips {
            if !comp.clip_is_disabled(&clip.clip_id) && track_is_visible(comp, &clip.track_id) && clip.duration_us > 0 {
                covered_intervals.push((clip.start_us, clip.start_us + clip.duration_us));
            }
        }
        for clip in &comp.image_clips {
            if !comp.clip_is_disabled(&clip.clip_id) && track_is_visible(comp, &clip.track_id) && clip.duration_us > 0 {
                covered_intervals.push((clip.start_us, clip.start_us + clip.duration_us));
            }
        }
        for clip in &comp.graphic_clips {
            if !comp.clip_is_disabled(&clip.clip_id) && track_is_visible(comp, &clip.track_id) && clip.duration_us > 0 {
                covered_intervals.push((clip.start_us, clip.start_us + clip.duration_us));
            }
        }
    }
    let merged_covered = merge_intervals(&covered_intervals);
    let covered_on_required_us = intersection_duration(&merged_required, &merged_covered);
    let uncovered_voice_us = required_total_us.saturating_sub(covered_on_required_us);
    let uncovered_voice_ratio = if required_total_us > 0 {
        uncovered_voice_us as f64 / required_total_us as f64
    } else {
        0.0
    };

    if required_total_us >= 10_000_000 && uncovered_voice_ratio > MAX_UNCOVERED_VOICE_RATIO {
        errors.push(diag(
            "UNCOVERED_VOICE_GAPS",
            "error",
            format!(
                "{:.1} % de la voix off évaluée ({:.1} s) reste sans couverture visuelle (maximum toléré : 5.0 %).",
                uncovered_voice_ratio * 100.0,
                uncovered_voice_us as f64 / 1_000_000.0
            ),
        ));
    }

    if let Some(comp) = composition {
        let hidden_visual_tracks: Vec<String> = comp
            .tracks
            .iter()
            .filter(|track| {
                !track.visible
                    && (comp.image_clips.iter().any(|c| c.track_id == track.track_id)
                        || comp.video_clips.iter().any(|c| c.track_id == track.track_id))
            })
            .map(|track| track.name.clone())
            .collect();
        if !hidden_visual_tracks.is_empty() {
            warnings.push(diag(
                "HIDDEN_VISUAL_TRACK",
                "warning",
                format!(
                    "Piste(s) visuelle(s) masquée(s) (`visible: false`) ignorée(s) au rendu : {}.",
                    hidden_visual_tracks.join(", ")
                ),
            ));
        }
    }

    let is_scripted_mode =
        !scoped_passages.is_empty() || document.voice_reference.is_some() || comp_has_voiceover;
    if !strict && !is_scripted_mode {
        for mut err in errors.drain(..) {
            err.severity = "warning".into();
            warnings.push(err);
        }
    }

    let passed = errors.is_empty();
    ScriptVisualCheckReport {
        schema_version: 1,
        project_id: document.project_id.clone(),
        composition_id: composition.map(|c| c.composition_id.clone()),
        scope_act_id: scope_act,
        strict,
        passed,
        errors,
        warnings,
        metrics: ScriptVisualCheckMetrics {
            evaluated_duration_us,
            distinct_visual_assets,
            distinct_assets_per_min,
            max_asset_reuses,
            total_placements: active_placements.len(),
            ghost_candidates,
            long_unsplit_images,
            static_image_clips,
            uncovered_voice_us,
            uncovered_voice_ratio,
            medium_violations,
        },
    }
}

impl Default for ScriptVisualDiagnostic {
    fn default() -> Self {
        Self {
            code: String::new(),
            severity: "error".into(),
            message: String::new(),
            passage_ids: Vec::new(),
            placement_ids: Vec::new(),
            candidate_ids: Vec::new(),
            clip_ids: Vec::new(),
        }
    }
}

fn diag(code: &str, severity: &str, message: String) -> ScriptVisualDiagnostic {
    ScriptVisualDiagnostic {
        code: code.to_owned(),
        severity: severity.to_owned(),
        message,
        ..Default::default()
    }
}

fn scoped_candidates_all_ghost(
    document: &ScriptVisualDocument,
    scope_act: Option<&str>,
    scoped_passage_ids: &HashSet<&str>,
) -> bool {
    let mut relevant = document.candidates.iter().filter(|c| match scope_act {
        Some(_) => c
            .passage_ids
            .iter()
            .any(|id| scoped_passage_ids.contains(id.as_str())),
        None => true,
    });
    let mut saw_any = false;
    for candidate in &mut relevant {
        saw_any = true;
        if candidate.kind.can_transfer() {
            return false;
        }
    }
    saw_any
}

fn canonical_candidate_media_key(candidate: &ScriptVisualCandidate) -> String {
    if !candidate.perceptual_hash.trim().is_empty() {
        format!("phash:{}", candidate.perceptual_hash.trim().to_ascii_lowercase())
    } else if !candidate.media_sha256.trim().is_empty() {
        format!("sha:{}", candidate.media_sha256.trim().to_ascii_lowercase())
    } else {
        format!("candidate:{}", candidate.candidate_id)
    }
}

fn track_is_visible(comp: &Composition, track_id: &str) -> bool {
    comp.tracks
        .iter()
        .find(|track| track.track_id == track_id)
        .is_none_or(|track| track.visible)
}

fn comp_has_visual_clips_in_range(comp: &Composition, start_us: i64, end_us: i64) -> bool {
    let lo = if end_us > start_us { start_us } else { 0 };
    let hi = if end_us > start_us {
        end_us
    } else {
        comp.duration_us().max(1)
    };
    comp.video_clips.iter().any(|c| {
        !comp.clip_is_disabled(&c.clip_id)
            && track_is_visible(comp, &c.track_id)
            && intervals_overlap(c.start_us, c.start_us + c.duration_us, lo, hi)
    }) || comp.image_clips.iter().any(|c| {
        !comp.clip_is_disabled(&c.clip_id)
            && track_is_visible(comp, &c.track_id)
            && intervals_overlap(c.start_us, c.start_us + c.duration_us, lo, hi)
    }) || comp.graphic_clips.iter().any(|c| {
        !comp.clip_is_disabled(&c.clip_id)
            && track_is_visible(comp, &c.track_id)
            && intervals_overlap(c.start_us, c.start_us + c.duration_us, lo, hi)
    })
}

fn collect_animated_overlay_intervals(comp: &Composition) -> Vec<(i64, i64)> {
    let mut intervals = Vec::new();
    for clip in &comp.graphic_clips {
        if !comp.clip_is_disabled(&clip.clip_id)
            && track_is_visible(comp, &clip.track_id)
            && clip.duration_us > 0
        {
            intervals.push((clip.start_us, clip.start_us + clip.duration_us));
        }
    }
    let animated_text_clip_ids: HashSet<&str> = comp
        .text_audio
        .animations
        .iter()
        .map(|anim| anim.clip_id.as_str())
        .collect();
    for clip in &comp.text_clips {
        if comp.clip_is_disabled(&clip.clip_id)
            || !track_is_visible(comp, &clip.track_id)
            || clip.duration_us <= 0
        {
            continue;
        }
        let has_rich_motion = clip.box_style.as_ref().is_some_and(|style| {
            style.code_motion.is_some()
                || style.vector_rig.is_some()
                || style.html_widget.is_some()
                || style.procedural_pattern.is_some()
        }) || animated_text_clip_ids.contains(clip.clip_id.as_str())
            || has_distinct_keyframes_for_owner(comp, &clip.clip_id);
        if has_rich_motion {
            intervals.push((clip.start_us, clip.start_us + clip.duration_us));
        }
    }
    merge_intervals(&intervals)
}

fn has_overlapping_overlay(overlays: &[(i64, i64)], start_us: i64, end_us: i64) -> bool {
    overlays.iter().any(|(os, oe)| {
        let overlap = (*oe).min(end_us) - (*os).max(start_us);
        overlap >= MIN_OVERLAP_FOR_MOTION_OVERLAY_US
    })
}

fn has_distinct_keyframes_for_owner(comp: &Composition, owner_id: &str) -> bool {
    let mut first_by_prop: HashMap<super::AnimationProperty, (u32, f64)> = HashMap::new();
    for key in comp.keyframes.iter().filter(|k| k.clip_id == owner_id) {
        if let Some(&(first_frame, first_val)) = first_by_prop.get(&key.property) {
            if key.frame != first_frame && (key.value - first_val).abs() > 1e-4 {
                return true;
            }
        } else {
            first_by_prop.insert(key.property, (key.frame, key.value));
        }
    }
    false
}

fn image_clip_has_real_motion(
    comp: &Composition,
    clip: &super::ImageClip,
    animated_overlays: &[(i64, i64)],
) -> bool {
    let clip_end = clip.start_us.saturating_add(clip.duration_us);
    let has_overlay = has_overlapping_overlay(animated_overlays, clip.start_us, clip_end);
    if clip.duration_us > MAX_IMAGE_HOLD_US && !has_overlay {
        return false;
    }

    if has_distinct_keyframes_for_owner(comp, &clip.clip_id) {
        return true;
    }
    if comp
        .transform_groups
        .iter()
        .filter(|group| group.member_clip_ids.contains(&clip.clip_id))
        .any(|group| has_distinct_keyframes_for_owner(comp, &group.group_id))
    {
        return true;
    }
    if comp
        .clip_visual_variations
        .get(&clip.clip_id)
        .is_some_and(|v| v.slow_zoom || v.reframe_crop)
    {
        return true;
    }
    has_overlay
}

fn intervals_overlap(a_start: i64, a_end: i64, b_start: i64, b_end: i64) -> bool {
    a_end > b_start && b_end > a_start
}

fn merge_intervals(intervals: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut clean: Vec<(i64, i64)> = intervals
        .iter()
        .copied()
        .filter(|(s, e)| *e > *s)
        .collect();
    clean.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(clean.len());
    for (start, end) in clean {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            merged.push((start, end));
        }
    }
    merged
}

fn intersection_duration(a: &[(i64, i64)], b: &[(i64, i64)]) -> i64 {
    let mut total = 0i64;
    for (as_, ae) in a {
        for (bs, be) in b {
            let lo = (*as_).max(*bs);
            let hi = (*ae).min(*be);
            if hi > lo {
                total = total.saturating_add(hi - lo);
            }
        }
    }
    total
}

#[cfg(test)]
mod script_visuals_check_tests {
    use super::*;
    use crate::editing_studio::{
        AnimationProperty, ClipVisualVariations, Composition, CompositionAsset,
        CompositionAssetKind, CompositionKeyframe, GraphicClip, ImageClip, KeyframeInterpolation,
        ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin, ScriptVisualPassage,
        ScriptVisualPlacement, ScriptVisualPlacementReviewState, ScriptVisualRecommendationRole,
        ScriptVisualVoiceReference, TextClipBoxStyle, VideoClip, VisualBeatRole,
        VisualCandidateKind, VisualDecision, VisualTargetMedium, VisualTimingBasis,
    };

    fn uuid(n: u128) -> String {
        uuid::Uuid::from_u128(n).to_string()
    }

    fn sha(ch: char) -> String {
        ch.to_string().repeat(64)
    }

    fn setup_timed_doc(count: usize, duration_each_us: i64) -> ScriptVisualDocument {
        let mut doc = ScriptVisualDocument::new("proj-check");
        let total = (count as i64) * duration_each_us;
        let text = (0..count)
            .map(|i| format!("Phrase {i:02}."))
            .collect::<Vec<_>>()
            .join(" ");
        doc.draft_text = Some(text.clone());
        doc.voice_reference = Some(ScriptVisualVoiceReference {
            composition_id: uuid(10),
            composition_revision: 1,
            audio_clip_id: uuid(11),
            label: "Voix off".into(),
            asset_id: uuid(12),
            asset_sha256: sha('a'),
            track_id: "track-audio".into(),
            source_in_us: 0,
            start_us: 0,
            end_us: total,
        });

        let mut cursor_char = 0usize;
        for i in 0..count {
            let chunk = if i == 0 {
                format!("Phrase {i:02}.")
            } else {
                format!(" Phrase {i:02}.")
            };
            let len = chunk.chars().count();
            doc.passages.push(ScriptVisualPassage {
                passage_id: uuid(100 + i as u128),
                start_char: cursor_char,
                end_char: cursor_char + len,
                text: chunk,
                meaning: format!("Beat {i}"),
                intent: "Illustrer".into(),
                act_id: "acte-01".into(),
                act_label: "Acte 1".into(),
                visual_role: VisualBeatRole::ArchiveProof,
                target_medium: VisualTargetMedium::LocalImage,
                recommended_skill: "search-wikimedia-archives".into(),
                visual_brief: "Plan d'archive".into(),
                script_sha256: crate::editing_studio::script_visuals::script_sha256(&text),
                word_cues: Vec::new(),
                start_us: Some((i as i64) * duration_each_us),
                end_us: Some(((i + 1) as i64) * duration_each_us),
                timing_basis: Some(VisualTimingBasis::Manual),
                decision: VisualDecision::Unresolved,
                needs_review: false,
                timing_needs_review: false,
                linked_text_passage_id: None,
                contract: Default::default(),
            });
            cursor_char += len;
        }
        doc
    }

    #[test]
    fn rejects_chevaline_wallpaper_6_assets_over_long_duration_and_static_images() {
        let mut doc = setup_timed_doc(12, 10_000_000); // 120 seconds, 10s each!
        for i in 0..12 {
            let reuse_idx = i % 3; // Only 3 unique hashes across 120s -> 4 reuses each, 1.5/min!
            let cand_id = uuid(200 + i as u128);
            doc.candidates.push(ScriptVisualCandidate {
                candidate_id: cand_id.clone(),
                kind: VisualCandidateKind::Image,
                title: format!("Image {i}"),
                description: "Stock".into(),
                rationale: None,
                origin: ScriptVisualOrigin::Agent,
                recommendation_role: ScriptVisualRecommendationRole::Recommended,
                display_duration_us: Some(10_000_000),
                query: "forest".into(),
                source_url: "https://example.org/img.jpg".into(),
                provider: "pixabay".into(),
                creator: "author".into(),
                license: "CC0".into(),
                credit: "author".into(),
                declared_use: "own_or_licensed".into(),
                media_path: format!("C:/medias/proj/01_sources/images/img_{reuse_idx}.jpg"),
                media_sha256: sha((b'b' + reuse_idx as u8) as char),
                media_duration_us: 0,
                media_width: 1920,
                media_height: 1080,
                media_fps_num: 0,
                media_fps_den: 1,
                passage_ids: vec![uuid(100 + i as u128)],
                source_skill: "search-stock-video-public".into(),
                perceptual_hash: format!("000000000000000{reuse_idx}"),
                ai_generated: false,
                is_working_card: false,
                linked_clip_id: None,
            });
            doc.placements.push(ScriptVisualPlacement {
                placement_id: uuid(300 + i as u128),
                candidate_id: cand_id,
                review_state: ScriptVisualPlacementReviewState::Approved,
                passage_ids: vec![uuid(100 + i as u128)],
                start_us: (i as i64) * 10_000_000,
                end_us: ((i + 1) as i64) * 10_000_000,
                timing_basis: VisualTimingBasis::Manual,
                source_in_us: 0,
                timing_needs_review: false,
            });
        }

        let report = evaluate_script_visuals(&doc, None, &[], None, true);
        assert!(!report.passed);
        assert!(report.errors.iter().any(|e| e.code == "MEDIA_LOOP_OVER_LIMIT"));
        assert!(report.errors.iter().any(|e| e.code == "LOW_VISUAL_DIVERSITY"));
        assert!(report.errors.iter().any(|e| e.code == "STATIC_IMAGE_FORBIDDEN"));
    }

    #[test]
    fn rejects_transferred_static_image_clip_without_keyframes_or_motion() {
        let doc = setup_timed_doc(1, 4_000_000);
        let mut comp = Composition::blank("proj-check", "Montage");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(CompositionAsset {
            asset_id: "asset-1".into(),
            kind: CompositionAssetKind::Image,
            name: "Photo.png".into(),
            path: "C:/medias/photo.png".into(),
            sha256: sha('c'),
            duration_us: 0,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.image_clips.push(ImageClip {
            clip_id: "img-static".into(),
            asset_id: "asset-1".into(),
            track_id,
            start_us: 0,
            duration_us: 4_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });

        let report = evaluate_script_visuals(&doc, Some(&comp), &[], Some("acte-01"), false);
        assert!(!report.passed);
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.code == "STATIC_IMAGE_FORBIDDEN" && e.clip_ids.contains(&"img-static".to_owned()))
        );
    }

    #[test]
    fn split_contiguous_video_clip_counts_as_single_usage_while_real_loop_blocks() {
        let doc = setup_timed_doc(1, 7_500_000);
        let mut comp = Composition::blank("proj-check", "SplitVideo");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(CompositionAsset {
            asset_id: "asset-vid".into(),
            kind: CompositionAssetKind::Video,
            name: "hook_motion.mp4".into(),
            path: "C:/medias/hook_motion.mp4".into(),
            sha256: sha('d'),
            duration_us: 7_500_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        // 3 segments contigus issus d'un `split` (source_in_us enchaîné) -> 1 usage logique.
        for i in 0..3 {
            comp.video_clips.push(VideoClip {
                clip_id: format!("v_seg_{i}"),
                asset_id: "asset-vid".into(),
                track_id: track_id.clone(),
                start_us: i * 2_500_000,
                duration_us: 2_500_000,
                source_in_us: i * 2_500_000,
            });
        }
        let split_rep = evaluate_script_visuals(&doc, Some(&comp), &[], Some("acte-01"), false);
        assert!(
            !split_rep.errors.iter().any(|e| e.code == "MEDIA_LOOP_OVER_LIMIT"),
            "un split contigu ne doit pas être compté comme boucle : {:?}",
            split_rep.errors
        );

        // Vraie boucle : même vidéo redémarrée 3 fois depuis source_in_us = 0 -> bloqué !
        for clip in &mut comp.video_clips {
            clip.source_in_us = 0;
        }
        let loop_rep = evaluate_script_visuals(&doc, Some(&comp), &[], Some("acte-01"), false);
        assert!(
            loop_rep.errors.iter().any(|e| e.code == "MEDIA_LOOP_OVER_LIMIT"),
            "une vraie boucle 3x doit être bloquée"
        );
    }

    #[test]
    fn passes_diverse_animated_multi_medium_act() {
        // 5 distinct assets over 20 seconds -> 15 assets/min (>= 4), 4s each (<= 6s), animated!
        let mut doc = setup_timed_doc(5, 4_000_000);
        let mut comp = Composition::blank("proj-check", "Montage");
        let track_id = comp.tracks[0].track_id.clone();
        let gfx_track_id = track_id.clone();

        for i in 0..5 {
            let cand_id = uuid(400 + i as u128);
            let hash = format!("{:064x}", 0x100 + i);
            let asset_id = uuid(500 + i as u128);
            let clip_id = uuid(600 + i as u128);
            doc.candidates.push(ScriptVisualCandidate {
                candidate_id: cand_id.clone(),
                kind: VisualCandidateKind::Image,
                title: format!("Archive {i}"),
                description: "Wikimedia".into(),
                rationale: None,
                origin: ScriptVisualOrigin::Agent,
                recommendation_role: ScriptVisualRecommendationRole::Recommended,
                display_duration_us: Some(4_000_000),
                query: "annecy".into(),
                source_url: "https://commons.wikimedia.org".into(),
                provider: "wikimedia".into(),
                creator: "archive".into(),
                license: "CC BY-SA 4.0".into(),
                credit: "archive".into(),
                declared_use: "own_or_licensed".into(),
                media_path: format!("C:/medias/proj/01_sources/images/arch_{i}.jpg"),
                media_sha256: hash.clone(),
                media_duration_us: 0,
                media_width: 1920,
                media_height: 1080,
                media_fps_num: 0,
                media_fps_den: 1,
                passage_ids: vec![uuid(100 + i as u128)],
                source_skill: "search-wikimedia-archives".into(),
                perceptual_hash: format!("aabbccddeeff000{i}"),
                ai_generated: false,
                is_working_card: false,
                linked_clip_id: Some(clip_id.clone()),
            });
            doc.placements.push(ScriptVisualPlacement {
                placement_id: uuid(700 + i as u128),
                candidate_id: cand_id,
                review_state: ScriptVisualPlacementReviewState::Approved,
                passage_ids: vec![uuid(100 + i as u128)],
                start_us: (i as i64) * 4_000_000,
                end_us: ((i + 1) as i64) * 4_000_000,
                timing_basis: VisualTimingBasis::Manual,
                source_in_us: 0,
                timing_needs_review: false,
            });
            comp.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Image,
                name: format!("arch_{i}.jpg"),
                path: format!("C:/medias/proj/01_sources/images/arch_{i}.jpg"),
                sha256: hash,
                duration_us: 0,
                width: 1920,
                height: 1080,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            comp.image_clips.push(ImageClip {
                clip_id: clip_id.clone(),
                asset_id,
                track_id: track_id.clone(),
                start_us: (i as i64) * 4_000_000,
                duration_us: 4_000_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
            if i % 2 == 0 {
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: uuid(800 + (i * 2) as u128),
                    clip_id: clip_id.clone(),
                    property: AnimationProperty::ScaleX,
                    frame: 0,
                    value: 1.0,
                    interpolation: KeyframeInterpolation::Linear,
                });
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: uuid(801 + (i * 2) as u128),
                    clip_id,
                    property: AnimationProperty::ScaleX,
                    frame: 120,
                    value: 1.08,
                    interpolation: KeyframeInterpolation::Linear,
                });
            } else {
                comp.clip_visual_variations.insert(
                    clip_id,
                    ClipVisualVariations {
                        slow_zoom: true,
                        ..Default::default()
                    },
                );
            }
        }
        comp.graphic_clips.push(GraphicClip {
            clip_id: uuid(900),
            track_id: gfx_track_id,
            start_us: 0,
            duration_us: 4_000_000,
            label: "Bandeau".into(),
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 85.0,
            box_style: TextClipBoxStyle::default(),
            placeholder_label: None,
        });

        let report = evaluate_script_visuals(&doc, Some(&comp), &[], Some("acte-01"), true);
        assert!(report.passed, "expected pass, got errors: {:?}", report.errors);
        assert_eq!(report.metrics.static_image_clips, 0);
        assert!(report.metrics.distinct_assets_per_min >= 14.9);
    }
}
