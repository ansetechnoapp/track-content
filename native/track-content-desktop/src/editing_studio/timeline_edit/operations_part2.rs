fn reflow_sequence_after_clip_edit(
    original: &Composition,
    candidate: &mut Composition,
    clip_id: &str,
) -> Result<(), String> {
    let Some(sequence_index) = candidate
        .sequences
        .iter()
        .position(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
    else {
        return Ok(());
    };
    let members = candidate.sequences[sequence_index].clip_ids.clone();
    let anchor_start_us = members
        .first()
        .and_then(|member| candidate.clip_timing_on_track(member))
        .map(|(start_us, _, _)| start_us)
        .ok_or("La séquence est vide et ne peut pas être recalculée.")?;
    reflow_sequence(
        original,
        candidate,
        sequence_index,
        members,
        anchor_start_us,
    )
}

fn linked_clip_group_is_sequence_attached(composition: &Composition, clip_id: &str) -> bool {
    composition.linked_clip_group(clip_id).is_some_and(|group| {
        group.iter().any(|member| {
            composition
                .sequences
                .iter()
                .any(|sequence| sequence.clip_ids.iter().any(|clip| clip == member))
        })
    })
}

fn set_clip_start_us(
    composition: &mut Composition,
    clip_id: &str,
    start_us: i64,
) -> Result<(), String> {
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
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .quiz_clips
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
    Err("Le clip à déplacer est absent de la composition.".into())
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
        .or_else(|| {
            composition
                .quiz_clips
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
                .graphic_clips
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

pub(super) fn mark_text_audio_passages_for_timeline_changes(
    composition: &mut Composition,
    changed_clip_ids: &HashSet<String>,
) {
    if changed_clip_ids.is_empty() {
        return;
    }
    for passage in &mut composition.text_audio.passages {
        let changed_for_passage = passage
            .linked_clip_ids
            .iter()
            .chain(passage.source_clip_ids.iter())
            .filter(|clip_id| changed_clip_ids.contains(*clip_id))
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

fn prune_video_playback_rates(composition: &mut Composition) {
    let clip_ids = composition
        .video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .collect::<std::collections::HashSet<_>>();
    composition
        .video_playback_rates
        .retain(|clip_id, _| clip_ids.contains(clip_id));
    composition
        .video_fit_modes
        .retain(|clip_id, _| clip_ids.contains(clip_id));
    composition
        .source_audio_muted_clip_ids
        .retain(|clip_id| clip_ids.contains(clip_id));
    composition
        .clip_visual_variations
        .retain(|clip_id, _| clip_ids.contains(clip_id));
    let visual_clip_ids = composition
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
                .quiz_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .collect::<std::collections::HashSet<_>>();
    composition
        .visual_fit_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    composition
        .canvas_background_modes
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    composition
        .canvas_background_colors
        .retain(|clip_id, _| visual_clip_ids.contains(clip_id));
    let mut all_visual_clip_ids = visual_clip_ids;
    all_visual_clip_ids.extend(
        composition
            .text_clips
            .iter()
            .map(|clip| clip.clip_id.clone()),
    );
    all_visual_clip_ids.extend(
        composition
            .graphic_clips
            .iter()
            .map(|clip| clip.clip_id.clone()),
    );
    composition
        .clip_effects
        .retain(|clip_id, _| all_visual_clip_ids.contains(clip_id));
    composition
        .clip_blend_modes
        .retain(|clip_id, _| all_visual_clip_ids.contains(clip_id));
    composition
        .clip_masks
        .retain(|clip_id, _| all_visual_clip_ids.contains(clip_id));
    for group in &mut composition.transform_groups {
        group
            .member_clip_ids
            .retain(|member_id| all_visual_clip_ids.contains(member_id));
    }
    let dropped_groups = composition
        .transform_groups
        .iter()
        .filter(|group| group.member_clip_ids.is_empty())
        .map(|group| group.group_id.clone())
        .collect::<Vec<_>>();
    composition
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    if !dropped_groups.is_empty() {
        composition
            .keyframes
            .retain(|key| !dropped_groups.contains(&key.clip_id));
    }
    let disabled_ids = composition
        .disabled_clip_ids
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    for clip_id in disabled_ids {
        if !composition.clip_exists(&clip_id) {
            composition.disabled_clip_ids.remove(&clip_id);
        }
    }
}

/// Places the embedded audio of a video occurrence on an audio track and silences its source.
/// The new clip keeps the timeline slot of the rush; an audio clip has no playback rate, so a
/// sped-up rush can only yield the sound that fits that slot.
fn extract_video_audio(
    composition: &mut Composition,
    video_clip_id: &str,
    audio_clip_id: &str,
    target_track_id: &str,
) -> Result<(), String> {
    if composition.clip_exists(audio_clip_id) {
        return Err("L’identifiant du clip audio extrait est déjà utilisé.".into());
    }
    if composition.track_index(target_track_id).is_none() {
        return Err("La piste audio de destination n’existe pas.".into());
    }
    let video_clip = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == video_clip_id)
        .ok_or("Seul un clip vidéo permet d’extraire le son.")?
        .clone();
    let source_asset = composition
        .asset(&video_clip.asset_id)
        .ok_or("Le média du clip vidéo est absent de la composition.")?
        .clone();

    let audio_asset = match composition
        .assets
        .iter()
        .find(|asset| {
            asset.kind == CompositionAssetKind::Audio
                && asset.path == source_asset.path
                && asset.sha256.eq_ignore_ascii_case(&source_asset.sha256)
        })
        .cloned()
    {
        Some(asset) => asset,
        None => {
            let asset = CompositionAsset {
                asset_id: uuid::Uuid::new_v4().to_string(),
                kind: CompositionAssetKind::Audio,
                name: format!("{} (son extrait)", source_asset.name),
                path: source_asset.path.clone(),
                sha256: source_asset.sha256.clone(),
                duration_us: source_asset.duration_us,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 0,
                waveform_path: None,
                source_path: None,
            };
            composition.assets.push(asset.clone());
            asset
        }
    };

    let available_us = audio_asset
        .duration_us
        .saturating_sub(video_clip.source_in_us)
        .max(0);
    let duration_us = video_clip.duration_us.min(available_us);
    if duration_us <= 0 {
        return Err("Ce fichier ne fournit pas de son exploitable à la position du rush.".into());
    }

    composition.audio_clips.push(AudioClip {
        clip_id: audio_clip_id.to_owned(),
        asset_id: audio_asset.asset_id,
        track_id: target_track_id.to_owned(),
        kind: AudioClipKind::Effect,
        start_us: video_clip.start_us,
        source_in_us: video_clip.source_in_us,
        duration_us,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    });
    composition
        .source_audio_muted_clip_ids
        .insert(video_clip_id.to_owned());
    Ok(())
}

/// Rebinds one clip to another media asset without touching the clips that still use the old one.
fn replace_clip_asset(
    composition: &mut Composition,
    clip_id: &str,
    new_asset_id: &str,
) -> Result<(), String> {
    let new_asset = composition
        .asset(new_asset_id)
        .ok_or("Le média de remplacement est absent de la composition.")?
        .clone();
    let max_source_in_us = new_asset.duration_us.saturating_sub(1).max(0);

    if let Some(index) = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        if new_asset.kind != CompositionAssetKind::Video {
            return Err("Un clip vidéo doit être remplacé par un fichier vidéo.".into());
        }
        let playback_rate = composition.video_playback_rate(clip_id);
        let clip = &mut composition.video_clips[index];
        clip.asset_id = new_asset.asset_id.clone();
        clip.source_in_us = clip.source_in_us.clamp(0, max_source_in_us);
        // A rush reads `duration × rate` source seconds, so how much of the slot the
        // replacement still covers depends on the speed the user set on that clip.
        let remaining_source_us = new_asset
            .duration_us
            .saturating_sub(clip.source_in_us)
            .max(0);
        let maximum_timeline_us = (remaining_source_us as f64 / playback_rate).floor() as i64;
        clip.duration_us = clip.duration_us.min(maximum_timeline_us.max(1));
        return Ok(());
    }

    if let Some(index) = composition
        .image_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        if new_asset.kind != CompositionAssetKind::Image {
            return Err("Une image doit être remplacée par un fichier image.".into());
        }
        let clip = &mut composition.image_clips[index];
        clip.asset_id = new_asset.asset_id.clone();
        return Ok(());
    }

    if let Some(index) = composition
        .audio_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        if new_asset.kind != CompositionAssetKind::Audio {
            return Err("Un clip audio doit être remplacé par un fichier audio.".into());
        }
        let clip = &mut composition.audio_clips[index];
        clip.asset_id = new_asset.asset_id.clone();
        clip.source_in_us = clip.source_in_us.clamp(0, max_source_in_us);
        clip.duration_us = clip.duration_us.min(
            new_asset
                .duration_us
                .saturating_sub(clip.source_in_us)
                .max(1),
        );
        clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
        clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
        // The generation provenance describes the previous file, not the replacement.
        clip.voiceover_generation = None;
        return Ok(());
    }

    Err("Ce type de clip ne possède pas de fichier média remplaçable.".into())
}

fn add_clip_effect(
    composition: &mut Composition,
    clip_id: &str,
    effect_id: &str,
    kind: CompositionClipEffectKind,
    intensity: f32,
) -> Result<(), String> {
    if !is_visual_clip(composition, clip_id) {
        return Err("Les effets visuels doivent cibler un clip visuel.".into());
    }
    if effect_id.trim().is_empty() {
        return Err("Un identifiant d’effet est obligatoire.".into());
    }
    if !intensity.is_finite() || !(0.0..=1.0).contains(&intensity) {
        return Err("L’intensité d’un effet doit être comprise entre 0 et 100 %.".into());
    }
    let effects = composition
        .clip_effects
        .entry(clip_id.to_owned())
        .or_default();
    if effects.len() >= 16 {
        return Err("Un clip ne peut pas contenir plus de 16 effets.".into());
    }
    if effects.iter().any(|effect| effect.effect_id == effect_id) {
        return Err("Un effet porte déjà cet identifiant sur le clip.".into());
    }
    if effects.iter().any(|effect| effect.kind == kind) {
        return Err("Ce type d’effet est déjà appliqué à ce clip.".into());
    }
    effects.push(CompositionClipEffect {
        effect_id: effect_id.to_owned(),
        kind,
        intensity,
        enabled: true,
    });
    Ok(())
}

fn is_visual_clip(composition: &Composition, clip_id: &str) -> bool {
    composition
        .video_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
        || composition
            .text_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
        || composition
            .graphic_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
}

fn set_clip_blend_mode(
    composition: &mut Composition,
    clip_id: &str,
    blend_mode: CompositionBlendMode,
) -> Result<(), String> {
    if !is_visual_clip(composition, clip_id) {
        return Err("Le mode de fusion doit cibler un clip visuel.".into());
    }
    if blend_mode == CompositionBlendMode::Normal {
        composition.clip_blend_modes.remove(clip_id);
    } else {
        composition
            .clip_blend_modes
            .insert(clip_id.to_owned(), blend_mode);
    }
    Ok(())
}

fn set_clip_mask(
    composition: &mut Composition,
    clip_id: &str,
    mask: Option<CompositionClipMask>,
) -> Result<(), String> {
    if !is_visual_clip(composition, clip_id) {
        return Err("Le masque doit cibler un clip visuel.".into());
    }
    if let Some(mask) = mask {
        mask.validate()?;
        composition.clip_masks.insert(clip_id.to_owned(), mask);
    } else {
        composition.clip_masks.remove(clip_id);
    }
    Ok(())
}

fn create_transform_group(
    composition: &mut Composition,
    group_id: &str,
    name: &str,
    member_clip_ids: &[String],
) -> Result<(), String> {
    if group_id.trim().is_empty()
        || composition.clip_exists(group_id)
        || composition
            .transform_groups
            .iter()
            .any(|group| group.group_id == group_id)
    {
        return Err("Le groupe de transformation doit avoir un identifiant unique.".into());
    }
    if member_clip_ids.is_empty() {
        return Err("Un groupe de transformation doit inclure au moins un clip.".into());
    }
    let mut seen = HashSet::with_capacity(member_clip_ids.len());
    for member_id in member_clip_ids {
        if !seen.insert(member_id.as_str()) {
            return Err("Un clip est listé en double dans le groupe de transformation.".into());
        }
        if !is_visual_clip(composition, member_id) {
            return Err("Chaque membre d’un groupe de transformation doit être un clip visuel.".into());
        }
        if composition
            .transform_groups
            .iter()
            .any(|group| group.member_clip_ids.iter().any(|id| id == member_id))
        {
            return Err("Un clip appartient déjà à un groupe de transformation.".into());
        }
    }
    composition.transform_groups.push(ClipTransformGroup {
        group_id: group_id.to_owned(),
        name: name.trim().to_owned(),
        member_clip_ids: member_clip_ids.to_vec(),
    });
    Ok(())
}

fn delete_transform_group(composition: &mut Composition, group_id: &str) -> Result<(), String> {
    let before = composition.transform_groups.len();
    composition
        .transform_groups
        .retain(|group| group.group_id != group_id);
    if composition.transform_groups.len() == before {
        return Err("Le groupe de transformation à supprimer est introuvable.".into());
    }
    composition.keyframes.retain(|key| key.clip_id != group_id);
    Ok(())
}

fn copy_visual_layer_attributes(composition: &mut Composition, source_id: &str, target_id: &str) {
    if let Some(effects) = composition.clip_effects.get(source_id).cloned() {
        composition
            .clip_effects
            .insert(target_id.to_owned(), effects);
    }
    if let Some(blend_mode) = composition.clip_blend_modes.get(source_id).copied() {
        composition
            .clip_blend_modes
            .insert(target_id.to_owned(), blend_mode);
    }
    if let Some(mask) = composition.clip_masks.get(source_id).cloned() {
        composition.clip_masks.insert(target_id.to_owned(), mask);
    }
}

fn remove_visual_layer_attributes(composition: &mut Composition, clip_id: &str) {
    composition.clip_effects.remove(clip_id);
    composition.clip_blend_modes.remove(clip_id);
    composition.clip_masks.remove(clip_id);
    for group in &mut composition.transform_groups {
        group.member_clip_ids.retain(|id| id != clip_id);
    }
    let removed_groups = composition
        .transform_groups
        .iter()
        .filter(|group| group.member_clip_ids.is_empty())
        .map(|group| group.group_id.clone())
        .collect::<Vec<_>>();
    composition
        .transform_groups
        .retain(|group| !group.member_clip_ids.is_empty());
    if !removed_groups.is_empty() {
        composition
            .keyframes
            .retain(|key| !removed_groups.contains(&key.clip_id));
    }
}

fn add_track(composition: &mut Composition, track_id: &str, name: &str) -> Result<(), String> {
    if track_id.trim().is_empty() || composition.track_index(track_id).is_some() {
        return Err("Le nouveau calque doit avoir un identifiant stable et unique.".into());
    }
    if name.trim().is_empty() || name.trim().chars().count() > 80 {
        return Err("Le nom d’un calque doit contenir de 1 à 80 caractères.".into());
    }
    if composition.tracks.len() >= MAX_COMPOSITION_TRACKS {
        return Err(format!(
            "La composition ne peut pas contenir plus de {MAX_COMPOSITION_TRACKS} calques."
        ));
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
    let members = if let Some(group) = composition
        .transform_groups
        .iter()
        .find(|group| group.group_id == clip_id)
    {
        group
            .member_clip_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    } else {
        composition
            .linked_clip_group(clip_id)
            .map(|group| group.iter().map(String::as_str).collect::<Vec<_>>())
            .unwrap_or_else(|| vec![clip_id])
    };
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
                    .graphic_clips
                    .iter()
                    .find(|clip| clip.clip_id == member_id)
                    .map(|clip| clip.track_id.as_str())
            })
            .or_else(|| {
                composition
                    .quiz_clips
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
    if composition.tracks[index].locked {
        return Err("Déverrouille la piste avant de la supprimer.".into());
    }
    composition.remove_image_sequencers_for_track(track_id)?;
    if composition.text_audio.passage_source_track_id.as_deref() == Some(track_id) {
        composition.text_audio.passage_source_track_id = None;
    }
    let mut deleted_clip_ids = Vec::new();
    for clip in &composition.video_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.image_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.audio_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.text_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.graphic_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }
    for clip in &composition.quiz_clips {
        if clip.track_id == track_id {
            deleted_clip_ids.push(clip.clip_id.clone());
        }
    }

    composition
        .video_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .image_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .audio_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .text_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .graphic_clips
        .retain(|clip| clip.track_id != track_id);
    composition
        .quiz_clips
        .retain(|clip| clip.track_id != track_id);

    for id in &deleted_clip_ids {
        composition.video_playback_rates.remove(id);
        remove_visual_layer_attributes(composition, id);
        composition.source_audio_muted_clip_ids.remove(id);
        composition.disabled_clip_ids.remove(id);
        composition.teaser_recipes.remove(id);
        composition
            .linked_clip_groups
            .retain(|group| !group.contains(id));
    }
    composition
        .keyframes
        .retain(|key| !deleted_clip_ids.contains(&key.clip_id));

    composition.prune_text_audio_for_deleted_clips(&deleted_clip_ids);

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
    } else if let Some((start_us, duration_us)) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.start_us, clip.duration_us))
    {
        let (resolved_track_id, resolved_start_us) =
            resolve_text_clip_lane(composition, Some(clip_id), track_id, start_us, duration_us);
        if let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.track_id = resolved_track_id;
            clip.start_us = resolved_start_us;
        }
    } else if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.track_id = track_id.to_owned();
    } else if let Some(clip) = composition
        .quiz_clips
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
    let target_exists = composition.clip_exists(clip_id)
        || composition
            .transform_groups
            .iter()
            .any(|group| group.group_id == clip_id);
    if !target_exists {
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
    if composition
        .quiz_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
    {
        return Err(
            "Un clip Quiz est atomique; éclate-le en calques natifs avant de le couper.".into(),
        );
    }
    if let Some(index) = composition
        .video_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.video_clips[index].clone();
        let source_audio_muted = composition.source_audio_is_muted(clip_id);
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
        copy_visual_framing(composition, clip_id, &second.clip_id);
        if playback_rate != 1.0 {
            composition
                .video_playback_rates
                .insert(second.clip_id.clone(), playback_rate);
        }
        if source_audio_muted {
            composition
                .source_audio_muted_clip_ids
                .insert(second.clip_id.clone());
        }
        copy_visual_layer_attributes(composition, clip_id, &second.clip_id);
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
        second.design_frame_id = None;
        second.auto_timing = false;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.image_clips[index].duration_us = offset;
        composition.image_clips.push(second.clone());
        copy_visual_framing(composition, clip_id, &second.clip_id);
        copy_visual_layer_attributes(composition, clip_id, &second.clip_id);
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

    if let Some(index) = composition
        .graphic_clips
        .iter()
        .position(|clip| clip.clip_id == clip_id)
    {
        let first = composition.graphic_clips[index].clone();
        let offset = at_us.saturating_sub(first.start_us);
        if offset <= 0 || offset >= first.duration_us {
            return Err("Le point de coupe doit se trouver à l’intérieur du clip.".into());
        }
        let mut second = first.clone();
        second.clip_id = uuid::Uuid::new_v4().to_string();
        second.start_us = at_us;
        second.duration_us = first.duration_us - offset;
        split_keyframes(composition, clip_id, &second.clip_id, offset);
        composition.graphic_clips[index].duration_us = offset;
        composition.graphic_clips.push(second.clone());
        composition.attach_split_clip_to_linked_group(clip_id, &second.clip_id);
        return Ok(second.clip_id);
    }

    Err("Le clip à couper est absent de cette composition.".into())
}

