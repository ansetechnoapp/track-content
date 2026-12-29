//! Opérations avancées Timeline, Chronologies & Inspecteur (ex-`studio_lot1b_timeline`).
//!
//! Regroupe :
//! - Suppression côté gauche / droit de la tête de lecture (`delete_side`)
//! - Suppression avec raccord (`ripple_delete`), déplacement groupé (`move_clips`) et duplication (`duplicate_clip`)
//! - Presse-papiers clips (`paste_clips`) et copie/collage d'attributs (`paste_attributes`)
//! - Édition étendue de l'inspecteur (`update_clip_extended` : images-clés, courbes Bézier,
//!   variations visuelles, débit vidéo, entrée source, fondus, traitements texte, quiz)
//! - Liaison / déliaison de clips (`toggle_link`, parité CapCut : dissolution complète)
//! - Gestion complète des pistes (`insert_track`, `rename_track`, `move_track`, `delete_track`,
//!   `duplicate_track`, `transfer_track`)
//! - Gestion complète des chronologies (`duplicate`, `pin`, `reorder`)

use super::studio_data::{
    choose_or_insert_stack_track_id, clip_is_audio, create_track_at_index, detect_asset_kind,
    is_track_compatible_with_clip, mutate_composition, remove_single_clip_in_place, required_str,
    resolve_insert_track_id, scan_project_hub_media,
};
use crate::editing_studio::{
    AnimationProperty, AudioClip, AudioClipKind, BackgroundStyle, CanvasBackgroundMode,
    ClipVisualVariation, Composition, CompositionAsset, CompositionAssetKind,
    CompositionClipEffect, CompositionTrack, FrameStyle, ImageClip, KeyframeInterpolation,
    MediaFitMode, OutlineStyle, ShadowStyle, StudioStore, TextAlignment, TextRole, TextTreatment,
    TimelineEdit, TrackPasteTimingInput, VideoClip, import_composition_asset,
};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub(crate) struct MoveClipsRequest {
    pub clip_ids: Vec<String>,
    pub delta_us: i64,
    pub anchor_clip_id: Option<String>,
    pub target_track_id: Option<String>,
    pub create_track_on_drop: bool,
    pub insert_track_at_index: Option<usize>,
    pub main_track_magnet: bool,
}

pub fn handle_composition_move_clips(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if clip_ids.is_empty() {
        return Err(("invalid_params", "Paramètre clipIds requis.".to_owned()));
    }
    let delta_us = params.get("deltaUs").and_then(Value::as_i64).unwrap_or(0);
    let anchor_clip_id = params
        .get("anchorClipId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let target_track_id = params
        .get("targetTrackId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let create_track_on_drop = params
        .get("createTrackOnDrop")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let insert_track_at_index = params
        .get("insertTrackAtIndex")
        .and_then(Value::as_u64)
        .map(|v| v as usize);
    let main_track_magnet = params
        .get("mainTrackMagnet")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let request = MoveClipsRequest {
        clip_ids,
        delta_us,
        anchor_clip_id,
        target_track_id,
        create_track_on_drop,
        insert_track_at_index,
        main_track_magnet,
    };

    mutate_composition(project_id, composition_id, |composition| {
        apply_move_clips(composition, &request)
    })
}

pub(crate) fn apply_move_clips(
    composition: &mut Composition,
    request: &MoveClipsRequest,
) -> Result<(), String> {
    let mut moving_set: HashSet<String> = request.clip_ids.iter().cloned().collect();
    let mut expanded = true;
    while expanded {
        expanded = false;
        for group in &composition.linked_clip_groups {
            if group.iter().any(|id| moving_set.contains(id)) {
                for id in group {
                    if moving_set.insert(id.clone()) {
                        expanded = true;
                    }
                }
            }
        }
    }

    let mut items: Vec<(String, i64, i64, String)> = Vec::new();
    for id in &moving_set {
        if let Some((start_us, duration_us, track_id)) = composition.clip_timing_on_track(id) {
            if composition.track_is_locked(track_id) {
                return Err("Déverrouille la piste avant de déplacer ce clip.".to_owned());
            }
            items.push((id.clone(), start_us, duration_us, track_id.to_owned()));
        }
    }
    if items.is_empty() {
        return Err("Aucun clip valide à déplacer.".to_owned());
    }
    items.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    let anchor_id = request
        .anchor_clip_id
        .as_deref()
        .filter(|id| moving_set.contains(*id))
        .unwrap_or(&items[0].0)
        .to_owned();
    let anchor_track_id = items
        .iter()
        .find(|(id, _, _, _)| id == &anchor_id)
        .map(|(_, _, _, track_id)| track_id.clone());

    let min_start = items.iter().map(|(_, s, _, _)| *s).min().unwrap_or(0);
    let clamped_delta = request.delta_us.max(-min_start);

    let orig_main_track_id = composition.tracks.first().map(|t| t.track_id.clone());

    let resolved_target_track = if let Some(insert_idx) = request.insert_track_at_index {
        Some(create_track_at_index(composition, insert_idx)?)
    } else if request.create_track_on_drop {
        let new_track_id = composition
            .add_track()
            .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
        Some(new_track_id)
    } else if let Some(ref tid) = request.target_track_id {
        if composition.track_index(tid).is_none() {
            return Err("Piste de destination introuvable.".to_owned());
        }
        if composition.track_is_locked(tid) {
            return Err("La piste de destination est verrouillée.".to_owned());
        }
        Some(tid.clone())
    } else {
        None
    };

    let mut touched_main_track = false;
    let ignore_owned: Vec<String> = items.iter().map(|(id, _, _, _)| id.clone()).collect();

    let mut placements: Vec<(String, i64, String)> = Vec::with_capacity(items.len());
    for (clip_id, old_start, duration_us, old_track) in &items {
        let next_start = old_start.saturating_add(clamped_delta).max(0);
        let desired_track = match resolved_target_track.as_ref() {
            Some(tgt)
                if items.len() == 1
                    || anchor_track_id.as_deref() == Some(old_track.as_str()) =>
            {
                tgt.clone()
            }
            _ => old_track.clone(),
        };
        let moving_into_fresh_track = (request.insert_track_at_index.is_some()
            || request.create_track_on_drop)
            && resolved_target_track.as_deref() == Some(desired_track.as_str());
        let moving_is_audio = clip_is_audio(composition, clip_id);
        let ignore_refs: HashSet<&str> = ignore_owned.iter().map(String::as_str).collect();
        let is_main = !moving_into_fresh_track
            && orig_main_track_id.as_deref() == Some(desired_track.as_str())
            && is_track_compatible_with_clip(
                composition,
                &desired_track,
                moving_is_audio,
                &ignore_refs,
            );
        if is_main {
            touched_main_track = true;
        }
        let final_track = if moving_into_fresh_track {
            desired_track
        } else if request.main_track_magnet
            && is_main
            && composition.image_sequencers.is_empty()
        {
            desired_track
        } else {
            choose_or_insert_stack_track_id(
                composition,
                &desired_track,
                old_track,
                moving_is_audio,
                next_start,
                *duration_us,
                &ignore_refs,
            )?
        };
        placements.push((clip_id.clone(), next_start, final_track));
    }

    for (clip_id, next_start, final_track) in &placements {
        set_clip_start_and_track(composition, clip_id, *next_start, final_track);
    }

    if request.main_track_magnet
        && touched_main_track
        && composition.image_sequencers.is_empty()
        && let Some(ref main_tid) = orig_main_track_id
    {
        compact_track_clips(composition, main_tid);
    }

    composition.validate()
}

fn set_clip_start_and_track(
    composition: &mut Composition,
    clip_id: &str,
    start_us: i64,
    track_id: &str,
) {
    if let Some(clip) = composition.video_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition.image_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition.text_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|c| c.clip_id == clip_id)
    {
        clip.start_us = start_us;
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition.audio_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition.quiz_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
        clip.track_id = track_id.to_owned();
    } else if let Some(seq) = composition
        .image_sequencers
        .iter_mut()
        .find(|s| s.instance_id == clip_id)
    {
        seq.start_us = start_us;
        seq.track_id = track_id.to_owned();
    }
}

fn compact_track_clips(composition: &mut Composition, track_id: &str) {
    let mut track_items: Vec<(String, i64, i64)> = Vec::new();
    for c in &composition.video_clips {
        if c.track_id == track_id {
            track_items.push((c.clip_id.clone(), c.start_us, c.duration_us));
        }
    }
    for c in &composition.image_clips {
        if c.track_id == track_id {
            track_items.push((c.clip_id.clone(), c.start_us, c.duration_us));
        }
    }
    for c in &composition.text_clips {
        if c.track_id == track_id {
            track_items.push((c.clip_id.clone(), c.start_us, c.duration_us));
        }
    }
    for c in &composition.graphic_clips {
        if c.track_id == track_id {
            track_items.push((c.clip_id.clone(), c.start_us, c.duration_us));
        }
    }
    for c in &composition.audio_clips {
        if c.track_id == track_id {
            track_items.push((c.clip_id.clone(), c.start_us, c.duration_us));
        }
    }
    for c in &composition.quiz_clips {
        if let Some((s, d, tid)) = composition.clip_timing_on_track(&c.clip_id)
            && tid == track_id
        {
            track_items.push((c.clip_id.clone(), s, d));
        }
    }
    track_items.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let mut cursor_us = 0_i64;
    for (clip_id, _, duration_us) in track_items {
        set_clip_start_and_track(composition, &clip_id, cursor_us, track_id);
        cursor_us = cursor_us.saturating_add(duration_us);
    }
}

pub fn handle_composition_delete_side(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let side = required_str(params, "side")?;
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let ripple_main_track = params
        .get("rippleMainTrack")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let delete_left = match side {
        "left" => true,
        "right" => false,
        other => {
            return Err((
                "invalid_side",
                format!("Côté de coupe invalide : {other} (attendu left ou right)."),
            ));
        }
    };

    let mut retained_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        retained_id = apply_delete_side(
            composition,
            clip_id,
            playhead_us,
            delete_left,
            ripple_main_track,
        )?;
        Ok(())
    })?;
    response["selectedClipId"] = json!(retained_id);
    Ok(response)
}

