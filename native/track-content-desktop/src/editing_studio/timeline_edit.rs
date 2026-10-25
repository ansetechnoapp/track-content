use serde::{Deserialize, Serialize};

use super::{AudioClip, Composition, TextClip, VideoClip};

/// A validated edit against a composition's timeline.
///
/// Timeline positions and source positions are separate: `start_us` is where a
/// clip appears in the composition, while `source_in_us` is the offset in its
/// asset. Playback maps a timeline time `t` to
/// `source_in_us + (t - start_us)` for audio and video clips.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum TimelineEdit {
    Split {
        clip_id: String,
        at_us: i64,
    },
    Trim {
        clip_id: String,
        source_in_us: i64,
        duration_us: i64,
    },
    SetBounds {
        clip_id: String,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
    },
    Move {
        clip_id: String,
        start_us: i64,
    },
    Delete {
        clip_id: String,
        #[serde(default)]
        ripple: bool,
    },
    KeepRange {
        clip_id: String,
        source_in_us: i64,
        duration_us: i64,
    },
}

impl Composition {
    /// Applies one edit atomically. Failed edits leave the composition unchanged.
    /// Returns the new clip ID for a split, the existing clip ID for a retained
    /// selection, or `None` after deletion.
    pub fn apply_timeline_edit(&mut self, edit: &TimelineEdit) -> Result<Option<String>, String> {
        let mut candidate = self.clone();
        let selection = match edit {
            TimelineEdit::Split { clip_id, at_us } => {
                Some(split_clip(&mut candidate, clip_id, *at_us)?)
            }
            TimelineEdit::Trim {
                clip_id,
                source_in_us,
                duration_us,
            }
            | TimelineEdit::KeepRange {
                clip_id,
                source_in_us,
                duration_us,
            } => {
                trim_media_clip(&mut candidate, clip_id, *source_in_us, *duration_us)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetBounds {
                clip_id,
                start_us,
                source_in_us,
                duration_us,
            } => {
                set_media_bounds(
                    &mut candidate,
                    clip_id,
                    *start_us,
                    *source_in_us,
                    *duration_us,
                )?;
                Some(clip_id.clone())
            }
            TimelineEdit::Move { clip_id, start_us } => {
                move_clip(&mut candidate, clip_id, *start_us)?;
                Some(clip_id.clone())
            }
            TimelineEdit::Delete { clip_id, ripple } => {
                delete_clip(&mut candidate, clip_id, *ripple)?;
                None
            }
        };

        candidate.validate()?;
        validate_video_sequence(&candidate.video_clips)?;
        *self = candidate;
        Ok(selection)
    }
}

fn split_clip(composition: &mut Composition, clip_id: &str, at_us: i64) -> Result<String, String> {
    if let Some(index) = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.video_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.source_in_us = first.source_in_us.saturating_add(offset);
        second.duration_us = first.duration_us - offset;
        composition.video_clips[index].duration_us = offset;
        composition.video_clips.push(second.clone());
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .audio_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.audio_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.source_in_us = first.source_in_us.saturating_add(offset);
        second.duration_us = first.duration_us - offset;
        second.fade_in_us = 0;
        second.fade_out_us = second.fade_out_us.min(second.duration_us);
        let first = &mut composition.audio_clips[index];
        first.duration_us = offset;
        first.fade_in_us = first.fade_in_us.min(offset);
        first.fade_out_us = 0;
        composition.audio_clips.push(second.clone());
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .text_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.text_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.duration_us = first.duration_us - offset;
        composition.text_clips[index].duration_us = offset;
        composition.text_clips.push(second.clone());
        return Ok(second.clip_id);
    }

    Err("Le clip à couper est absent de cette composition.".into())
}

fn trim_media_clip(
    composition: &mut Composition,
    clip_id: &str,
    source_in_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        clip.fade_in_us = clip.fade_in_us.min(duration_us.max(0));
        clip.fade_out_us = clip.fade_out_us.min(duration_us.max(0));
        return Ok(());
    }
    if composition
        .text_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        return Err("Trim et keep_range ne s’appliquent qu’aux clips audio ou vidéo.".into());
    }
    Err("Le clip à ajuster est absent de cette composition.".into())
}