fn copy_visual_framing(composition: &mut Composition, source_id: &str, target_id: &str) {
    let fit_mode = composition.media_fit_mode(source_id);
    let background_mode = composition.canvas_background_mode(source_id);
    let background_color = composition.canvas_background_color(source_id).to_owned();
    if let Some(variations) = composition.clip_visual_variations.get(source_id).copied() {
        composition
            .clip_visual_variations
            .insert(target_id.to_owned(), variations);
    }
    if fit_mode != MediaFitMode::Contain {
        let _ = composition.set_media_fit_mode(target_id, fit_mode);
    }
    if background_mode != CanvasBackgroundMode::None {
        let _ = composition.set_canvas_background_mode(target_id, background_mode);
        if background_mode == CanvasBackgroundMode::SolidColor {
            let _ = composition.set_canvas_background_color(target_id, &background_color);
        }
    }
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
        .graphic_clips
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
        .graphic_clips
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
    if let Some((duration_us, track_id)) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.duration_us, clip.track_id.clone()))
    {
        if start_us >= 0 && start_us.saturating_add(duration_us) <= MAX_COMPOSITION_DURATION_US {
            let (resolved_track_id, resolved_start_us) = resolve_text_clip_lane(
                composition,
                Some(clip_id),
                &track_id,
                start_us,
                duration_us,
            );
            if let Some(clip) = composition
                .text_clips
                .iter_mut()
                .find(|clip| clip.clip_id == clip_id)
            {
                clip.track_id = resolved_track_id;
                clip.start_us = resolved_start_us;
            }
        } else if let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = start_us;
        }
        return Ok(());
    }
    if let Some(clip) = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    {
        clip.start_us = start_us;
        return Ok(());
    }
    if let Some(clip) = composition
        .quiz_clips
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

