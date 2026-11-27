use crate::editing_studio::{Composition, CompositionEditorState};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkAreaRange {
    pub in_us: Option<i64>,
    pub out_us: Option<i64>,
    /// `None` means all tracks; otherwise the range is scoped to these tracks.
    pub track_ids: Option<Vec<String>>,
}

impl WorkAreaRange {
    pub fn bounds(&self) -> Option<(i64, i64)> {
        let (start_us, end_us) = (self.in_us?, self.out_us?);
        (end_us > start_us).then_some((start_us, end_us))
    }

    pub fn frame_count(&self, fps_num: u32, fps_den: u32) -> Option<u64> {
        let (start_us, end_us) = self.bounds()?;
        let denominator = 1_000_000_i128 * i128::from(fps_den.max(1));
        let frames = (i128::from(end_us - start_us) * i128::from(fps_num.max(1)) + denominator / 2)
            / denominator;
        Some(frames.max(1).min(i128::from(u64::MAX)) as u64)
    }

    pub fn duration_us(&self) -> Option<i64> {
        let (start_us, end_us) = self.bounds()?;
        Some(end_us - start_us)
    }

    pub fn includes_track(&self, track_id: &str) -> bool {
        self.track_ids
            .as_ref()
            .is_none_or(|track_ids| track_ids.iter().any(|id| id == track_id))
    }
}

pub fn align_to_frame(time_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    let fps_num = i128::from(fps_num.max(1));
    let denominator = 1_000_000_i128 * i128::from(fps_den.max(1));
    let frame = ((i128::from(time_us.max(0)) * fps_num + denominator / 2) / denominator).max(0);
    ((frame * denominator + fps_num / 2) / fps_num).min(i128::from(i64::MAX)) as i64
}

pub fn snap_time_to_timeline(composition: &Composition, time_us: i64, tolerance_us: i64) -> i64 {
    let target = align_to_frame(time_us, composition.fps_num, composition.fps_den)
        .clamp(0, composition.duration_us().max(0));
    let tolerance_us = tolerance_us.max(0);
    let mut nearest = target;
    let mut nearest_distance = tolerance_us.saturating_add(1);
    let mut consider = |candidate: i64| {
        let candidate = candidate.clamp(0, composition.duration_us().max(0));
        let distance = candidate.abs_diff(target).min(i64::MAX as u64) as i64;
        if distance < nearest_distance {
            nearest = candidate;
            nearest_distance = distance;
        }
    };
    for marker in &composition.timeline_markers {
        consider(marker.time_us);
    }
    for clip in &composition.video_clips {
        consider(clip.start_us);
        consider(clip.start_us.saturating_add(clip.duration_us));
    }
    for clip in &composition.image_clips {
        consider(clip.start_us);
        consider(clip.start_us.saturating_add(clip.duration_us));
    }
    for clip in &composition.text_clips {
        consider(clip.start_us);
        consider(clip.start_us.saturating_add(clip.duration_us));
    }
    for clip in &composition.quiz_clips {
        consider(clip.start_us);
        consider(clip.start_us.saturating_add(clip.duration_us));
    }
    for clip in &composition.audio_clips {
        let start_us = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
        consider(start_us);
        consider(start_us.saturating_add(clip.duration_us));
    }
    align_to_frame(nearest, composition.fps_num, composition.fps_den)
        .clamp(0, composition.duration_us().max(0))
}

pub(super) fn set_in(area: &mut Option<WorkAreaRange>, composition: &Composition, time_us: i64) {
    let duration_us = composition.duration_us().max(0);
    let time_us =
        align_to_frame(time_us, composition.fps_num, composition.fps_den).clamp(0, duration_us);
    let area = area.get_or_insert_with(WorkAreaRange::default);
    area.in_us = Some(time_us);
    if area.out_us.is_some_and(|out_us| out_us <= time_us) {
        area.out_us = None;
    }
}

pub(super) fn set_out(area: &mut Option<WorkAreaRange>, composition: &Composition, time_us: i64) {
    let duration_us = composition.duration_us().max(0);
    let time_us =
        align_to_frame(time_us, composition.fps_num, composition.fps_den).clamp(0, duration_us);
    let area = area.get_or_insert_with(WorkAreaRange::default);
    if area.in_us.is_some_and(|in_us| in_us >= time_us) {
        area.in_us = None;
    }
    area.out_us = Some(time_us);
}

fn clip_bounds(composition: &Composition, clip_id: &str) -> Option<(i64, i64, String)> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
                clip.track_id.clone(),
            )
        })
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        clip.track_id.clone(),
                    )
                })
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        clip.track_id.clone(),
                    )
                })
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        clip.track_id.clone(),
                    )
                })
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    let start_us =
                        composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                    (
                        start_us,
                        start_us.saturating_add(clip.duration_us),
                        clip.track_id.clone(),
                    )
                })
        })
}

