pub use tc_core::events::cli_notify;

pub mod studio_data {
    use crate::editing_studio::{Composition, StudioStore};
    use serde_json::{Value, json};
    use std::collections::HashSet;

    pub(super) fn mutate_composition<F>(
        project_id: &str,
        composition_id: &str,
        mutate: F,
    ) -> Result<Value, (&'static str, String)>
    where
        F: FnOnce(&mut Composition) -> Result<(), String>,
    {
        let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
        let mut composition = store
            .list_compositions(project_id)
            .map_err(|error| ("compositions_load_failed", error))?
            .into_iter()
            .find(|candidate| candidate.composition_id == composition_id)
            .ok_or(("composition_not_found", "Composition introuvable.".to_owned()))?;
        mutate(&mut composition).map_err(|error| ("composition_edit_failed", error))?;
        let saved = store
            .save_composition(&composition)
            .map_err(|error| ("composition_save_failed", error))?;
        Ok(json!({ "composition": saved }))
    }

    fn track_has_interval_overlap(
        composition: &Composition,
        track_id: &str,
        start_us: i64,
        duration_us: i64,
        ignore_clip_ids: &HashSet<&str>,
    ) -> bool {
        let end_us = start_us.saturating_add(duration_us);
        let overlaps = |clip_id: &str, c_track: &str, c_start: i64, c_dur: i64| {
            c_track == track_id
                && !ignore_clip_ids.contains(clip_id)
                && c_start < end_us
                && c_start.saturating_add(c_dur) > start_us
        };
        composition
            .video_clips
            .iter()
            .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
            || composition
                .image_clips
                .iter()
                .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
            || composition
                .text_clips
                .iter()
                .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
            || composition
                .graphic_clips
                .iter()
                .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
            || composition
                .audio_clips
                .iter()
                .any(|c| overlaps(&c.clip_id, &c.track_id, c.start_us, c.duration_us))
            || composition.quiz_clips.iter().any(|c| {
                composition
                    .clip_timing_on_track_pub(&c.clip_id)
                    .is_some_and(|(s, d, tid)| overlaps(&c.clip_id, tid, s, d))
            })
            || composition
                .image_sequencers
                .iter()
                .any(|c| overlaps(&c.instance_id, &c.track_id, c.start_us, c.duration_us))
    }

    pub(super) fn resolve_insert_track_id(
        composition: &mut Composition,
        requested: Option<&str>,
        create_track_on_drop: bool,
        start_us: i64,
        duration_us: i64,
        ignore_clip_ids: &HashSet<&str>,
    ) -> Result<String, String> {
        if create_track_on_drop {
            return composition
                .add_track()
                .ok_or_else(crate::editing_studio::track_limit_reached_message);
        }
        if let Some(track_id) = requested
            && composition
                .tracks
                .iter()
                .any(|track| track.track_id == track_id && !track.locked)
            && !track_has_interval_overlap(
                composition,
                track_id,
                start_us,
                duration_us,
                ignore_clip_ids,
            )
        {
            return Ok(track_id.to_owned());
        }
        if let Some(track) = composition.tracks.iter().find(|track| {
            !track.locked
                && !track_has_interval_overlap(
                    composition,
                    &track.track_id,
                    start_us,
                    duration_us,
                    ignore_clip_ids,
                )
        }) {
            return Ok(track.track_id.clone());
        }
        composition
            .add_track()
            .ok_or_else(crate::editing_studio::track_limit_reached_message)
    }

    pub(super) fn required_str<'a>(
        params: &'a Value,
        key: &str,
    ) -> Result<&'a str, (&'static str, String)> {
        params
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(("invalid_params", format!("Paramètre {key} requis.")))
    }
}

pub mod studio_timeline_ops {
    use crate::editing_studio::AnimationProperty;

    pub(crate) fn parse_animation_property(raw: &str) -> Result<AnimationProperty, String> {
        match raw {
            "PositionX" | "position_x" => Ok(AnimationProperty::PositionX),
            "PositionY" | "position_y" => Ok(AnimationProperty::PositionY),
            "ScaleX" | "scale_x" => Ok(AnimationProperty::ScaleX),
            "ScaleY" | "scale_y" => Ok(AnimationProperty::ScaleY),
            "RotationDegrees" | "rotation_degrees" => Ok(AnimationProperty::RotationDegrees),
            "Opacity" | "opacity" => Ok(AnimationProperty::Opacity),
            other => Err(format!("Propriété d’animation inconnue : {other}")),
        }
    }
}

#[path = "../../../src/ui_bridge/inspect_headless.rs"]
pub mod inspect;
#[path = "../../../src/ui_bridge/studio_motion_ops.rs"]
pub mod studio_motion_ops;
#[path = "../../../src/ui_bridge/studio_stage_compose.rs"]
pub mod studio_stage_compose;
#[path = "../../../src/ui_bridge/studio_stage_ops.rs"]
pub mod studio_stage_ops;
#[path = "../../../src/ui_bridge/studio_storyboard.rs"]
pub mod studio_storyboard;
#[path = "../../../src/ui_bridge/studio_voice_ops.rs"]
pub mod studio_voice;