pub(crate) fn apply_delete_side(
    composition: &mut Composition,
    clip_id: &str,
    playhead_us: i64,
    delete_left: bool,
    ripple_main_track: bool,
) -> Result<String, String> {
    let (_, _, track_id) = composition
        .clip_timing_on_track(clip_id)
        .ok_or_else(|| "Clip introuvable dans cette composition.".to_owned())?;
    let track_id = track_id.to_owned();
    if composition.track_is_locked(&track_id) {
        return Err("Déverrouille la piste avant de modifier ce clip.".to_owned());
    }

    let suffix_id = match composition.apply_timeline_edit(&TimelineEdit::Split {
        clip_id: clip_id.to_owned(),
        at_us: playhead_us,
    })? {
        Some(id) => id,
        None => return Err("La coupe n’a créé aucun segment à conserver.".to_owned()),
    };

    let deleted_clip_id = if delete_left {
        clip_id.to_owned()
    } else {
        suffix_id.clone()
    };
    let main_track_id = composition
        .tracks
        .first()
        .map(|track| track.track_id.as_str());
    let sequence_ripple = composition.sequences.iter().any(|sequence| {
        sequence
            .clip_ids
            .iter()
            .any(|member| member == &deleted_clip_id)
    });
    let track_magnet_ripple = !sequence_ripple
        && ripple_main_track
        && main_track_id == Some(track_id.as_str());

    if track_magnet_ripple {
        composition.apply_timeline_edit(&TimelineEdit::DeleteWithTrackRipple {
            clip_id: deleted_clip_id,
            track_id,
        })?;
    } else {
        composition.apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: deleted_clip_id,
            ripple: false,
        })?;
    }

    composition.validate()?;
    Ok(if delete_left {
        suffix_id
    } else {
        clip_id.to_owned()
    })
}

pub fn handle_composition_ripple_delete(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    mutate_composition(project_id, composition_id, |composition| {
        if let Some(track_id) = composition.track_id_for_clip(clip_id)
            && composition.track_is_locked(track_id)
        {
            return Err("Déverrouille la piste avant de supprimer ce clip.".to_owned());
        }
        composition.apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: clip_id.to_owned(),
            ripple: true,
        })?;
        composition.validate()
    })
}

pub(crate) fn apply_delete_clips(
    composition: &mut Composition,
    clip_ids: &[String],
    ripple: bool,
) -> Result<usize, String> {
    let mut seen = HashSet::new();
    let seed_ids: Vec<String> = clip_ids
        .iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && seen.insert(s.clone()))
        .collect();
    if seed_ids.is_empty() {
        return Err("Aucun clip valide à supprimer.".to_owned());
    }
    // Parité CapCut : supprimer un membre d'un groupe lié supprime tout le groupe solidairement.
    let unique_ids = composition.expand_linked_group_ids(&seed_ids);

    if ripple {
        let mut targets: Vec<(String, i64)> = Vec::new();
        for id in unique_ids {
            if let Some((start_us, _, track_id)) = composition.clip_timing_on_track(&id) {
                if composition.track_is_locked(track_id) {
                    return Err("Déverrouille la piste avant de supprimer ce clip.".to_owned());
                }
                targets.push((id, start_us));
            }
        }
        // Supprimer de droite à gauche pour ne pas décaler les timecodes des clips précédents.
        targets.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
        let count = targets.len();
        for (clip_id, _) in targets {
            composition.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id,
                ripple: true,
            })?;
        }
        composition.validate()?;
        return Ok(count);
    }

    let mut deleted = 0usize;
    for id in unique_ids {
        if remove_single_clip_in_place(composition, &id)? {
            deleted += 1;
        }
    }
    composition.normalize_linked_clip_groups();
    composition.prune_empty_template_tracks();
    composition.sync_text_audio_from_source_track()?;
    composition.reconcile_text_audio_timeline_bounds();
    composition.validate()?;
    Ok(deleted)
}

pub fn handle_composition_delete_clips(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if clip_ids.is_empty() {
        return Err(("invalid_params", "Paramètre clipIds requis.".to_owned()));
    }
    let ripple = params
        .get("ripple")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut deleted_count = 0usize;
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        deleted_count = apply_delete_clips(composition, &clip_ids, ripple)?;
        Ok(())
    })?;
    response["deletedCount"] = json!(deleted_count);
    Ok(response)
}

enum BatchMediaItem {
    AssetId(String),
    Imported(CompositionAsset),
}

pub fn handle_composition_insert_media_batch(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let start_us = params
        .get("startUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let requested_track = params
        .get("trackId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let raw_items = params
        .get("items")
        .and_then(Value::as_array)
        .ok_or(("invalid_params", "Paramètre items requis.".to_owned()))?;
    if raw_items.is_empty() {
        return Err(("invalid_params", "Aucun média à insérer.".to_owned()));
    }

    let mut prepared: Vec<BatchMediaItem> = Vec::with_capacity(raw_items.len());
    for item in raw_items {
        let asset_id_param = item
            .get("assetId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty());
        if let Some(asset_id) = asset_id_param {
            prepared.push(BatchMediaItem::AssetId(asset_id.to_owned()));
            continue;
        }
        let raw_path = item
            .get("sourcePath")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or((
                "invalid_params",
                "Chaque média doit fournir assetId ou sourcePath.".to_owned(),
            ))?;
        let resolved = crate::project_media_paths::resolve_existing_media_path(raw_path);
        if !crate::project_media_paths::is_allowed_media_path(&resolved) {
            return Err((
                "forbidden_media_path",
                "Le fichier média doit résider dans le hub projet autorisé.".to_owned(),
            ));
        }
        let kind = match item.get("kind").and_then(Value::as_str) {
            Some("video") => CompositionAssetKind::Video,
            Some("audio") => CompositionAssetKind::Audio,
            Some("image") => CompositionAssetKind::Image,
            _ => detect_asset_kind(&resolved).ok_or((
                "unsupported_media",
                "Type de fichier média non pris en charge.".to_owned(),
            ))?,
        };
        let imported = import_composition_asset(project_id, composition_id, &resolved, kind)
            .map_err(|error| ("media_import_failed", error))?;
        prepared.push(BatchMediaItem::Imported(imported));
    }

    let mut created_ids: Vec<String> = Vec::with_capacity(prepared.len());
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let mut cursor_us = start_us;
        for entry in prepared {
            let asset = match entry {
                BatchMediaItem::Imported(imported) => {
                    if let Some(existing) = composition
                        .assets
                        .iter()
                        .find(|candidate| {
                            candidate.sha256 == imported.sha256 && candidate.kind == imported.kind
                        })
                        .cloned()
                    {
                        existing
                    } else {
                        composition.assets.push(imported.clone());
                        imported
                    }
                }
                BatchMediaItem::AssetId(asset_id) => composition
                    .asset(&asset_id)
                    .cloned()
                    .ok_or_else(|| format!("Média introuvable dans la composition : {asset_id}"))?,
            };
            let clip_duration_us = match asset.kind {
                CompositionAssetKind::Image => 3_000_000,
                CompositionAssetKind::Video | CompositionAssetKind::Audio => {
                    asset.duration_us.max(500_000)
                }
            };
            let track_id = resolve_insert_track_id(
                composition,
                requested_track.as_deref(),
                false,
                cursor_us,
                clip_duration_us,
                &HashSet::new(),
            )?;
            let clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
            match asset.kind {
                CompositionAssetKind::Video => {
                    composition.video_clips.push(VideoClip {
                        clip_id: clip_id.clone(),
                        asset_id: asset.asset_id,
                        track_id,
                        start_us: cursor_us,
                        source_in_us: 0,
                        duration_us: clip_duration_us,
                    });
                }
                CompositionAssetKind::Image => {
                    composition.image_clips.push(ImageClip {
                        clip_id: clip_id.clone(),
                        asset_id: asset.asset_id,
                        track_id,
                        start_us: cursor_us,
                        duration_us: clip_duration_us,
                        design_frame_id: None,
                        scene_id: None,
                        auto_timing: false,
                    });
                }
                CompositionAssetKind::Audio => {
                    composition.audio_clips.push(AudioClip {
                        clip_id: clip_id.clone(),
                        asset_id: asset.asset_id,
                        track_id,
                        kind: AudioClipKind::Voiceover,
                        start_us: cursor_us,
                        source_in_us: 0,
                        duration_us: clip_duration_us,
                        gain: 1.0,
                        fade_in_us: 0,
                        fade_out_us: 0,
                        narration_text: String::new(),
                        voiceover_generation: None,
                    });
                }
            }
            created_ids.push(clip_id);
            cursor_us = cursor_us.saturating_add(clip_duration_us);
        }
        composition.validate()
    })?;
    response["createdClipIds"] = json!(created_ids);
    response["hubMedia"] = json!(scan_project_hub_media(project_id));
    Ok(response)
}

pub fn handle_media_pick_replace_asset(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err((
            "no_active_project",
            "Sélectionne d’abord un projet actif.".to_owned(),
        ));
    }
    let composition_id = required_str(params, "compositionId")?;
    let asset_id = required_str(params, "assetId")?;
    let picked = rfd::FileDialog::new()
        .set_title("Relocaliser le média dans le montage")
        .add_filter(
            "Médias pris en charge",
            &[
                "mp4", "webm", "png", "jpg", "jpeg", "webp", "svg", "mp3", "wav", "m4a", "aac",
                "ogg", "opus", "flac",
            ],
        )
        .add_filter("Vidéos", &["mp4", "webm"])
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "svg"])
        .add_filter("Audio", &["mp3", "wav", "m4a", "aac", "ogg", "opus", "flac"])
        .pick_file();

    let Some(picked_path) = picked else {
        return Ok(json!({ "cancelled": true }));
    };
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let report = crate::editing_studio::replace_composition_asset_from_store(
        &mut store,
        project_id,
        composition_id,
        None,
        asset_id,
        &picked_path,
        None,
    )
    .map_err(|error| ("replace_asset_failed", error))?;
    let composition = store
        .list_compositions(project_id)
        .map_err(|error| ("store_list_failed", error))?
        .into_iter()
        .find(|c| c.composition_id == composition_id);
    Ok(json!({
        "cancelled": false,
        "report": report,
        "composition": composition,
        "hubMedia": scan_project_hub_media(project_id),
    }))
}

pub fn handle_composition_duplicate_clip(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let mut duplicated_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        duplicated_id = duplicate_single_clip(composition, clip_id)?;
        Ok(())
    })?;
    response["duplicatedClipId"] = json!(duplicated_id);
    Ok(response)
}

