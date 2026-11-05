//! Non-destructive classification of one composition video occurrence.
//!
//! The analysis is source-independent. This module only maps reviewed speech
//! intervals back to a selected timeline occurrence and creates three native
//! tracks that reference the existing asset.

use sha2::{Digest, Sha256};

use super::animation::{frame_to_us, split_keyframes, us_to_frame};
use super::composition::{
    Composition, CompositionTrack, MAX_CLIPS, MAX_COMPOSITION_TRACKS, scale_video_time_us,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechTrackCategory {
    SpeechHumanVisible,
    SpeechNoHumanDetected,
    Rest,
}

impl SpeechTrackCategory {
    fn key(self) -> &'static str {
        match self {
            Self::SpeechHumanVisible => "human",
            Self::SpeechNoHumanDetected => "no-human",
            Self::Rest => "rest",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::SpeechHumanVisible => "Parole · personne visible",
            Self::SpeechNoHumanDetected => "Parole · aucune personne détectée",
            Self::Rest => "Reste",
        }
    }
}

/// One reviewed speech interval in absolute source-file microseconds.
/// `None` means the user still needs to resolve the interval's classification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedSpeechInterval {
    pub start_us: i64,
    pub end_us: i64,
    pub category: Option<SpeechTrackCategory>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechClassificationTracks {
    pub group_id: String,
    pub source_clip_id: String,
    pub track_ids: [String; 3],
    pub created_clip_ids: Vec<String>,
    pub classified_duration_us: i64,
}

#[derive(Clone, Copy, Debug)]
struct FrameInterval {
    start_frame: u32,
    end_frame: u32,
    category: Option<SpeechTrackCategory>,
}

#[derive(Clone, Copy, Debug)]
struct PlannedSlice {
    start_frame: u32,
    end_frame: u32,
    category: SpeechTrackCategory,
}

impl Composition {
    /// Creates three hidden, editable tracks from the reviewed intervals.
    /// The original occurrence, source asset, sequences, and linked groups are
    /// left untouched. Generated video clips have their embedded audio muted.
    pub fn create_speech_classification_tracks(
        &mut self,
        source_clip_id: &str,
        intervals: &[ReviewedSpeechInterval],
    ) -> Result<SpeechClassificationTracks, String> {
        let source_clip = self
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == source_clip_id)
            .cloned()
            .ok_or("Le clip sélectionné n’existe plus dans cette composition.")?;
        let asset = self
            .asset(&source_clip.asset_id)
            .ok_or("Le média vidéo du clip sélectionné n’existe plus.")?;
        if asset.kind != super::composition::CompositionAssetKind::Video {
            return Err("Le clip sélectionné ne référence pas un média vidéo.".into());
        }

        let group_id = classification_group_id(source_clip_id);
        let track_ids = speech_classification_track_ids(source_clip_id);
        let generated_clip_prefix = format!("speech-{group_id}-");
        if self
            .tracks
            .iter()
            .any(|track| track_ids.iter().any(|id| id == &track.track_id))
            || self
                .video_clips
                .iter()
                .any(|clip| clip.clip_id.starts_with(&generated_clip_prefix))
        {
            return Err(
                "Les pistes ou clips de classement existent déjà pour cette vidéo. Annule la création précédente ou supprime-les avant de recommencer.".into(),
            );
        }
        if self.tracks.len().saturating_add(track_ids.len()) > MAX_COMPOSITION_TRACKS {
            return Err(format!(
                "Il faut trois pistes libres pour ce classement. La composition est limitée à {MAX_COMPOSITION_TRACKS} pistes."
            ));
        }

        let playback_rate = self.video_playback_rate(source_clip_id);
        if !playback_rate.is_finite() || playback_rate <= 0.0 {
            return Err("La vitesse du clip sélectionné est invalide.".into());
        }
        let total_frames = duration_frame_count(self, source_clip.duration_us)?;
        let source_end_us = source_clip
            .source_in_us
            .checked_add(scale_video_time_us(source_clip.duration_us, playback_rate))
            .ok_or("La fin source du clip dépasse les limites temporelles.")?;

