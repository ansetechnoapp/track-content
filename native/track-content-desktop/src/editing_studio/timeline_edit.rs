use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::{
    AnimationProperty, AudioClip, AudioClipKind, Composition, CompositionAsset,
    CompositionAssetKind, CompositionKeyframe, ImageClip, KeyframeInterpolation,
    MAX_COMPOSITION_DURATION_US, MAX_COMPOSITION_TRACKS, TextClip, VideoClip,
    animation::{prune_keyframes_for_clip, split_keyframes},
    scale_video_time_us, validate_video_playback_rate,
};

/// A validated edit against a composition's timeline.
///
/// Timeline positions and source positions are separate: `start_us` is where a
/// clip appears in the composition, while `source_in_us` is the offset in its
/// asset. Video playback maps a timeline time `t` to
/// `source_in_us + round((t - start_us) * playback_rate)`; audio remains at 1×.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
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
    SetPlaybackRate {
        clip_id: String,
        playback_rate: f64,
    },
    AddTrack {
        track_id: String,
        name: String,
    },
    RenameTrack {
        track_id: String,
        name: String,
    },
    MoveTrack {
        track_id: String,
        index: usize,
    },
    DeleteTrack {
        track_id: String,
    },
    SetTrackState {
        track_id: String,
        locked: bool,
        visible: bool,
        muted: bool,
    },
    SetClipTrack {
        clip_id: String,
        track_id: String,
    },
    SetKeyframe {
        clip_id: String,
        property: AnimationProperty,
        frame: u32,
        value: f64,
        #[serde(default)]
        interpolation: KeyframeInterpolation,
    },
    RemoveKeyframe {
        clip_id: String,
        property: AnimationProperty,
        frame: u32,
    },
}

impl Composition {
    /// Applies one edit atomically. Failed edits leave the composition unchanged.
    /// Returns the new clip ID for a split, the existing clip ID for a retained
    /// selection, or `None` after deletion.
    pub fn apply_timeline_edit(&mut self, edit: &TimelineEdit) -> Result<Option<String>, String> {
        let clip_id = match edit {
            TimelineEdit::Split { clip_id, .. }
            | TimelineEdit::Trim { clip_id, .. }
            | TimelineEdit::SetBounds { clip_id, .. }
            | TimelineEdit::Move { clip_id, .. }
            | TimelineEdit::Delete { clip_id, .. }
            | TimelineEdit::KeepRange { clip_id, .. }
            | TimelineEdit::SetPlaybackRate { clip_id, .. }
            | TimelineEdit::SetClipTrack { clip_id, .. }
            | TimelineEdit::SetKeyframe { clip_id, .. }
            | TimelineEdit::RemoveKeyframe { clip_id, .. } => Some(clip_id.as_str()),
            _ => None,
        };
        if let Some(clip_id) = clip_id {
            ensure_clip_track_unlocked(self, clip_id)?;
        }
        if let TimelineEdit::SetClipTrack { track_id, .. } = edit
            && self.track_is_locked(track_id)
        {
            return Err("La piste de destination est verrouillée.".into());
        }

        let mut candidate = self.clone();
        let linked_clip_ids = self
            .text_audio
            .passages
            .iter()
            .flat_map(|passage| passage.linked_clip_ids.iter().cloned())
            .collect::<std::collections::HashSet<_>>();
        let original_bounds = linked_clip_ids
            .iter()
            .map(|clip_id| (clip_id.clone(), clip_timeline_signature(self, clip_id)))
            .collect::<std::collections::HashMap<_, _>>();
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
            TimelineEdit::SetPlaybackRate {
                clip_id,
                playback_rate,
            } => {
                set_video_playback_rate(&mut candidate, clip_id, *playback_rate)?;
                Some(clip_id.clone())
            }
            TimelineEdit::Delete { clip_id, ripple } => {
                delete_clip(&mut candidate, clip_id, *ripple)?;
                None
            }
            TimelineEdit::AddTrack { track_id, name } => {
                add_track(&mut candidate, track_id, name)?;
                Some(track_id.clone())
            }
            TimelineEdit::RenameTrack { track_id, name } => {
                rename_track(&mut candidate, track_id, name)?;
                Some(track_id.clone())
            }
            TimelineEdit::MoveTrack { track_id, index } => {
                move_track(&mut candidate, track_id, *index)?;
                Some(track_id.clone())
            }
            TimelineEdit::DeleteTrack { track_id } => {
                delete_track(&mut candidate, track_id)?;
                None
            }
            TimelineEdit::SetTrackState {
                track_id,
                locked,
                visible,
                muted,
            } => {
                set_track_state(&mut candidate, track_id, *locked, *visible, *muted)?;
                None
            }
            TimelineEdit::SetClipTrack { clip_id, track_id } => {
                set_clip_track(&mut candidate, clip_id, track_id)?;
                Some(clip_id.clone())
            }
            TimelineEdit::SetKeyframe {
                clip_id,
                property,
                frame,
                value,
                interpolation,
            } => Some(set_keyframe(
                &mut candidate,
                clip_id,
                *property,
                *frame,
                *value,
                interpolation.clone(),
            )?),
            TimelineEdit::RemoveKeyframe {
                clip_id,
                property,
                frame,
            } => {
                remove_keyframe(&mut candidate, clip_id, *property, *frame)?;
                None
            }
        };

