use super::workspace::{Destination, TrackPasteTiming, apply_track_payload, capture_track};
use super::{Composition, CompositionAspectRatio, MAX_COMPOSITION_DURATION_US, TimelineEdit};
#[cfg(test)]
use super::{CompositionAsset, CompositionAssetKind, ImageClip};

pub(crate) const MIN_DESIGN_CLIP_DURATION_US: i64 = 10_000;

fn clip_track_id<'a>(composition: &'a Composition, clip_id: &'a str) -> Option<&'a str> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| clip.track_id.as_str())
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| clip.track_id.as_str())
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| clip.track_id.as_str())
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| clip.track_id.as_str())
        })
}

fn resolve_paste_timing(input: Option<super::TrackPasteTimingInput>) -> TrackPasteTiming {
    match input {
        Some(super::TrackPasteTimingInput::AtPlayhead) => TrackPasteTiming::AtPlayhead,
        Some(super::TrackPasteTimingInput::PreserveOriginalTimecodes) | None => {
            TrackPasteTiming::PreserveOriginalTimecodes
        }
    }
}

fn validate_design_image_window(
    composition: &Composition,
    clip_id: &str,
    start_us: i64,
    end_us: i64,
) -> Result<(), String> {
    let overlaps = composition.image_clips.iter().any(|clip| {
        clip.clip_id != clip_id
            && clip.track_id == "track-v1"
            && clip.start_us < end_us
            && start_us < clip.start_us.saturating_add(clip.duration_us)
    });
    if overlaps {
        return Err("Le rognage chevauche une autre frame de V1.".into());
    }
    Ok(())
}