pub(crate) fn duplicate_single_clip(
    composition: &mut Composition,
    clip_id: &str,
) -> Result<String, String> {
    if let Some(track_id) = composition.track_id_for_clip(clip_id)
        && composition.track_is_locked(track_id)
    {
        return Err("Déverrouille la piste avant de dupliquer ce clip.".to_owned());
    }
    let start_us = composition
        .clip_timing_on_track(clip_id)
        .map(|(start, duration, _)| start.saturating_add(duration))
        .ok_or_else(|| "Clip introuvable ou non duplicable.".to_owned())?;
    clone_clip_at(composition, clip_id, start_us, None)
}

fn clone_clip_at(
    composition: &mut Composition,
    clip_id: &str,
    target_start_us: i64,
    target_track_id: Option<&str>,
) -> Result<String, String> {
    let new_id = format!("dup-{}", uuid::Uuid::new_v4().simple());
    let mut found = false;

    if let Some(src) = composition
        .video_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .cloned()
    {
        let mut cloned = src;
        cloned.clip_id = new_id.clone();
        cloned.start_us = target_start_us.max(0);
        if let Some(tid) = target_track_id {
            cloned.track_id = tid.to_owned();
        }
        composition.video_clips.push(cloned);
        found = true;
    } else if let Some(src) = composition
        .image_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .cloned()
    {
        let mut cloned = src;
        cloned.clip_id = new_id.clone();
        cloned.start_us = target_start_us.max(0);
        if let Some(tid) = target_track_id {
            cloned.track_id = tid.to_owned();
        }
        cloned.design_frame_id = None;
        composition.image_clips.push(cloned);
        found = true;
    } else if let Some(src) = composition
        .text_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .cloned()
    {
        let mut cloned = src;
        cloned.clip_id = new_id.clone();
        cloned.start_us = target_start_us.max(0);
        if let Some(tid) = target_track_id {
            cloned.track_id = tid.to_owned();
        }
        composition.text_clips.push(cloned);
        found = true;
    } else if let Some(src) = composition
        .graphic_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .cloned()
    {
        let mut cloned = src;
        cloned.clip_id = new_id.clone();
        cloned.start_us = target_start_us.max(0);
        if let Some(tid) = target_track_id {
            cloned.track_id = tid.to_owned();
        }
        composition.graphic_clips.push(cloned);
        found = true;
    } else if let Some(src) = composition
        .audio_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .cloned()
    {
        let mut cloned = src;
        cloned.clip_id = new_id.clone();
        cloned.start_us = target_start_us.max(0);
        if let Some(tid) = target_track_id {
            cloned.track_id = tid.to_owned();
        }
        composition.audio_clips.push(cloned);
        found = true;
    }

    if !found {
        return Err("Clip introuvable ou non duplicable.".to_owned());
    }

    copy_clip_metadata(composition, clip_id, &new_id);
    crate::editing_studio::motion_craft_recipes::share_recipe_after_duplicate(
        composition,
        clip_id,
        &new_id,
    );
    composition.validate()?;
    Ok(new_id)
}

fn copy_clip_metadata(composition: &mut Composition, src_id: &str, dst_id: &str) {
    if let Some(rate) = composition.video_playback_rates.get(src_id).copied() {
        composition.video_playback_rates.insert(dst_id.to_owned(), rate);
    }
    if let Some(fit) = composition.video_fit_modes.get(src_id).copied() {
        composition.video_fit_modes.insert(dst_id.to_owned(), fit);
    }
    if let Some(fit) = composition.visual_fit_modes.get(src_id).copied() {
        composition.visual_fit_modes.insert(dst_id.to_owned(), fit);
    }
    if let Some(bg) = composition.canvas_background_modes.get(src_id).copied() {
        composition.canvas_background_modes.insert(dst_id.to_owned(), bg);
    }
    if let Some(color) = composition.canvas_background_colors.get(src_id).cloned() {
        composition
            .canvas_background_colors
            .insert(dst_id.to_owned(), color);
    }
    if composition.source_audio_muted_clip_ids.contains(src_id) {
        composition.source_audio_muted_clip_ids.insert(dst_id.to_owned());
    }
    if let Some(effects) = composition.clip_effects.get(src_id).cloned() {
        let cloned_effects: Vec<CompositionClipEffect> = effects
            .into_iter()
            .map(|mut eff| {
                eff.effect_id = format!("eff-{}", uuid::Uuid::new_v4().simple());
                eff
            })
            .collect();
        composition.clip_effects.insert(dst_id.to_owned(), cloned_effects);
    }
    if let Some(blend) = composition.clip_blend_modes.get(src_id).copied() {
        composition.clip_blend_modes.insert(dst_id.to_owned(), blend);
    }
}

pub fn handle_composition_paste_clips(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if clip_ids.is_empty() {
        return Err(("empty_clipboard", "Presse-papiers vide.".to_owned()));
    }

    let mut pasted_ids = Vec::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let timings: Vec<(String, i64)> = clip_ids
            .iter()
            .filter_map(|id| {
                composition
                    .clip_timing_on_track(id)
                    .map(|(start, _, _)| (id.clone(), start))
            })
            .collect();
        let Some(base_start) = timings.iter().map(|(_, s)| *s).min() else {
            return Err("Les clips copiés ne sont plus présents sur ce montage.".to_owned());
        };
        for (src_id, src_start) in timings {
            let offset = src_start.saturating_sub(base_start);
            let new_id = clone_clip_at(
                composition,
                &src_id,
                playhead_us.saturating_add(offset),
                None,
            )?;
            pasted_ids.push(new_id);
        }
        Ok(())
    })?;
    response["pastedClipIds"] = json!(pasted_ids);
    Ok(response)
}

pub fn handle_composition_paste_attributes(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let source_clip_id = required_str(params, "sourceClipId")?;
    let target_ids: Vec<String> = params
        .get("targetClipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if target_ids.is_empty() {
        return Err(("no_targets", "Sélectionne au moins un clip cible.".to_owned()));
    }

    mutate_composition(project_id, composition_id, |composition| {
        if !composition.clip_exists(source_clip_id) {
            return Err("Le clip source des attributs n’existe plus.".to_owned());
        }
        let variations = composition.clip_visual_variations(source_clip_id);
        for target_id in &target_ids {
            if target_id == source_clip_id || !composition.clip_exists(target_id) {
                continue;
            }
            if let Some(track_id) = composition.track_id_for_clip(target_id)
                && composition.track_is_locked(track_id)
            {
                return Err("Déverrouille la piste avant de coller les attributs.".to_owned());
            }
            copy_clip_metadata(composition, source_clip_id, target_id);
            for (var, enabled) in [
                (ClipVisualVariation::FlipHorizontal, variations.flip_horizontal),
                (ClipVisualVariation::ReframeCrop, variations.reframe_crop),
                (ClipVisualVariation::SlowZoom, variations.slow_zoom),
                (ClipVisualVariation::SubtleLook, variations.subtle_look),
            ] {
                composition.apply_timeline_edit(&TimelineEdit::SetClipVariation {
                    clip_ids: vec![target_id.clone()],
                    variation: var,
                    enabled,
                })?;
            }
        }
        composition.validate()
    })
}

fn apply_set_keyframe_object(
    composition: &mut Composition,
    clip_id: &str,
    kf_obj: &Map<String, Value>,
) -> Result<(), String> {
    let prop_str = kf_obj
        .get("property")
        .and_then(Value::as_str)
        .ok_or_else(|| "Propriété d’animation requise.".to_owned())?;
    let property = parse_animation_property(prop_str)?;
    let frame = kf_obj.get("frame").and_then(Value::as_u64).unwrap_or(0) as u32;
    let value = kf_obj
        .get("value")
        .and_then(Value::as_f64)
        .ok_or_else(|| "Valeur d’image-clé requise.".to_owned())?;
    let interp_str = kf_obj
        .get("interpolation")
        .and_then(Value::as_str)
        .unwrap_or("Linear");
    let interpolation = match interp_str {
        "Hold" | "hold" => KeyframeInterpolation::Hold,
        "CubicBezier" | "cubic_bezier" => KeyframeInterpolation::CubicBezier {
            x1: kf_obj.get("x1").and_then(Value::as_f64).unwrap_or(0.25).clamp(0.0, 1.0),
            y1: kf_obj.get("y1").and_then(Value::as_f64).unwrap_or(0.1).clamp(-8.0, 8.0),
            x2: kf_obj.get("x2").and_then(Value::as_f64).unwrap_or(0.25).clamp(0.0, 1.0),
            y2: kf_obj.get("y2").and_then(Value::as_f64).unwrap_or(1.0).clamp(-8.0, 8.0),
        },
        _ => KeyframeInterpolation::Linear,
    };
    let exists = composition.clip_exists(clip_id)
        || composition
            .transform_groups
            .iter()
            .any(|group| group.group_id == clip_id);
    if !exists {
        return Err(format!("Clip introuvable pour l’image-clé : {clip_id}"));
    }
    if let Some(existing) = composition.keyframes.iter_mut().find(|key| {
        key.clip_id == clip_id && key.property == property && key.frame == frame
    }) {
        existing.value = value;
        existing.interpolation = interpolation;
    } else {
        composition.keyframes.push(crate::editing_studio::CompositionKeyframe {
            keyframe_id: uuid::Uuid::new_v4().to_string(),
            clip_id: clip_id.to_owned(),
            property,
            frame,
            value,
            interpolation,
        });
    }
    Ok(())
}

fn apply_reset_transformations(
    composition: &mut Composition,
    clip_id: &str,
) -> Result<(), String> {
    let is_video = composition.video_clips.iter().any(|c| c.clip_id == clip_id);
    let is_visual_framing = is_video
        || composition.image_clips.iter().any(|c| c.clip_id == clip_id)
        || composition.quiz_clips.iter().any(|c| c.clip_id == clip_id);

    if is_video {
        if composition.video_playback_rates.contains_key(clip_id) {
            composition.apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
                clip_id: clip_id.to_owned(),
                playback_rate: 1.0,
            })?;
        }
        composition.clip_visual_variations.remove(clip_id);
    }
    if is_visual_framing {
        composition.set_media_fit_mode(clip_id, MediaFitMode::Contain)?;
        composition.set_canvas_background_mode(clip_id, CanvasBackgroundMode::None)?;
    }
    composition.keyframes.retain(|key| key.clip_id != clip_id);
    if let Some(graphic) = composition
        .graphic_clips
        .iter_mut()
        .find(|c| c.clip_id == clip_id)
    {
        graphic.x_percent = 50.0;
        graphic.y_percent = 50.0;
    }
    Ok(())
}