        let changed_linked_clip_ids = original_bounds
            .into_iter()
            .filter_map(|(clip_id, previous)| {
                (clip_timeline_signature(&candidate, &clip_id) != previous).then_some(clip_id)
            })
            .collect::<std::collections::HashSet<_>>();
        if !changed_linked_clip_ids.is_empty() {
            for passage in &mut candidate.text_audio.passages {
                let changed_for_passage = passage
                    .linked_clip_ids
                    .iter()
                    .filter(|clip_id| changed_linked_clip_ids.contains(*clip_id))
                    .cloned()
                    .collect::<Vec<_>>();
                if changed_for_passage.is_empty() {
                    continue;
                }
                passage.timeline_outdated = true;
                passage.review_state = super::PassageReviewState::NeedsReview;
                for clip_id in changed_for_passage {
                    if !passage.timeline_changed_clip_ids.contains(&clip_id) {
                        passage.timeline_changed_clip_ids.push(clip_id);
                    }
                }
            }
        }

        prune_video_playback_rates(&mut candidate);
        candidate.normalize_linked_clip_groups();
        candidate.validate()?;
        validate_video_sequence(&candidate.video_clips)?;
        *self = candidate;
        Ok(selection)
    }

    /// Adds a project-library asset to an existing composition atomically.
    pub fn insert_asset_clip(
        &mut self,
        asset: CompositionAsset,
        track_id: &str,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        playback_rate: f64,
        audio_kind: AudioClipKind,
        audio_gain: f32,
    ) -> Result<String, String> {
        let mut candidate = self.clone();
        if candidate.track_index(track_id).is_none() {
            return Err("La piste cible n’existe pas dans cette composition.".into());
        }
        if candidate.track_is_locked(track_id) {
            return Err("La piste cible est verrouillée.".into());
        }
        if candidate
            .assets
            .iter()
            .any(|current| current.asset_id == asset.asset_id)
        {
            return Err("Ce média est déjà importé dans cette composition.".into());
        }
        if duration_us <= 0
            || start_us < 0
            || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
        {
            return Err("Les bornes temporelles du média à insérer sont invalides.".into());
        }

        let clip_id = uuid::Uuid::new_v4().to_string();
        candidate.assets.push(asset.clone());
        match asset.kind {
            CompositionAssetKind::Video => {
                if audio_kind != AudioClipKind::Voiceover || audio_gain != 1.0 {
                    return Err("audio_kind et gain ne s’appliquent qu’à l’insertion d’un fichier audio séparé.".into());
                }
                validate_video_playback_rate(playback_rate)?;
                candidate.video_clips.push(VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    source_in_us,
                    duration_us,
                });
                if playback_rate != 1.0 {
                    candidate
                        .video_playback_rates
                        .insert(clip_id.clone(), playback_rate);
                }
            }
            CompositionAssetKind::Image => {
                if source_in_us != 0
                    || playback_rate != 1.0
                    || audio_kind != AudioClipKind::Voiceover
                    || audio_gain != 1.0
                {
                    return Err(
                        "Une image ne peut pas avoir de point d’entrée source ni de vitesse."
                            .into(),
                    );
                }
                candidate.image_clips.push(ImageClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    duration_us,
                });
            }
            CompositionAssetKind::Audio => {
                if playback_rate != 1.0 {
                    return Err(
                        "La vitesse de lecture est actuellement réglable sur les clips vidéo."
                            .into(),
                    );
                }
                candidate.audio_clips.push(AudioClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.to_owned(),
                    kind: audio_kind,
                    start_us,
                    source_in_us,
                    duration_us,
                    gain: audio_gain,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                });
            }
        }
        candidate.validate()?;
        validate_video_sequence(&candidate.video_clips)?;
        *self = candidate;
        Ok(clip_id)
    }
}