fn remove_ranges_with_ripple(
    composition: &mut Composition,
    clip_id: &str,
    ranges: &[(i64, i64)],
) -> Result<(), String> {
    if ranges.is_empty() {
        return Err("Aucune pause n’a été sélectionnée pour la coupe.".into());
    }
    if ranges.len() > MAX_RIPPLE_REMOVAL_RANGES {
        return Err(format!(
            "La coupe dépasse la limite de {MAX_RIPPLE_REMOVAL_RANGES} plages par opération."
        ));
    }
    if !composition
        .audio_clips
        .iter()
        .any(|clip| clip.clip_id == clip_id)
        && !composition
            .video_clips
            .iter()
            .any(|clip| clip.clip_id == clip_id)
    {
        return Err("La coupe automatique ne s’applique qu’aux clips audio ou vidéo.".into());
    }
    let (clip_start_us, clip_duration_us, _) = composition
        .clip_timing_on_track(clip_id)
        .ok_or("Le clip analysé n’existe plus dans cette composition.")?;
    let clip_end_us = clip_start_us.saturating_add(clip_duration_us);
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|range| range.0);
    let mut normalized: Vec<(i64, i64)> = Vec::with_capacity(sorted.len());
    for (start_us, end_us) in sorted {
        if start_us < clip_start_us || end_us > clip_end_us || start_us >= end_us {
            return Err("Une plage de silence ne correspond plus aux bornes du clip.".into());
        }
        if let Some(previous) = normalized.last_mut()
            && start_us <= previous.1
        {
            previous.1 = previous.1.max(end_us);
        } else {
            normalized.push((start_us, end_us));
        }
    }

    if composition.ripple_would_disrupt_audio_treatment(&normalized) {
        return Err(
            "Le ripple toucherait un clip audio avec ancrage, enveloppe ou ducking. Désactive ou dissocie ce traitement avant la coupe pour préserver son minutage.".into(),
        );
    }

    for (start_us, end_us) in &normalized {
        for sequence in &composition.sequences {
            let span = sequence
                .clip_ids
                .iter()
                .filter_map(|member| composition.clip_timing_on_track(member))
                .fold(None, |span: Option<(i64, i64)>, (start, duration, _)| {
                    let end = start.saturating_add(duration);
                    Some(span.map_or((start, end), |(min_start, max_end)| {
                        (min_start.min(start), max_end.max(end))
                    }))
                });
            if span.is_some_and(|(sequence_start, sequence_end)| {
                *start_us < sequence_end && *end_us > sequence_start
            }) {
                return Err(
                    "Une plage traverse une séquence narrative; le ripple de cette coupe n’est pas pris en charge. Ajuste d’abord la séquence dans Montage vidéo.".into(),
                );
            }
        }

        if composition.tracks.iter().any(|track| {
            composition.track_is_locked(&track.track_id)
                && track_has_clip_ending_after(composition, &track.track_id, *start_us)
        }) {
            return Err(
                "Une piste verrouillée serait déplacée par le ripple. Déverrouille-la avant d’appliquer les coupes.".into(),
            );
        }
    }

    for (start_us, end_us) in normalized.iter().rev() {
        let (current_start_us, current_duration_us, _) = composition
            .clip_timing_on_track(clip_id)
            .ok_or("Le clip analysé a été entièrement retiré par les coupes.")?;
        let current_end_us = current_start_us.saturating_add(current_duration_us);
        if *start_us < current_start_us || *end_us > current_end_us {
            return Err("Les plages de coupe ne suivent plus le clip analysé.".into());
        }
        if *end_us < current_end_us {
            split_clip(composition, clip_id, *end_us)?;
        }
        let removed_clip_id = if *start_us > current_start_us {
            split_clip(composition, clip_id, *start_us)?
        } else {
            clip_id.to_owned()
        };
        delete_clip(composition, &removed_clip_id, true)?;
    }
    Ok(())
}