pub fn handle_composition_update_clip_extended(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;

    mutate_composition(project_id, composition_id, |composition| {
        let is_transform_group = composition
            .transform_groups
            .iter()
            .any(|group| group.group_id == clip_id);
        if !composition.clip_exists(clip_id) && !is_transform_group {
            return Err("Clip ou groupe de transformation introuvable dans cette composition.".to_owned());
        }
        if let Some(track_id) = composition.track_id_for_clip(clip_id)
            && composition.track_is_locked(track_id)
        {
            return Err("Déverrouille la piste avant de modifier ce clip.".to_owned());
        }

        if let Some(rate) = params.get("playbackRate").and_then(Value::as_f64) {
            let clamped = rate.clamp(0.25, 4.0);
            composition.apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
                clip_id: clip_id.to_owned(),
                playback_rate: clamped,
            })?;
        }

        if let Some(var_obj) = params.get("variation").and_then(Value::as_object)
            && let Some(kind_str) = var_obj.get("kind").and_then(Value::as_str)
            && let Some(enabled) = var_obj.get("enabled").and_then(Value::as_bool)
        {
            let variation = parse_variation(kind_str)?;
            composition.apply_timeline_edit(&TimelineEdit::SetClipVariation {
                clip_ids: vec![clip_id.to_owned()],
                variation,
                enabled,
            })?;
        }

        if params
            .get("resetTransformations")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            apply_reset_transformations(composition, clip_id)?;
        }

        if let Some(kf_obj) = params.get("setKeyframe").and_then(Value::as_object) {
            apply_set_keyframe_object(composition, clip_id, kf_obj)?;
        }
        if let Some(kf_arr) = params.get("setKeyframes").and_then(Value::as_array) {
            for item in kf_arr {
                let kf_obj = item
                    .as_object()
                    .ok_or_else(|| "Chaque entrée de setKeyframes doit être un objet.".to_owned())?;
                apply_set_keyframe_object(composition, clip_id, kf_obj)?;
            }
        }

        if let Some(rm_obj) = params.get("removeKeyframe").and_then(Value::as_object) {
            let prop_str = rm_obj
                .get("property")
                .and_then(Value::as_str)
                .ok_or_else(|| "Propriété d’animation requise.".to_owned())?;
            let property = parse_animation_property(prop_str)?;
            let frame = rm_obj.get("frame").and_then(Value::as_u64).unwrap_or(0) as u32;
            if is_transform_group {
                composition
                    .keyframes
                    .retain(|k| !(k.clip_id == clip_id && k.property == property && k.frame == frame));
            } else {
                composition.apply_timeline_edit(&TimelineEdit::RemoveKeyframe {
                    clip_id: clip_id.to_owned(),
                    property,
                    frame,
                })?;
            }
        }

        if let Some(clip) = composition.video_clips.iter_mut().find(|c| c.clip_id == clip_id)
            && let Some(source_in) = params.get("sourceInUs").and_then(Value::as_i64)
        {
            clip.source_in_us = source_in.max(0);
        }

        if let Some(clip) = composition.audio_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(source_in) = params.get("sourceInUs").and_then(Value::as_i64) {
                clip.source_in_us = source_in.max(0);
            }
            if let Some(fade_in) = params.get("fadeInUs").and_then(Value::as_i64) {
                clip.fade_in_us = fade_in.max(0);
            }
            if let Some(fade_out) = params.get("fadeOutUs").and_then(Value::as_i64) {
                clip.fade_out_us = fade_out.max(0);
            }
            if let Some(narration) = params.get("narrationText").and_then(Value::as_str) {
                clip.narration_text = narration.to_owned();
            }
        }

        if let Some(clip) = composition.graphic_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(x) = params.get("xPercent").and_then(Value::as_f64) {
                clip.x_percent = (x as f32).clamp(0.0, 100.0);
            }
            if let Some(y) = params.get("yPercent").and_then(Value::as_f64) {
                clip.y_percent = (y as f32).clamp(0.0, 100.0);
            }
        }

        if let Some(clip) = composition.quiz_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(bg) = params.get("quizBgColor").and_then(Value::as_str)
                && crate::editing_studio::parse_color(bg).is_some()
            {
                clip.background_color = bg.to_owned();
            }
            if let Some(acc) = params.get("quizAccentColor").and_then(Value::as_str)
                && crate::editing_studio::parse_color(acc).is_some()
            {
                clip.accent_color = acc.to_owned();
            }
        }

        if let Some(clip) = composition.text_clips.iter_mut().find(|c| c.clip_id == clip_id) {
            if let Some(align) = params.get("alignment").and_then(Value::as_str) {
                clip.alignment = match align {
                    "left" => TextAlignment::Left,
                    "right" => TextAlignment::Right,
                    _ => TextAlignment::Center,
                };
            }
            if let Some(x) = params.get("xPercent").and_then(Value::as_f64) {
                clip.x_percent = (x as f32).clamp(0.0, 100.0);
            }
            if let Some(y) = params.get("yPercent").and_then(Value::as_f64) {
                clip.y_percent = (y as f32).clamp(0.0, 100.0);
            }
        }

        if let Some(tr_obj) = params.get("textTreatment").and_then(Value::as_object) {
            if tr_obj
                .get("remove")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                composition
                    .text_audio
                    .treatments
                    .retain(|item| item.clip_id != clip_id);
            } else {
                let bold = composition
                    .text_clips
                    .iter()
                    .find(|c| c.clip_id == clip_id)
                    .is_some_and(|c| c.bold);
                let mut treatment = composition
                    .text_audio
                    .treatments
                    .iter()
                    .find(|item| item.clip_id == clip_id)
                    .cloned()
                    .unwrap_or_else(|| {
                        let mut neutral = TextTreatment::neutral_for_clip(clip_id);
                        neutral.font_weight = if bold { 700 } else { 400 };
                        neutral
                    });

                if let Some(ff) = tr_obj.get("fontFamily") {
                    treatment.font_family = ff
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != "Système")
                        .map(str::to_owned);
                }
                if let Some(fw) = tr_obj.get("fontWeight").and_then(Value::as_u64) {
                    treatment.font_weight = (fw as u16).clamp(100, 900);
                }
                if let Some(role) = tr_obj.get("role").and_then(Value::as_str) {
                    treatment.role = match role {
                        "subtitle" => TextRole::Subtitle,
                        "narration" => TextRole::Narration,
                        _ => TextRole::Graphic,
                    };
                }
                if let Some(ls) = tr_obj.get("letterSpacingPx").and_then(Value::as_f64) {
                    treatment.letter_spacing_px = (ls as f32).clamp(-8.0, 32.0);
                }
                if let Some(lh) = tr_obj.get("lineHeight").and_then(Value::as_f64) {
                    treatment.line_height = (lh as f32).clamp(0.7, 2.5);
                }
                if let Some(mw) = tr_obj.get("maxWidthPercent").and_then(Value::as_f64) {
                    treatment.max_width_percent = (mw as f32).clamp(20.0, 100.0);
                }
                if let Some(wrap) = tr_obj.get("wrap").and_then(Value::as_bool) {
                    treatment.wrap = wrap;
                }
                if let Some(out_val) = tr_obj.get("outline") {
                    treatment.outline = out_val.as_object().map(|o| OutlineStyle {
                        color_hex: o
                            .get("colorHex")
                            .and_then(Value::as_str)
                            .unwrap_or("#000000")
                            .to_owned(),
                        width_px: o
                            .get("widthPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(2.0)
                            .clamp(0.0, 16.0) as f32,
                    });
                }
                if let Some(sh_val) = tr_obj.get("shadow") {
                    treatment.shadow = sh_val.as_object().map(|s| ShadowStyle {
                        color_hex: s
                            .get("colorHex")
                            .and_then(Value::as_str)
                            .unwrap_or("#000000")
                            .to_owned(),
                        blur_px: s
                            .get("blurPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(4.0)
                            .clamp(0.0, 64.0) as f32,
                        offset_x_px: s
                            .get("offsetXPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(2.0)
                            .clamp(-64.0, 64.0) as f32,
                        offset_y_px: s
                            .get("offsetYPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(2.0)
                            .clamp(-64.0, 64.0) as f32,
                    });
                }
                if let Some(bg_val) = tr_obj.get("background") {
                    treatment.background = bg_val.as_object().map(|b| BackgroundStyle {
                        color_hex: b
                            .get("colorHex")
                            .and_then(Value::as_str)
                            .unwrap_or("#1B1E22")
                            .to_owned(),
                        padding_x_px: b
                            .get("paddingXPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(16.0)
                            .clamp(0.0, 160.0) as f32,
                        padding_y_px: b
                            .get("paddingYPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(8.0)
                            .clamp(0.0, 160.0) as f32,
                        radius_px: b
                            .get("radiusPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(8.0)
                            .clamp(0.0, 80.0) as f32,
                    });
                }
                if let Some(fr_val) = tr_obj.get("frame") {
                    treatment.frame = fr_val.as_object().map(|f| FrameStyle {
                        color_hex: f
                            .get("colorHex")
                            .and_then(Value::as_str)
                            .unwrap_or("#FFFFFF")
                            .to_owned(),
                        width_px: f
                            .get("widthPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(2.0)
                            .clamp(0.5, 16.0) as f32,
                        padding_px: f
                            .get("paddingPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(18.0)
                            .clamp(0.0, 160.0) as f32,
                        radius_px: f
                            .get("radiusPx")
                            .and_then(Value::as_f64)
                            .unwrap_or(10.0)
                            .clamp(0.0, 80.0) as f32,
                    });
                }

                composition
                    .text_audio
                    .treatments
                    .retain(|item| item.clip_id != clip_id);
                composition.text_audio.treatments.push(treatment);
            }
        }

        composition.validate()
    })
}

fn parse_variation(raw: &str) -> Result<ClipVisualVariation, String> {
    match raw {
        "FlipHorizontal" => Ok(ClipVisualVariation::FlipHorizontal),
        "ReframeCrop" => Ok(ClipVisualVariation::ReframeCrop),
        "SlowZoom" => Ok(ClipVisualVariation::SlowZoom),
        "SubtleLook" => Ok(ClipVisualVariation::SubtleLook),
        "MuteSourceAudio" => Ok(ClipVisualVariation::MuteSourceAudio),
        other => Err(format!("Variation visuelle inconnue : {other}")),
    }
}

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

pub fn handle_composition_toggle_link(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = params
        .get("clipId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    mutate_composition(project_id, composition_id, |composition| {
        if let Some(single_id) = clip_id
            && clip_ids.len() < 2
        {
            if composition.dissolve_linked_group_for_clip(single_id) {
                return composition.validate();
            }
            return Err(
                "Sélectionne au moins deux clips pour les grouper."
                    .to_owned(),
            );
        }
        if clip_ids.len() >= 2 {
            let all_same_group = clip_ids
                .first()
                .and_then(|first| composition.linked_clip_group(first))
                .is_some_and(|group| {
                    let group_set: HashSet<&str> = group.iter().map(String::as_str).collect();
                    clip_ids.iter().all(|id| group_set.contains(id.as_str()))
                });
            if all_same_group {
                composition.dissolve_linked_groups_for_clips(&clip_ids);
            } else {
                composition.link_clip_group(clip_ids.clone())?;
            }
            return composition.validate();
        }
        Err("Aucun clip sélectionné à grouper ou séparer.".to_owned())
    })
}

pub fn handle_composition_insert_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let reference_track_id = required_str(params, "referenceTrackId")?;
    let above = params.get("above").and_then(Value::as_bool).unwrap_or(true);

    let mut created_track_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let ref_index = composition
            .track_index(reference_track_id)
            .ok_or_else(|| "Piste de référence introuvable.".to_owned())?;
        let new_id = composition
            .add_track()
            .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
        let appended_idx = composition
            .track_index(&new_id)
            .ok_or_else(|| "Nouvelle piste introuvable.".to_owned())?;
        let new_track = composition.tracks.remove(appended_idx);
        let insert_idx = (ref_index + usize::from(!above)).min(composition.tracks.len());
        composition.tracks.insert(insert_idx, new_track);
        created_track_id = new_id;
        composition.validate()
    })?;
    response["createdTrackId"] = json!(created_track_id);
    Ok(response)
}