fn clip_timeline_signature(
    composition: &Composition,
    clip_id: &str,
) -> Option<(i64, i64, Option<i64>, Option<u64>)> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
                Some(clip.source_in_us),
                Some(composition.video_playback_rate(clip_id).to_bits()),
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
                        None,
                        None,
                    )
                })
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.start_us,
                        clip.start_us.saturating_add(clip.duration_us),
                        Some(clip.source_in_us),
                        None,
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
                        None,
                        None,
                    )
                })
        })
}

fn prune_video_playback_rates(composition: &mut Composition) {
    let clip_ids = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .collect::<std::collections::HashSet<_>>();
    composition
        .video_playback_rates
        .retain(|clip_id, _| clip_ids.contains(clip_id));
}

fn add_track(composition: &mut Composition, track_id: &str, name: &str) -> Result<(), String> {
    if track_id.trim().is_empty() || composition.track_index(track_id).is_some() {
        return Err("Le nouveau calque doit avoir un identifiant stable et unique.".into());
    }
    if name.trim().is_empty() || name.trim().chars().count() > 80 {
        return Err("Le nom d’un calque doit contenir de 1 à 80 caractères.".into());
    }
    if composition.tracks.len() >= MAX_COMPOSITION_TRACKS {
        return Err("La composition ne peut pas contenir plus de 32 calques.".into());
    }
    composition.tracks.push(super::CompositionTrack {
        track_id: track_id.to_owned(),
        name: name.to_owned(),
        locked: false,
        visible: true,
        muted: false,
    });
    Ok(())
}

fn rename_track(composition: &mut Composition, track_id: &str, name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.trim().chars().count() > 80 {
        return Err("Le nom d’un calque doit contenir de 1 à 80 caractères.".into());
    }
    let track = composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == track_id)
        .ok_or("Le calque à renommer n’existe pas.")?;
    track.name = name.to_owned();
    Ok(())
}

fn set_track_state(
    composition: &mut Composition,
    track_id: &str,
    locked: bool,
    visible: bool,
    muted: bool,
) -> Result<(), String> {
    let track = composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == track_id)
        .ok_or("La piste à modifier n’existe pas.")?;
    track.locked = locked;
    track.visible = visible;
    track.muted = muted;
    Ok(())
}