impl Composition {
    pub(crate) fn apply_set_frame_rate(
        &mut self,
        fps_num: u32,
        fps_den: u32,
    ) -> Result<(), String> {
        if fps_num == 0 || fps_den == 0 || fps_num > fps_den.saturating_mul(120) {
            return Err(
                "La cadence de la composition doit être comprise entre > 0 et 120 i/s.".into(),
            );
        }
        let mut candidate = self.clone();
        candidate.fps_num = fps_num;
        candidate.fps_den = fps_den;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub(crate) fn apply_set_dimensions(&mut self, width: u32, height: u32) -> Result<(), String> {
        if width < 2
            || height < 2
            || width > 8192
            || height > 8192
            || !width.is_multiple_of(2)
            || !height.is_multiple_of(2)
        {
            return Err(
                "Les dimensions doivent être paires et comprises entre 2 et 8192 px.".into(),
            );
        }
        let mut candidate = self.clone();
        candidate.width = width;
        candidate.height = height;
        candidate.aspect_ratio = CompositionAspectRatio::from_dimensions(width, height);
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub(crate) fn apply_update_image_clip(
        &mut self,
        edit: &TimelineEdit,
    ) -> Result<Option<String>, String> {
        let TimelineEdit::UpdateImageClip {
            clip_id,
            start_us,
            duration_us,
            design_frame_id,
            scene_id,
            auto_timing,
        } = edit
        else {
            return Err("update_image_clip exige une édition de clip image.".into());
        };
        if start_us.is_none()
            && duration_us.is_none()
            && design_frame_id.is_none()
            && scene_id.is_none()
            && auto_timing.is_none()
        {
            return Err("update_image_clip exige au moins un champ à modifier.".into());
        }

        let mut candidate = self.clone();
        let index = candidate
            .image_clips
            .iter()
            .position(|clip| clip.clip_id == *clip_id)
            .ok_or("Le clip image demandé n’existe pas dans ce montage.")?;
        if candidate.track_is_locked(&candidate.image_clips[index].track_id) {
            return Err("La piste de ce clip est verrouillée.".into());
        }

        let next_start_us = start_us.unwrap_or(candidate.image_clips[index].start_us);
        let next_duration_us = duration_us.unwrap_or(candidate.image_clips[index].duration_us);
        if next_start_us < 0
            || next_duration_us <= 0
            || next_start_us.saturating_add(next_duration_us) > MAX_COMPOSITION_DURATION_US
        {
            return Err("Les bornes de durée de l’image sont invalides.".into());
        }
        let next_end_us = next_start_us.saturating_add(next_duration_us);
        let track_id = candidate.image_clips[index].track_id.clone();
        if candidate.image_clips.iter().any(|clip| {
            clip.clip_id != *clip_id
                && clip.track_id == track_id
                && next_start_us < clip.start_us.saturating_add(clip.duration_us)
                && clip.start_us < next_end_us
        }) {
            return Err("Les clips image ne peuvent pas se chevaucher sur une même piste.".into());
        }

        if let Some(frame_id) = design_frame_id {
            let frame_id = match frame_id {
                Some(frame_id) => {
                    let trimmed = frame_id.trim();
                    if trimmed.is_empty() || trimmed.chars().count() > 160 {
                        return Err(
                            "L’identifiant de frame de conception doit contenir de 1 à 160 caractères."
                                .into(),
                        );
                    }
                    Some(trimmed.to_owned())
                }
                None => None,
            };
            candidate.image_clips[index].design_frame_id = frame_id;
        }
        if let Some(scene_id) = scene_id {
            let scene_id = match scene_id {
                Some(scene_id) => {
                    let trimmed = scene_id.trim();
                    if trimmed.is_empty() || trimmed.chars().count() > 160 {
                        return Err(
                            "L’identifiant de scène doit contenir de 1 à 160 caractères.".into(),
                        );
                    }
                    Some(trimmed.to_owned())
                }
                None => None,
            };
            candidate.image_clips[index].scene_id = scene_id;
        }
        candidate.image_clips[index].start_us = next_start_us;
        candidate.image_clips[index].duration_us = next_duration_us;
        if let Some(auto_timing) = auto_timing {
            candidate.image_clips[index].auto_timing = *auto_timing;
        }

        candidate.validate()?;
        *self = candidate;
        Ok(Some(clip_id.clone()))
    }

    pub(crate) fn trim_design_clip_ripple(
        &mut self,
        clip_id: &str,
        requested_duration_us: i64,
    ) -> Result<(), String> {
        if requested_duration_us < MIN_DESIGN_CLIP_DURATION_US {
            return Err(format!(
                "La durée d’une frame de conception doit être d’au moins {MIN_DESIGN_CLIP_DURATION_US} µs."
            ));
        }
        let mut candidate = self.clone();
        let target_index = candidate
            .image_clips
            .iter()
            .position(|clip| {
                clip.clip_id == clip_id
                    && clip.track_id == "track-v1"
                    && clip.design_frame_id.is_some()
            })
            .ok_or("La frame sélectionnée n’est plus présente sur V1.")?;
        if candidate.track_is_locked("track-v1") {
            return Err("La piste V1 est verrouillée.".into());
        }

        let original_start_us = candidate.image_clips[target_index].start_us;
        let original_duration_us = candidate.image_clips[target_index].duration_us;
        let original_end_us = original_start_us.saturating_add(original_duration_us);
        let target_scene_id = candidate.image_clips[target_index].scene_id.clone();
        let latest_v1_end_us = candidate
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == "track-v1")
            .map(|clip| clip.start_us.saturating_add(clip.duration_us))
            .chain(
                candidate
                    .image_clips
                    .iter()
                    .filter(|clip| clip.track_id == "track-v1")
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                candidate
                    .text_clips
                    .iter()
                    .filter(|clip| clip.track_id == "track-v1")
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                candidate
                    .quiz_clips
                    .iter()
                    .filter(|clip| clip.track_id == "track-v1")
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                candidate
                    .audio_clips
                    .iter()
                    .filter(|clip| clip.track_id == "track-v1")
                    .map(|clip| clip.start_us.saturating_add(clip.duration_us)),
            )
            .chain(
                candidate
                    .image_sequencers
                    .iter()
                    .filter(|sequencer| sequencer.track_id == "track-v1")
                    .map(|sequencer| sequencer.start_us.saturating_add(sequencer.duration_us)),
            )
            .max()
            .unwrap_or(original_end_us);
        let positive_ripple_limit_us = MAX_COMPOSITION_DURATION_US.saturating_sub(latest_v1_end_us);
        let maximum_duration_us = original_duration_us
            .saturating_add(positive_ripple_limit_us)
            .max(MIN_DESIGN_CLIP_DURATION_US);
        let next_duration_us = requested_duration_us.min(maximum_duration_us);
        let delta_us = next_duration_us.saturating_sub(original_duration_us);
        if delta_us == 0 {
            return Ok(());
        }

        candidate.image_clips[target_index].duration_us = next_duration_us;
        candidate.image_clips[target_index].auto_timing = false;
        for clip in &mut candidate.video_clips {
            if clip.track_id == "track-v1" && clip.start_us >= original_end_us {
                clip.start_us = clip.start_us.saturating_add(delta_us);
            }
        }
        for clip in &mut candidate.image_clips {
            if clip.clip_id == clip_id || clip.track_id != "track-v1" {
                continue;
            }
            if clip.start_us >= original_end_us {
                clip.start_us = clip.start_us.saturating_add(delta_us);
            }
            if target_scene_id
                .as_deref()
                .is_some_and(|scene_id| clip.scene_id.as_deref() == Some(scene_id))
            {
                clip.auto_timing = false;
            }
        }
        for clip in &mut candidate.text_clips {
            if clip.track_id == "track-v1" && clip.start_us >= original_end_us {
                clip.start_us = clip.start_us.saturating_add(delta_us);
            }
        }
        for clip in &mut candidate.quiz_clips {
            if clip.track_id == "track-v1" && clip.start_us >= original_end_us {
                clip.start_us = clip.start_us.saturating_add(delta_us);
            }
        }
        for clip in &mut candidate.audio_clips {
            if clip.track_id == "track-v1" && clip.start_us >= original_end_us {
                clip.start_us = clip.start_us.saturating_add(delta_us);
            }
        }
        for sequencer in &mut candidate.image_sequencers {
            if sequencer.track_id == "track-v1" && sequencer.start_us >= original_end_us {
                sequencer.start_us = sequencer.start_us.saturating_add(delta_us);
            }
        }
        validate_design_image_window(
            &candidate,
            clip_id,
            original_start_us,
            original_start_us.saturating_add(next_duration_us),
        )?;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub(crate) fn trim_design_clip_roll_start(
        &mut self,
        clip_id: &str,
        requested_start_us: i64,
    ) -> Result<(), String> {
        let mut candidate = self.clone();
        let target_index = candidate
            .image_clips
            .iter()
            .position(|clip| {
                clip.clip_id == clip_id
                    && clip.track_id == "track-v1"
                    && clip.design_frame_id.is_some()
            })
            .ok_or("La frame sélectionnée n’est plus présente sur V1.")?;
        if candidate.track_is_locked("track-v1") {
            return Err("La piste V1 est verrouillée.".into());
        }

        let original_start_us = candidate.image_clips[target_index].start_us;
        let original_duration_us = candidate.image_clips[target_index].duration_us;
        let target_scene_id = candidate.image_clips[target_index].scene_id.clone();
        let previous_index = candidate
            .image_clips
            .iter()
            .enumerate()
            .filter(|(index, clip)| {
                *index != target_index
                    && clip.track_id == "track-v1"
                    && clip.start_us.saturating_add(clip.duration_us) == original_start_us
            })
            .max_by_key(|(_, clip)| clip.start_us.saturating_add(clip.duration_us))
            .map(|(index, _)| index);
        let mut minimum_delta_us = -original_start_us;
        let mut maximum_delta_us = original_duration_us - MIN_DESIGN_CLIP_DURATION_US;
        if let Some(previous_index) = previous_index {
            minimum_delta_us = minimum_delta_us.max(
                MIN_DESIGN_CLIP_DURATION_US
                    .saturating_sub(candidate.image_clips[previous_index].duration_us),
            );
        } else {
            maximum_delta_us = maximum_delta_us.min(0);
        }
        let requested_delta_us = requested_start_us.saturating_sub(original_start_us);
        if requested_delta_us == 0 {
            return Ok(());
        }
        if minimum_delta_us > maximum_delta_us {
            return Err(
                "Le rognage ne peut pas préserver à la fois la durée minimale de la frame et celle de la frame précédente."
                    .into(),
            );
        }
        let delta_us = requested_delta_us.clamp(minimum_delta_us, maximum_delta_us);
        if delta_us == 0 {
            return Ok(());
        }

        candidate.image_clips[target_index].start_us = original_start_us.saturating_add(delta_us);
        candidate.image_clips[target_index].duration_us = original_duration_us - delta_us;
        if let Some(previous_index) = previous_index {
            candidate.image_clips[previous_index].duration_us = candidate.image_clips
                [previous_index]
                .duration_us
                .saturating_add(delta_us);
        }
        for clip in &mut candidate.image_clips {
            if clip.clip_id == clip_id
                || target_scene_id
                    .as_deref()
                    .is_some_and(|scene_id| clip.scene_id.as_deref() == Some(scene_id))
            {
                clip.auto_timing = false;
            }
        }
        validate_design_image_window(
            &candidate,
            clip_id,
            original_start_us.saturating_add(delta_us),
            original_start_us.saturating_add(original_duration_us),
        )?;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub(crate) fn remove_asset_cascade(
        &mut self,
        asset_id: &str,
        remove_referencing_clips: bool,
    ) -> Result<(usize, usize), String> {
        if self.asset(asset_id).is_none() {
            return Err("La source à retirer n’existe pas dans cette composition.".into());
        }
        let mut clip_ids = self
            .video_clips
            .iter()
            .filter(|clip| clip.asset_id == asset_id)
            .map(|clip| clip.clip_id.clone())
            .chain(
                self.image_clips
                    .iter()
                    .filter(|clip| clip.asset_id == asset_id)
                    .map(|clip| clip.clip_id.clone()),
            )
            .chain(
                self.audio_clips
                    .iter()
                    .filter(|clip| clip.asset_id == asset_id)
                    .map(|clip| clip.clip_id.clone()),
            )
            .chain(
                self.quiz_clips
                    .iter()
                    .filter(|clip| clip.clue_asset_id.as_deref() == Some(asset_id))
                    .map(|clip| clip.clip_id.clone()),
            )
            .collect::<Vec<_>>();
        clip_ids.sort();
        clip_ids.dedup();
        let cleared_slot_count = self
            .image_sequencers
            .iter()
            .flat_map(|instance| instance.slots.iter())
            .filter(|slot| slot.asset_id.as_deref() == Some(asset_id))
            .count();
        if (!clip_ids.is_empty() || cleared_slot_count > 0) && !remove_referencing_clips {
            return Err(
                "Ce média est encore utilisé par un ou plusieurs clips; active remove_referencing_clips=true pour les retirer."
                    .into(),
            );
        }

        let mut candidate = self.clone();
        let affected_tracks = clip_ids
            .iter()
            .filter_map(|clip_id| clip_track_id(&candidate, clip_id).map(str::to_owned))
            .collect::<std::collections::HashSet<_>>();
        let locked_tracks = candidate
            .tracks
            .iter()
            .filter(|track| track.locked && affected_tracks.contains(&track.track_id))
            .map(|track| track.track_id.clone())
            .collect::<std::collections::HashSet<_>>();
        for track in &mut candidate.tracks {
            if locked_tracks.contains(&track.track_id) {
                track.locked = false;
            }
        }
        for clip_id in &clip_ids {
            candidate.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: clip_id.clone(),
                ripple: false,
            })?;
        }
        for track in &mut candidate.tracks {
            if locked_tracks.contains(&track.track_id) {
                track.locked = true;
            }
        }
        candidate.clear_image_sequencer_asset_references(asset_id)?;
        candidate.assets.retain(|asset| asset.asset_id != asset_id);
        candidate.validate()?;
        *self = candidate;
        Ok((clip_ids.len(), cleared_slot_count))
    }

    pub(crate) fn duplicate_track_as_edit(
        &mut self,
        track_id: &str,
        new_track_id: Option<&str>,
        insert_after_track_id: Option<&str>,
        paste_timing: Option<super::TrackPasteTimingInput>,
        playhead_us: Option<i64>,
    ) -> Result<Option<String>, String> {
        if let Some(after_track_id) = insert_after_track_id
            && self.track_index(after_track_id).is_none()
        {
            return Err("La piste d’insertion demandée est introuvable.".into());
        }
        if let Some(playhead_us) = playhead_us
            && !(0..=MAX_COMPOSITION_DURATION_US).contains(&playhead_us)
        {
            return Err("La position de tête de lecture demandée est invalide.".into());
        }
        let payload = capture_track(self, track_id)?;
        let mut candidate = self.clone();
        let (created_track_id, _) = apply_track_payload(
            &mut candidate,
            &payload,
            Destination::NewTrack {
                insert_after: Some(insert_after_track_id.unwrap_or(track_id)),
                requested_track_id: new_track_id,
            },
            resolve_paste_timing(paste_timing),
            playhead_us.unwrap_or(0),
        )?;
        candidate.validate()?;
        *self = candidate;
        Ok(Some(created_track_id))
    }

    pub(crate) fn copy_track_to_existing_track(
        &mut self,
        source_track_id: &str,
        target_track_id: &str,
        paste_timing: Option<super::TrackPasteTimingInput>,
        playhead_us: Option<i64>,
    ) -> Result<Option<String>, String> {
        if source_track_id == target_track_id {
            return Err(
                "La piste source et la piste de destination doivent être distinctes.".into(),
            );
        }
        if let Some(playhead_us) = playhead_us
            && !(0..=MAX_COMPOSITION_DURATION_US).contains(&playhead_us)
        {
            return Err("La position de tête de lecture demandée est invalide.".into());
        }
        let payload = capture_track(self, source_track_id)?;
        let mut candidate = self.clone();
        apply_track_payload(
            &mut candidate,
            &payload,
            Destination::Existing(target_track_id),
            resolve_paste_timing(paste_timing),
            playhead_us.unwrap_or(0),
        )?;
        candidate.validate()?;
        *self = candidate;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::image_sequencer::ImageSequencerInstance;
    use crate::editing_studio::{CreativeCostProfile, TextAlignment, TextClip};

    fn image_asset(asset_id: &str) -> CompositionAsset {
        CompositionAsset {
            asset_id: asset_id.into(),
            kind: CompositionAssetKind::Image,
            name: format!("{asset_id}.png"),
            path: format!("C:/medias/{asset_id}.png"),
            sha256: "a".repeat(64),
            duration_us: 10_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        }
    }

    fn image_clip(clip_id: &str, track_id: &str, start_us: i64, duration_us: i64) -> ImageClip {
        ImageClip {
            clip_id: clip_id.into(),
            asset_id: "asset-a".into(),
            track_id: track_id.into(),
            start_us,
            duration_us,
            design_frame_id: Some(format!("frame-{clip_id}")),
            scene_id: Some("scene-a".into()),
            auto_timing: true,
        }
    }

    fn composition() -> Composition {
        let mut composition = Composition::blank("project-a", "Montage");
        composition.assets.push(image_asset("asset-a"));
        composition.assets.push(image_asset("asset-b"));
        composition
            .tracks
            .push(crate::editing_studio::CompositionTrack {
                track_id: "track-v1".into(),
                name: "V1".into(),
                locked: false,
                visible: true,
                muted: false,
            });
        composition
            .image_clips
            .push(image_clip("image-a", "track-v1", 0, 2_000_000));
        composition
            .image_clips
            .push(image_clip("image-b", "track-v1", 2_000_000, 2_000_000));
        composition
    }

    #[test]
    fn frame_rate_and_dimensions_are_validated_atomically() {
        let mut composition = composition();
        composition.apply_set_frame_rate(29_970, 1001).unwrap();
        assert_eq!((composition.fps_num, composition.fps_den), (29_970, 1001));
        let before = composition.clone();
        assert!(composition.apply_set_frame_rate(121, 1).is_err());
        assert_eq!(composition, before);

        composition.apply_set_dimensions(1920, 1080).unwrap();
        assert_eq!(
            composition.aspect_ratio,
            Some(CompositionAspectRatio::Landscape16x9)
        );
        composition.apply_set_dimensions(1000, 1000).unwrap();
        assert_eq!(composition.aspect_ratio, None);
        let before = composition.clone();
        assert!(composition.apply_set_dimensions(1919, 1080).is_err());
        assert_eq!(composition, before);
    }

    #[test]
    fn update_image_clip_distinguishes_omitted_null_and_value_fields() {
        let mut composition = composition();
        composition.image_clips[1].start_us = 3_000_000;
        composition
            .apply_update_image_clip(&TimelineEdit::UpdateImageClip {
                clip_id: "image-a".into(),
                start_us: None,
                duration_us: Some(3_000_000),
                design_frame_id: Some(None),
                scene_id: None,
                auto_timing: Some(false),
            })
            .unwrap();
        let clip = &composition.image_clips[0];
        assert_eq!(clip.duration_us, 3_000_000);
        assert_eq!(clip.design_frame_id, None);
        assert_eq!(clip.scene_id.as_deref(), Some("scene-a"));
        assert!(!clip.auto_timing);

        let before = composition.clone();
        assert!(
            composition
                .apply_update_image_clip(&TimelineEdit::UpdateImageClip {
                    clip_id: "image-a".into(),
                    start_us: None,
                    duration_us: None,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: None,
                })
                .is_err()
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn update_image_clip_rejects_locked_tracks_and_overlaps() {
        let mut composition = composition();
        composition.tracks[1].locked = true;
        let before = composition.clone();
        assert!(
            composition
                .apply_update_image_clip(&TimelineEdit::UpdateImageClip {
                    clip_id: "image-a".into(),
                    start_us: Some(0),
                    duration_us: None,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: None,
                })
                .is_err()
        );
        assert_eq!(composition, before);

        composition.tracks[1].locked = false;
        let before = composition.clone();
        assert!(
            composition
                .apply_update_image_clip(&TimelineEdit::UpdateImageClip {
                    clip_id: "image-a".into(),
                    start_us: Some(1_000_000),
                    duration_us: None,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: None,
                })
                .is_err()
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn design_trims_keep_minimums_and_manual_timing() {
        let mut composition = composition();
        composition
            .trim_design_clip_ripple("image-a", 3_000_000)
            .unwrap();
        assert_eq!(composition.image_clips[0].duration_us, 3_000_000);
        assert_eq!(composition.image_clips[1].start_us, 3_000_000);
        assert!(composition.image_clips.iter().all(|clip| !clip.auto_timing));
        let before = composition.clone();
        assert!(
            composition
                .trim_design_clip_ripple("image-a", 9_999)
                .is_err()
        );
        assert_eq!(composition, before);

        composition
            .trim_design_clip_roll_start("image-b", 3_500_000)
            .unwrap();
        assert_eq!(composition.image_clips[0].duration_us, 3_500_000);
        assert_eq!(composition.image_clips[1].start_us, 3_500_000);
        assert_eq!(composition.image_clips[1].duration_us, 1_500_000);
    }

    #[test]
    fn design_ripple_shifts_later_v1_text_and_sequencers() {
        let mut composition = composition();
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-v1".into(),
            start_us: 4_000_000,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "sequencer",
                "track-v1",
                5_000_000,
                1_000_000,
                vec![],
            ));
        composition.validate().unwrap();

        composition
            .trim_design_clip_ripple("image-a", 3_000_000)
            .unwrap();

        assert_eq!(composition.text_clips[0].start_us, 5_000_000);
        assert_eq!(composition.image_sequencers[0].start_us, 6_000_000);
        assert_eq!(composition.image_clips[1].start_us, 3_000_000);
    }

    #[test]
    fn design_roll_start_uses_nearest_neighbor_and_preserves_previous_minimum() {
        let mut composition = composition();
        composition
            .image_clips
            .push(image_clip("image-c", "track-v1", 4_000_000, 2_000_000));
        composition
            .trim_design_clip_roll_start("image-c", 5_000_000)
            .unwrap();
        assert_eq!(composition.image_clips[0].duration_us, 2_000_000);
        assert_eq!(composition.image_clips[1].duration_us, 3_000_000);
        assert_eq!(composition.image_clips[2].start_us, 5_000_000);

        composition
            .trim_design_clip_roll_start("image-c", 0)
            .unwrap();
        assert_eq!(composition.image_clips[0].duration_us, 2_000_000);
        assert_eq!(
            composition.image_clips[1].duration_us,
            MIN_DESIGN_CLIP_DURATION_US
        );
        assert_eq!(
            composition.image_clips[2].start_us,
            2_000_000 + MIN_DESIGN_CLIP_DURATION_US
        );
    }

    #[test]
    fn design_trim_rejects_existing_design_overlap_atomically() {
        let mut composition = composition();
        composition.image_clips.push(image_clip(
            "image-overlap",
            "track-v1",
            1_500_000,
            1_000_000,
        ));
        let before = composition.clone();

        assert!(
            composition
                .trim_design_clip_ripple("image-a", 3_000_000)
                .is_err()
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn design_roll_start_rejects_impossible_previous_minimum_without_panicking() {
        let mut composition = composition();
        composition.image_clips[0].design_frame_id = None;
        composition.image_clips[0].duration_us = 5_000;
        composition.image_clips[1].start_us = 5_000;
        composition.image_clips[1].duration_us = MIN_DESIGN_CLIP_DURATION_US;
        composition.validate().unwrap();
        let before = composition.clone();

        composition
            .trim_design_clip_roll_start("image-b", 5_000)
            .unwrap();
        assert_eq!(composition, before);
        assert!(
            composition
                .trim_design_clip_roll_start("image-b", 6_000)
                .is_err()
        );
        assert_eq!(composition, before);
    }

    #[test]
    fn asset_cascade_prunes_cross_track_linked_groups() {
        let mut composition = composition();
        composition
            .image_clips
            .push(image_clip("image-other", "track-1", 0, 2_000_000));
        composition.linked_clip_groups = vec![vec!["image-a".into(), "image-other".into()]];
        composition.validate().unwrap();

        composition.remove_asset_cascade("asset-a", true).unwrap();
        assert!(composition.image_clips.is_empty());
        assert!(composition.linked_clip_groups.is_empty());
        composition.validate().unwrap();
    }

    #[test]
    fn asset_cascade_requires_consent_and_removes_references() {
        let mut composition = composition();
        let before = composition.clone();
        assert!(composition.remove_asset_cascade("asset-a", false).is_err());
        assert_eq!(composition, before);
        assert_eq!(
            composition.remove_asset_cascade("asset-a", true).unwrap(),
            (2, 0)
        );
        assert!(composition.image_clips.is_empty());
        assert!(composition.asset("asset-a").is_none());
        assert!(composition.asset("asset-b").is_some());
        composition.validate().unwrap();
    }

    #[test]
    fn track_copy_and_duplicate_are_atomic_and_support_requested_ids() {
        let mut composition = composition();
        let new_track = composition
            .duplicate_track_as_edit("track-v1", Some("track-copy"), None, None, None)
            .unwrap();
        assert_eq!(new_track.as_deref(), Some("track-copy"));
        assert_eq!(composition.image_clips.len(), 4);
        let before = composition.clone();
        assert!(
            composition
                .duplicate_track_as_edit("track-v1", Some("track-copy"), None, None, None,)
                .is_err()
        );
        assert_eq!(composition, before);
        assert!(
            composition
                .copy_track_to_existing_track("track-v1", "track-v1", None, None)
                .is_err()
        );
        assert!(
            composition
                .duplicate_track_as_edit("track-v1", None, Some("missing-track"), None, None,)
                .is_err()
        );
        assert!(
            composition
                .duplicate_track_as_edit(
                    "track-v1",
                    None,
                    None,
                    Some(super::super::TrackPasteTimingInput::AtPlayhead),
                    Some(-1),
                )
                .is_err()
        );
        assert!(
            composition
                .copy_track_to_existing_track(
                    "track-v1",
                    "track-1",
                    Some(super::super::TrackPasteTimingInput::AtPlayhead),
                    Some(-1),
                )
                .is_err()
        );
        assert_eq!(composition.tracks.len(), 3);
    }

    #[test]
    fn creative_cost_profile_can_be_changed() {
        let mut composition = composition();
        composition
            .apply_timeline_edit(&TimelineEdit::SetCreativeCostProfile {
                cost_profile: CreativeCostProfile::Cinematic,
            })
            .unwrap();
        assert_eq!(
            composition.text_audio.creative.cost_profile,
            CreativeCostProfile::Cinematic
        );
    }
}