pub fn handle_composition_duplicate_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let track_id = required_str(params, "trackId")?;
    mutate_composition(project_id, composition_id, |composition| {
        let ref_index = composition
            .track_index(track_id)
            .ok_or_else(|| "Piste introuvable.".to_owned())?;
        let source_name = composition.tracks[ref_index].name.clone();
        let new_track_id = composition
            .add_track()
            .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
        let appended_idx = composition
            .track_index(&new_track_id)
            .ok_or_else(|| "Nouvelle piste introuvable.".to_owned())?;
        let mut new_track = composition.tracks.remove(appended_idx);
        new_track.name = format!("{source_name} (copie)");
        let insert_idx = (ref_index + 1).min(composition.tracks.len());
        composition.tracks.insert(insert_idx, new_track);

        let track_clip_ids: Vec<(String, i64)> = composition
            .video_clips
            .iter()
            .filter(|c| c.track_id == track_id)
            .map(|c| (c.clip_id.clone(), c.start_us))
            .chain(
                composition
                    .image_clips
                    .iter()
                    .filter(|c| c.track_id == track_id)
                    .map(|c| (c.clip_id.clone(), c.start_us)),
            )
            .chain(
                composition
                    .text_clips
                    .iter()
                    .filter(|c| c.track_id == track_id)
                    .map(|c| (c.clip_id.clone(), c.start_us)),
            )
            .chain(
                composition
                    .graphic_clips
                    .iter()
                    .filter(|c| c.track_id == track_id)
                    .map(|c| (c.clip_id.clone(), c.start_us)),
            )
            .chain(
                composition
                    .audio_clips
                    .iter()
                    .filter(|c| c.track_id == track_id)
                    .map(|c| (c.clip_id.clone(), c.start_us)),
            )
            .collect();

        for (cid, start_us) in track_clip_ids {
            let _ = clone_clip_at(composition, &cid, start_us, Some(&new_track_id))?;
        }
        composition.validate()
    })
}

pub fn handle_composition_transfer_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let source_comp_id = required_str(params, "compositionId")?;
    let track_id = required_str(params, "trackId")?;
    let mode = params.get("mode").and_then(Value::as_str).unwrap_or("copy");
    let target_comp_id = params
        .get("targetCompositionId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let existing = store
        .list_compositions(project_id)
        .map_err(|error| ("store_list_failed", error))?;
    let mut source_comp = existing
        .iter()
        .find(|c| c.composition_id == source_comp_id)
        .cloned()
        .ok_or(("not_found", "Chronologie source introuvable.".to_owned()))?;
    let track = source_comp
        .tracks
        .iter()
        .find(|t| t.track_id == track_id)
        .cloned()
        .ok_or(("not_found", "Piste introuvable.".to_owned()))?;
    if mode == "move" && (track.locked || source_comp.tracks.len() <= 1) {
        return Err((
            "track_locked_or_last",
            "Impossible de déplacer une piste verrouillée ou dernière piste.".to_owned(),
        ));
    }

    let mut target_comp = if let Some(tid) = target_comp_id {
        existing
            .iter()
            .find(|c| c.composition_id == tid)
            .cloned()
            .ok_or(("not_found", "Chronologie cible introuvable.".to_owned()))?
    } else {
        let mut number = existing.len() + 1;
        while existing
            .iter()
            .any(|c| c.name == format!("Chronologie {:02}", number))
        {
            number += 1;
        }
        Composition::blank(project_id, &format!("Chronologie {:02}", number))
    };

    let dst_track_id = format!("track-{}", uuid::Uuid::new_v4().simple());
    target_comp.tracks.push(CompositionTrack {
        track_id: dst_track_id.clone(),
        name: track.name.clone(),
        locked: false,
        visible: track.visible,
        muted: track.muted,
    });

    let mut asset_remap: HashMap<String, String> = HashMap::new();
    let ensure_asset = |src: &Composition, dst: &mut Composition, asset_id: &str| -> String {
        if let Some(existing_asset) = src.asset(asset_id) {
            if let Some(found) = dst
                .assets
                .iter()
                .find(|a| a.sha256 == existing_asset.sha256 && a.kind == existing_asset.kind)
            {
                return found.asset_id.clone();
            }
            let mut cloned_asset = existing_asset.clone();
            cloned_asset.asset_id = format!("asset-{}", uuid::Uuid::new_v4().simple());
            let new_aid = cloned_asset.asset_id.clone();
            dst.assets.push(cloned_asset);
            return new_aid;
        }
        asset_id.to_owned()
    };

    for v in source_comp.video_clips.iter().filter(|c| c.track_id == track_id) {
        let aid = asset_remap
            .entry(v.asset_id.clone())
            .or_insert_with(|| ensure_asset(&source_comp, &mut target_comp, &v.asset_id))
            .clone();
        let mut cloned = v.clone();
        let new_cid = format!("clip-{}", uuid::Uuid::new_v4().simple());
        cloned.clip_id = new_cid.clone();
        cloned.track_id = dst_track_id.clone();
        cloned.asset_id = aid;
        if let Some(mut recipe) = source_comp.motion_craft_recipes.get(&v.clip_id).cloned() {
            recipe.linked_sfx_clip_ids.clear();
            target_comp.motion_craft_recipes.insert(new_cid, recipe);
        }
        target_comp.video_clips.push(cloned);
    }
    for im in source_comp.image_clips.iter().filter(|c| c.track_id == track_id) {
        let aid = asset_remap
            .entry(im.asset_id.clone())
            .or_insert_with(|| ensure_asset(&source_comp, &mut target_comp, &im.asset_id))
            .clone();
        let mut cloned = im.clone();
        cloned.clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
        cloned.track_id = dst_track_id.clone();
        cloned.asset_id = aid;
        cloned.design_frame_id = None;
        target_comp.image_clips.push(cloned);
    }
    for tx in source_comp.text_clips.iter().filter(|c| c.track_id == track_id) {
        let mut cloned = tx.clone();
        cloned.clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
        cloned.track_id = dst_track_id.clone();
        target_comp.text_clips.push(cloned);
    }
    for gr in source_comp.graphic_clips.iter().filter(|c| c.track_id == track_id) {
        let mut cloned = gr.clone();
        cloned.clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
        cloned.track_id = dst_track_id.clone();
        target_comp.graphic_clips.push(cloned);
    }
    for au in source_comp.audio_clips.iter().filter(|c| c.track_id == track_id) {
        let aid = asset_remap
            .entry(au.asset_id.clone())
            .or_insert_with(|| ensure_asset(&source_comp, &mut target_comp, &au.asset_id))
            .clone();
        let mut cloned = au.clone();
        cloned.clip_id = format!("clip-{}", uuid::Uuid::new_v4().simple());
        cloned.track_id = dst_track_id.clone();
        cloned.asset_id = aid;
        target_comp.audio_clips.push(cloned);
    }

    target_comp
        .validate()
        .map_err(|error| ("validation_failed", error))?;
    let saved_target = store
        .save_composition(&target_comp)
        .map_err(|error| ("save_failed", error))?;

    let saved_source = if mode == "move" {
        source_comp
            .apply_timeline_edit(&TimelineEdit::DeleteTrack {
                track_id: track_id.to_owned(),
            })
            .map_err(|error| ("delete_track_failed", error))?;
        store
            .save_composition(&source_comp)
            .map_err(|error| ("save_failed", error))?
    } else {
        source_comp
    };

    Ok(json!({
        "composition": saved_source,
        "targetComposition": saved_target,
    }))
}

pub fn handle_composition_rename_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let track_id = required_str(params, "trackId")?;
    let name = required_str(params, "name")?;
    mutate_composition(project_id, composition_id, |composition| {
        composition.apply_timeline_edit(&TimelineEdit::RenameTrack {
            track_id: track_id.to_owned(),
            name: name.to_owned(),
        })?;
        Ok(())
    })
}

pub fn handle_composition_move_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let track_id = required_str(params, "trackId")?;
    let index = params
        .get("index")
        .and_then(Value::as_u64)
        .ok_or(("invalid_params", "Paramètre index requis.".to_owned()))? as usize;
    mutate_composition(project_id, composition_id, |composition| {
        composition.apply_timeline_edit(&TimelineEdit::MoveTrack {
            track_id: track_id.to_owned(),
            index,
        })?;
        Ok(())
    })
}