fn ensure_clip_track_unlocked(composition: &Composition, clip_id: &str) -> Result<(), String> {
    let members = composition
        .linked_clip_group(clip_id)
        .map(|group| group.iter().map(String::as_str).collect::<Vec<_>>())
        .unwrap_or_else(|| vec![clip_id]);
    for member_id in members {
        let track_id = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == member_id)
            .map(|clip| clip.track_id.as_str())
            .or_else(|| {
                composition
                    .image_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .ok_or("Le clip à modifier n’existe plus dans le montage.")?;
        if let Some(track) = composition
            .tracks
            .iter()
            .find(|track| track.track_id == track_id && track.locked)
        {
            return Err(format!("La piste « {} » est verrouillée.", track.name));
        }
    }
    Ok(())
}

fn move_track(composition: &mut Composition, track_id: &str, index: usize) -> Result<(), String> {
    if index >= composition.tracks.len() {
        return Err("La nouvelle position du calque est hors limites.".into());
    }
    let current = composition
        .track_index(track_id)
        .ok_or("Le calque à déplacer n’existe pas.")?;
    let track = composition.tracks.remove(current);
    composition.tracks.insert(index, track);
    Ok(())
}

fn delete_track(composition: &mut Composition, track_id: &str) -> Result<(), String> {
    if composition.tracks.len() <= 1 {
        return Err("Une composition doit garder au moins un calque.".into());
    }
    let index = composition
        .track_index(track_id)
        .ok_or("Le calque à supprimer n’existe pas.")?;
    if composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .text_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
    {
        return Err("Déplace les clips du calque avant de le supprimer.".into());
    }
    composition.tracks.remove(index);
    Ok(())
}

fn set_clip_track(
    composition: &mut Composition,
    clip_id: &str,
    track_id: &str,
) -> Result<(), String> {
    if composition.track_index(track_id).is_none() {
        return Err("Le calque de destination n’existe pas.".into());
    }
    if let Some(clip) = composition
        .video_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else {
        return Err("Le clip à déplacer n’existe pas.".into());
    }
    Ok(())
}

fn set_keyframe(
    composition: &mut Composition,
    clip_id: &str,
    property: AnimationProperty,
    frame: u32,
    value: f64,
    interpolation: KeyframeInterpolation,
) -> Result<String, String> {
    if !composition.clip_exists(clip_id) {
        return Err("Le clip ciblé par l’image clé n’existe pas.".into());
    }
    if let Some(existing) = composition
        .keyframes
        .iter_mut()
        .find(|key| key.clip_id == clip_id && key.property == property && key.frame == frame)
    {
        existing.value = value;
        existing.interpolation = interpolation;
        return Ok(existing.keyframe_id.clone());
    }
    let keyframe_id = uuid::Uuid::new_v4().to_string();
    composition.keyframes.push(CompositionKeyframe {
        keyframe_id: keyframe_id.clone(),
        clip_id: clip_id.to_owned(),
        property,
        frame,
        value,
        interpolation,
    });
    Ok(keyframe_id)
}

fn remove_keyframe(
    composition: &mut Composition,
    clip_id: &str,
    property: AnimationProperty,
    frame: u32,
) -> Result<(), String> {
    let before = composition.keyframes.len();
    composition
        .keyframes
        .retain(|key| !(key.clip_id == clip_id && key.property == property && key.frame == frame));
    if composition.keyframes.len() == before {
        return Err(
            "Aucune image clé ne correspond à ce clip, cette propriété et cette image.".into(),
        );
    }
    Ok(())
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
        let playback_rate = composition.video_playback_rate(clip_id);
        second.source_in_us = first
            .source_in_us
            .saturating_add(scale_video_time_us(offset, playback_rate));
        second.duration_us = first.duration_us - offset;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.video_clips[index].duration_us = offset;
        composition.video_clips.push(second.clone());
        if playback_rate != 1.0 {
            composition
                .video_playback_rates
                .insert(second.clip_id.clone(), playback_rate);
        }
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    if let Some(index) = composition
        .image_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.image_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.duration_us = first.duration_us - offset;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.image_clips[index].duration_us = offset;
        composition.image_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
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
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        let first = &mut composition.audio_clips[index];
        first.duration_us = offset;
        first.fade_in_us = first.fade_in_us.min(offset);
        first.fade_out_us = 0;
        composition.audio_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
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
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.text_clips[index].duration_us = offset;
        composition.text_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    Err("Le clip à couper est absent de cette composition.".into())
}

fn set_video_playback_rate(
    composition: &mut Composition,
    clip_id: &str,
    playback_rate: f64,
) -> Result<(), String> {
    validate_video_playback_rate(playback_rate)?;
    let clip_index = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
        .ok_or(
            "La vitesse de lecture ne s’applique qu’à un clip vidéo présent dans la composition.",
        )?;
    let previous_rate = composition
        .video_playback_rates
        .get(clip_id)
        .copied()
        .unwrap_or(1.0);
    let source_duration_us = scale_video_time_us(
        composition.video_clips[clip_index].duration_us,
        previous_rate,
    );
    let next_duration_us = (source_duration_us as f64 / playback_rate).round() as i64;
    if next_duration_us < 1
        || composition.video_clips[clip_index]
            .start_us
            .saturating_add(next_duration_us)
            > MAX_COMPOSITION_DURATION_US
    {
        return Err("La nouvelle vitesse produit une durée de clip hors limites.".into());
    }
    composition.video_clips[clip_index].duration_us = next_duration_us;
    if playback_rate == 1.0 {
        composition.video_playback_rates.remove(clip_id);
    } else {
        composition
            .video_playback_rates
            .insert(clip_id.to_owned(), playback_rate);
    }
    Ok(())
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
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = source_in_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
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
        prune_keyframes_for_clip(composition, clip_id);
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
        prune_keyframes_for_clip(composition, clip_id);
        return Ok(());
    }
    if let Some(clip) = composition
        .image_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        let _ = source_in_us;
        clip.start_us = start_us;
        clip.duration_us = duration_us;
        prune_keyframes_for_clip(composition, clip_id);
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
        prune_keyframes_for_clip(composition, clip_id);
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
        .image_clips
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

#[derive(Default)]
struct KeyframeRipplePlan {
    splits: Vec<(String, String, i64, i64)>,
    rebases: Vec<(String, i64)>,
}

fn delete_clip(composition: &mut Composition, clip_id: &str, ripple: bool) -> Result<(), String> {
    let (start_us, duration_us) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.start_us, clip.duration_us))
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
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
        let mut keyframe_plan = KeyframeRipplePlan::default();
        ripple_delete_video(
            &mut composition.video_clips,
            &mut composition.video_playback_rates,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
        );
        ripple_delete_image(
            &mut composition.image_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
        );
        ripple_delete_audio(
            &mut composition.audio_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
        );
        ripple_delete_text(
            &mut composition.text_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
        );
        for (clip_id, offset_us) in keyframe_plan.rebases {
            super::animation::rebase_keyframes_for_clip(composition, &clip_id, offset_us);
        }
        for (clip_id, suffix_id, split_offset_us, removed_prefix_us) in keyframe_plan.splits {
            split_keyframes(composition, &clip_id, &suffix_id, split_offset_us);
            super::animation::rebase_keyframes_for_clip(composition, &suffix_id, removed_prefix_us);
        }
        prune_video_playback_rates(composition);
        prune_keyframes_for_existing_clips(composition, clip_id);
        return Ok(());
    }

    composition
        .video_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .image_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .audio_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .text_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition.video_playback_rates.remove(clip_id);
    composition.keyframes.retain(|key| key.clip_id != clip_id);

    Ok(())
}

