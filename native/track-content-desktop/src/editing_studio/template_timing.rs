//! Ancrage temporel 9-slice des recettes de templates.
//!
//! Un template décrit ses clips et ses images clés à l'échelle d'une durée de
//! référence (`durationUsDefault`). Quand une instance demande une autre durée,
//! l'étirement purement proportionnel dilate aussi les micro-animations
//! d'entrée/sortie (220 ms devient 550 ms). Ces fonctions pures découpent la
//! recette en « bord d'entrée / coeur / bord de sortie » afin que chaque clip
//! choisisse son ancrage sans jamais dépasser la durée cible.

use super::template_manifest::TemplateTimingAnchor;

/// Projette la position et la durée d'un clip de recette vers la durée cible.
///
/// `recipe_total_us` est la durée de référence du manifeste et
/// `target_total_us` la durée réellement demandée. Le résultat respecte
/// toujours `start + duration <= T` et `duration >= 1`.
pub(crate) fn map_clip_span(
    recipe_offset_us: i64,
    recipe_duration_us: i64,
    recipe_total_us: i64,
    target_total_us: i64,
    anchor: TemplateTimingAnchor,
) -> (i64, i64) {
    let recipe_total = recipe_total_us.max(1);
    let target_total = target_total_us.max(1);
    let scale = target_total as f64 / recipe_total as f64;
    let tail_gap = (recipe_total - (recipe_offset_us + recipe_duration_us)).max(0);

    let (start, duration) = match anchor {
        TemplateTimingAnchor::Proportional => (
            (recipe_offset_us as f64 * scale).round() as i64,
            (recipe_duration_us as f64 * scale).round() as i64,
        ),
        TemplateTimingAnchor::FromStart => (
            recipe_offset_us.min(target_total.saturating_sub(1)),
            recipe_duration_us.min(
                target_total.saturating_sub(recipe_offset_us.min(target_total.saturating_sub(1))),
            ),
        ),
        TemplateTimingAnchor::FromEnd => {
            let end = (target_total - tail_gap).clamp(1, target_total);
            let start = (end - recipe_duration_us).max(0);
            (start, (end - start).max(1))
        }
        TemplateTimingAnchor::Stretch => {
            let start = recipe_offset_us.min(target_total.saturating_sub(1));
            let end = (target_total - tail_gap).max(start + 1).min(target_total);
            (start, (end - start).max(1))
        }
    };
    let start = start.clamp(0, target_total - 1);
    let duration = duration.clamp(1, target_total - start);
    (start, duration)
}

/// Projette l'offset d'une image clé dans la durée cible de son clip.
///
/// Le résultat reste strictement inférieur à `TC`, ce qui garantit
/// l'invariant `keyframe.offset_us < clip.duration_us` du manifeste.
pub(crate) fn map_keyframe_offset(
    kf_offset_us: i64,
    recipe_clip_dur_us: i64,
    target_clip_dur_us: i64,
    anchor: TemplateTimingAnchor,
) -> i64 {
    let recipe_clip = recipe_clip_dur_us.max(1);
    let target_clip = target_clip_dur_us.max(1);
    let tail_gap = (recipe_clip - kf_offset_us).max(0);
    let offset = match anchor {
        // `Stretch` n'a de sens que sur un clip ; sur un point temporel il se
        // replie sur la proportionnelle (validé en amont).
        TemplateTimingAnchor::Proportional | TemplateTimingAnchor::Stretch => {
            ((kf_offset_us as f64 * target_clip as f64) / recipe_clip as f64).round() as i64
        }
        TemplateTimingAnchor::FromStart => kf_offset_us.min(target_clip.saturating_sub(1)),
        TemplateTimingAnchor::FromEnd => {
            (target_clip - tail_gap).clamp(0, target_clip.saturating_sub(1))
        }
    };
    offset.clamp(0, target_clip.saturating_sub(1))
}

