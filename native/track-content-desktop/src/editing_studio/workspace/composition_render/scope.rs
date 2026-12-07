//! Track scoping and visual-content detection for targeted Work Area previews.

use std::collections::HashSet;

use crate::editing_studio::{Composition, MotionAnchorKind};

pub(super) fn scope_preview_composition(
    composition: &Composition,
    track_ids: &[String],
) -> Result<Composition, String> {
    if track_ids.is_empty() {
        return Err("Sélectionne au moins une piste pour le rendu test.".into());
    }
    if track_ids.iter().any(|track_id| {
        !composition
            .tracks
            .iter()
            .any(|track| track.track_id == *track_id)
    }) {
        return Err("Une piste du périmètre In/Out n’existe plus dans le montage actif.".into());
    }
    let mut scoped = composition.clone();
    for track in &mut scoped.tracks {
        if !track_ids.iter().any(|track_id| track_id == &track.track_id) {
            track.visible = false;
            track.muted = true;
        }
    }
    let is_in_scope = |track_id: &str| {
        track_ids
            .iter()
            .any(|selected| selected.as_str() == track_id)
    };
    // Disabled clips are dropped rather than flagged: every renderer, current or legacy, then
    // excludes them without having to understand `disabled_clip_ids`.
    scoped
        .video_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .image_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .text_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .graphic_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .quiz_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped
        .audio_clips
        .retain(|clip| is_in_scope(&clip.track_id) && !composition.clip_is_disabled(&clip.clip_id));
    scoped.image_sequencers.retain(|instance| {
        is_in_scope(&instance.track_id) && !composition.clip_is_disabled(&instance.instance_id)
    });
    scoped.disabled_clip_ids.clear();

    let video_clip_ids = scoped
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .collect::<HashSet<_>>();
    let visual_clip_ids = scoped
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(scoped.image_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.quiz_clips.iter().map(|clip| clip.clip_id.clone()))
        .collect::<HashSet<_>>();
    let clip_ids = scoped
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(scoped.image_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.text_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.graphic_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.quiz_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(scoped.audio_clips.iter().map(|clip| clip.clip_id.clone()))
        .chain(
            scoped
                .image_sequencers
                .iter()
                .map(|instance| instance.instance_id.clone()),
        )
        .collect::<HashSet<_>>();
    scoped
        .video_playback_rates
        .retain(|clip_id, _| video_clip_ids.contains(clip_id));
    scoped
        .video_fit_modes
        .retain(|clip_id, _| video_clip_ids.contains(clip_id));
    scoped
        .source_audio_muted_clip_ids
        .retain(|clip_id| video_clip_ids.contains(clip_id));
    scoped
        .visual_fit_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .canvas_background_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .canvas_background_colors
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .clip_effects
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .clip_blend_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    scoped
        .clip_masks
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    for group in &mut scoped.transform_groups {
        group
            .member_clip_ids
            .retain(|member_id| visual_clip_ids.contains(member_id));
    }
    scoped
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    let group_ids = scoped
        .transform_groups
        .iter()
        .map(|group| group.group_id.clone())
        .collect::<HashSet<_>>();
    scoped
        .keyframes
        .retain(|keyframe| clip_ids.contains(&keyframe.clip_id) || group_ids.contains(&keyframe.clip_id));
    scoped
        .text_audio
        .treatments
        .retain(|treatment| clip_ids.contains(&treatment.clip_id));
    scoped
        .text_audio
        .decorations
        .retain(|decoration| clip_ids.contains(&decoration.clip_id));
    scoped
        .text_audio
        .audio
        .retain(|treatment| clip_ids.contains(&treatment.clip_id));
    scoped
        .text_audio
        .animations
        .retain(|animation| clip_ids.contains(&animation.clip_id));
    for passage in &mut scoped.text_audio.passages {
        passage
            .linked_clip_ids
            .retain(|clip_id| clip_ids.contains(clip_id));
    }
    scoped.text_audio.motion_elements.retain(|element| {
        element.anchor.kind != MotionAnchorKind::Clip
            || element
                .anchor
                .clip_id
                .as_ref()
                .is_some_and(|clip_id| clip_ids.contains(clip_id))
    });
    Ok(scoped)
}

pub(super) fn has_visible_visual_content(composition: &Composition) -> bool {
    composition
        .tracks
        .iter()
        .filter(|track| track.visible)
        .any(|track| {
            composition.video_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.image_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.text_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.graphic_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.quiz_clips.iter().any(|clip| {
                clip.track_id == track.track_id && !composition.clip_is_disabled(&clip.clip_id)
            }) || composition.image_sequencers.iter().any(|instance| {
                instance.track_id == track.track_id
                    && !composition.clip_is_disabled(&instance.instance_id)
            })
        })
}