fn prune_keyframes_for_existing_clips(composition: &mut Composition, deleted_clip_id: &str) {
    let clip_ids = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .collect::<std::collections::HashSet<_>>();
    composition
        .keyframes
        .retain(|key| key.clip_id != deleted_clip_id && clip_ids.contains(&key.clip_id));
    for clip_id in clip_ids {
        prune_keyframes_for_clip(composition, &clip_id);
    }
}

fn ripple_delete_video(
    clips: &mut Vec<VideoClip>,
    playback_rates: &mut BTreeMap<String, f64>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let original_id = clip.clip_id.clone();
        let rate = playback_rates.get(&original_id).copied().unwrap_or(1.0);
        let mut pieces = ripple_video_pieces(
            clip,
            interval_start_us,
            interval_end_us,
            rate,
            keyframe_plan,
        );
        if rate != 1.0 {
            for piece in &pieces {
                if piece.clip_id != original_id {
                    playback_rates.insert(piece.clip_id.clone(), rate);
                }
            }
        }
        clips.append(&mut pieces);
    }
}

fn ripple_video_pieces(
    clip: VideoClip,
    interval_start_us: i64,
    interval_end_us: i64,
    playback_rate: f64,
    keyframe_plan: &mut KeyframeRipplePlan,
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
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
            let mut suffix = clip;
            suffix.source_in_us = suffix.source_in_us.saturating_add(scale_video_time_us(
                interval_end_us - suffix.start_us,
                playback_rate,
            ));
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.source_in_us = suffix.source_in_us.saturating_add(scale_video_time_us(
                interval_end_us - suffix.start_us,
                playback_rate,
            ));
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_image(
    clips: &mut Vec<ImageClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
        if clip_end_us <= interval_start_us {
            clips.push(clip);
        } else if clip.start_us >= interval_end_us {
            let mut shifted = clip;
            shifted.start_us = shifted
                .start_us
                .saturating_sub(interval_end_us - interval_start_us);
            clips.push(shifted);
        } else {
            let has_prefix = clip.start_us < interval_start_us;
            let has_suffix = clip_end_us > interval_end_us;
            match (has_prefix, has_suffix) {
                (false, false) => {}
                (true, false) => {
                    let mut prefix = clip;
                    prefix.duration_us = interval_start_us - prefix.start_us;
                    clips.push(prefix);
                }
                (false, true) => {
                    keyframe_plan.rebases.push((
                        clip.clip_id.clone(),
                        interval_end_us.saturating_sub(clip.start_us),
                    ));
                    let mut suffix = clip;
                    suffix.start_us = interval_start_us;
                    suffix.duration_us = clip_end_us - interval_end_us;
                    clips.push(suffix);
                }
                (true, true) => {
                    let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
                    let mut prefix = clip.clone();
                    prefix.duration_us = interval_start_us - prefix.start_us;
                    let mut suffix = clip;
                    let suffix_id = uuid::Uuid::new_v4().to_string();
                    suffix.clip_id = suffix_id.clone();
                    suffix.start_us = interval_start_us;
                    suffix.duration_us = clip_end_us - interval_end_us;
                    keyframe_plan.splits.push((
                        prefix.clip_id.clone(),
                        suffix_id,
                        split_offset_us,
                        interval_end_us.saturating_sub(interval_start_us),
                    ));
                    clips.extend([prefix, suffix]);
                }
            }
        }
    }
}