impl CompositionEditorState {
    pub fn set_work_area_bounds(&mut self, in_us: i64, out_us: i64) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let duration_us = composition.duration_us().max(0);
        let in_us =
            align_to_frame(in_us, composition.fps_num, composition.fps_den).clamp(0, duration_us);
        let out_us =
            align_to_frame(out_us, composition.fps_num, composition.fps_den).clamp(0, duration_us);
        if out_us <= in_us {
            return false;
        }
        let track_ids = self
            .work_area
            .as_ref()
            .and_then(|area| area.track_ids.clone());
        self.work_area = Some(WorkAreaRange {
            in_us: Some(in_us),
            out_us: Some(out_us),
            track_ids,
        });
        true
    }

    pub fn set_work_area_in(&mut self, time_us: i64) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        set_in(&mut self.work_area, composition, time_us);
        true
    }

    pub fn set_work_area_out(&mut self, time_us: i64) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        set_out(&mut self.work_area, composition, time_us);
        true
    }

    pub fn mark_work_area_clip(&mut self) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let selected = self
            .selected_clip_id
            .as_deref()
            .and_then(|clip_id| clip_bounds(composition, clip_id));
        let target = selected.or_else(|| {
            let preferred_track = self.selected_track_id.as_deref().or_else(|| {
                composition
                    .tracks
                    .first()
                    .map(|track| track.track_id.as_str())
            });
            let playhead_us = self.playhead_us;
            let mut candidates = Vec::new();
            for clip in &composition.video_clips {
                candidates.push((
                    clip.clip_id.as_str(),
                    clip.track_id.as_str(),
                    clip.start_us,
                    clip.duration_us,
                ));
            }
            for clip in &composition.image_clips {
                candidates.push((
                    clip.clip_id.as_str(),
                    clip.track_id.as_str(),
                    clip.start_us,
                    clip.duration_us,
                ));
            }
            for clip in &composition.text_clips {
                candidates.push((
                    clip.clip_id.as_str(),
                    clip.track_id.as_str(),
                    clip.start_us,
                    clip.duration_us,
                ));
            }
            for clip in &composition.quiz_clips {
                candidates.push((
                    clip.clip_id.as_str(),
                    clip.track_id.as_str(),
                    clip.start_us,
                    clip.duration_us,
                ));
            }
            for clip in &composition.audio_clips {
                let start_us =
                    composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                candidates.push((
                    clip.clip_id.as_str(),
                    clip.track_id.as_str(),
                    start_us,
                    clip.duration_us,
                ));
            }
            candidates
                .into_iter()
                .filter(|(_, _, start_us, duration_us)| {
                    playhead_us >= *start_us && playhead_us < start_us.saturating_add(*duration_us)
                })
                .min_by_key(|(_, track_id, start_us, _)| {
                    (
                        usize::from(
                            preferred_track.is_some_and(|preferred| preferred != *track_id),
                        ),
                        *start_us,
                    )
                })
                .and_then(|(clip_id, _, _, _)| clip_bounds(composition, clip_id))
        });
        let Some((start_us, end_us, _)) = target else {
            return false;
        };
        set_in(&mut self.work_area, composition, start_us);
        set_out(&mut self.work_area, composition, end_us);
        true
    }

    pub fn clear_work_area(&mut self) -> bool {
        self.work_area.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::VideoClip;

    fn composition_with_clip() -> Composition {
        let mut composition = Composition::blank("project", "Test");
        composition.video_clips.push(VideoClip {
            clip_id: "clip-1".into(),
            asset_id: "asset-1".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition
    }

    #[test]
    fn range_counts_124_frames_for_4_12_seconds_at_30_fps() {
        let range = WorkAreaRange {
            in_us: Some(2_000_000),
            out_us: Some(6_120_000),
            track_ids: None,
        };

        assert_eq!(range.duration_us(), Some(4_120_000));
        assert_eq!(range.frame_count(30, 1), Some(124));
    }

    #[test]
    fn work_area_markers_snap_to_frames_and_nearby_clip_edges() {
        let composition = composition_with_clip();
        let snapped = snap_time_to_timeline(&composition, 995_000, 10_000);
        assert_eq!(snapped, 1_000_000);

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.work_area = Some(WorkAreaRange {
            in_us: None,
            out_us: None,
            track_ids: Some(vec!["track-1".into()]),
        });

        assert!(editor.set_work_area_in(1_016_000));
        assert!(editor.set_work_area_out(2_501_000));
        let area = editor.work_area.as_ref().unwrap();
        assert_eq!(area.in_us, Some(1_000_000));
        assert_eq!(area.out_us, Some(2_500_000));
        assert_eq!(
            area.track_ids.as_ref().unwrap(),
            &vec!["track-1".to_owned()]
        );
    }

    #[test]
    fn moving_in_past_out_keeps_scope_and_clears_the_invalid_out() {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition_with_clip());
        editor.work_area = Some(WorkAreaRange {
            in_us: Some(0),
            out_us: Some(1_500_000),
            track_ids: Some(vec!["track-1".into()]),
        });

        assert!(editor.set_work_area_in(2_000_000));
        let area = editor.work_area.as_ref().unwrap();
        assert_eq!(area.in_us, Some(2_000_000));
        assert_eq!(area.out_us, None);
        assert_eq!(
            area.track_ids.as_ref().unwrap(),
            &vec!["track-1".to_owned()]
        );
    }
}