pub(crate) fn monotonic_keyframe_frames(frames: &[u32], maximum_frame: u32) -> Vec<Option<u32>> {
    let mut resolved = vec![None; frames.len()];
    let mut previous_index = None;
    let mut previous_frame = None;
    for (index, requested_frame) in frames.iter().copied().enumerate() {
        let candidate = requested_frame.min(maximum_frame).max(
            previous_frame
                .and_then(|frame: u32| frame.checked_add(1))
                .unwrap_or(0),
        );
        if candidate <= maximum_frame {
            resolved[index] = Some(candidate);
            previous_frame = Some(candidate);
        } else {
            if let Some(previous_index) = previous_index {
                resolved[previous_index] = None;
            }
            resolved[index] = Some(maximum_frame);
            previous_frame = Some(maximum_frame);
        }
        previous_index = Some(index);
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 1_000;

    #[test]
    fn from_start_keeps_220ms_intro_fixed_when_1_6s_stretches_to_4s() {
        let (start, duration) = map_clip_span(
            0,
            220 * MS,
            1_600 * MS,
            4_000 * MS,
            TemplateTimingAnchor::FromStart,
        );
        assert_eq!(start, 0);
        assert_eq!(duration, 220 * MS);
    }

    #[test]
    fn from_end_keeps_300ms_outro_fixed_when_stretched() {
        // Le clip se termine 300 ms avant la fin de la recette.
        let recipe_total = 1_600 * MS;
        let clip_duration = 300 * MS;
        let offset = recipe_total - clip_duration;
        let (start, duration) = map_clip_span(
            offset,
            clip_duration,
            recipe_total,
            4_000 * MS,
            TemplateTimingAnchor::FromEnd,
        );
        assert_eq!(start + duration, 4_000 * MS);
        assert_eq!(duration, 300 * MS);
    }

    #[test]
    fn stretch_anchors_both_edges_and_clamps_safely_on_shrink() {
        let (start, duration) = map_clip_span(
            200 * MS,
            1_200 * MS,
            1_600 * MS,
            4_000 * MS,
            TemplateTimingAnchor::Stretch,
        );
        assert_eq!(start, 200 * MS);
        assert_eq!(duration, 3_600 * MS);
        assert_eq!(start + duration, 3_800 * MS);

        // Sans marge de fin, le clip étiré rejoint la fin exacte de la cible.
        let (full_start, full_duration) = map_clip_span(
            200 * MS,
            1_400 * MS,
            1_600 * MS,
            4_000 * MS,
            TemplateTimingAnchor::Stretch,
        );
        assert_eq!(full_start, 200 * MS);
        assert_eq!(full_start + full_duration, 4_000 * MS);

        // Réduction violente : on ne produit jamais un clip vide ou hors borne.
        let (start, duration) = map_clip_span(
            1_500 * MS,
            500 * MS,
            2_000 * MS,
            600 * MS,
            TemplateTimingAnchor::Stretch,
        );
        assert!(start >= 0);
        assert!(duration >= 1);
        assert!(start + duration <= 600 * MS);
    }

    #[test]
    fn keyframe_collision_on_short_clip_keeps_monotonic_frames() {
        assert_eq!(
            monotonic_keyframe_frames(&[0, 0, 0, 0], 2),
            vec![Some(0), Some(1), None, Some(2)]
        );
        let target_clip = 300 * MS;
        let intro =
            map_keyframe_offset(0, 1_600 * MS, target_clip, TemplateTimingAnchor::FromStart);
        let outro = map_keyframe_offset(
            1_580 * MS,
            1_600 * MS,
            target_clip,
            TemplateTimingAnchor::FromStart,
        );
        assert_eq!(intro, 0);
        assert_eq!(outro, target_clip - 1);
        assert!(outro > intro);

        let proportional = map_keyframe_offset(
            1_600 * MS,
            1_600 * MS,
            target_clip,
            TemplateTimingAnchor::Proportional,
        );
        assert_eq!(proportional, target_clip - 1);
    }

    #[test]
    fn proportional_clip_span_is_backwards_compatible() {
        assert_eq!(
            map_clip_span(
                800 * MS,
                400 * MS,
                1_600 * MS,
                3_200 * MS,
                TemplateTimingAnchor::Proportional
            ),
            (1_600 * MS, 800 * MS)
        );
    }
}