fn set_media_bounds(
    composition: &mut Composition,
    clip_id: &str,
    start_us: i64,
    source_in_us: i64,
    duration_us: i64,
) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        clip.source_in_us = source_in_us;
        clip.duration_us = duration_us;
        clip.fade_in_us = clip.fade_in_us.min(duration_us.max(0));
        clip.fade_out_us = clip.fade_out_us.min(duration_us.max(0));
        return Ok(());
    }
    if composition
        .text_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        return Err("set_bounds ne s’applique qu’aux clips audio ou vidéo.".into());
    }
    Err("Le clip à modifier est absent de cette composition.".into())
}

fn move_clip(composition: &mut Composition, clip_id: &str, start_us: i64) -> Result<(), String> {
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    Err("Le clip à déplacer est absent de cette composition.".into())
}

fn delete_clip(composition: &mut Composition, clip_id: &str, ripple: bool) -> Result<(), String> {
    let (start_us, duration_us) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.start_us, clip.duration_us))
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .ok_or("Le clip à supprimer est absent de cette composition.")?;
    let end_us = start_us.saturating_add(duration_us);

    if ripple {
        ripple_delete_video(&mut composition.video_clips, clip_id, start_us, end_us);
        ripple_delete_audio(&mut composition.audio_clips, clip_id, start_us, end_us);
        ripple_delete_text(&mut composition.text_clips, clip_id, start_us, end_us);
        return Ok(());
    }

    composition
        .video_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .audio_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .text_clips
        .retain(|clip| clip.clip_id != clip_id);

    Ok(())
}

fn ripple_delete_video(
    clips: &mut Vec<VideoClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let mut pieces = ripple_video_pieces(clip, interval_start_us, interval_end_us);
        clips.append(&mut pieces);
    }
}

fn ripple_video_pieces(
    clip: VideoClip,
    interval_start_us: i64,
    interval_end_us: i64,
) -> Vec<VideoClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            vec![prefix]
        }
        (false, true) => {
            let mut suffix = clip;
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            suffix.clip_id = uuid::Uuid::new_v4().to_string();
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_audio(
    clips: &mut Vec<AudioClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let mut pieces = ripple_audio_pieces(clip, interval_start_us, interval_end_us);
        clips.append(&mut pieces);
    }
}

fn ripple_audio_pieces(
    clip: AudioClip,
    interval_start_us: i64,
    interval_end_us: i64,
) -> Vec<AudioClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            prefix.fade_out_us = 0;
            clamp_audio_fades(&mut prefix);
            vec![prefix]
        }
        (false, true) => {
            let mut suffix = clip;
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            suffix.fade_in_us = 0;
            clamp_audio_fades(&mut suffix);
            vec![suffix]
        }
        (true, true) => {
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            prefix.fade_out_us = 0;
            clamp_audio_fades(&mut prefix);

            let mut suffix = clip;
            suffix.clip_id = uuid::Uuid::new_v4().to_string();
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            suffix.fade_in_us = 0;
            clamp_audio_fades(&mut suffix);
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_text(
    clips: &mut Vec<TextClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let mut pieces = ripple_text_pieces(clip, interval_start_us, interval_end_us);
        clips.append(&mut pieces);
    }
}

fn ripple_text_pieces(
    clip: TextClip,
    interval_start_us: i64,
    interval_end_us: i64,
) -> Vec<TextClip> {
    let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
    if clip_end_us <= interval_start_us {
        return vec![clip];
    }
    if clip.start_us >= interval_end_us {
        let mut shifted = clip;
        shifted.start_us = shifted
            .start_us
            .saturating_sub(interval_end_us - interval_start_us);
        return vec![shifted];
    }

    let has_prefix = clip.start_us < interval_start_us;
    let has_suffix = clip_end_us > interval_end_us;
    match (has_prefix, has_suffix) {
        (false, false) => Vec::new(),
        (true, false) => {
            let mut prefix = clip;
            prefix.duration_us = interval_start_us - prefix.start_us;
            vec![prefix]
        }
        (false, true) => {
            let mut suffix = clip;
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            suffix.clip_id = uuid::Uuid::new_v4().to_string();
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![prefix, suffix]
        }
    }
}

fn clamp_audio_fades(clip: &mut AudioClip) {
    clip.fade_in_us = clip.fade_in_us.clamp(0, clip.duration_us.max(0));
    clip.fade_out_us = clip.fade_out_us.clamp(0, clip.duration_us.max(0));
}