fn track_has_clip_ending_after(composition: &Composition, track_id: &str, time_us: i64) -> bool {
    composition.video_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.image_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.audio_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.text_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.quiz_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    }) || composition.graphic_clips.iter().any(|clip| {
        clip.track_id == track_id && clip.start_us.saturating_add(clip.duration_us) > time_us
    })
}

fn delete_clip(composition: &mut Composition, clip_id: &str, ripple: bool) -> Result<(), String> {
    delete_clip_with_scope(composition, clip_id, ripple, None)
}

fn delete_clip_with_scope(
    composition: &mut Composition,
    clip_id: &str,
    ripple: bool,
    ripple_track_id: Option<&str>,
) -> Result<(), String> {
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
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .or_else(|| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us))
        })
        .ok_or("Le clip à supprimer est absent de cette composition.")?;
    let end_us = start_us.saturating_add(duration_us);
    composition.source_audio_muted_clip_ids.remove(clip_id);
    composition.disabled_clip_ids.remove(clip_id);

    if ripple {
        let mut keyframe_plan = KeyframeRipplePlan::default();
        ripple_delete_video(
            &mut composition.video_clips,
            &mut composition.video_playback_rates,
            &mut composition.video_fit_modes,
            &mut composition.source_audio_muted_clip_ids,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_image(
            &mut composition.image_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_audio(
            &mut composition.audio_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_text(
            &mut composition.text_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        ripple_delete_quiz(
            &mut composition.quiz_clips,
            clip_id,
            start_us,
            end_us,
            ripple_track_id,
        );
        ripple_delete_graphic(
            &mut composition.graphic_clips,
            clip_id,
            start_us,
            end_us,
            &mut keyframe_plan,
            ripple_track_id,
        );
        for (original_id, suffix_id, _, _) in &keyframe_plan.splits {
            composition.attach_split_clip_to_linked_group(original_id, suffix_id);
            copy_visual_framing(composition, original_id, suffix_id);
            copy_visual_layer_attributes(composition, original_id, suffix_id);
            if composition.disabled_clip_ids.contains(original_id) {
                composition.disabled_clip_ids.insert(suffix_id.clone());
            }
        }
        for (clip_id, offset_us) in keyframe_plan.rebases {
            super::animation::rebase_keyframes_for_clip(composition, &clip_id, offset_us);
        }
        for (clip_id, suffix_id, split_offset_us, removed_prefix_us) in keyframe_plan.splits {
            split_keyframes(composition, &clip_id, &suffix_id, split_offset_us);
            super::animation::rebase_keyframes_for_clip(composition, &suffix_id, removed_prefix_us);
        }
        prune_video_playback_rates(composition);
        remove_visual_layer_attributes(composition, clip_id);
        prune_keyframes_for_existing_clips(composition, clip_id);
        composition.teaser_recipes.remove(clip_id);
        composition.prune_text_audio_for_deleted_clips(&[clip_id.to_string()]);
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
    composition
        .quiz_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition
        .graphic_clips
        .retain(|clip| clip.clip_id != clip_id);
    composition.video_playback_rates.remove(clip_id);
    prune_video_playback_rates(composition);
    remove_visual_layer_attributes(composition, clip_id);
    composition.keyframes.retain(|key| key.clip_id != clip_id);
    composition.teaser_recipes.remove(clip_id);
    composition.prune_text_audio_for_deleted_clips(&[clip_id.to_string()]);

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
                .quiz_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .graphic_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            composition
                .transform_groups
                .iter()
                .map(|group| group.group_id.clone()),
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
    fit_modes: &mut BTreeMap<String, MediaFitMode>,
    source_audio_muted_clip_ids: &mut std::collections::BTreeSet<String>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            source_audio_muted_clip_ids.remove(deleted_clip_id);
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let original_id = clip.clip_id.clone();
        let source_audio_muted = source_audio_muted_clip_ids.contains(&original_id);
        let rate = playback_rates.get(&original_id).copied().unwrap_or(1.0);
        let fit_mode = fit_modes.get(&original_id).copied().unwrap_or_default();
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
        if fit_mode != MediaFitMode::Contain {
            for piece in &pieces {
                if piece.clip_id != original_id {
                    fit_modes.insert(piece.clip_id.clone(), fit_mode);
                }
            }
        }
        if source_audio_muted {
            source_audio_muted_clip_ids.remove(&original_id);
            source_audio_muted_clip_ids.extend(pieces.iter().map(|piece| piece.clip_id.clone()));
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
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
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
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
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
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let mut pieces =
            ripple_text_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_delete_quiz(
    clips: &mut Vec<super::composition::QuizClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    ripple_track_id: Option<&str>,
) {
    let removed_duration_us = interval_end_us.saturating_sub(interval_start_us);
    if removed_duration_us <= 0 {
        return;
    }
    let original = std::mem::take(clips);
    for mut clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
        if clip_end_us <= interval_start_us {
            clips.push(clip);
        } else if clip.start_us >= interval_end_us {
            clip.start_us = clip.start_us.saturating_sub(removed_duration_us);
            clips.push(clip);
        } else {
            let prefix_us = interval_start_us.saturating_sub(clip.start_us).max(0);
            let suffix_us = clip_end_us.saturating_sub(interval_end_us).max(0);
            let remaining_us = prefix_us.saturating_add(suffix_us);
            let seconds = ((remaining_us + 500_000) / 1_000_000) as u32;
            if !(crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS)
                .contains(&seconds)
            {
                continue;
            }
            if prefix_us == 0 {
                clip.start_us = interval_start_us;
            }
            clip.set_duration_seconds(seconds);
            clips.push(clip);
        }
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

fn ripple_delete_graphic(
    clips: &mut Vec<GraphicClip>,
    deleted_clip_id: &str,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
    ripple_track_id: Option<&str>,
) {
    let original = std::mem::take(clips);
    for clip in original {
        if clip.clip_id == deleted_clip_id {
            continue;
        }
        if ripple_track_id.is_some_and(|track_id| clip.track_id.as_str() != track_id) {
            clips.push(clip);
            continue;
        }
        let mut pieces =
            ripple_graphic_pieces(clip, interval_start_us, interval_end_us, keyframe_plan);
        clips.append(&mut pieces);
    }
}

fn ripple_graphic_pieces(
    clip: GraphicClip,
    interval_start_us: i64,
    interval_end_us: i64,
    keyframe_plan: &mut KeyframeRipplePlan,
) -> Vec<GraphicClip> {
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

/// Distinguishes a missing field (`None`) from an explicit `null` (`Some(None)`).
fn deserialize_present_nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

fn ensure_track_available_for_new_clip(
    composition: &Composition,
    track_id: &str,
) -> Result<(), String> {
    if !composition
        .tracks
        .iter()
        .any(|track| track.track_id == track_id)
    {
        return Err("La piste de destination n’existe pas dans cette composition.".into());
    }
    if composition.track_is_locked(track_id) {
        return Err("La piste de destination est verrouillée.".into());
    }
    Ok(())
}

fn resolve_new_clip_id(
    composition: &Composition,
    requested_id: Option<&str>,
) -> Result<String, String> {
    let clip_id = requested_id
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if clip_id.trim().is_empty() || clip_id.len() > 160 {
        return Err("L’identifiant du nouveau clip est invalide.".into());
    }
    if composition.clip_exists(&clip_id) {
        return Err("L’identifiant du nouveau clip est déjà utilisé.".into());
    }
    Ok(clip_id)
}

#[allow(clippy::too_many_arguments)]
fn add_text_clip(
    composition: &mut Composition,
    requested_clip_id: Option<&str>,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    text: &str,
    preset: TextPresetKind,
    font_size_px: Option<f32>,
    color_hex: Option<&str>,
    x_percent: Option<f32>,
    y_percent: Option<f32>,
    alignment: Option<TextAlignment>,
    bold: Option<bool>,
    box_style: Option<TextClipBoxStyle>,
) -> Result<String, String> {
    ensure_track_available_for_new_clip(composition, track_id)?;
    if start_us < 0
        || duration_us <= 0
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Les bornes de durée du texte sont invalides.".into());
    }
    let clip_id = resolve_new_clip_id(composition, requested_clip_id)?;
    let (resolved_track_id, resolved_start_us) =
        resolve_text_clip_lane(composition, None, track_id, start_us, duration_us);
    let (mut clip, treatment) = build_preset_clip_and_treatment(
        clip_id.clone(),
        resolved_track_id,
        resolved_start_us,
        duration_us,
        preset,
    );
    clip.text = text.to_owned();
    if let Some(font_size_px) = font_size_px {
        clip.font_size_px = font_size_px;
    }
    if let Some(color_hex) = color_hex {
        clip.color_hex = color_hex.to_owned();
    }
    if let Some(x_percent) = x_percent {
        clip.x_percent = x_percent;
    }
    if let Some(y_percent) = y_percent {
        clip.y_percent = y_percent;
    }
    if let Some(alignment) = alignment {
        clip.alignment = alignment;
    }
    if let Some(bold) = bold {
        clip.bold = bold;
    }
    if let Some(mut box_style) = box_style {
        if let Some(code_motion) = box_style.code_motion.as_mut() {
            super::code_motion::normalize_code_motion(code_motion);
        }
        clip.box_style = Some(box_style);
    }
    composition.text_clips.push(clip);
    if let Some(treatment) = treatment {
        composition
            .text_audio
            .treatments
            .retain(|existing| existing.clip_id != clip_id);
        composition.text_audio.treatments.push(treatment);
    }
    Ok(clip_id)
}

fn add_graphic_clip(
    composition: &mut Composition,
    requested_clip_id: Option<&str>,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    label: &str,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
    mut box_style: TextClipBoxStyle,
) -> Result<String, String> {
    ensure_track_available_for_new_clip(composition, track_id)?;
    if start_us < 0
        || duration_us <= 0
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Les bornes de durée du calque graphique sont invalides.".into());
    }
    if let Some(code_motion) = box_style.code_motion.as_mut() {
        super::code_motion::normalize_code_motion(code_motion);
    }
    let clip_id = resolve_new_clip_id(composition, requested_clip_id)?;
    composition.graphic_clips.push(GraphicClip {
        clip_id: clip_id.clone(),
        track_id: track_id.to_owned(),
        start_us,
        duration_us,
        label: label.to_owned(),
        color_hex: color_hex.to_owned(),
        x_percent,
        y_percent,
        box_style,
        placeholder_label: None,
    });
    Ok(clip_id)
}

fn update_graphic_clip(
    composition: &mut Composition,
    clip_id: &str,
    label: Option<&str>,
    color_hex: Option<&str>,
    x_percent: Option<f32>,
    y_percent: Option<f32>,
    box_style: Option<TextClipBoxStyle>,
) -> Result<(), String> {
    if label.is_none()
        && color_hex.is_none()
        && x_percent.is_none()
        && y_percent.is_none()
        && box_style.is_none()
    {
        return Err("Au moins un champ du calque graphique doit être fourni.".into());
    }
    let clip = composition
        .graphic_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le calque graphique indiqué n’existe pas dans cette composition.")?;
    if let Some(label) = label {
        clip.label = label.to_owned();
    }
    if let Some(color_hex) = color_hex {
        clip.color_hex = color_hex.to_owned();
    }
    if let Some(x_percent) = x_percent {
        clip.x_percent = x_percent;
    }
    if let Some(y_percent) = y_percent {
        clip.y_percent = y_percent;
    }
    if let Some(mut box_style) = box_style {
        if let Some(code_motion) = box_style.code_motion.as_mut() {
            super::code_motion::normalize_code_motion(code_motion);
        }
        clip.box_style = box_style;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn update_text_clip(
    composition: &mut Composition,
    clip_id: &str,
    text: Option<&str>,
    font_size_px: Option<f32>,
    color_hex: Option<&str>,
    x_percent: Option<f32>,
    y_percent: Option<f32>,
    alignment: Option<TextAlignment>,
    bold: Option<bool>,
    box_style: Option<Option<TextClipBoxStyle>>,
) -> Result<(), String> {
    if text.is_none()
        && font_size_px.is_none()
        && color_hex.is_none()
        && x_percent.is_none()
        && y_percent.is_none()
        && alignment.is_none()
        && bold.is_none()
        && box_style.is_none()
    {
        return Err("Au moins un champ du clip texte doit être fourni.".into());
    }
    if let Some(text) = text
        && text.len() > 20_000
    {
        return Err("Un texte de montage ne peut pas dépasser 20 000 caractères.".into());
    }
    if let Some(font_size_px) = font_size_px
        && (!font_size_px.is_finite() || !(8.0..=512.0).contains(&font_size_px))
    {
        return Err("La taille du texte doit être comprise entre 8 et 512 px.".into());
    }
    for value in [x_percent, y_percent].into_iter().flatten() {
        if !value.is_finite() || !(0.0..=100.0).contains(&value) {
            return Err("La position du texte doit rester dans l’image.".into());
        }
    }
    let clip = composition
        .text_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le clip texte indiqué n’existe pas dans cette composition.")?;
    if let Some(text) = text {
        clip.text = text.to_owned();
    }
    if let Some(font_size_px) = font_size_px {
        clip.font_size_px = font_size_px;
    }
    if let Some(color_hex) = color_hex {
        clip.color_hex = color_hex.to_owned();
    }
    if let Some(x_percent) = x_percent {
        clip.x_percent = x_percent;
    }
    if let Some(y_percent) = y_percent {
        clip.y_percent = y_percent;
    }
    if let Some(alignment) = alignment {
        clip.alignment = alignment;
    }
    if let Some(bold) = bold {
        clip.bold = bold;
    }
    if let Some(mut box_style) = box_style {
        if let Some(ref mut style) = box_style
            && let Some(code_motion) = style.code_motion.as_mut()
        {
            super::code_motion::normalize_code_motion(code_motion);
        }
        clip.box_style = box_style;
    }
    Ok(())
}

fn set_audio_clip(
    composition: &mut Composition,
    clip_id: &str,
    kind: Option<AudioClipKind>,
    gain: Option<f32>,
    fade_in_us: Option<i64>,
    fade_out_us: Option<i64>,
    narration_text: Option<&str>,
) -> Result<(), String> {
    if kind.is_none()
        && gain.is_none()
        && fade_in_us.is_none()
        && fade_out_us.is_none()
        && narration_text.is_none()
    {
        return Err("Au moins un champ du clip audio doit être fourni.".into());
    }
    if let Some(gain) = gain
        && (!gain.is_finite() || !(0.0..=4.0).contains(&gain))
    {
        return Err("Le gain audio doit être compris entre 0 et 4.".into());
    }
    let clip = composition
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
        .ok_or("Le clip audio indiqué n’existe pas dans cette composition.")?;
    if let Some(kind) = kind {
        clip.kind = kind;
    }
    if let Some(gain) = gain {
        clip.gain = gain;
    }
    if let Some(fade_in_us) = fade_in_us {
        clip.fade_in_us = fade_in_us;
    }
    if let Some(fade_out_us) = fade_out_us {
        clip.fade_out_us = fade_out_us;
    }
    if let Some(narration_text) = narration_text {
        clip.narration_text = narration_text.to_owned();
    }
    if clip.fade_in_us < 0
        || clip.fade_out_us < 0
        || clip.fade_in_us > clip.duration_us
        || clip.fade_out_us > clip.duration_us
    {
        return Err("La durée des fondus audio dépasse celle du clip.".into());
    }
    Ok(())
}

fn duplicate_clip(
    composition: &mut Composition,
    source_id: &str,
    requested_clip_id: Option<&str>,
    requested_start_us: Option<i64>,
    requested_track_id: Option<&str>,
) -> Result<String, String> {
    let (source_start_us, duration_us, source_track_id) = composition
        .clip_timing_on_track(source_id)
        .ok_or("Le clip à dupliquer n’existe pas dans cette composition.")?;
    let target_track_id = requested_track_id.unwrap_or(source_track_id).to_owned();
    ensure_track_available_for_new_clip(composition, &target_track_id)?;
    let start_us =
        requested_start_us.unwrap_or_else(|| source_start_us.saturating_add(duration_us));
    if start_us < 0 || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US {
        return Err("Les bornes de durée du clip dupliqué sont invalides.".into());
    }
    let clip_id = resolve_new_clip_id(composition, requested_clip_id)?;

    let mut duplicated = false;
    if let Some(mut clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned()
    {
        if let Some(rate) = composition.video_playback_rates.get(source_id).copied() {
            composition
                .video_playback_rates
                .insert(clip_id.clone(), rate);
        }
        if let Some(mode) = composition.video_fit_modes.get(source_id).copied() {
            composition.video_fit_modes.insert(clip_id.clone(), mode);
        }
        if composition.source_audio_muted_clip_ids.contains(source_id) {
            composition
                .source_audio_muted_clip_ids
                .insert(clip_id.clone());
        }
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.video_clips.push(clip);
        duplicated = true;
    }
    let image = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = image {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        // Une frame de conception ne peut rester liée qu’à un seul clip.
        clip.design_frame_id = None;
        composition.image_clips.push(clip);
        duplicated = true;
    }
    let text = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = text {
        let (resolved_track_id, resolved_start_us) = resolve_text_clip_lane(
            composition,
            None,
            &target_track_id,
            start_us,
            clip.duration_us,
        );
        clip.clip_id = clip_id.clone();
        clip.track_id = resolved_track_id;
        clip.start_us = resolved_start_us;
        let treatment = composition
            .text_audio
            .treatments
            .iter()
            .find(|treatment| treatment.clip_id == source_id)
            .cloned();
        if let Some(mut treatment) = treatment {
            treatment.clip_id = clip_id.clone();
            composition.text_audio.treatments.push(treatment);
        }
        composition.text_clips.push(clip);
        duplicated = true;
    }
    let quiz = composition
        .quiz_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = quiz {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.quiz_clips.push(clip);
        duplicated = true;
    }
    let audio = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = audio {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.audio_clips.push(clip);
        duplicated = true;
    }
    let graphic = composition
        .graphic_clips
        .iter()
        .find(|clip| clip.clip_id == source_id)
        .cloned();
    if !duplicated && let Some(mut clip) = graphic {
        clip.clip_id = clip_id.clone();
        clip.track_id = target_track_id.clone();
        clip.start_us = start_us;
        composition.graphic_clips.push(clip);
        duplicated = true;
    }
    if !duplicated {
        return Err(
            "Seuls les clips vidéo, image, texte, graphique, quiz et audio peuvent être dupliqués."
                .into(),
        );
    }

    if let Some(mode) = composition.visual_fit_modes.get(source_id).copied() {
        composition.visual_fit_modes.insert(clip_id.clone(), mode);
    }
    if let Some(mode) = composition.canvas_background_modes.get(source_id).copied() {
        composition
            .canvas_background_modes
            .insert(clip_id.clone(), mode);
    }
    if let Some(color) = composition.canvas_background_colors.get(source_id).cloned() {
        composition
            .canvas_background_colors
            .insert(clip_id.clone(), color);
    }
    copy_visual_layer_attributes(composition, source_id, &clip_id);
    if let Some(variations) = composition.clip_visual_variations.get(source_id).copied() {
        composition
            .clip_visual_variations
            .insert(clip_id.clone(), variations);
    }
    if composition.disabled_clip_ids.contains(source_id) {
        composition.disabled_clip_ids.insert(clip_id.clone());
    }
    let copied_keyframes = composition
        .keyframes
        .iter()
        .filter(|keyframe| keyframe.clip_id == source_id)
        .cloned()
        .collect::<Vec<_>>();
    for mut keyframe in copied_keyframes {
        keyframe.keyframe_id = uuid::Uuid::new_v4().to_string();
        keyframe.clip_id = clip_id.clone();
        composition.keyframes.push(keyframe);
    }
    Ok(clip_id)
}

fn unlink_clip_group(composition: &mut Composition, clip_ids: &[String]) -> Result<(), String> {
    if clip_ids.is_empty() {
        return Err("Sélectionne au moins un clip à séparer.".into());
    }
    let mut seen = HashSet::with_capacity(clip_ids.len());
    for clip_id in clip_ids {
        if !seen.insert(clip_id.as_str()) {
            return Err("La sélection contient plusieurs fois le même clip.".into());
        }
        if !composition.clip_exists(clip_id) {
            return Err("Un des clips sélectionnés n’existe plus dans ce montage.".into());
        }
    }
    let template_instances = composition
        .template_instances
        .iter()
        .filter(|instance| {
            clip_ids.iter().any(|clip_id| {
                instance.master_clip_id == *clip_id
                    || instance.member_clip_ids.iter().any(|id| id == clip_id)
            })
        })
        .cloned()
        .collect::<Vec<_>>();
    let detached = !template_instances.is_empty();
    for instance in &template_instances {
        composition
            .template_instances
            .retain(|entry| entry.instance_id != instance.instance_id);
        for group in &mut composition.linked_clip_groups {
            group.retain(|clip_id| !instance.member_clip_ids.contains(clip_id));
        }
    }
    if detached {
        composition.normalize_linked_clip_groups();
    }
    let unlinked = clip_ids
        .iter()
        .filter(|clip_id| composition.unlink_clip(clip_id))
        .count();
    if !detached && unlinked == 0 {
        return Err("Aucun de ces clips n’appartient à un groupe lié.".into());
    }
    Ok(())
}

pub(super) fn validate_video_sequence(clips: &[VideoClip]) -> Result<(), String> {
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

fn track_has_non_text_clips(composition: &Composition, track_id: &str) -> bool {
    composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .graphic_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .image_sequencers
            .iter()
            .any(|instance| instance.track_id == track_id)
}

pub(crate) fn track_text_range_is_free(
    composition: &Composition,
    track_id: &str,
    exclude_clip_id: Option<&str>,
    start_us: i64,
    duration_us: i64,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    !composition.text_clips.iter().any(|clip| {
        Some(clip.clip_id.as_str()) != exclude_clip_id
            && clip.track_id == track_id
            && start_us < clip.start_us.saturating_add(clip.duration_us)
            && clip.start_us < end_us
    })
}

/// Resolves a non-overlapping `(track_id, start_us)` for a text clip using
/// NLE auto-lane stacking: keeps `preferred_track_id` when free, otherwise
/// reuses an unlocked compatible text/empty track or creates a new lane
/// immediately above `preferred_track_id` (falling back to the nearest free
/// time slot only if `MAX_COMPOSITION_TRACKS` is reached).
pub(crate) fn resolve_text_clip_lane(
    composition: &mut Composition,
    exclude_clip_id: Option<&str>,
    preferred_track_id: &str,
    requested_start_us: i64,
    duration_us: i64,
) -> (String, i64) {
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us.max(1));
    let requested_start_us = requested_start_us.clamp(0, maximum_start);

    if composition.track_index(preferred_track_id).is_some()
        && !composition.track_is_locked(preferred_track_id)
        && track_text_range_is_free(
            composition,
            preferred_track_id,
            exclude_clip_id,
            requested_start_us,
            duration_us,
        )
    {
        return (preferred_track_id.to_owned(), requested_start_us);
    }

    if let Some(existing_track_id) = composition.tracks.iter().find_map(|track| {
        (track.track_id != preferred_track_id
            && !track.locked
            && !track_has_non_text_clips(composition, &track.track_id)
            && track_text_range_is_free(
                composition,
                &track.track_id,
                exclude_clip_id,
                requested_start_us,
                duration_us,
            ))
        .then(|| track.track_id.clone())
    }) {
        return (existing_track_id, requested_start_us);
    }

    let preferred_index = composition.track_index(preferred_track_id).unwrap_or(0);
    if let Some(new_track_id) = composition.add_track() {
        if let Some(new_index) = composition.track_index(&new_track_id) {
            let insert_at = preferred_index.min(new_index);
            if insert_at < new_index {
                let track = composition.tracks.remove(new_index);
                composition.tracks.insert(insert_at, track);
            }
        }
        return (new_track_id, requested_start_us);
    }

    let blockers = composition
        .text_clips
        .iter()
        .filter(|clip| {
            clip.track_id == preferred_track_id && Some(clip.clip_id.as_str()) != exclude_clip_id
        })
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            )
        })
        .collect::<Vec<_>>();
    let snapped_start_us =
        nearest_unblocked_range_start(&blockers, requested_start_us, duration_us)
            .unwrap_or(requested_start_us);
    (preferred_track_id.to_owned(), snapped_start_us)
}