pub fn handle_composition_delete_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let track_id = required_str(params, "trackId")?;
    mutate_composition(project_id, composition_id, |composition| {
        composition.apply_timeline_edit(&TimelineEdit::DeleteTrack {
            track_id: track_id.to_owned(),
        })?;
        Ok(())
    })
}

pub fn handle_composition_duplicate(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let existing = store
        .list_compositions(project_id)
        .map_err(|error| ("store_list_failed", error))?;
    let mut duplicated = existing
        .iter()
        .find(|c| c.composition_id == composition_id)
        .cloned()
        .ok_or(("not_found", "Chronologie introuvable.".to_owned()))?;

    let mut number = existing.len() + 1;
    while existing
        .iter()
        .any(|c| c.name == format!("Chronologie {:02}", number))
    {
        number += 1;
    }
    duplicated.composition_id = uuid::Uuid::new_v4().to_string();
    duplicated.revision = 0;
    duplicated.name = format!("Chronologie {:02}", number);
    for clip in &mut duplicated.image_clips {
        clip.design_frame_id = None;
    }
    let saved = store
        .save_composition(&duplicated)
        .map_err(|error| ("composition_save_failed", error))?;
    Ok(json!({ "composition": saved }))
}

pub fn handle_composition_pin(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let ordered_ids = store
        .pin_composition_id(project_id, composition_id)
        .map_err(|error| ("order_save_failed", error))?;
    Ok(json!({ "compositionIds": ordered_ids, "primaryCompositionId": ordered_ids.first() }))
}

pub fn handle_composition_reorder(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let ordered_ids: Vec<String> = params
        .get("compositionIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if ordered_ids.is_empty() {
        return Err(("invalid_params", "Paramètre compositionIds requis.".to_owned()));
    }
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let reordered_ids = store
        .reorder_composition_ids(project_id, &ordered_ids)
        .map_err(|error| ("order_save_failed", error))?;
    Ok(json!({ "compositionIds": reordered_ids, "primaryCompositionId": reordered_ids.first() }))
}

pub fn handle_composition_replace_asset(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let pid = params
        .get("projectId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(project_id);
    let composition_id = required_str(params, "compositionId")?;
    let asset_id = required_str(params, "assetId")?;
    let source_path = required_str(params, "sourcePath")?;
    let expected_revision = params.get("expectedRevision").and_then(|v| v.as_u64());
    let expected_sha256 = params.get("expectedSha256").and_then(|v| v.as_str());

    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let report = crate::editing_studio::replace_composition_asset_from_store(
        &mut store,
        pid,
        composition_id,
        expected_revision,
        asset_id,
        std::path::Path::new(source_path),
        expected_sha256,
    )
    .map_err(|error| ("replace_asset_failed", error))?;
    let composition = store
        .list_compositions(pid)
        .map_err(|error| ("store_list_failed", error))?
        .into_iter()
        .find(|c| c.composition_id == composition_id);
    Ok(json!({ "report": report, "composition": composition }))
}

pub fn handle_composition_sync_assets(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let pid = params
        .get("projectId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(project_id);
    let composition_id = required_str(params, "compositionId")?;
    let expected_revision = params.get("expectedRevision").and_then(|v| v.as_u64());
    let match_by_name = params
        .get("matchByName")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let dry_run = params
        .get("dryRun")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let report = crate::editing_studio::sync_composition_assets_from_store(
        &mut store,
        pid,
        composition_id,
        expected_revision,
        match_by_name,
        dry_run,
    )
    .map_err(|error| ("sync_assets_failed", error))?;
    let composition = if !dry_run && report.updated_count > 0 {
        store
            .list_compositions(pid)
            .map_err(|error| ("store_list_failed", error))?
            .into_iter()
            .find(|c| c.composition_id == composition_id)
    } else {
        None
    };
    Ok(json!({ "report": report, "composition": composition }))
}

pub fn handle_preview_capture(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let pid = params
        .get("projectId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(project_id)
        .to_owned();
    let composition_id = required_str(params, "compositionId")?.to_owned();
    let timecode_sec = params.get("timecodeSec").and_then(|v| v.as_f64());
    let contact_sheet_count = params
        .get("contactSheetCount")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize);
    let width = params
        .get("width")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);
    let output_path = params
        .get("outputPath")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(std::path::PathBuf::from);
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let report = crate::editing_studio::capture_composition_preview_from_store(
        &store,
        &crate::editing_studio::PreviewCaptureOptions {
            project_id: pid,
            composition_id,
            timecode_sec,
            contact_sheet_count,
            width,
            output_path,
            start_sec: None,
            end_sec: None,
        },
    )
    .map_err(|error| ("preview_capture_failed", error))?;
    Ok(json!({ "report": report }))
}

pub fn handle_composition_paste_track(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let source_track_id = required_str(params, "sourceTrackId")?;
    let target_track_id = params
        .get("targetTrackId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mode = params
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("duplicate_preserve");
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .map(|v| v.max(0));

    mutate_composition(project_id, composition_id, |composition| {
        apply_paste_track(composition, source_track_id, target_track_id, mode, playhead_us)
    })
}

pub(crate) fn apply_paste_track(
    composition: &mut Composition,
    source_track_id: &str,
    target_track_id: Option<&str>,
    mode: &str,
    playhead_us: Option<i64>,
) -> Result<(), String> {
    match mode {
        "merge" => {
            let target = target_track_id
                .ok_or_else(|| "Piste cible requise pour fusionner.".to_owned())?;
            composition.apply_timeline_edit(&TimelineEdit::CopyTrackToTrack {
                source_track_id: source_track_id.to_owned(),
                target_track_id: target.to_owned(),
                paste_timing: Some(TrackPasteTimingInput::PreserveOriginalTimecodes),
                playhead_us,
            })?;
            Ok(())
        }
        "duplicate_playhead" => {
            composition.apply_timeline_edit(&TimelineEdit::DuplicateTrack {
                track_id: source_track_id.to_owned(),
                new_track_id: None,
                insert_after_track_id: target_track_id.map(str::to_owned),
                paste_timing: Some(TrackPasteTimingInput::AtPlayhead),
                playhead_us,
            })?;
            Ok(())
        }
        _ => {
            composition.apply_timeline_edit(&TimelineEdit::DuplicateTrack {
                track_id: source_track_id.to_owned(),
                new_track_id: None,
                insert_after_track_id: target_track_id.map(str::to_owned),
                paste_timing: Some(TrackPasteTimingInput::PreserveOriginalTimecodes),
                playhead_us,
            })?;
            Ok(())
        }
    }
}

pub fn handle_composition_extract_audio(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let mut created_audio_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let target_track_id = composition
            .add_track()
            .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
        let audio_clip_id = format!("audio-{}", uuid::Uuid::new_v4().simple());
        composition.apply_timeline_edit(&TimelineEdit::ExtractVideoAudio {
            video_clip_id: clip_id.to_owned(),
            audio_clip_id: audio_clip_id.clone(),
            target_track_id,
        })?;
        created_audio_id = audio_clip_id;
        Ok(())
    })?;
    response["createdClipId"] = json!(created_audio_id);
    Ok(response)
}

fn parse_share_targets(
    params: &Value,
) -> Result<Vec<crate::editing_studio::TimelineShareTarget>, String> {
    let Some(raw_targets) = params.get("targets") else {
        return Ok(Vec::new());
    };
    let items = raw_targets
        .as_array()
        .ok_or_else(|| "Le paramètre targets doit être un tableau.".to_owned())?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let kind = item
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| "Chaque cible de partage doit préciser kind.".to_owned())?;
        match kind {
            "range" => {
                let start_us = item
                    .get("startUs")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| "Passage invalide : startUs manquant.".to_owned())?;
                let end_us = item
                    .get("endUs")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| "Passage invalide : endUs manquant.".to_owned())?;
                let track_ids = item
                    .get("trackIds")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .filter(|ids| !ids.is_empty());
                out.push(crate::editing_studio::TimelineShareTarget::Range {
                    start_us,
                    end_us,
                    track_ids,
                });
            }
            "clip" => {
                let clip_id = item
                    .get("clipId")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "Clip de partage invalide : clipId manquant.".to_owned())?;
                out.push(crate::editing_studio::TimelineShareTarget::Clip {
                    clip_id: clip_id.to_owned(),
                });
            }
            other => return Err(format!("Type de cible de partage inconnu : {other}")),
        }
    }
    Ok(out)
}

pub fn handle_composition_share_selection(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let targets = parse_share_targets(params).map_err(|msg| ("invalid_params", msg))?;
    let project_title = params
        .get("projectTitle")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Montage");
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let dirty = params.get("dirty").and_then(Value::as_bool).unwrap_or(false);
    let fallback_clip_id = params
        .get("fallbackClipId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let composition = StudioStore::open()
        .map_err(|err| ("studio_store", err))?
        .list_compositions(project_id)
        .map_err(|err| ("studio_store", err))?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| {
            (
                "not_found",
                format!("Composition {composition_id} introuvable."),
            )
        })?;
    let receipt = crate::services::context_share::share_composition_selection_sync(
        project_title,
        &composition,
        targets,
        dirty,
        playhead_us,
        fallback_clip_id,
    )
    .map_err(|msg| ("share_selection", msg))?;
    Ok(json!({
        "folder": receipt.folder.display().to_string(),
        "manifestPath": receipt.manifest_path.display().to_string(),
        "summaryPath": receipt.summary_path.display().to_string(),
        "clipboardText": receipt.clipboard_text,
        "targetLabel": receipt.target_label,
    }))
}

#[cfg(test)]
mod tests {
    use super::{MoveClipsRequest, apply_delete_side, apply_move_clips, duplicate_single_clip};
    use crate::editing_studio::{
        Composition, CompositionAsset, CompositionAssetKind, MediaFitMode, TextAlignment, TextClip,
        VideoClip,
    };
    use serde_json::json;