fn validate_video_sequence(clips: &[VideoClip]) -> Result<(), String> {
    let mut ordered = clips.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|clip| (clip.start_us, clip.duration_us));
    if ordered
        .windows(2)
        .any(|pair| pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us))
    {
        return Err("Les clips vidéo ne peuvent pas se chevaucher dans la timeline.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{AudioClipKind, CompositionAsset, CompositionAssetKind};

    fn sample_composition() -> Composition {
        let mut composition = Composition::blank("project-a", "Timeline de test");
        composition.assets = vec![
            CompositionAsset {
                asset_id: "video-asset".into(),
                kind: CompositionAssetKind::Video,
                name: "source.mp4".into(),
                path: "source.mp4".into(),
                sha256: "0".repeat(64),
                duration_us: 20_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
            CompositionAsset {
                asset_id: "audio-asset".into(),
                kind: CompositionAssetKind::Audio,
                name: "voice.wav".into(),
                path: "voice.wav".into(),
                sha256: "1".repeat(64),
                duration_us: 20_000_000,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            },
        ];
        composition.video_clips.push(VideoClip {
            clip_id: "video-a".into(),
            asset_id: "video-asset".into(),
            start_us: 2_000_000,
            source_in_us: 5_000_000,
            duration_us: 4_000_000,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-a".into(),
            asset_id: "audio-asset".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 7_000_000,
            source_in_us: 1_000_000,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 250_000,
            fade_out_us: 250_000,
            narration_text: String::new(),
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-a".into(),
            start_us: 9_000_000,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
        });
        composition
    }

    #[test]
    fn split_preserves_source_mapping_and_creates_second_clip() {
        let mut composition = sample_composition();
        let second_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 3_500_000,
            })
            .unwrap()
            .unwrap();

        let first = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "video-a")
            .unwrap();
        let second = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == second_id)
            .unwrap();
        assert_eq!(
            (first.start_us, first.source_in_us, first.duration_us),
            (2_000_000, 5_000_000, 1_500_000)
        );
        assert_eq!(
            (second.start_us, second.source_in_us, second.duration_us),
            (3_500_000, 6_500_000, 2_500_000)
        );
    }

    #[test]
    fn trim_and_move_keep_source_offset_and_timeline_position_separate() {
        let mut composition = sample_composition();
        assert_eq!(
            composition
                .apply_timeline_edit(&TimelineEdit::Trim {
                    clip_id: "video-a".into(),
                    source_in_us: 8_000_000,
                    duration_us: 2_000_000,
                })
                .unwrap(),
            Some("video-a".into())
        );
        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 4_000_000,
            })
            .unwrap();
        let clip = &composition.video_clips[0];
        assert_eq!(
            (clip.start_us, clip.source_in_us, clip.duration_us),
            (4_000_000, 8_000_000, 2_000_000)
        );
    }

    #[test]
    fn set_bounds_validates_the_complete_final_range_atomically() {
        let mut composition = sample_composition();
        let max_duration = crate::editing_studio::MAX_COMPOSITION_DURATION_US;
        composition.video_clips[0].start_us = max_duration - 3_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 3_000_000;
        composition.assets[0].duration_us = 20_000_000;

        composition
            .apply_timeline_edit(&TimelineEdit::SetBounds {
                clip_id: "video-a".into(),
                start_us: max_duration - 4_000_000,
                source_in_us: 10_000_000,
                duration_us: 4_000_000,
            })
            .unwrap();

        let clip = &composition.video_clips[0];
        assert_eq!(
            (clip.start_us, clip.source_in_us, clip.duration_us),
            (max_duration - 4_000_000, 10_000_000, 4_000_000)
        );
    }

    #[test]
    fn invalid_trim_and_video_overlap_leave_composition_unchanged() {
        let mut composition = sample_composition();
        let original = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Trim {
                    clip_id: "video-a".into(),
                    source_in_us: 19_000_000,
                    duration_us: 2_000_000,
                })
                .is_err()
        );
        assert_eq!(composition, original);

        composition.video_clips.push(VideoClip {
            clip_id: "video-b".into(),
            asset_id: "video-asset".into(),
            start_us: 7_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let before_move = composition.clone();
        assert!(
            composition
                .apply_timeline_edit(&TimelineEdit::Move {
                    clip_id: "video-b".into(),
                    start_us: 5_000_000,
                })
                .is_err()
        );
        assert_eq!(composition, before_move);
    }

    #[test]
    fn ripple_delete_removes_interval_from_continuous_music_and_maps_source_suffix() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 4_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 2_000_000;
        composition.audio_clips[0].start_us = 0;
        composition.audio_clips[0].source_in_us = 5_000_000;
        composition.audio_clips[0].duration_us = 10_000_000;
        composition.audio_clips[0].fade_in_us = 2_000_000;
        composition.audio_clips[0].fade_out_us = 3_000_000;
        composition.video_clips.push(VideoClip {
            clip_id: "video-after".into(),
            asset_id: "video-asset".into(),
            start_us: 6_000_000,
            source_in_us: 10_000_000,
            duration_us: 2_000_000,
        });

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();
        assert_eq!(composition.video_clips.len(), 1);
        assert_eq!(composition.video_clips[0].clip_id, "video-after");
        assert_eq!(composition.video_clips[0].start_us, 4_000_000);
        assert_eq!(composition.audio_clips.len(), 2);
        let prefix = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "audio-a")
            .unwrap();
        let suffix = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id != "audio-a")
            .unwrap();
        assert_eq!(
            (prefix.start_us, prefix.source_in_us, prefix.duration_us),
            (0, 5_000_000, 4_000_000)
        );
        assert_eq!(
            (suffix.start_us, suffix.source_in_us, suffix.duration_us),
            (4_000_000, 11_000_000, 4_000_000)
        );
        assert_eq!(prefix.fade_out_us, 0);
        assert_eq!(suffix.fade_in_us, 0);
        assert_eq!(suffix.fade_out_us, 3_000_000);
        assert_eq!(composition.text_clips[0].start_us, 7_000_000);
    }

    #[test]
    fn ripple_delete_trims_audio_clips_on_each_interval_edge_and_clamps_fades() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 4_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 2_000_000;
        composition.audio_clips[0].start_us = 0;
        composition.audio_clips[0].source_in_us = 1_000_000;
        composition.audio_clips[0].duration_us = 5_000_000;
        composition.audio_clips[0].fade_in_us = 500_000;
        composition.audio_clips[0].fade_out_us = 1_000_000;
        let mut right = composition.audio_clips[0].clone();
        right.clip_id = "audio-right".into();
        right.start_us = 5_000_000;
        right.source_in_us = 4_000_000;
        right.duration_us = 3_000_000;
        right.fade_in_us = 500_000;
        right.fade_out_us = 1_000_000;
        composition.audio_clips.push(right);

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();

        let left = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "audio-a")
            .unwrap();
        let right = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == "audio-right")
            .unwrap();
        assert_eq!(
            (left.start_us, left.source_in_us, left.duration_us),
            (0, 1_000_000, 4_000_000)
        );
        assert_eq!(
            (right.start_us, right.source_in_us, right.duration_us),
            (4_000_000, 5_000_000, 2_000_000)
        );
        assert_eq!((left.fade_in_us, left.fade_out_us), (500_000, 0));
        assert_eq!((right.fade_in_us, right.fade_out_us), (0, 1_000_000));
    }

    #[test]
    fn ripple_delete_removes_contained_text_and_splits_crossing_text() {
        let mut composition = sample_composition();
        composition.video_clips[0].start_us = 4_000_000;
        composition.video_clips[0].source_in_us = 0;
        composition.video_clips[0].duration_us = 2_000_000;
        let mut contained = composition.text_clips[0].clone();
        contained.clip_id = "text-contained".into();
        contained.start_us = 4_000_000;
        contained.duration_us = 2_000_000;
        let mut crossing = contained.clone();
        crossing.clip_id = "text-crossing".into();
        crossing.start_us = 1_000_000;
        crossing.duration_us = 8_000_000;
        crossing.text = "Titre traversant".into();
        composition.text_clips = vec![contained, crossing];

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: true,
            })
            .unwrap();

        assert!(
            !composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "text-contained")
        );
        let crossing = composition
            .text_clips
            .iter()
            .filter(|clip| clip.text == "Titre traversant")
            .collect::<Vec<_>>();
        assert_eq!(crossing.len(), 2);
        assert_eq!(
            (crossing[0].start_us, crossing[0].duration_us),
            (1_000_000, 3_000_000)
        );
        assert_eq!(
            (crossing[1].start_us, crossing[1].duration_us),
            (4_000_000, 3_000_000)
        );
        assert_eq!(crossing[0].text, crossing[1].text);
    }

    #[test]
    fn delete_ripple_defaults_to_false_in_agent_json() {
        let edit: TimelineEdit = serde_json::from_value(serde_json::json!({
            "action": "delete",
            "clip_id": "video-a"
        }))
        .unwrap();
        assert_eq!(
            edit,
            TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: false,
            }
        );
    }
}