fn ripple_delete_audio(
    clips: &mut Vec<AudioClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let mut pieces =
            ripple_audio_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_audio_pieces(
    clip: AudioClip,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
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
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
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
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            prefix.fade_out_us = 0;
            clamp_audio_fades(&mut prefix);

            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.source_in_us = suffix
                .source_in_us
                .saturating_add(interval_end_us - suffix.start_us);
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            suffix.fade_in_us = 0;
            clamp_audio_fades(&mut suffix);
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
            vec![prefix, suffix]
        }
    }
}

fn ripple_delete_text(
    clips: &mut Vec<TextClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        let mut pieces =
            ripple_text_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_text_pieces(
    clip: TextClip,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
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
            keyframe_plan.rebases.push((
                clip.clip_id.clone(),
                interval_end_us.saturating_sub(clip.start_us),
            ));
            let mut suffix = clip;
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            vec![suffix]
        }
        (true, true) => {
            let split_offset_us = interval_start_us.saturating_sub(clip.start_us);
            let mut prefix = clip.clone();
            prefix.duration_us = interval_start_us - prefix.start_us;
            let mut suffix = clip;
            let suffix_id = uuid::Uuid::new_v4().to_string();
            suffix.clip_id = suffix_id.clone();
            suffix.start_us = interval_start_us;
            suffix.duration_us = clip_end_us - interval_end_us;
            keyframe_plan.splits.push((
                prefix.clip_id.clone(),
                suffix_id,
                split_offset_us,
                interval_end_us.saturating_sub(interval_start_us),
            ));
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
    ordered.sort_by(|left, right| {
        left.track_id
            .cmp(&right.track_id)
            .then_with(|| left.start_us.cmp(&right.start_us))
            .then_with(|| left.duration_us.cmp(&right.duration_us))
    });
    if ordered.windows(2).any(|pair| {
        pair[0].track_id == pair[1].track_id
            && pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us)
    }) {
        return Err("Les clips vidéo ne peuvent pas se chevaucher sur une même piste.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        AudioClipKind, CompositionAsset, CompositionAssetKind, PassageReviewState, TextAudioEdit,
        TextPassage, TimingSource,
    };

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
            track_id: "track-1".into(),
            start_us: 2_000_000,
            source_in_us: 5_000_000,
            duration_us: 4_000_000,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-a".into(),
            asset_id: "audio-asset".into(),
            track_id: "track-1".into(),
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
            track_id: "track-1".into(),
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
    fn splitting_a_linked_clip_keeps_both_segments_in_the_group() {
        let mut composition = sample_composition();
        composition.link_clips("video-a", "audio-a").unwrap();

        let second_id = composition
            .apply_timeline_edit(&TimelineEdit::Split {
                clip_id: "video-a".into(),
                at_us: 4_000_000,
            })
            .unwrap()
            .unwrap();

        let group = composition.linked_clip_group("video-a").unwrap();
        assert!(group.iter().any(|member| member == "audio-a"));
        assert!(group.iter().any(|member| member == &second_id));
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
    fn moving_a_linked_clip_marks_its_passage_for_review_even_if_times_still_overlap() {
        let mut composition = sample_composition();
        composition.text_audio.passages.push(TextPassage {
            passage_id: "passage-a".into(),
            text: "Un titre".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 2_100_000,
            end_us: 2_500_000,
            timing_source: TimingSource::Imported,
            intent: "Maintenir le lien entre la phrase et son titre".into(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["video-a".into()],
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });

        composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 1_900_000,
            })
            .unwrap();

        let passage = &composition.text_audio.passages[0];
        assert!(passage.timeline_outdated);
        assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
        assert_eq!(passage.timeline_changed_clip_ids, ["video-a"]);
        assert!(
            composition
                .text_audio_diagnostics()
                .iter()
                .any(|item| item["code"] == "linked_clip_timeline_changed")
        );
        assert!(
            !composition
                .text_audio_diagnostics()
                .iter()
                .any(|item| item["code"] == "linked_clip_timing_drift")
        );

        composition
            .apply_text_audio_edit(&TextAudioEdit::SetReviewState {
                passage_id: "passage-a".into(),
                state: PassageReviewState::Reviewed,
            })
            .unwrap();
        assert!(!composition.text_audio.passages[0].timeline_outdated);
        assert!(
            composition.text_audio.passages[0]
                .timeline_changed_clip_ids
                .is_empty()
        );
    }

    #[test]
    fn trimming_a_linked_audio_source_marks_its_passage_for_review() {
        let mut composition = sample_composition();
        composition.text_audio.passages.push(TextPassage {
            passage_id: "voice-passage".into(),
            text: "Une phrase parlée".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 7_100_000,
            end_us: 8_500_000,
            timing_source: TimingSource::Imported,
            intent: "Synchroniser le sous-titre à la voix".into(),
            accents: vec![],
            placement_notes: String::new(),
            review_state: PassageReviewState::Reviewed,
            linked_clip_ids: vec!["audio-a".into()],
            tokens: vec![],
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: vec![],
        });

        composition
            .apply_timeline_edit(&TimelineEdit::Trim {
                clip_id: "audio-a".into(),
                source_in_us: 2_000_000,
                duration_us: 2_000_000,
            })
            .unwrap();

        let passage = &composition.text_audio.passages[0];
        assert!(passage.timeline_outdated);
        assert_eq!(passage.review_state, PassageReviewState::NeedsReview);
        assert_eq!(passage.timeline_changed_clip_ids, ["audio-a"]);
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
            track_id: "track-1".into(),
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
    fn deleting_the_last_clip_keeps_its_track_until_explicit_deletion() {
        let mut composition = sample_composition();
        let audio_track_id = composition.add_track().unwrap();
        let text_track_id = composition.add_track().unwrap();
        let deleted_track_id = composition.add_track().unwrap();
        composition.audio_clips[0].track_id = audio_track_id.clone();
        composition.text_clips[0].track_id = text_track_id.clone();
        composition.video_clips[0].track_id = deleted_track_id.clone();

        let mut base_video = composition.video_clips[0].clone();
        base_video.clip_id = "video-base".into();
        base_video.track_id = "track-1".into();
        base_video.start_us = 0;
        base_video.source_in_us = 0;
        composition.video_clips.push(base_video);
        assert_eq!(composition.tracks.len(), 4);

        composition
            .apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: "video-a".into(),
                ripple: false,
            })
            .unwrap();

        assert_eq!(composition.tracks.len(), 4);
        assert_eq!(
            composition
                .tracks
                .iter()
                .map(|track| track.track_id.as_str())
                .collect::<Vec<_>>(),
            [
                "track-1",
                audio_track_id.as_str(),
                text_track_id.as_str(),
                deleted_track_id.as_str()
            ]
        );

        composition
            .apply_timeline_edit(&TimelineEdit::DeleteTrack {
                track_id: deleted_track_id.clone(),
            })
            .unwrap();
        assert_eq!(composition.tracks.len(), 3);
        assert!(
            !composition
                .tracks
                .iter()
                .any(|track| track.track_id == deleted_track_id)
        );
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
            track_id: "track-1".into(),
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
    fn locked_tracks_reject_clip_edits_and_locked_destinations_reject_transfers() {
        let mut composition = sample_composition();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: true,
                visible: false,
                muted: true,
            })
            .unwrap();
        assert!(composition.track_is_locked("track-1"));
        assert!(!composition.track_is_visible("track-1"));
        assert!(composition.track_is_muted("track-1"));

        let original_video = composition.video_clips[0].clone();
        let edit_error = composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 5_000_000,
            })
            .unwrap_err();
        assert!(edit_error.contains("verrouillée"));
        assert_eq!(composition.video_clips[0], original_video);

        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: false,
                visible: true,
                muted: false,
            })
            .unwrap();
        let destination = composition.add_track().unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: destination.clone(),
                locked: true,
                visible: true,
                muted: false,
            })
            .unwrap();
        let transfer_error = composition
            .apply_timeline_edit(&TimelineEdit::SetClipTrack {
                clip_id: "video-a".into(),
                track_id: destination,
            })
            .unwrap_err();
        assert!(transfer_error.contains("destination"));
        assert_eq!(composition.video_clips[0], original_video);
    }

    #[test]
    fn editing_a_linked_clip_is_rejected_when_another_group_track_is_locked() {
        let mut composition = sample_composition();
        let locked_track = composition.add_track().unwrap();
        composition.audio_clips[0].track_id = locked_track.clone();
        composition.link_clips("video-a", "audio-a").unwrap();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: locked_track,
                locked: true,
                visible: true,
                muted: false,
            })
            .unwrap();

        let original_video = composition.video_clips[0].clone();
        let error = composition
            .apply_timeline_edit(&TimelineEdit::Move {
                clip_id: "video-a".into(),
                start_us: 5_000_000,
            })
            .unwrap_err();
        assert!(error.contains("verrouillée"));
        assert_eq!(composition.video_clips[0], original_video);
    }

    #[test]
    fn direct_asset_insertion_rejects_a_locked_track_without_mutating_composition() {
        let mut composition = sample_composition();
        composition
            .apply_timeline_edit(&TimelineEdit::SetTrackState {
                track_id: "track-1".into(),
                locked: true,
                visible: true,
                muted: false,
            })
            .unwrap();
        let before = composition.clone();
        let asset = CompositionAsset {
            asset_id: "imported-image".into(),
            kind: CompositionAssetKind::Image,
            name: "image.png".into(),
            path: "image.png".into(),
            sha256: "2".repeat(64),
            duration_us: 3_000_000,
            width: 1280,
            height: 720,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };

        let error = composition
            .insert_asset_clip(
                asset,
                "track-1",
                0,
                0,
                1_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap_err();

        assert!(error.contains("verrouillée"));
        assert_eq!(composition, before);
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