        let mut frame_intervals = Vec::new();
        for interval in intervals {
            if interval.end_us <= interval.start_us {
                return Err(
                    "Un segment de parole possède des bornes temporelles invalides.".into(),
                );
            }
            let start_us = interval.start_us.max(source_clip.source_in_us);
            let end_us = interval.end_us.min(source_end_us);
            if end_us <= start_us {
                continue;
            }
            let local_start_us = timeline_offset_for_source(
                start_us.saturating_sub(source_clip.source_in_us),
                playback_rate,
            );
            let local_end_us = timeline_offset_for_source(
                end_us.saturating_sub(source_clip.source_in_us),
                playback_rate,
            );
            let start_frame = us_to_frame(self, local_start_us).min(total_frames);
            let end_frame = us_to_frame(self, local_end_us).min(total_frames);
            if end_frame > start_frame {
                frame_intervals.push(FrameInterval {
                    start_frame,
                    end_frame,
                    category: interval.category,
                });
            }
        }

        let slices = plan_slices(total_frames, &frame_intervals)?;
        if slices.is_empty() {
            return Err("Le clip ne contient aucune image exploitable à classer.".into());
        }
        let current_clip_count = self.video_clips.len()
            + self.image_clips.len()
            + self.text_clips.len()
            + self.audio_clips.len();
        if current_clip_count.saturating_add(slices.len()) > MAX_CLIPS {
            return Err(format!(
                "Le classement créerait {} clips et dépasserait la limite de {MAX_CLIPS} éléments de la composition.",
                slices.len()
            ));
        }

        let mut candidate = self.clone();
        let categories = [
            SpeechTrackCategory::SpeechHumanVisible,
            SpeechTrackCategory::SpeechNoHumanDetected,
            SpeechTrackCategory::Rest,
        ];
        for (track_id, category) in track_ids.iter().zip(categories) {
            candidate.tracks.push(CompositionTrack {
                track_id: track_id.clone(),
                name: category.label().to_owned(),
                locked: false,
                // New lanes are hidden so classification never changes the
                // current picture until the user chooses to reveal them.
                visible: false,
                muted: false,
            });
        }

        let mut created_clip_ids = Vec::with_capacity(slices.len());
        for (index, slice) in slices.iter().enumerate() {
            let category_index = match slice.category {
                SpeechTrackCategory::SpeechHumanVisible => 0,
                SpeechTrackCategory::SpeechNoHumanDetected => 1,
                SpeechTrackCategory::Rest => 2,
            };
            let track_id = &track_ids[category_index];
            let clip_id = format!("speech-{group_id}-{}-{index}", slice.category.key());
            if candidate.clip_exists(&clip_id) {
                return Err("Un identifiant de clip de classement existe déjà.".into());
            }

            let local_start_us = if slice.start_frame == 0 {
                0
            } else {
                frame_to_us(&candidate, slice.start_frame).min(source_clip.duration_us)
            };
            let local_end_us = if slice.end_frame == total_frames {
                source_clip.duration_us
            } else {
                frame_to_us(&candidate, slice.end_frame).min(source_clip.duration_us)
            };
            let duration_us = local_end_us.saturating_sub(local_start_us);
            if duration_us <= 0 {
                return Err("Le classement produit un segment vidéo de durée nulle.".into());
            }

            let mut clip = source_clip.clone();
            clip.clip_id = clip_id.clone();
            clip.track_id = track_id.clone();
            clip.start_us = source_clip
                .start_us
                .checked_add(local_start_us)
                .ok_or("La position d’un clip classé dépasse la durée de composition.")?;
            let expected_source_in_us = source_clip
                .source_in_us
                .checked_add(scale_video_time_us(local_start_us, playback_rate))
                .ok_or("L’entrée source d’un clip classé dépasse les limites temporelles.")?;
            clip.duration_us = duration_us;
            let source_slice_end_us = source_clip
                .source_in_us
                .checked_add(scale_video_time_us(local_end_us, playback_rate))
                .ok_or("La fin source d’un clip classé dépasse les limites temporelles.")?;
            let latest_valid_source_in_us = source_slice_end_us
                .checked_sub(scale_video_time_us(duration_us, playback_rate))
                .ok_or("Un clip classé dépasse les limites du média source.")?;
            if latest_valid_source_in_us < source_clip.source_in_us {
                return Err("Un clip classé dépasse les limites du média source.".into());
            }
            // Independent rounding of the slice start and duration can exceed
            // the original source bound by one microsecond at fractional rates.
            clip.source_in_us = expected_source_in_us.min(latest_valid_source_in_us);

            copy_clip_keyframes(
                self,
                source_clip_id,
                &clip_id,
                local_start_us,
                duration_us,
                source_clip.duration_us,
                &mut candidate,
            );
            candidate.video_clips.push(clip);
            if playback_rate != 1.0 {
                candidate
                    .video_playback_rates
                    .insert(clip_id.clone(), playback_rate);
            }
            // Keep audio from the untouched original occurrence as the only
            // soundtrack; classified video copies never duplicate it.
            candidate
                .source_audio_muted_clip_ids
                .insert(clip_id.clone());
            created_clip_ids.push(clip_id);
        }