    fn sample_comp_with_text() -> Composition {
        let mut comp = Composition::blank("proj-test", "Montage test");
        comp.text_clips.push(TextClip {
            clip_id: "text-1".into(),
            track_id: comp.tracks[0].track_id.clone(),
            start_us: 0,
            duration_us: 4_000_000,
            text: "Bonjour".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        comp
    }

    #[test]
    fn delete_left_side_splits_and_ripples_main_track() {
        let mut comp = sample_comp_with_text();
        let kept_id = apply_delete_side(&mut comp, "text-1", 1_500_000, true, true)
            .expect("delete left succeeds");
        assert_ne!(kept_id, "text-1");
        assert_eq!(comp.text_clips.len(), 1);
        assert_eq!(comp.text_clips[0].clip_id, kept_id);
        assert_eq!(comp.text_clips[0].start_us, 0);
        assert_eq!(comp.text_clips[0].duration_us, 2_500_000);
    }

    #[test]
    fn delete_right_side_keeps_prefix() {
        let mut comp = sample_comp_with_text();
        let kept_id = apply_delete_side(&mut comp, "text-1", 1_500_000, false, true)
            .expect("delete right succeeds");
        assert_eq!(kept_id, "text-1");
        assert_eq!(comp.text_clips.len(), 1);
        assert_eq!(comp.text_clips[0].start_us, 0);
        assert_eq!(comp.text_clips[0].duration_us, 1_500_000);
    }

    #[test]
    fn duplicate_single_clip_appends_contiguous_copy() {
        let mut comp = sample_comp_with_text();
        let dup_id = duplicate_single_clip(&mut comp, "text-1").expect("duplicate succeeds");
        assert_eq!(comp.text_clips.len(), 2);
        let copy = comp
            .text_clips
            .iter()
            .find(|c| c.clip_id == dup_id)
            .expect("copy exists");
        assert_eq!(copy.start_us, 4_000_000);
        assert_eq!(copy.duration_us, 4_000_000);
    }

    #[test]
    fn move_clips_moves_linked_group_atomically() {
        let mut comp = sample_comp_with_text();
        let second_track = comp.add_track().expect("second track");
        comp.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: second_track,
            start_us: 1_000_000,
            duration_us: 2_000_000,
            text: "Lié".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        comp.link_clip_group(vec!["text-1".into(), "text-2".into()])
            .expect("link group");
        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-1".into()],
                delta_us: 2_000_000,
                anchor_clip_id: Some("text-1".into()),
                target_track_id: None,
                create_track_on_drop: false,
                insert_track_at_index: None,
                main_track_magnet: false,
            },
        )
        .expect("linked move succeeds");
        assert_eq!(comp.text_clips[0].start_us, 2_000_000);
        assert_eq!(comp.text_clips[1].start_us, 3_000_000);
    }