        candidate.validate()?;
        *self = candidate;
        Ok(SpeechClassificationTracks {
            group_id,
            source_clip_id: source_clip_id.to_owned(),
            track_ids,
            created_clip_ids,
            classified_duration_us: source_clip.duration_us,
        })
    }
}

pub fn speech_classification_track_ids(source_clip_id: &str) -> [String; 3] {
    let group_id = classification_group_id(source_clip_id);
    [
        format!("speech-{group_id}-human"),
        format!("speech-{group_id}-no-human"),
        format!("speech-{group_id}-rest"),
    ]
}

fn classification_group_id(source_clip_id: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(b"track-content-speech-classification-v1\0");
    digest.update(source_clip_id.as_bytes());
    let bytes = digest.finalize();
    bytes[..12]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn duration_frame_count(composition: &Composition, duration_us: i64) -> Result<u32, String> {
    if duration_us <= 0 {
        return Err("La durée du clip sélectionné doit être positive.".into());
    }
    let numerator = u128::try_from(duration_us)
        .ok()
        .and_then(|duration| duration.checked_mul(u128::from(composition.fps_num)))
        .ok_or("La durée du clip dépasse les limites de calcul.")?;
    let denominator = 1_000_000_u128
        .checked_mul(u128::from(composition.fps_den))
        .ok_or("La cadence de la composition dépasse les limites de calcul.")?;
    let frames = numerator
        .checked_add(denominator.saturating_sub(1))
        .ok_or("La durée du clip dépasse les limites de calcul.")?
        / denominator;
    u32::try_from(frames.max(1)).map_err(|_| "La durée du clip dépasse la limite d’images.".into())
}

fn timeline_offset_for_source(source_offset_us: i64, playback_rate: f64) -> i64 {
    ((source_offset_us.max(0) as f64 / playback_rate).round() as i64).max(0)
}

fn plan_slices(
    total_frames: u32,
    intervals: &[FrameInterval],
) -> Result<Vec<PlannedSlice>, String> {
    if total_frames == 0 {
        return Err("Le clip ne contient aucune image exploitable à classer.".into());
    }

    #[derive(Clone, Copy)]
    struct Event {
        frame: u32,
        category: Option<SpeechTrackCategory>,
        delta: i8,
    }

    let mut events = Vec::with_capacity(intervals.len().saturating_mul(2));
    for interval in intervals {
        let start_frame = interval.start_frame.min(total_frames);
        let end_frame = interval.end_frame.min(total_frames);
        if end_frame <= start_frame {
            continue;
        }
        events.push(Event {
            frame: start_frame,
            category: interval.category,
            delta: 1,
        });
        events.push(Event {
            frame: end_frame,
            category: interval.category,
            delta: -1,
        });
    }
    events.sort_by_key(|event| event.frame);

    let mut active_counts = [0_usize; 4];
    let mut slices: Vec<PlannedSlice> = Vec::new();
    let mut cursor = 0_u32;
    let mut event_index = 0;
    while cursor < total_frames {
        let next_event_frame = events
            .get(event_index)
            .map_or(total_frames, |event| event.frame);
        if next_event_frame > cursor {
            let category = if active_counts[3] > 0 {
                return Err(
                    "Une plage parlée n’a pas de contexte visuel confirmé. Vérifie-la ou classe-la manuellement avant de créer les pistes."
                        .into(),
                );
            } else if active_counts[0] > 0 {
                SpeechTrackCategory::SpeechHumanVisible
            } else if active_counts[1] > 0 {
                SpeechTrackCategory::SpeechNoHumanDetected
            } else {
                SpeechTrackCategory::Rest
            };
            if let Some(previous) = slices.last_mut()
                && previous.category == category
                && previous.end_frame == cursor
            {
                previous.end_frame = next_event_frame;
            } else {
                slices.push(PlannedSlice {
                    start_frame: cursor,
                    end_frame: next_event_frame,
                    category,
                });
            }
        }

        cursor = next_event_frame;
        while events
            .get(event_index)
            .is_some_and(|event| event.frame == cursor)
        {
            let event = events[event_index];
            let count = &mut active_counts[match event.category {
                Some(SpeechTrackCategory::SpeechHumanVisible) => 0,
                Some(SpeechTrackCategory::SpeechNoHumanDetected) => 1,
                Some(SpeechTrackCategory::Rest) => 2,
                None => 3,
            }];
            if event.delta > 0 {
                *count += 1;
            } else {
                *count = (*count)
                    .checked_sub(1)
                    .ok_or("Le planificateur de plages a reçu une fin sans début correspondant.")?;
            }
            event_index += 1;
        }
    }
    Ok(slices)
}

fn copy_clip_keyframes(
    source: &Composition,
    source_clip_id: &str,
    target_clip_id: &str,
    start_offset_us: i64,
    duration_us: i64,
    source_duration_us: i64,
    candidate: &mut Composition,
) {
    if !source
        .keyframes
        .iter()
        .any(|keyframe| keyframe.clip_id == source_clip_id)
    {
        return;
    }
    let mut scratch = source.clone();
    let piece_id = if start_offset_us > 0 {
        let suffix_id = format!("speech-keyframe-suffix-{}", uuid::Uuid::new_v4());
        split_keyframes(&mut scratch, source_clip_id, &suffix_id, start_offset_us);
        suffix_id
    } else {
        source_clip_id.to_owned()
    };
    if start_offset_us.saturating_add(duration_us) < source_duration_us {
        let tail_id = format!("speech-keyframe-tail-{}", uuid::Uuid::new_v4());
        split_keyframes(&mut scratch, &piece_id, &tail_id, duration_us);
    }

    for mut keyframe in scratch
        .keyframes
        .into_iter()
        .filter(|keyframe| keyframe.clip_id == piece_id)
    {
        keyframe.keyframe_id = uuid::Uuid::new_v4().to_string();
        keyframe.clip_id = target_clip_id.to_owned();
        candidate.keyframes.push(keyframe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{CompositionAsset, CompositionAssetKind, VideoClip};

    #[test]
    fn fractional_playback_rate_keeps_classified_slices_inside_source_bounds() {
        let mut composition = Composition::blank("project", "fractional speed");
        composition.assets.push(CompositionAsset {
            asset_id: "asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "C:/media/source.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 1_500_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "source-clip".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition
            .video_playback_rates
            .insert("source-clip".into(), 1.5);

        composition
            .create_speech_classification_tracks(
                "source-clip",
                &[ReviewedSpeechInterval {
                    start_us: 50_000,
                    end_us: 1_500_000,
                    category: Some(SpeechTrackCategory::SpeechHumanVisible),
                }],
            )
            .unwrap();

        assert!(composition.validate().is_ok());
        for clip in &composition.video_clips {
            if clip.clip_id == "source-clip" {
                continue;
            }
            assert!(clip.source_in_us + scale_video_time_us(clip.duration_us, 1.5) <= 1_500_000);
        }
    }

    #[test]
    fn plan_slices_partitions_gaps_and_adjacent_categories() {
        let slices = plan_slices(
            8,
            &[
                FrameInterval {
                    start_frame: 2,
                    end_frame: 4,
                    category: Some(SpeechTrackCategory::SpeechHumanVisible),
                },
                FrameInterval {
                    start_frame: 4,
                    end_frame: 6,
                    category: Some(SpeechTrackCategory::SpeechNoHumanDetected),
                },
            ],
        )
        .unwrap();

        assert_eq!(
            slices
                .iter()
                .map(|slice| (slice.start_frame, slice.end_frame, slice.category))
                .collect::<Vec<_>>(),
            vec![
                (0, 2, SpeechTrackCategory::Rest),
                (2, 4, SpeechTrackCategory::SpeechHumanVisible),
                (4, 6, SpeechTrackCategory::SpeechNoHumanDetected),
                (6, 8, SpeechTrackCategory::Rest),
            ]
        );
    }

    #[test]
    fn plan_slices_keeps_existing_overlap_priority() {
        let slices = plan_slices(
            6,
            &[
                FrameInterval {
                    start_frame: 1,
                    end_frame: 5,
                    category: Some(SpeechTrackCategory::SpeechNoHumanDetected),
                },
                FrameInterval {
                    start_frame: 2,
                    end_frame: 3,
                    category: Some(SpeechTrackCategory::SpeechHumanVisible),
                },
            ],
        )
        .unwrap();

        assert_eq!(
            slices[1].category,
            SpeechTrackCategory::SpeechNoHumanDetected
        );
        assert_eq!(slices[2].category, SpeechTrackCategory::SpeechHumanVisible);
        assert_eq!(
            slices[3].category,
            SpeechTrackCategory::SpeechNoHumanDetected
        );
    }

    #[test]
    fn plan_slices_rejects_unresolved_intervals() {
        let result = plan_slices(
            4,
            &[FrameInterval {
                start_frame: 1,
                end_frame: 2,
                category: None,
            }],
        );

        assert!(result.unwrap_err().contains("contexte visuel confirmé"));
    }

    #[test]
    fn plan_slices_assigns_an_empty_report_to_rest_and_rejects_zero_frames() {
        let empty_report = plan_slices(12, &[]).unwrap();
        assert_eq!(
            empty_report
                .iter()
                .map(|slice| (slice.start_frame, slice.end_frame, slice.category))
                .collect::<Vec<_>>(),
            vec![(0, 12, SpeechTrackCategory::Rest)]
        );
        assert!(
            plan_slices(0, &[])
                .unwrap_err()
                .contains("aucune image exploitable")
        );
    }

    #[test]
    fn plan_slices_clamps_out_of_range_and_ignores_empty_intervals() {
        let slices = plan_slices(
            8,
            &[
                FrameInterval {
                    start_frame: 3,
                    end_frame: 100,
                    category: Some(SpeechTrackCategory::SpeechHumanVisible),
                },
                FrameInterval {
                    start_frame: 5,
                    end_frame: 5,
                    category: Some(SpeechTrackCategory::SpeechNoHumanDetected),
                },
            ],
        )
        .unwrap();

        assert_eq!(
            slices
                .iter()
                .map(|slice| (slice.start_frame, slice.end_frame, slice.category))
                .collect::<Vec<_>>(),
            vec![
                (0, 3, SpeechTrackCategory::Rest),
                (3, 8, SpeechTrackCategory::SpeechHumanVisible),
            ]
        );
    }

    #[test]
    fn plan_slices_handles_many_segments_without_pairwise_scans() {
        let intervals = (0..10_000)
            .map(|index| FrameInterval {
                start_frame: index * 2,
                end_frame: index * 2 + 1,
                category: Some(SpeechTrackCategory::SpeechHumanVisible),
            })
            .collect::<Vec<_>>();

        let slices = plan_slices(20_000, &intervals).unwrap();

        assert_eq!(slices.len(), 20_000);
        assert_eq!(slices.first().unwrap().start_frame, 0);
        assert_eq!(slices.last().unwrap().end_frame, 20_000);
    }
}