    #[test]
    fn move_clips_auto_stacks_when_target_track_overlaps() {
        let mut comp = sample_comp_with_text();
        let track0 = comp.tracks[0].track_id.clone();
        comp.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: track0.clone(),
            start_us: 5_000_000,
            duration_us: 2_000_000,
            text: "Autre".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        let tracks_before = comp.tracks.len();
        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-2".into()],
                delta_us: -4_000_000,
                anchor_clip_id: Some("text-2".into()),
                target_track_id: Some(track0.clone()),
                create_track_on_drop: false,
                insert_track_at_index: None,
                main_track_magnet: false,
            },
        )
        .expect("auto-stack move succeeds");
        assert!(comp.tracks.len() > tracks_before);
        assert_ne!(comp.text_clips[1].track_id, track0);
        assert_eq!(comp.text_clips[1].start_us, 1_000_000);
    }

    #[test]
    fn move_clips_compacts_main_track_when_magnet_enabled() {
        let mut comp = sample_comp_with_text();
        let track0 = comp.tracks[0].track_id.clone();
        comp.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: track0,
            start_us: 4_000_000,
            duration_us: 2_000_000,
            text: "Deux".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-2".into()],
                delta_us: 3_000_000,
                anchor_clip_id: Some("text-2".into()),
                target_track_id: None,
                create_track_on_drop: false,
                insert_track_at_index: None,
                main_track_magnet: true,
            },
        )
        .expect("magnet compact succeeds");
        assert_eq!(comp.text_clips[0].start_us, 0);
        assert_eq!(comp.text_clips[1].start_us, 4_000_000);
    }

    #[test]
    fn move_clips_insert_track_at_index_zero_creates_top_track() {
        let mut comp = sample_comp_with_text();
        let orig_track0 = comp.tracks[0].track_id.clone();
        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-1".into()],
                delta_us: 1_000_000,
                anchor_clip_id: Some("text-1".into()),
                target_track_id: None,
                create_track_on_drop: false,
                insert_track_at_index: Some(0),
                main_track_magnet: false,
            },
        )
        .expect("insert track at index 0 succeeds");
        assert_eq!(comp.tracks.len(), 2);
        assert_ne!(comp.tracks[0].track_id, orig_track0);
        assert_eq!(comp.tracks[1].track_id, orig_track0);
        assert_eq!(comp.text_clips[0].track_id, comp.tracks[0].track_id);
        assert_eq!(comp.text_clips[0].start_us, 1_000_000);
    }

    #[test]
    fn move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time() {
        let mut comp = sample_comp_with_text();
        let orig_track0 = comp.tracks[0].track_id.clone();
        comp.text_clips[0].start_us = 36_000_000;
        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-1".into()],
                delta_us: 0,
                anchor_clip_id: Some("text-1".into()),
                target_track_id: None,
                create_track_on_drop: false,
                insert_track_at_index: Some(0),
                main_track_magnet: true,
            },
        )
        .expect("insert track at index 0 with magnet preserves timestamp");
        assert_eq!(comp.tracks.len(), 2);
        assert_ne!(comp.tracks[0].track_id, orig_track0);
        assert_eq!(comp.text_clips[0].track_id, comp.tracks[0].track_id);
        assert_eq!(comp.text_clips[0].start_us, 36_000_000);
    }

    #[test]
    fn move_clips_text_dropped_on_audio_track_zero_auto_stacks_above_never_bounces_back() {
        let mut comp = sample_comp_with_text();
        let track0 = comp.tracks[0].track_id.clone();
        let _track1 = comp.add_track().expect("track1");
        let track2 = comp.add_track().expect("track2");

        comp.assets.push(crate::editing_studio::CompositionAsset {
            asset_id: "asset-audio".into(),
            kind: crate::editing_studio::CompositionAssetKind::Audio,
            name: "audio.wav".into(),
            path: "audio.wav".into(),
            sha256: "0".repeat(64),
            duration_us: 10_000_000,
            width: 0,
            height: 0,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.audio_clips.push(crate::editing_studio::AudioClip {
            clip_id: "audio-1".into(),
            asset_id: "asset-audio".into(),
            track_id: track0.clone(),
            kind: crate::editing_studio::AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 10_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        comp.text_clips[0].clip_id = "text-main".into();
        comp.text_clips[0].track_id = track2.clone();
        comp.text_clips[0].start_us = 2_000_000;
        comp.text_clips[0].duration_us = 3_000_000;
        comp.text_clips[0].text = "TITRE PRINCIPAL".into();

        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-main".into()],
                delta_us: 0,
                anchor_clip_id: Some("text-main".into()),
                target_track_id: Some(track0.clone()),
                create_track_on_drop: false,
                insert_track_at_index: None,
                main_track_magnet: true,
            },
        )
        .expect("text dropped on audio track0 auto-stacks above");

        assert_eq!(comp.tracks.len(), 4);
        assert_eq!(comp.tracks[1].track_id, track0);
        assert_eq!(comp.audio_clips[0].track_id, track0);
        assert_eq!(comp.audio_clips[0].start_us, 0);
        assert_eq!(comp.text_clips[0].track_id, comp.tracks[0].track_id);
        assert_ne!(comp.text_clips[0].track_id, track2);
        assert_eq!(comp.text_clips[0].start_us, 2_000_000);
    }

    #[test]
    fn move_clips_overlapping_visual_track_stacks_above_instead_of_origin() {
        let mut comp = sample_comp_with_text();
        let track0 = comp.tracks[0].track_id.clone();
        let track1 = comp.add_track().expect("track1");
        let track2 = comp.add_track().expect("track2");

        // Placer text-1 sur track1 à 0..3s
        comp.text_clips[0].track_id = track1.clone();
        // Placer text-2 sur track2 à 1..4s
        comp.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: track2.clone(),
            start_us: 1_000_000,
            duration_us: 3_000_000,
            text: "Deux".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        // Occuper aussi track0 à 0..5s pour forcer la création d'une piste au-dessus de track1
        comp.text_clips.push(TextClip {
            clip_id: "text-0".into(),
            track_id: track0.clone(),
            start_us: 0,
            duration_us: 5_000_000,
            text: "Zero".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });

        apply_move_clips(
            &mut comp,
            &MoveClipsRequest {
                clip_ids: vec!["text-2".into()],
                delta_us: 0,
                anchor_clip_id: Some("text-2".into()),
                target_track_id: Some(track1.clone()),
                create_track_on_drop: false,
                insert_track_at_index: None,
                main_track_magnet: false,
            },
        )
        .expect("overlapping visual track stacks above");

        assert_eq!(comp.tracks.len(), 4);
        assert_ne!(comp.text_clips[1].track_id, track2);
        assert_ne!(comp.text_clips[1].track_id, track1);
        assert_eq!(comp.text_clips[1].track_id, comp.tracks[1].track_id);
        assert_eq!(comp.tracks[2].track_id, track1);
    }

    #[test]
    fn paste_track_duplicates_at_playhead_and_merges() {
        let mut comp = sample_comp_with_text();
        let track0 = comp.tracks[0].track_id.clone();
        super::apply_paste_track(
            &mut comp,
            &track0,
            Some(&track0),
            "duplicate_playhead",
            Some(5_000_000),
        )
        .expect("paste duplicate at playhead succeeds");
        assert_eq!(comp.tracks.len(), 2);
        assert_eq!(comp.text_clips.len(), 2);
        assert!(comp.text_clips.iter().any(|c| c.start_us == 5_000_000));
    }

    #[test]
    fn parse_share_targets_parses_ranges_and_clips() {
        let params = serde_json::json!({
            "targets": [
                {
                    "kind": "range",
                    "startUs": 1_000_000,
                    "endUs": 3_500_000,
                    "trackIds": ["track-1", ""]
                },
                {
                    "kind": "clip",
                    "clipId": "clip-42"
                }
            ]
        });
        let targets = super::parse_share_targets(&params).expect("valid targets");
        assert_eq!(
            targets,
            vec![
                crate::editing_studio::TimelineShareTarget::Range {
                    start_us: 1_000_000,
                    end_us: 3_500_000,
                    track_ids: Some(vec!["track-1".into()]),
                },
                crate::editing_studio::TimelineShareTarget::Clip {
                    clip_id: "clip-42".into(),
                },
            ]
        );
    }

    #[test]
    fn set_keyframes_batch_updates_multiple_properties_atomically() {
        let mut comp = sample_comp_with_text();
        let batch = serde_json::json!([
            { "property": "PositionX", "frame": 12, "value": 120.0, "interpolation": "Linear" },
            { "property": "PositionY", "frame": 12, "value": -45.0, "interpolation": "Linear" },
            { "property": "ScaleX", "frame": 12, "value": 1.25, "interpolation": "Linear" },
            { "property": "ScaleY", "frame": 12, "value": 1.25, "interpolation": "Linear" },
            { "property": "RotationDegrees", "frame": 12, "value": 15.0, "interpolation": "Linear" }
        ]);
        for item in batch.as_array().expect("array") {
            let kf_obj = item.as_object().expect("object");
            super::apply_set_keyframe_object(&mut comp, "text-1", kf_obj).expect("apply keyframe");
        }
        assert!(comp.validate().is_ok());
        for prop in [
            crate::editing_studio::AnimationProperty::PositionX,
            crate::editing_studio::AnimationProperty::PositionY,
            crate::editing_studio::AnimationProperty::ScaleX,
            crate::editing_studio::AnimationProperty::ScaleY,
            crate::editing_studio::AnimationProperty::RotationDegrees,
        ] {
            let found = comp
                .keyframes
                .iter()
                .any(|k| k.clip_id == "text-1" && k.property == prop && k.frame == 12);
            assert!(found, "missing keyframe for {:?}", prop);
        }
    }

    #[test]
    fn set_keyframes_batch_accepts_snake_case_and_replaces_existing_frame() {
        let mut comp = sample_comp_with_text();
        let first_batch = serde_json::json!([
            { "property": "ScaleX", "frame": 6, "value": 1.1, "interpolation": "linear" },
            { "property": "scale_y", "frame": 6, "value": 1.2, "interpolation": "hold" },
            { "property": "position_x", "frame": 6, "value": 40.0, "interpolation": "Linear" }
        ]);
        for item in first_batch.as_array().expect("array") {
            super::apply_set_keyframe_object(&mut comp, "text-1", item.as_object().expect("obj"))
                .expect("first batch");
        }
        let second_batch = serde_json::json!([
            { "property": "scale_x", "frame": 6, "value": 1.5, "interpolation": "Linear" },
            { "property": "ScaleY", "frame": 6, "value": 1.5, "interpolation": "cubic_bezier", "x1": 0.2, "y1": 0.0, "x2": 0.8, "y2": 1.0 }
        ]);
        for item in second_batch.as_array().expect("array") {
            super::apply_set_keyframe_object(&mut comp, "text-1", item.as_object().expect("obj"))
                .expect("second batch");
        }
        assert!(comp.validate().is_ok());
        assert_eq!(comp.keyframes.len(), 3);
        let sx = comp
            .keyframes
            .iter()
            .find(|k| k.property == crate::editing_studio::AnimationProperty::ScaleX && k.frame == 6)
            .expect("scale_x");
        assert!((sx.value - 1.5).abs() < 1e-6);
    }

    #[test]
    fn reset_transformations_succeeds_on_image_clip_and_clears_all_keyframes() {
        let mut comp = sample_comp_with_text();
        comp.tracks.push(crate::editing_studio::CompositionTrack {
            track_id: "track-video".to_owned(),
            name: "Video".to_owned(),
            muted: false,
            locked: false,
            visible: true,
        });
        comp.image_clips.push(crate::editing_studio::ImageClip {
            clip_id: "img-1".to_owned(),
            track_id: "track-video".to_owned(),
            asset_id: "asset-img-1".to_owned(),
            start_us: 0,
            duration_us: 2_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        for frame in [0_u32, 15_u32] {
            for prop in ["ScaleX", "ScaleY", "PositionX", "PositionY", "RotationDegrees"] {
                let obj = serde_json::json!({
                    "property": prop,
                    "frame": frame,
                    "value": if prop.starts_with("Scale") { 1.4 } else { 25.0 },
                    "interpolation": "Linear"
                });
                super::apply_set_keyframe_object(&mut comp, "img-1", obj.as_object().expect("obj"))
                    .expect("set keyframe");
            }
        }
        assert_eq!(comp.keyframes.len(), 10);
        super::apply_reset_transformations(&mut comp, "img-1").expect("reset transformations");
        assert!(comp.keyframes.is_empty());
    }

    #[test]
    fn apply_delete_clips_removes_metadata_and_transitions_atomically() {
        let mut comp = sample_comp_with_text();
        comp.text_clips.push(crate::editing_studio::TextClip {
            clip_id: "text-2".to_owned(),
            track_id: "track-1".to_owned(),
            start_us: 2_500_000,
            duration_us: 2_000_000,
            text: "Deux".to_owned(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".to_owned(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        comp.clip_transitions
            .push(crate::editing_studio::visual_fx_ir::ClipTransition {
                transition_id: "tr-1".to_owned(),
                from_clip_id: "text-1".to_owned(),
                to_clip_id: "text-2".to_owned(),
                track_id: "track-1".to_owned(),
                kind: crate::editing_studio::visual_fx_ir::TransitionKind::CrossDissolve,
                duration_us: 500_000,
            });
        let deleted = super::apply_delete_clips(
            &mut comp,
            &["text-1".to_owned(), "text-2".to_owned(), "text-1".to_owned()],
            false,
        )
        .expect("batch delete");
        assert_eq!(deleted, 2);
        assert!(comp.text_clips.is_empty());
        assert!(comp.clip_transitions.is_empty());
    }

    #[test]
    fn apply_delete_clips_ripple_processes_right_to_left() {
        let mut comp = sample_comp_with_text();
        comp.text_clips[0].duration_us = 2_000_000;
        comp.text_clips.push(crate::editing_studio::TextClip {
            clip_id: "text-2".to_owned(),
            track_id: "track-1".to_owned(),
            start_us: 2_000_000,
            duration_us: 1_000_000,
            text: "Deux".to_owned(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".to_owned(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        comp.text_clips.push(crate::editing_studio::TextClip {
            clip_id: "text-3".to_owned(),
            track_id: "track-1".to_owned(),
            start_us: 3_000_000,
            duration_us: 1_000_000,
            text: "Trois".to_owned(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".to_owned(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        let deleted = super::apply_delete_clips(
            &mut comp,
            &["text-1".to_owned(), "text-2".to_owned()],
            true,
        )
        .expect("ripple batch delete");
        assert_eq!(deleted, 2);
        assert_eq!(comp.text_clips.len(), 1);
        assert_eq!(comp.text_clips[0].clip_id, "text-3");
        assert_eq!(comp.text_clips[0].start_us, 0);
    }

    #[test]
    fn apply_delete_clips_deletes_linked_group_members_together() {
        let mut comp = sample_comp_with_text();
        let second_track = comp.add_track().expect("second track");
        comp.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: second_track,
            start_us: 500_000,
            duration_us: 2_000_000,
            text: "Lié".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 60.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        comp.link_clip_group(vec!["text-1".into(), "text-2".into()])
            .expect("link");
        let deleted = super::apply_delete_clips(&mut comp, &["text-1".to_owned()], false)
            .expect("group delete");
        assert_eq!(deleted, 2);
        assert!(comp.text_clips.is_empty());
        assert!(comp.linked_clip_groups.is_empty());
    }

    fn comp_with_live_scene_and_broll() -> Composition {
        let mut comp = Composition::blank("proj_ops_ls", "Ops LiveScene");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(CompositionAsset {
            asset_id: "vid-ls".into(),
            kind: CompositionAssetKind::Video,
            name: "scene.mp4".into(),
            path: "C:/fixture/scene.mp4".into(),
            sha256: "0".repeat(64),
            duration_us: 4_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.assets.push(CompositionAsset {
            asset_id: "vid-broll".into(),
            kind: CompositionAssetKind::Video,
            name: "broll.mp4".into(),
            path: "C:/fixture/broll.mp4".into(),
            sha256: "1".repeat(64),
            duration_us: 4_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "ls-1".into(),
            asset_id: "vid-ls".into(),
            track_id: track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 4_000_000,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "broll-1".into(),
            asset_id: "vid-broll".into(),
            track_id,
            start_us: 4_000_000,
            source_in_us: 0,
            duration_us: 4_000_000,
        });
        let recipe = serde_json::from_value(json!({
            "component": "clean_typo_punch",
            "durationSec": 4.0,
            "fps": 30,
            "aspectRatio": "16:9",
            "width": 1920,
            "height": 1080,
            "params": { "lines": ["Live"] },
            "linkedSfxClipIds": ["sfx-1"],
            "cacheKey": "abc"
        }))
        .unwrap();
        comp.motion_craft_recipes.insert("ls-1".into(), recipe);
        comp.video_fit_modes
            .insert("ls-1".into(), MediaFitMode::Cover);
        comp
    }

    #[test]
    fn paste_attributes_does_not_copy_live_scene_recipe() {
        let mut comp = comp_with_live_scene_and_broll();
        super::copy_clip_metadata(&mut comp, "ls-1", "broll-1");
        assert!(comp.motion_craft_recipes.contains_key("ls-1"));
        assert!(!comp.motion_craft_recipes.contains_key("broll-1"));
        assert_eq!(
            comp.video_fit_modes.get("broll-1"),
            Some(&MediaFitMode::Cover)
        );
    }

    #[test]
    fn duplicate_single_clip_keeps_recipe_and_clears_linked_sfx() {
        let mut comp = comp_with_live_scene_and_broll();
        let dup_id = duplicate_single_clip(&mut comp, "ls-1").expect("duplicate live scene");
        assert_eq!(
            comp.motion_craft_recipes["ls-1"].linked_sfx_clip_ids,
            vec!["sfx-1".to_owned()]
        );
        assert!(comp.motion_craft_recipes.contains_key(&dup_id));
        assert!(
            comp.motion_craft_recipes[&dup_id]
                .linked_sfx_clip_ids
                .is_empty()
        );
    }
}
