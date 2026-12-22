use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value, json};

use super::animation::{
    AnimationProperty, CompositionKeyframe, KeyframeInterpolation, max_keyframe_frame, us_to_frame,
};
use super::composition::{
    AudioClip, AudioClipKind, Composition, CompositionAspectRatio, CompositionTrack, GraphicClip,
    ImageClip, MediaFitMode, TextAlignment, TextClip, TextClipBoxStyle, VideoClip,
};
use super::template_manifest::{
    TemplateManifest, TemplateMediaFallback, TemplateParameterKind, TemplateRecipeClip,
    TemplateRecipeClipKind, TemplateRecipeKeyframe, TemplateRecipeStyle, aspect_ratio_allowed,
    find_any_manifest, find_manifest_version, parameter_object, resolve_parameters,
    validate_parameter_value,
};
use super::template_timing::{map_clip_span, map_keyframe_offset, monotonic_keyframe_frames};
use super::text_audio::{TextRole, TextTreatment};

pub use super::composition::TemplateInstanceMetadata;

pub fn apply_template(
    composition: &mut Composition,
    template_id: &str,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
) -> Result<TemplateInstanceMetadata, String> {
    apply_template_with_options(
        composition,
        template_id,
        start_us,
        provided_parameters,
        requested_instance_id,
        false,
    )
}

pub fn apply_template_with_options(
    composition: &mut Composition,
    template_id: &str,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
    allow_version_upgrade: bool,
) -> Result<TemplateInstanceMetadata, String> {
    let manifest = find_any_manifest(template_id)?;
    apply_template_manifest_with_options(
        composition,
        manifest,
        start_us,
        provided_parameters,
        requested_instance_id,
        allow_version_upgrade,
    )
}

#[cfg(test)]
pub(super) fn apply_template_manifest(
    composition: &mut Composition,
    manifest: TemplateManifest,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
) -> Result<TemplateInstanceMetadata, String> {
    apply_template_manifest_with_options(
        composition,
        manifest,
        start_us,
        provided_parameters,
        requested_instance_id,
        false,
    )
}

pub(super) fn apply_template_manifest_with_options(
    composition: &mut Composition,
    manifest: TemplateManifest,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
    allow_version_upgrade: bool,
) -> Result<TemplateInstanceMetadata, String> {
    let mut candidate = composition.clone();
    let metadata = apply_template_inner(
        &mut candidate,
        manifest,
        start_us,
        provided_parameters,
        requested_instance_id,
        allow_version_upgrade,
    )?;
    candidate.validate()?;
    *composition = candidate;
    Ok(metadata)
}

fn apply_template_inner(
    composition: &mut Composition,
    manifest: TemplateManifest,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
    allow_version_upgrade: bool,
) -> Result<TemplateInstanceMetadata, String> {
    if start_us < 0 {
        return Err("Le début d’un template doit être positif ou nul.".into());
    }
    let Some(aspect_ratio) =
        CompositionAspectRatio::from_dimensions(composition.width, composition.height)
    else {
        return Err("Le format de cette composition n’est pas accepté par le template.".into());
    };
    if !aspect_ratio_allowed(&manifest, aspect_ratio) {
        return Err("Le format de cette composition n’est pas accepté par le template.".into());
    }
    let aspect_ratio_key = match aspect_ratio {
        CompositionAspectRatio::Landscape16x9 => "16:9",
        CompositionAspectRatio::Portrait9x16 => "9:16",
    };
    let instance_id = match requested_instance_id {
        Some(id) if id.trim().is_empty() || id.len() > 120 => {
            return Err("L’identifiant de l’instance de template est invalide.".into());
        }
        Some(id) => id.to_owned(),
        None => uuid::Uuid::new_v4().to_string(),
    };
    let previous = composition
        .template_instances
        .iter()
        .find(|instance| instance.instance_id == instance_id)
        .cloned();
    if requested_instance_id.is_some() && previous.is_none() {
        return Err("L’instance à mettre à jour n’existe plus dans cette composition.".into());
    }
    if let Some(previous) = &previous {
        if previous.template_id != manifest.id {
            return Err("Une mise à jour doit conserver le même manifeste.".into());
        }
        if manifest.version < previous.template_version {
            return Err(
                "La rétrogradation de version d’une instance n’est pas prise en charge.".into(),
            );
        }
        if previous.template_version != manifest.version && !allow_version_upgrade {
            return Err("Une mise à jour de version nécessite allow_version_upgrade=true.".into());
        }
        if composition.sequences.iter().any(|sequence| {
            sequence
                .clip_ids
                .iter()
                .any(|clip_id| previous.member_clip_ids.contains(clip_id))
        }) {
            return Err("Retire d’abord les calques du template des séquences narratives pour les mettre à jour.".into());
        }
    }

    let previous_manifest = previous.as_ref().and_then(|instance| {
        find_manifest_version(&instance.template_id, instance.template_version)
    });
    let mut merged_parameters = previous
        .as_ref()
        .map(|instance| {
            instance
                .parameters
                .iter()
                .filter(|(key, value)| {
                    manifest.parameters.iter().any(|parameter| {
                        if parameter.key != **key {
                            return false;
                        }
                        let previous_kind =
                            instance.parameter_kinds.get(*key).copied().or_else(|| {
                                previous_manifest
                                    .as_ref()?
                                    .parameters
                                    .iter()
                                    .find(|previous| previous.key == **key)
                                    .map(|previous| previous.kind)
                            });
                        let compatible_kind = match previous_kind {
                            Some(kind) => kind == parameter.kind,
                            None => instance.template_version == manifest.version,
                        };
                        compatible_kind && validate_parameter_value(parameter, value).is_ok()
                    })
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<Map<String, Value>>()
        })
        .unwrap_or_default();
    for (key, value) in provided_parameters {
        merged_parameters.insert(key.clone(), value.clone());
    }
    let parameters = resolve_parameters(&manifest, &merged_parameters)?;
    let requested_duration_us = parameters
        .get("durationUs")
        .and_then(Value::as_u64)
        .and_then(|duration_us| i64::try_from(duration_us).ok())
        .or_else(|| {
            parameters
                .get("durationSeconds")
                .and_then(Value::as_u64)
                .and_then(|seconds| i64::try_from(seconds).ok())
                .and_then(|seconds| seconds.checked_mul(1_000_000))
        });
    let duration_us = requested_duration_us.unwrap_or_else(|| manifest.default_duration_us());
    let [minimum_duration_us, maximum_duration_us] = manifest.duration_range_us();
    if !(minimum_duration_us..=maximum_duration_us).contains(&duration_us) {
        return Err("La durée demandée est hors des limites du template.".into());
    }
    if start_us.saturating_add(duration_us) > super::MAX_COMPOSITION_DURATION_US {
        return Err("Le template dépasserait les six heures autorisées.".into());
    }

    composition.prune_empty_template_tracks();
    let mut track_ids = BTreeMap::new();
    let span_end_us = start_us.saturating_add(duration_us);
    // Intervalle réellement occupé par chaque piste de la recette, à l'échelle
    // de la durée demandée. Un playbook qui ne touche une piste que tard permet
    // ainsi de recycler une piste occupée tôt par un autre gabarit.
    let recipe_total_us = manifest.default_duration_us().max(1);
    let mut track_spans = HashMap::<&str, (i64, i64)>::new();
    for recipe_clip in &manifest.timeline_recipe.clips {
        let (relative_start, relative_duration) = map_clip_span(
            recipe_clip.offset_us,
            recipe_clip.duration_us,
            recipe_total_us,
            duration_us,
            recipe_clip.timing_anchor.unwrap_or_default(),
        );
        let clip_start_us = start_us.saturating_add(relative_start);
        let clip_end_us = clip_start_us
            .saturating_add(relative_duration)
            .min(span_end_us);
        let span = track_spans
            .entry(recipe_clip.track.as_str())
            .or_insert((clip_start_us, clip_end_us));
        span.0 = span.0.min(clip_start_us);
        span.1 = span.1.max(clip_end_us);
    }
    let mut last_track_index: Option<usize> = None;
    for track_recipe in &manifest.timeline_recipe.tracks {
        let retained_id = previous
            .as_ref()
            .and_then(|instance| instance.track_ids.get(&track_recipe.name))
            .filter(|track_id| composition.track_index(track_id).is_some())
            .cloned();
        if let Some(track_id) = retained_id.as_deref()
            && composition
                .tracks
                .iter()
                .find(|track| track.track_id == track_id)
                .is_some_and(|track| track.locked)
        {
            return Err(format!(
                "La piste du rôle « {} » est verrouillée.",
                track_recipe.name
            ));
        }
        let stable_name = format!("template/{}/{}", manifest.id, track_recipe.name);
        let (track_start_us, track_end_us) = track_spans
            .get(track_recipe.name.as_str())
            .copied()
            .unwrap_or((start_us, span_end_us));
        let existing = retained_id.or_else(|| {
            resolve_pooled_template_track(
                composition,
                &stable_name,
                track_start_us,
                track_end_us,
                &track_ids,
                last_track_index,
            )
        });
        let track_id = if let Some(track_id) = existing {
            track_id
        } else {
            if composition.tracks.len() >= super::MAX_COMPOSITION_TRACKS {
                return Err(super::track_limit_reached_message());
            }
            let track_id = uuid::Uuid::new_v4().to_string();
            let suffix = composition
                .tracks
                .iter()
                .filter(|track| track.name.starts_with(&stable_name))
                .count();
            let track_name = if suffix == 0 {
                stable_name
            } else {
                format!("{stable_name} {}", suffix + 1)
            };
            composition.tracks.push(CompositionTrack {
                track_id: track_id.clone(),
                name: track_name,
                locked: false,
                visible: true,
                muted: false,
            });
            track_id
        };
        if let Some(idx) = composition.track_index(&track_id) {
            last_track_index = Some(last_track_index.map_or(idx, |prev| prev.max(idx)));
        }
        track_ids.insert(track_recipe.name.clone(), track_id);
    }

    let old_members = previous
        .as_ref()
        .map(|instance| instance.member_clip_ids.clone())
        .unwrap_or_default();
    let old_generated_keyframe_ids = match previous.as_ref() {
        Some(instance) if instance.tracks_generated_keyframes => instance
            .generated_keyframe_ids
            .iter()
            .cloned()
            .collect::<HashSet<_>>(),
        Some(instance) => legacy_generated_keyframe_ids(
            composition,
            previous_manifest.as_ref().unwrap_or(&manifest),
            instance,
        )?,
        None => HashSet::new(),
    };
    let can_preserve_custom_keyframes = previous.is_some();
    composition
        .template_instances
        .retain(|instance| instance.instance_id != instance_id);

    let mut old_ids_by_role = previous
        .as_ref()
        .map(|instance| instance.role_clip_ids.clone())
        .unwrap_or_default();
    let mut role_indices = HashMap::<String, usize>::new();
    let mut generated = Vec::with_capacity(manifest.timeline_recipe.clips.len());
    for recipe in &manifest.timeline_recipe.clips {
        if let Some(expected_index) = recipe.list_index {
            let (list_key, template_index) =
                first_list_token(&recipe.text_template).ok_or_else(|| {
                    format!(
                        "Le rôle « {} » déclare listIndex sans placeholder de liste.",
                        recipe.role
                    )
                })?;
            if template_index != expected_index {
                return Err(format!(
                    "Le rôle « {} » a un listIndex différent de son placeholder.",
                    recipe.role
                ));
            }
            let items = parameters
                .get(&list_key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("Le paramètre de liste « {list_key} » est invalide."))?;
            if expected_index >= items.len() {
                continue;
            }
        }
        let Some(track_id) = track_ids.get(&recipe.track) else {
            return Err(format!(
                "La piste « {} » manque dans la recette du template.",
                recipe.track
            ));
        };
        let index = role_indices.entry(recipe.role.clone()).or_default();
        let reused_id = old_ids_by_role
            .get_mut(&recipe.role)
            .and_then(|ids| ids.get(*index).cloned());
        *index += 1;
        let clip_id = reused_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let (offset_us, clip_duration_us) = map_clip_span(
            recipe.offset_us,
            recipe.duration_us,
            manifest.default_duration_us(),
            duration_us,
            recipe.timing_anchor.unwrap_or_default(),
        );
        if clip_duration_us <= 0 {
            return Err(format!(
                "Le rôle « {} » n’a plus de durée après ajustement.",
                recipe.role
            ));
        }
        let clip_start_us = start_us.saturating_add(offset_us);
        if clip_start_us.saturating_add(clip_duration_us) > super::MAX_COMPOSITION_DURATION_US {
            return Err(format!(
                "Le rôle « {} » dépasse la durée maximale du montage.",
                recipe.role
            ));
        }

        if recipe.kind != TemplateRecipeClipKind::Text
            && recipe
                .parameter_key
                .as_ref()
                .and_then(|key| parameters.get(key))
                .is_some_and(Value::is_null)
            && media_placeholder_label(&manifest, recipe, &parameters).is_none()
        {
            continue;
        }
        let mut generated_clip = build_recipe_clip(
            composition,
            &manifest,
            recipe,
            &parameters,
            clip_id,
            track_id,
            clip_start_us,
            clip_duration_us,
            aspect_ratio_key,
        )?;
        if let Some(previous) = &previous
            && let GeneratedTemplateClip::Text { clip, .. } = &mut generated_clip
            && let Some(edited) = composition
                .text_clips
                .iter()
                .find(|old| old.clip_id == clip.clip_id)
            && edited.text != clip.text
        {
            let style = recipe.effective_style_for(aspect_ratio_key);
            let previous_text = render_recipe_text(recipe, &style, &previous.parameters)?;
            if previous_text == clip.text {
                clip.text.clone_from(&edited.text);
                clip.font_size_px = compute_auto_shrunk_font_size(
                    &clip.text,
                    style.font_size_px.unwrap_or(32.0),
                    style.auto_shrink_min_px,
                    clip.box_style
                        .as_ref()
                        .and_then(|box_style| box_style.width_percent),
                    f64::from(composition.width.max(1)),
                );
            }
        }
        generated.push(generated_clip);
    }

    let desired_ids = generated
        .iter()
        .map(|clip| clip.clip_id().to_owned())
        .collect::<HashSet<_>>();
    let removed_ids = old_members
        .iter()
        .filter(|clip_id| !desired_ids.contains(clip_id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let old_member_ids = old_members
        .iter()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    composition.keyframes.retain(|keyframe| {
        if old_generated_keyframe_ids.contains(&keyframe.keyframe_id) {
            return false;
        }
        if old_member_ids.contains(keyframe.clip_id.as_str()) {
            return can_preserve_custom_keyframes
                && desired_ids.contains(keyframe.clip_id.as_str());
        }
        true
    });
    for clip_id in &old_members {
        composition
            .video_clips
            .retain(|clip| clip.clip_id != *clip_id);
        composition
            .image_clips
            .retain(|clip| clip.clip_id != *clip_id);
        composition
            .text_clips
            .retain(|clip| clip.clip_id != *clip_id);
        composition
            .graphic_clips
            .retain(|clip| clip.clip_id != *clip_id);
        composition
            .audio_clips
            .retain(|clip| clip.clip_id != *clip_id);
        composition
            .quiz_clips
            .retain(|clip| clip.clip_id != *clip_id);
        composition.video_playback_rates.remove(clip_id);
        composition.video_fit_modes.remove(clip_id);
        composition.source_audio_muted_clip_ids.remove(clip_id);
        composition.clip_effects.remove(clip_id);
    }
    for group in &mut composition.linked_clip_groups {
        group.retain(|clip_id| !removed_ids.contains(clip_id));
    }
    composition
        .linked_clip_groups
        .retain(|group| group.len() >= 2);
    if !removed_ids.is_empty() {
        for sequence in &mut composition.sequences {
            sequence
                .clip_ids
                .retain(|clip_id| !removed_ids.contains(clip_id));
        }
        composition
            .sequences
            .retain(|sequence| !sequence.clip_ids.is_empty());
        composition.prune_text_audio_for_deleted_clips(&removed_ids);
    }

    let mut member_clip_ids = Vec::with_capacity(generated.len());
    let mut role_clip_ids = BTreeMap::<String, Vec<String>>::new();
    let mut generated_keyframes = Vec::new();
    for generated_clip in generated {
        let (clip_id, role, keyframes) = insert_generated_clip(composition, generated_clip)?;
        member_clip_ids.push(clip_id.clone());
        role_clip_ids.entry(role).or_default().push(clip_id);
        generated_keyframes.extend(keyframes);
    }
    if member_clip_ids.len() < 2 {
        return Err(
            "La recette doit créer au moins deux calques natifs pour former un groupe.".into(),
        );
    }
    let custom_keyframe_properties = composition
        .keyframes
        .iter()
        .filter(|keyframe| desired_ids.contains(keyframe.clip_id.as_str()))
        .map(|keyframe| (keyframe.clip_id.clone(), keyframe.property))
        .collect::<HashSet<_>>();
    generated_keyframes.retain(|keyframe| {
        !custom_keyframe_properties.contains(&(keyframe.clip_id.clone(), keyframe.property))
    });
    let generated_keyframe_ids = generated_keyframes
        .iter()
        .map(|keyframe| keyframe.keyframe_id.clone())
        .collect();
    composition.keyframes.extend(generated_keyframes);
    composition.link_clip_group(member_clip_ids.clone())?;
    let parameter_kinds = manifest
        .parameters
        .iter()
        .map(|parameter| (parameter.key.clone(), parameter.kind))
        .collect();
    let metadata = TemplateInstanceMetadata {
        instance_id,
        template_id: manifest.id,
        template_version: manifest.version,
        category: manifest.category,
        master_clip_id: member_clip_ids[0].clone(),
        member_clip_ids,
        role_clip_ids,
        generated_keyframe_ids,
        tracks_generated_keyframes: true,
        track_ids,
        parameters,
        parameter_kinds,
        start_us,
        duration_us,
        is_collapsed: previous
            .as_ref()
            .is_none_or(|previous| previous.is_collapsed),
    };
    composition.template_instances.push(metadata.clone());
    composition.normalize_linked_clip_groups();
    Ok(metadata)
}

/// Insère une piste sémantique d’un gabarit comme brique autonome et librement éditable.
pub fn apply_template_component(
    composition: &mut Composition,
    template_id: &str,
    component_track_name: &str,
    target_track_id: Option<&str>,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
) -> Result<Vec<String>, String> {
    let mut candidate = composition.clone();
    let created = apply_template_component_inner(
        &mut candidate,
        template_id,
        component_track_name,
        target_track_id,
        start_us,
        provided_parameters,
    )?;
    candidate.validate()?;
    *composition = candidate;
    Ok(created)
}

fn apply_template_component_inner(
    composition: &mut Composition,
    template_id: &str,
    component_track_name: &str,
    target_track_id: Option<&str>,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
) -> Result<Vec<String>, String> {
    let manifest = find_any_manifest(template_id)?;
    if start_us < 0 {
        return Err("Le début d’une brique doit être positif ou nul.".into());
    }
    let Some(aspect_ratio) =
        CompositionAspectRatio::from_dimensions(composition.width, composition.height)
    else {
        return Err("Le format de cette composition n’est pas accepté par le template.".into());
    };
    if !aspect_ratio_allowed(&manifest, aspect_ratio) {
        return Err("Le format de cette composition n’est pas accepté par le template.".into());
    }
    let aspect_ratio_key = match aspect_ratio {
        CompositionAspectRatio::Landscape16x9 => "16:9",
        CompositionAspectRatio::Portrait9x16 => "9:16",
    };
    let recipe_clips = manifest
        .timeline_recipe
        .clips
        .iter()
        .filter(|clip| clip.track == component_track_name)
        .cloned()
        .collect::<Vec<_>>();
    if recipe_clips.is_empty() {
        return Err(format!(
            "Le template « {template_id} » ne contient pas de brique « {component_track_name} »."
        ));
    }
    let parameters = resolve_parameters(&manifest, provided_parameters)?;
    let requested_duration_us = parameters
        .get("durationUs")
        .and_then(Value::as_u64)
        .and_then(|duration_us| i64::try_from(duration_us).ok())
        .or_else(|| {
            parameters
                .get("durationSeconds")
                .and_then(Value::as_u64)
                .and_then(|seconds| i64::try_from(seconds).ok())
                .and_then(|seconds| seconds.checked_mul(1_000_000))
        });
    let duration_us = requested_duration_us.unwrap_or_else(|| manifest.default_duration_us());
    let [minimum_duration_us, maximum_duration_us] = manifest.duration_range_us();
    if !(minimum_duration_us..=maximum_duration_us).contains(&duration_us) {
        return Err("La durée demandée est hors des limites du template.".into());
    }
    let min_offset_us = recipe_clips
        .iter()
        .map(|clip| clip.offset_us)
        .min()
        .unwrap_or(0);

    let expected_kind = recipe_clips[0].kind;
    let track_id = resolve_brick_track(
        composition,
        &manifest.id,
        component_track_name,
        target_track_id,
        expected_kind,
        start_us,
        start_us.saturating_add(duration_us),
    )?;

    let mut generated = Vec::with_capacity(recipe_clips.len());
    for recipe in &recipe_clips {
        if let Some(expected_index) = recipe.list_index {
            let Some((list_key, _)) = first_list_token(&recipe.text_template) else {
                return Err(format!(
                    "Le rôle « {} » déclare listIndex sans placeholder de liste.",
                    recipe.role
                ));
            };
            let items = parameters
                .get(&list_key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("Le paramètre de liste « {list_key} » est invalide."))?;
            if expected_index >= items.len() {
                continue;
            }
        }
        if recipe.kind != TemplateRecipeClipKind::Text
            && recipe
                .parameter_key
                .as_ref()
                .and_then(|key| parameters.get(key))
                .is_some_and(Value::is_null)
            && media_placeholder_label(&manifest, recipe, &parameters).is_none()
        {
            continue;
        }
        let (relative_offset_us, clip_duration_us) = map_clip_span(
            recipe.offset_us.saturating_sub(min_offset_us),
            recipe.duration_us,
            manifest
                .default_duration_us()
                .saturating_sub(min_offset_us)
                .max(1),
            duration_us,
            recipe.timing_anchor.unwrap_or_default(),
        );
        if clip_duration_us <= 0 {
            continue;
        }
        let clip_start_us = start_us.saturating_add(relative_offset_us);
        if clip_start_us.saturating_add(clip_duration_us) > super::MAX_COMPOSITION_DURATION_US {
            return Err(format!(
                "Le rôle « {} » dépasse la durée maximale du montage.",
                recipe.role
            ));
        }
        generated.push(build_recipe_clip(
            composition,
            &manifest,
            recipe,
            &parameters,
            uuid::Uuid::new_v4().to_string(),
            &track_id,
            clip_start_us,
            clip_duration_us,
            aspect_ratio_key,
        )?);
    }

    let mut created_clip_ids = Vec::with_capacity(generated.len());
    let mut generated_keyframes = Vec::new();
    for clip in generated {
        let (clip_id, _, keyframes) = insert_generated_clip(composition, clip)?;
        created_clip_ids.push(clip_id);
        generated_keyframes.extend(keyframes);
    }
    if created_clip_ids.is_empty() {
        return Err("Cette brique ne produit aucun calque avec les paramètres fournis.".into());
    }
    composition.keyframes.extend(generated_keyframes);
    if created_clip_ids.len() >= 2 {
        composition.link_clip_group(created_clip_ids.clone())?;
    }
    composition.normalize_linked_clip_groups();
    Ok(created_clip_ids)
}

fn track_interval_is_free(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    end_us: i64,
) -> bool {
    let overlaps = |clip_start: i64, clip_duration: i64| -> bool {
        let clip_end = clip_start.saturating_add(clip_duration.max(0));
        clip_start < end_us && clip_end > start_us
    };
    if composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track_id && overlaps(clip.start_us, clip.duration_us))
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.track_id == track_id && overlaps(clip.start_us, clip.duration_us))
        || composition
            .text_clips
            .iter()
            .any(|clip| clip.track_id == track_id && overlaps(clip.start_us, clip.duration_us))
        || composition
            .graphic_clips
            .iter()
            .any(|clip| clip.track_id == track_id && overlaps(clip.start_us, clip.duration_us))
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.track_id == track_id && overlaps(clip.start_us, clip.duration_us))
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.track_id == track_id && overlaps(clip.start_us, clip.duration_us))
        || composition
            .image_sequencers
            .iter()
            .any(|seq| seq.track_id == track_id && overlaps(seq.start_us, seq.duration_us))
    {
        return false;
    }
    true
}

fn resolve_pooled_template_track(
    composition: &Composition,
    stable_name: &str,
    start_us: i64,
    end_us: i64,
    already_assigned: &BTreeMap<String, String>,
    min_track_index: Option<usize>,
) -> Option<String> {
    let assigned_ids = already_assigned
        .values()
        .map(String::as_str)
        .collect::<HashSet<_>>();
    let order_ok = |idx: usize| min_track_index.is_none_or(|min_idx| idx > min_idx);
    // 1. Exact stable track match first (preserves single-template naming & all tests)
    if let Some((_, track)) = composition.tracks.iter().enumerate().find(|(idx, track)| {
        order_ok(*idx)
            && track.name == stable_name
            && !track.locked
            && track.visible
            && !assigned_ids.contains(track.track_id.as_str())
            && track_interval_is_free(composition, &track.track_id, start_us, end_us)
    }) {
        return Some(track.track_id.clone());
    }
    // 2. Pool across existing template tracks once composition track count grows (>= 14)
    // so dozens of templates can live in one timeline without hitting MAX_COMPOSITION_TRACKS,
    // while keeping strict monotonic Z-order across recipe tracks.
    if composition.tracks.len() < 14 {
        return None;
    }
    let role_suffix = stable_name.rsplit('/').next()?;
    let expected_suffix = format!("/{role_suffix}");
    composition
        .tracks
        .iter()
        .enumerate()
        .find(|(idx, track)| {
            let is_template_track =
                track.name.starts_with("template/") || track.name.starts_with("brique/");
            let role_matches = track.name.ends_with(&expected_suffix);
            order_ok(*idx)
                && is_template_track
                && role_matches
                && !track.locked
                && track.visible
                && !assigned_ids.contains(track.track_id.as_str())
                && track_interval_is_free(composition, &track.track_id, start_us, end_us)
        })
        .map(|(_, track)| track.track_id.clone())
}

fn track_matches_clip_kind(
    composition: &Composition,
    track_id: &str,
    expected_kind: TemplateRecipeClipKind,
) -> bool {
    let has_text = composition.text_clips.iter().any(|c| c.track_id == track_id);
    let has_graphic = composition.graphic_clips.iter().any(|c| c.track_id == track_id);
    let has_image = composition.image_clips.iter().any(|c| c.track_id == track_id);
    let has_video = composition.video_clips.iter().any(|c| c.track_id == track_id);
    let has_audio = composition.audio_clips.iter().any(|c| c.track_id == track_id);
    match expected_kind {
        TemplateRecipeClipKind::Text => !has_graphic && !has_image && !has_video && !has_audio,
        TemplateRecipeClipKind::Graphic => !has_text && !has_image && !has_video && !has_audio,
        TemplateRecipeClipKind::Image => !has_text && !has_graphic && !has_video && !has_audio,
        TemplateRecipeClipKind::Video => !has_text && !has_graphic && !has_image && !has_audio,
        TemplateRecipeClipKind::Audio => !has_text && !has_graphic && !has_image && !has_video,
    }
}

/// Réutilise la piste demandée, sinon la piste propre à la brique, sinon une piste du pool libre, sinon en crée une.
fn resolve_brick_track(
    composition: &mut Composition,
    template_id: &str,
    component_track_name: &str,
    target_track_id: Option<&str>,
    expected_kind: TemplateRecipeClipKind,
    start_us: i64,
    end_us: i64,
) -> Result<String, String> {
    if let Some(track_id) = target_track_id {
        let track = composition
            .tracks
            .iter()
            .find(|track| track.track_id == track_id)
            .ok_or("La piste de destination de la brique n’existe plus.")?;
        if track.locked {
            return Err("La piste de destination de la brique est verrouillée.".into());
        }
        return Ok(track_id.to_owned());
    }
    let stable_name = format!("brique/{}/{}", template_id, component_track_name);
    if let Some(track) = composition.tracks.iter().find(|track| {
        track.name == stable_name
            && !track.locked
            && track.visible
            && track_matches_clip_kind(composition, &track.track_id, expected_kind)
            && track_interval_is_free(composition, &track.track_id, start_us, end_us)
    }) {
        return Ok(track.track_id.clone());
    }
    composition.prune_empty_template_tracks();
    if composition.tracks.len() >= 26
        && let Some(pooled) = composition.tracks.iter().find(|track| {
            (track.name.starts_with("brique/") || track.name.starts_with("template/"))
                && !super::template_manifest::is_backdrop_track_name(
                    track.name.rsplit('/').next().unwrap_or(""),
                )
                && !track.locked
                && track.visible
                && track_matches_clip_kind(composition, &track.track_id, expected_kind)
                && track_interval_is_free(composition, &track.track_id, start_us, end_us)
        }) {
            return Ok(pooled.track_id.clone());
        }
    if composition.tracks.len() >= super::MAX_COMPOSITION_TRACKS {
        return Err(super::track_limit_reached_message());
    }
    let track_id = uuid::Uuid::new_v4().to_string();
    composition.tracks.push(CompositionTrack {
        track_id: track_id.clone(),
        name: stable_name,
        locked: false,
        visible: true,
        muted: false,
    });
    Ok(track_id)
}

fn legacy_generated_keyframe_ids(
    composition: &Composition,
    manifest: &TemplateManifest,
    instance: &TemplateInstanceMetadata,
) -> Result<HashSet<String>, String> {
    let mut generated_ids = HashSet::new();
    let mut role_indices = HashMap::<String, usize>::new();

    for recipe in &manifest.timeline_recipe.clips {
        if let Some(expected_index) = recipe.list_index {
            let (list_key, template_index) =
                first_list_token(&recipe.text_template).ok_or_else(|| {
                    format!(
                        "Le rôle « {} » a perdu son placeholder de liste.",
                        recipe.role
                    )
                })?;
            if template_index != expected_index {
                return Err(format!(
                    "Le rôle « {} » a un listIndex différent de son placeholder.",
                    recipe.role
                ));
            }
            let items = instance
                .parameters
                .get(&list_key)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("Le paramètre de liste « {list_key} » est invalide."))?;
            if expected_index >= items.len() {
                continue;
            }
        }

        let index = role_indices.entry(recipe.role.clone()).or_default();
        let clip_id = instance
            .role_clip_ids
            .get(&recipe.role)
            .and_then(|ids| ids.get(*index))
            .cloned();
        *index += 1;
        let Some(clip_id) = clip_id else {
            continue;
        };
        if recipe.kind != TemplateRecipeClipKind::Text
            && recipe
                .parameter_key
                .as_ref()
                .and_then(|key| instance.parameters.get(key))
                .is_some_and(Value::is_null)
            && media_placeholder_label(manifest, recipe, &instance.parameters).is_none()
        {
            continue;
        }

        let (_, clip_duration_us) = map_clip_span(
            recipe.offset_us,
            recipe.duration_us,
            manifest.default_duration_us(),
            instance.duration_us,
            recipe.timing_anchor.unwrap_or_default(),
        );
        for expected in compile_keyframes(composition, recipe, &clip_id, clip_duration_us)? {
            if let Some(existing) = composition.keyframes.iter().find(|keyframe| {
                !generated_ids.contains(&keyframe.keyframe_id)
                    && keyframe.clip_id == expected.clip_id
                    && keyframe.property == expected.property
                    && keyframe.frame == expected.frame
                    && keyframe.value == expected.value
                    && keyframe.interpolation == expected.interpolation
            }) {
                generated_ids.insert(existing.keyframe_id.clone());
            }
        }
    }

    Ok(generated_ids)
}

enum GeneratedTemplateClip {
    Text {
        role: String,
        clip: TextClip,
        keyframes: Vec<CompositionKeyframe>,
        line_height_px: Option<f32>,
        font_family: Option<String>,
        letter_spacing_px: Option<f32>,
    },
    Graphic {
        role: String,
        clip: GraphicClip,
        keyframes: Vec<CompositionKeyframe>,
    },
    Image {
        role: String,
        clip: ImageClip,
        keyframes: Vec<CompositionKeyframe>,
    },
    Video {
        role: String,
        clip: VideoClip,
        keyframes: Vec<CompositionKeyframe>,
    },
    Audio {
        role: String,
        clip: AudioClip,
        keyframes: Vec<CompositionKeyframe>,
    },
}

impl GeneratedTemplateClip {
    fn clip_id(&self) -> &str {
        match self {
            Self::Text { clip, .. } => &clip.clip_id,
            Self::Graphic { clip, .. } => &clip.clip_id,
            Self::Image { clip, .. } => &clip.clip_id,
            Self::Video { clip, .. } => &clip.clip_id,
            Self::Audio { clip, .. } => &clip.clip_id,
        }
    }

    fn role(&self) -> &str {
        match self {
            Self::Text { role, .. }
            | Self::Graphic { role, .. }
            | Self::Image { role, .. }
            | Self::Video { role, .. }
            | Self::Audio { role, .. } => role,
        }
    }
}

/// Place une couche de recette dans la composition et renvoie son identifiant, son rôle et ses images-clés générées.
fn insert_generated_clip(
    composition: &mut Composition,
    generated: GeneratedTemplateClip,
) -> Result<(String, String, Vec<CompositionKeyframe>), String> {
    let clip_id = generated.clip_id().to_owned();
    let role = generated.role().to_owned();
    let keyframes = match generated {
        GeneratedTemplateClip::Text {
            clip,
            keyframes,
            line_height_px,
            font_family,
            letter_spacing_px,
            ..
        } => {
            let max_width_percent = clip
                .box_style
                .as_ref()
                .and_then(|style| style.width_percent);
            let mut treatment = composition
                .text_audio
                .treatments
                .iter()
                .find(|existing| existing.clip_id == clip.clip_id)
                .cloned()
                .unwrap_or_else(|| {
                    let mut treatment = TextTreatment::neutral_for_clip(clip.clip_id.clone());
                    treatment.shadow = None;
                    treatment
                });
            treatment.role = TextRole::Graphic;
            treatment.font_weight = if clip.bold { 700 } else { 400 };
            treatment.line_height =
                line_height_px.unwrap_or(clip.font_size_px * 1.08) / clip.font_size_px.max(1.0);
            treatment.font_family = font_family;
            treatment.letter_spacing_px = letter_spacing_px.unwrap_or_default();
            treatment.max_width_percent = max_width_percent.unwrap_or(84.0);
            composition
                .text_audio
                .treatments
                .retain(|existing| existing.clip_id != clip.clip_id);
            composition.text_audio.treatments.push(treatment);
            composition.text_clips.push(clip);
            keyframes
        }
        GeneratedTemplateClip::Image {
            clip, keyframes, ..
        } => {
            composition.image_clips.push(clip);
            keyframes
        }
        GeneratedTemplateClip::Graphic {
            clip, keyframes, ..
        } => {
            composition.graphic_clips.push(clip);
            keyframes
        }
        GeneratedTemplateClip::Video {
            clip, keyframes, ..
        } => {
            let id = clip.clip_id.clone();
            composition.video_clips.push(clip);
            composition.set_video_fit_mode(&id, MediaFitMode::Contain)?;
            keyframes
        }
        GeneratedTemplateClip::Audio {
            clip, keyframes, ..
        } => {
            composition.audio_clips.push(clip);
            keyframes
        }
    };
    Ok((clip_id, role, keyframes))
}

#[allow(clippy::too_many_arguments)]
fn render_recipe_text(
    recipe: &TemplateRecipeClip,
    style: &TemplateRecipeStyle,
    parameters: &BTreeMap<String, Value>,
) -> Result<String, String> {
    let text = if recipe.text_template.is_empty() {
        recipe
            .parameter_key
            .as_ref()
            .and_then(|key| parameters.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    } else {
        render_text_template(&recipe.text_template, parameters)?
    };
    Ok(if style.uppercase == Some(true) {
        text.to_uppercase()
    } else {
        text
    })
}

fn media_placeholder_label(
    manifest: &TemplateManifest,
    recipe: &TemplateRecipeClip,
    parameters: &BTreeMap<String, Value>,
) -> Option<String> {
    if recipe.kind == TemplateRecipeClipKind::Text {
        return None;
    }
    let key = recipe.parameter_key.as_deref()?;
    if !parameters.get(key).is_some_and(Value::is_null) {
        return None;
    }
    let definition = manifest
        .parameters
        .iter()
        .find(|parameter| parameter.key == key)?;
    (definition.optional_media_fallback == Some(TemplateMediaFallback::PlaceholderBox))
        .then(|| format!("Média à associer : {}", definition.label))
}

#[allow(clippy::too_many_arguments)]
fn build_media_placeholder(
    recipe: &TemplateRecipeClip,
    style: &TemplateRecipeStyle,
    parameters: &BTreeMap<String, Value>,
    clip_id: String,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    label: String,
    keyframes: Vec<CompositionKeyframe>,
) -> Result<GeneratedTemplateClip, String> {
    let mut box_style = style
        .box_style
        .as_ref()
        .map(|style| build_box_style(style, parameters))
        .transpose()?
        .unwrap_or_default();
    if box_style.width_percent.is_none() {
        box_style.width_percent = Some(40.0);
    }
    if box_style.height_percent.is_none() {
        box_style.height_percent = Some(25.0);
    }
    box_style.background_color_hex = Some("#1F2937".into());
    box_style.border_color_hex = Some("#94A3B8".into());
    box_style.border_width_px = Some(2.0);
    box_style.corner_radius_px = Some(8.0);
    Ok(GeneratedTemplateClip::Graphic {
        role: recipe.role.clone(),
        clip: GraphicClip {
            clip_id,
            track_id: track_id.to_owned(),
            start_us,
            duration_us,
            label: label.clone(),
            color_hex: "#E2E8F0".into(),
            x_percent: style.x_percent.unwrap_or(50.0),
            y_percent: style.y_percent.unwrap_or(50.0),
            box_style,
            placeholder_label: Some(label),
        },
        keyframes,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_recipe_clip(
    composition: &Composition,
    manifest: &TemplateManifest,
    recipe: &TemplateRecipeClip,
    parameters: &BTreeMap<String, Value>,
    clip_id: String,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
    aspect_ratio: &str,
) -> Result<GeneratedTemplateClip, String> {
    let mut keyframes = compile_keyframes(composition, recipe, &clip_id, duration_us)?;
    let style = recipe.effective_style_for(aspect_ratio);
    if let Some(label) = media_placeholder_label(manifest, recipe, parameters) {
        return build_media_placeholder(
            recipe,
            &style,
            parameters,
            clip_id,
            track_id,
            start_us,
            duration_us,
            label,
            keyframes,
        );
    }
    match recipe.kind {
        TemplateRecipeClipKind::Text => {
            let text = render_recipe_text(recipe, &style, parameters)?;
            let color = resolve_color(
                style.color_parameter.as_deref(),
                style.color_hex.as_deref(),
                parameters,
                "#FFFFFF",
            )?;
            let box_style = style
                .box_style
                .as_ref()
                .map(|style| build_box_style(style, parameters))
                .transpose()?;
            let base_font_size = style.font_size_px.unwrap_or(32.0);
            let font_size_px = compute_auto_shrunk_font_size(
                &text,
                base_font_size,
                style.auto_shrink_min_px,
                box_style.as_ref().and_then(|box_s| box_s.width_percent),
                f64::from(composition.width.max(1)),
            );
            Ok(GeneratedTemplateClip::Text {
                role: recipe.role.clone(),
                clip: TextClip {
                    clip_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    duration_us,
                    text,
                    font_size_px,
                    color_hex: color,
                    x_percent: style.x_percent.unwrap_or(50.0),
                    y_percent: style.y_percent.unwrap_or(50.0),
                    alignment: style.align.unwrap_or(TextAlignment::Center),
                    bold: style
                        .bold
                        .unwrap_or_else(|| style.font_weight.as_deref() == Some("bold")),
                    box_style,
                },
                keyframes,
                line_height_px: style.line_height,
                font_family: style.font_family.clone(),
                letter_spacing_px: style.letter_spacing_px,
            })
        }
        TemplateRecipeClipKind::Graphic => {
            let color = resolve_color(
                style.color_parameter.as_deref(),
                style.color_hex.as_deref(),
                parameters,
                "#FFFFFF",
            )?;
            let box_style = style
                .box_style
                .as_ref()
                .map(|style| build_box_style(style, parameters))
                .transpose()?
                .unwrap_or_default();
            Ok(GeneratedTemplateClip::Graphic {
                role: recipe.role.clone(),
                clip: GraphicClip {
                    clip_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    duration_us,
                    label: recipe.label.clone().unwrap_or_else(|| recipe.role.clone()),
                    color_hex: color,
                    x_percent: style.x_percent.unwrap_or(50.0),
                    y_percent: style.y_percent.unwrap_or(50.0),
                    box_style,
                    placeholder_label: None,
                },
                keyframes,
            })
        }
        TemplateRecipeClipKind::Image => {
            let asset_id = resolve_asset_parameter(
                composition,
                manifest,
                recipe,
                parameters,
                super::CompositionAssetKind::Image,
            )?;
            let asset = composition
                .asset(&asset_id)
                .ok_or("Le média image du template n’existe plus dans la composition.")?;
            apply_media_style_transform(
                composition,
                &style,
                asset.width,
                asset.height,
                &clip_id,
                &mut keyframes,
            );
            Ok(GeneratedTemplateClip::Image {
                role: recipe.role.clone(),
                clip: ImageClip {
                    clip_id,
                    asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    duration_us,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                },
                keyframes,
            })
        }
        TemplateRecipeClipKind::Video => {
            let asset_id = resolve_asset_parameter(
                composition,
                manifest,
                recipe,
                parameters,
                super::CompositionAssetKind::Video,
            )?;
            let asset = composition
                .asset(&asset_id)
                .ok_or("Le média vidéo du template n’existe plus dans la composition.")?;
            if recipe.source_in_us.saturating_add(duration_us) > asset.duration_us {
                return Err(format!(
                    "Le rôle « {} » dépasse la durée de sa source vidéo.",
                    recipe.role
                ));
            }
            apply_media_style_transform(
                composition,
                &style,
                asset.width,
                asset.height,
                &clip_id,
                &mut keyframes,
            );
            Ok(GeneratedTemplateClip::Video {
                role: recipe.role.clone(),
                clip: VideoClip {
                    clip_id,
                    asset_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    source_in_us: recipe.source_in_us,
                    duration_us,
                },
                keyframes,
            })
        }
        TemplateRecipeClipKind::Audio => {
            let asset_id = resolve_asset_parameter(
                composition,
                manifest,
                recipe,
                parameters,
                super::CompositionAssetKind::Audio,
            )?;
            let asset = composition
                .asset(&asset_id)
                .ok_or("Le média audio du template n’existe plus dans la composition.")?;
            if recipe.source_in_us.saturating_add(duration_us) > asset.duration_us {
                return Err(format!(
                    "Le rôle « {} » dépasse la durée de sa source audio.",
                    recipe.role
                ));
            }
            Ok(GeneratedTemplateClip::Audio {
                role: recipe.role.clone(),
                clip: AudioClip {
                    clip_id,
                    asset_id,
                    track_id: track_id.to_owned(),
                    kind: match recipe
                        .audio_kind
                        .unwrap_or(super::template_manifest::TemplateAudioKind::Effect)
                    {
                        super::template_manifest::TemplateAudioKind::Voiceover => {
                            AudioClipKind::Voiceover
                        }
                        super::template_manifest::TemplateAudioKind::Music => AudioClipKind::Music,
                        super::template_manifest::TemplateAudioKind::Effect => {
                            AudioClipKind::Effect
                        }
                    },
                    start_us,
                    source_in_us: recipe.source_in_us,
                    duration_us,
                    gain: 1.0,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                    voiceover_generation: None,
                },
                keyframes,
            })
        }
    }
}

fn resolve_asset_parameter(
    composition: &Composition,
    manifest: &TemplateManifest,
    recipe: &TemplateRecipeClip,
    parameters: &BTreeMap<String, Value>,
    expected_kind: super::CompositionAssetKind,
) -> Result<String, String> {
    let key = recipe
        .parameter_key
        .as_deref()
        .ok_or_else(|| format!("Le rôle « {} » ne référence aucun média.", recipe.role))?;
    let definition = manifest
        .parameters
        .iter()
        .find(|parameter| parameter.key == key)
        .ok_or_else(|| format!("Le paramètre média « {key} » a disparu du manifeste."))?;
    if definition.kind != TemplateParameterKind::AssetId {
        return Err(format!(
            "Le paramètre « {key} » doit être de type asset_id."
        ));
    }
    let asset_id = parameters
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Choisis un média pour le paramètre « {key} »."))?;
    let asset = composition.asset(asset_id).ok_or_else(|| {
        format!("Le média « {asset_id} » n’est pas importé dans cette composition.")
    })?;
    if asset.kind != expected_kind {
        return Err(format!(
            "Le média « {asset_id} » n’a pas le type attendu par le rôle « {} ».",
            recipe.role
        ));
    }
    Ok(asset_id.to_owned())
}

fn render_text_template(
    template: &str,
    parameters: &BTreeMap<String, Value>,
) -> Result<String, String> {
    let mut rendered = String::with_capacity(template.len());
    let mut remainder = template;
    while let Some(open) = remainder.find("{{") {
        rendered.push_str(&remainder[..open]);
        let after_open = &remainder[open + 2..];
        let close = after_open
            .find("}}")
            .ok_or("Un placeholder de texte n’est pas fermé.")?;
        let token = &after_open[..close];
        if token == "correctOption" {
            let options = parameters
                .get("options")
                .and_then(Value::as_array)
                .ok_or("Le template attend une liste de choix de réponse.")?;
            let index = parameters
                .get("correctIndex")
                .and_then(Value::as_u64)
                .ok_or("Le template attend un index de bonne réponse.")?
                as usize;
            let option = options
                .get(index)
                .and_then(Value::as_str)
                .ok_or("L’index de bonne réponse ne désigne aucun choix.")?;
            rendered.push_str(option);
        } else if let Some((key, index)) = parse_list_token(token) {
            let item = parameters
                .get(key)
                .and_then(Value::as_array)
                .and_then(|items| items.get(index))
                .and_then(Value::as_str)
                .ok_or_else(|| format!("Le placeholder {token} ne désigne aucune valeur."))?;
            rendered.push_str(item);
        } else {
            let value = parameters
                .get(token)
                .ok_or_else(|| format!("Le placeholder « {token} » n’existe pas."))?;
            if let Some(text) = value.as_str() {
                rendered.push_str(text);
            } else if let Some(number) = value.as_i64() {
                rendered.push_str(&number.to_string());
            } else if let Some(number) = value.as_u64() {
                rendered.push_str(&number.to_string());
            } else {
                return Err(format!(
                    "Le paramètre « {token} » ne peut pas remplir un texte."
                ));
            }
        }
        remainder = &after_open[close + 2..];
    }
    rendered.push_str(remainder);
    if rendered.chars().count() > 20_000 {
        return Err("Le texte généré dépasse 20 000 caractères.".into());
    }
    Ok(rendered)
}

fn parse_list_token(token: &str) -> Option<(&str, usize)> {
    let (key, index) = token.split_once('[')?;
    let index = index.strip_suffix(']')?.parse::<usize>().ok()?;
    Some((key, index))
}

fn first_list_token(template: &str) -> Option<(String, usize)> {
    let open = template.find("{{")?;
    let token_start = open + 2;
    let token_end = template[token_start..].find("}}")? + token_start;
    let (key, index) = parse_list_token(&template[token_start..token_end])?;
    Some((key.to_owned(), index))
}

fn resolve_color(
    parameter_key: Option<&str>,
    literal: Option<&str>,
    parameters: &BTreeMap<String, Value>,
    fallback: &str,
) -> Result<String, String> {
    let color = if let Some(key) = parameter_key {
        parameters
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Le paramètre couleur « {key} » est absent ou invalide."))?
    } else {
        literal.unwrap_or(fallback)
    };
    if super::parse_color(color).is_none() {
        return Err(format!(
            "La couleur « {color} » doit utiliser le format #RRGGBB."
        ));
    }
    Ok(color.to_owned())
}

fn build_box_style(
    style: &super::template_manifest::TemplateRecipeBoxStyle,
    parameters: &BTreeMap<String, Value>,
) -> Result<TextClipBoxStyle, String> {
    let background_color_hex = match style.background_color_parameter.as_deref() {
        Some(key) => Some(resolve_color(Some(key), None, parameters, "#000000")?),
        None => style.background_color_hex.clone(),
    };
    let border_color_hex = match style.border_color_parameter.as_deref() {
        Some(key) => Some(resolve_color(Some(key), None, parameters, "#FFFFFF")?),
        None => style.border_color_hex.clone(),
    };
    let procedural_flag_pattern = match style.procedural_flag_pattern_parameter.as_deref() {
        Some(key) => {
            let pattern = parameters.get(key).and_then(Value::as_str).ok_or_else(|| {
                format!("Le paramètre de drapeau « {key} » est absent ou invalide.")
            })?;
            match pattern {
                "none" => None,
                "ghana" | "senegal" | "nigeria" => Some(pattern.to_owned()),
                _ => {
                    return Err(format!(
                        "Le motif de drapeau « {pattern} » n’est pas pris en charge."
                    ));
                }
            }
        }
        None => None,
    };
    let procedural_pattern = match style.procedural_pattern_parameter.as_deref() {
        Some(key) => {
            let pattern = parameters.get(key).and_then(Value::as_str).ok_or_else(|| {
                format!("Le paramètre de motif motion « {key} » est absent ou invalide.")
            })?;
            if super::composition::is_supported_procedural_motion_pattern(pattern) {
                Some(pattern.to_owned())
            } else {
                return Err(format!(
                    "Le motif motion « {pattern} » n’est pas pris en charge."
                ));
            }
        }
        None => match style.procedural_pattern.as_deref() {
            Some(pattern)
                if super::composition::is_supported_procedural_motion_pattern(pattern) =>
            {
                Some(pattern.to_owned())
            }
            Some(pattern) => {
                return Err(format!(
                    "Le motif motion « {pattern} » n’est pas pris en charge."
                ));
            }
            None => None,
        },
    };
    let html_widget = style
        .html_widget
        .as_ref()
        .map(|widget| {
            let html_template = render_text_template(&widget.html_template, parameters)?;
            Ok::<_, String>(super::vector_rig::HtmlWidgetSpec {
                html_template,
                css_template: widget.css_template.clone(),
                badge_label: widget.badge_label.clone(),
            })
        })
        .transpose()?;
    let code_motion = style
        .code_motion
        .as_ref()
        .map(|spec| {
            let mut updated = spec.clone();
            if updated.entry_source.contains("{{") {
                updated.entry_source = render_text_template(&updated.entry_source, parameters)?;
                super::code_motion::validate_code_motion(&updated)?;
            }
            Ok::<_, String>(updated)
        })
        .transpose()?;
    Ok(TextClipBoxStyle {
        width_percent: style.width_percent,
        height_percent: style.height_percent,
        background_color_hex,
        border_color_hex,
        border_width_px: style.border_width_px,
        corner_radius_px: style.corner_radius_px,
        padding_x_px: style.padding_x_px,
        padding_y_px: style.padding_y_px,
        procedural_flag_pattern,
        procedural_pattern,
        vector_rig: style.vector_rig.clone(),
        html_widget,
        code_motion,
    })
}

fn compute_auto_shrunk_font_size(
    text: &str,
    base_font_size: f32,
    min_font_size: Option<f32>,
    width_percent: Option<f32>,
    composition_width: f64,
) -> f32 {
    let Some(min_px) = min_font_size else {
        return base_font_size;
    };
    let longest_line_chars = text
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0) as f64;
    if longest_line_chars <= 1.0 {
        return base_font_size;
    }
    let box_px =
        composition_width * f64::from(width_percent.unwrap_or(84.0).clamp(10.0, 100.0)) / 100.0;
    let estimated_fit =
        (box_px / (longest_line_chars * 0.58)).max(f64::from(min_px.max(8.0))) as f32;
    base_font_size
        .min(estimated_fit)
        .max(min_px.min(base_font_size))
}

fn apply_media_style_transform(
    composition: &Composition,
    style: &super::template_manifest::TemplateRecipeStyle,
    asset_width: u32,
    asset_height: u32,
    clip_id: &str,
    keyframes: &mut Vec<CompositionKeyframe>,
) {
    let box_style = style.box_style.as_ref();
    if style.x_percent.is_none()
        && style.y_percent.is_none()
        && box_style.is_none_or(|box_style| {
            box_style.width_percent.is_none() && box_style.height_percent.is_none()
        })
    {
        return;
    }

    let width = f64::from(composition.width.max(1));
    let height = f64::from(composition.height.max(1));
    let source_width = f64::from(asset_width.max(1));
    let source_height = f64::from(asset_height.max(1));
    let base_scale = (width / source_width).min(height / source_height);
    let target_width = width
        * f64::from(
            box_style
                .and_then(|style| style.width_percent)
                .unwrap_or(100.0),
        )
        / 100.0;
    let target_height = height
        * f64::from(
            box_style
                .and_then(|style| style.height_percent)
                .unwrap_or(100.0),
        )
        / 100.0;
    let fit_scale = (target_width / (source_width * base_scale.max(0.0001)))
        .min(target_height / (source_height * base_scale.max(0.0001)))
        .clamp(0.01, 20.0);
    let offset_x = width * f64::from(style.x_percent.unwrap_or(50.0)) / 100.0 - width / 2.0;
    let offset_y = height * f64::from(style.y_percent.unwrap_or(50.0)) / 100.0 - height / 2.0;

    for (property, base_value, is_scale) in [
        (AnimationProperty::PositionX, offset_x, false),
        (AnimationProperty::PositionY, offset_y, false),
        (AnimationProperty::ScaleX, fit_scale, true),
        (AnimationProperty::ScaleY, fit_scale, true),
    ] {
        let mut found = false;
        for keyframe in keyframes
            .iter_mut()
            .filter(|keyframe| keyframe.property == property)
        {
            found = true;
            keyframe.value = if is_scale {
                keyframe.value * base_value
            } else {
                keyframe.value + base_value
            };
        }
        if !found {
            keyframes.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: clip_id.to_owned(),
                property,
                frame: 0,
                value: base_value,
                interpolation: KeyframeInterpolation::default(),
            });
        }
    }
}

fn compile_keyframes(
    composition: &Composition,
    recipe: &TemplateRecipeClip,
    clip_id: &str,
    target_clip_duration_us: i64,
) -> Result<Vec<CompositionKeyframe>, String> {
    let maximum_frame = max_keyframe_frame(composition, target_clip_duration_us);
    let mut keyframes = recipe
        .keyframes
        .iter()
        .map(|keyframe| {
            let offset_us = map_keyframe_offset(
                keyframe.offset_us,
                recipe.duration_us,
                target_clip_duration_us,
                keyframe.timing_anchor.unwrap_or_default(),
            );
            let mut compiled = compile_keyframe(composition, keyframe, clip_id, offset_us)?;
            compiled.frame = compiled.frame.min(maximum_frame);
            Ok(Some(compiled))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut property_indices: HashMap<AnimationProperty, Vec<usize>> = HashMap::new();
    for (index, keyframe) in keyframes.iter().enumerate() {
        let Some(keyframe) = keyframe else {
            continue;
        };
        property_indices
            .entry(keyframe.property)
            .or_default()
            .push(index);
    }
    for indices in property_indices.values_mut() {
        indices.sort_by_key(|index| {
            keyframes[*index]
                .as_ref()
                .map_or((u32::MAX, *index), |keyframe| (keyframe.frame, *index))
        });
        let frames = indices
            .iter()
            .map(|index| keyframes[*index].as_ref().unwrap().frame)
            .collect::<Vec<_>>();
        for (index, frame) in indices
            .iter()
            .copied()
            .zip(monotonic_keyframe_frames(&frames, maximum_frame))
        {
            if let (Some(keyframe), Some(frame)) = (&mut keyframes[index], frame) {
                keyframe.frame = frame;
            } else {
                keyframes[index] = None;
            }
        }
    }
    Ok(keyframes.into_iter().flatten().collect())
}

fn compile_keyframe(
    composition: &Composition,
    keyframe: &TemplateRecipeKeyframe,
    clip_id: &str,
    offset_us: i64,
) -> Result<CompositionKeyframe, String> {
    let property = match keyframe.property.as_str() {
        "position_x" => AnimationProperty::PositionX,
        "position_y" => AnimationProperty::PositionY,
        "scale_x" => AnimationProperty::ScaleX,
        "scale_y" => AnimationProperty::ScaleY,
        "rotation_degrees" => AnimationProperty::RotationDegrees,
        "opacity" => AnimationProperty::Opacity,
        _ => return Err("La recette contient une propriété animée inconnue.".into()),
    };
    let interpolation = match keyframe.interpolation.as_ref() {
        None => KeyframeInterpolation::default(),
        Some(super::template_manifest::TemplateKeyframeInterpolation::Preset(name)) => {
            match name.as_str() {
                "linear" => KeyframeInterpolation::Linear,
                "hold" => KeyframeInterpolation::Hold,
                "ease_out" => KeyframeInterpolation::CubicBezier {
                    x1: 0.16,
                    y1: 1.0,
                    x2: 0.3,
                    y2: 1.0,
                },
                "snappy" => KeyframeInterpolation::CubicBezier {
                    x1: 0.2,
                    y1: 0.9,
                    x2: 0.2,
                    y2: 1.0,
                },
                "spring_overshoot" => KeyframeInterpolation::CubicBezier {
                    x1: 0.34,
                    y1: 1.56,
                    x2: 0.64,
                    y2: 1.0,
                },
                other => return Err(format!("Interpolation de clé inconnue : {other}.")),
            }
        }
        Some(super::template_manifest::TemplateKeyframeInterpolation::CubicBezier {
            x1,
            y1,
            x2,
            y2,
            ..
        }) => KeyframeInterpolation::CubicBezier {
            x1: *x1,
            y1: *y1,
            x2: *x2,
            y2: *y2,
        },
    };
    Ok(CompositionKeyframe {
        keyframe_id: uuid::Uuid::new_v4().to_string(),
        clip_id: clip_id.to_owned(),
        property,
        frame: us_to_frame(composition, offset_us),
        value: keyframe.value,
        interpolation,
    })
}

pub fn template_instance_summary(instance: &TemplateInstanceMetadata) -> Value {
    json!({
        "instance_id": instance.instance_id,
        "template_id": instance.template_id,
        "template_version": instance.template_version,
        "category": instance.category,
        "master_clip_id": instance.master_clip_id,
        "member_clip_ids": instance.member_clip_ids,
        "role_clip_ids": instance.role_clip_ids,
        "track_ids": instance.track_ids,
        "parameters": parameter_object(&instance.parameters),
        "start_us": instance.start_us,
        "duration_us": instance.duration_us,
        "is_collapsed": instance.is_collapsed,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        GeneratedTemplateClip, apply_template, apply_template_component,
        apply_template_manifest_with_options, build_recipe_clip, find_any_manifest,
        resolve_pooled_template_track,
    };
    use crate::editing_studio::{
        AnimationProperty, Composition, CompositionAspectRatio, CompositionAsset,
        CompositionAssetKind, TextAlignment, TextClip, TextClipBoxStyle,
    };
    use serde_json::{Map, json};

    fn portrait_composition() -> Composition {
        Composition::blank_with_aspect_ratio(
            "template-test-project",
            "Template test",
            CompositionAspectRatio::Portrait9x16,
        )
    }

    #[test]
    fn quiz_template_inserts_native_clips_in_one_linked_macro() {
        let mut composition = portrait_composition();
        let instance = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            2_000_000,
            &Map::new(),
            None,
        )
        .unwrap();

        assert_eq!(composition.quiz_clips.len(), 0);
        assert_eq!(composition.text_clips.len(), 15);
        assert_eq!(instance.member_clip_ids.len(), composition.text_clips.len());
        assert_eq!(composition.linked_clip_groups.len(), 1);
        assert_eq!(
            composition.linked_clip_groups[0].len(),
            instance.member_clip_ids.len()
        );
        assert_eq!(composition.template_instances, vec![instance]);
        let instance = composition.template_instances.last().unwrap();
        let question = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == instance.role_clip_ids["question_text"][0])
            .unwrap();
        assert_eq!((question.x_percent, question.y_percent), (50.0, 18.0));
        let clue_frame = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == instance.role_clip_ids["clue_frame"][0])
            .unwrap();
        assert_eq!((clue_frame.x_percent, clue_frame.y_percent), (50.0, 38.0));
        assert_eq!(
            clue_frame.box_style.as_ref().unwrap().width_percent,
            Some(80.0)
        );
        let first_option = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == instance.role_clip_ids["option_text"][0])
            .unwrap();
        assert_eq!(
            (first_option.x_percent, first_option.y_percent),
            (50.0, 48.0)
        );
        composition.validate().unwrap();
    }

    #[test]
    fn title_card_basic_keeps_its_portrait_layout() {
        let mut composition = portrait_composition();
        let instance =
            apply_template(&mut composition, "title-card-basic", 0, &Map::new(), None).unwrap();
        let title = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == instance.role_clip_ids["title_text"][0])
            .unwrap();
        let subtitle = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == instance.role_clip_ids["subtitle_text"][0])
            .unwrap();

        assert_eq!(
            (title.x_percent, title.y_percent, title.font_size_px),
            (50.0, 42.0, 72.0)
        );
        assert_eq!(
            (
                subtitle.x_percent,
                subtitle.y_percent,
                subtitle.font_size_px
            ),
            (50.0, 56.0, 31.0)
        );
        composition.validate().unwrap();
    }

    #[test]
    fn fable_css_wave_card_uses_native_graphics_and_editable_text_without_media_assets() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "fable-css-test",
            "Fable CSS",
            CompositionAspectRatio::Landscape16x9,
        );
        let instance = apply_template(
            &mut composition,
            "fable-css-wave-card",
            0,
            &Map::new(),
            None,
        )
        .unwrap();

        assert_eq!(composition.graphic_clips.len(), 3);
        assert_eq!(composition.text_clips.len(), 6);
        assert!(composition.assets.is_empty());
        assert!(composition.video_clips.is_empty());
        assert!(composition.image_clips.is_empty());
        assert!(composition.audio_clips.is_empty());
        assert_eq!(instance.member_clip_ids.len(), 9);

        let graphic = |role: &str| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| instance.role_clip_ids[role].contains(&clip.clip_id))
                .unwrap()
        };
        let frame = graphic("window_frame");
        assert_eq!(frame.label, "Cadre de fenêtre");
        assert!(frame.box_style.vector_rig.is_some());
        assert!(frame.box_style.border_color_hex.is_some());

        let grid = graphic("wave_grid");
        assert_eq!(grid.label, "Grille animée 7×7");
        assert!(grid.box_style.vector_rig.is_some());
        assert!(grid.box_style.border_color_hex.is_none());
        assert!(grid.box_style.background_color_hex.is_none());
        assert_ne!(frame.track_id, grid.track_id);

        let filename = composition
            .text_clips
            .iter()
            .find(|clip| instance.role_clip_ids["window_filename"].contains(&clip.clip_id))
            .unwrap();
        assert_eq!(filename.text, "  wave.css");
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.text == "a css animation")
        );
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.text == "@keyframes")
        );
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.text.contains("wave {"))
        );

        let motion_layer = grid.as_motion_layer();
        assert!(motion_layer.text.is_empty());
        assert_eq!(motion_layer.color_hex, grid.color_hex);
        assert_eq!(motion_layer.box_style.as_ref(), Some(&grid.box_style));
        composition.validate().unwrap();
    }

    #[test]
    fn template_update_reuses_clip_ids_and_keeps_omitted_parameters() {
        let mut composition = portrait_composition();
        let first = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            2_000_000,
            &Map::new(),
            None,
        )
        .unwrap();
        let question_clip_id = first.role_clip_ids["question_text"][0].clone();
        let parameters = json!({ "question": "Quelle est la capitale du Bénin ?" })
            .as_object()
            .unwrap()
            .clone();

        let updated = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            2_000_000,
            &parameters,
            Some(&first.instance_id),
        )
        .unwrap();

        assert_eq!(updated.member_clip_ids, first.member_clip_ids);
        assert_eq!(updated.parameters["subject"], "Culture générale");
        assert_eq!(
            updated.parameters["question"],
            "Quelle est la capitale du Bénin ?"
        );
        assert_eq!(
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == question_clip_id)
                .map(|clip| clip.text.as_str()),
            Some("Quelle est la capitale du Bénin ?")
        );
        composition.validate().unwrap();
    }

    #[test]
    fn upgrade_instance_from_v1_to_v2_preserves_compatible_parameters_and_manual_text() {
        let mut composition = portrait_composition();
        let mut v1 = find_any_manifest("title-card-basic").unwrap();
        v1.id = "template-upgrade-contract".into();
        v1.version = 1;
        let mut legacy_parameter = v1.parameters[2].clone();
        legacy_parameter.key = "legacyAccent".into();
        legacy_parameter.label = "Ancien accent".into();
        v1.parameters.push(legacy_parameter);
        let parameters = json!({ "title": "Titre initial" })
            .as_object()
            .unwrap()
            .clone();
        let first = apply_template_manifest_with_options(
            &mut composition,
            v1.clone(),
            0,
            &parameters,
            None,
            false,
        )
        .unwrap();
        let title_clip_id = first.role_clip_ids["title_text"][0].clone();
        composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == title_clip_id)
            .unwrap()
            .text = "Titre modifié à la main".into();

        let mut v2 = v1.clone();
        v2.version = 2;
        v2.parameters
            .retain(|parameter| parameter.key != "legacyAccent");
        let before_denied_upgrade = composition.clone();
        assert!(
            apply_template_manifest_with_options(
                &mut composition,
                v2.clone(),
                0,
                &Map::new(),
                Some(&first.instance_id),
                false,
            )
            .is_err()
        );
        assert_eq!(composition, before_denied_upgrade);

        let upgraded = apply_template_manifest_with_options(
            &mut composition,
            v2,
            0,
            &Map::new(),
            Some(&first.instance_id),
            true,
        )
        .unwrap();
        assert_eq!(upgraded.template_version, 2);
        assert_eq!(upgraded.parameters["title"], "Titre initial");
        assert!(!upgraded.parameters.contains_key("legacyAccent"));
        assert_eq!(
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == title_clip_id)
                .unwrap()
                .text,
            "Titre modifié à la main"
        );
        composition.validate().unwrap();
    }

    #[test]
    fn downgrade_instance_from_v2_to_v1_is_rejected() {
        let mut composition = portrait_composition();
        let mut v1 = find_any_manifest("title-card-basic").unwrap();
        v1.id = "template-downgrade-contract".into();
        v1.version = 1;
        let first = apply_template_manifest_with_options(
            &mut composition,
            v1.clone(),
            0,
            &Map::new(),
            None,
            false,
        )
        .unwrap();
        let mut v2 = v1.clone();
        v2.version = 2;
        apply_template_manifest_with_options(
            &mut composition,
            v2,
            0,
            &Map::new(),
            Some(&first.instance_id),
            true,
        )
        .unwrap();
        let before_downgrade = composition.clone();
        let error = apply_template_manifest_with_options(
            &mut composition,
            v1,
            0,
            &Map::new(),
            Some(&first.instance_id),
            true,
        )
        .unwrap_err();
        assert!(error.contains("rétrogradation"));
        assert_eq!(composition, before_downgrade);
    }

    #[test]
    fn optional_asset_with_placeholder_box_fallback_creates_graphic_placeholder() {
        use crate::editing_studio::template_manifest::TemplateManifest;

        let manifest: TemplateManifest = serde_json::from_value(json!({
            "id": "optional-media-placeholder",
            "version": 1,
            "category": "Test",
            "name": "Média optionnel",
            "description": "Contrat de slot média absent.",
            "durationSecondsDefault": 2,
            "durationSecondsRange": [1, 5],
            "supportedAspectRatios": ["9:16"],
            "parameters": [{
                "key": "hero",
                "type": "asset_id",
                "label": "Image héros",
                "required": false,
                "optionalMediaFallback": "placeholder_box"
            }],
            "timelineRecipe": {
                "tracks": [{"name": "T_Video", "kind": "video"}],
                "clips": [
                    {
                        "role": "title", "kind": "text", "track": "T_Video",
                        "offsetUs": 0, "durationUs": 2_000_000, "textTemplate": "Titre",
                        "style": {"colorHex": "#FFFFFF"}
                    },
                    {
                        "role": "hero", "kind": "image", "track": "T_Video",
                        "offsetUs": 0, "durationUs": 2_000_000, "parameterKey": "hero",
                        "style": {
                            "xPercent": 50, "yPercent": 55,
                            "boxStyle": {"widthPercent": 72, "heightPercent": 38}
                        }
                    }
                ]
            }
        }))
        .unwrap();
        let mut composition = portrait_composition();
        let instance = apply_template_manifest_with_options(
            &mut composition,
            manifest,
            0,
            &json!({ "hero": null }).as_object().unwrap().clone(),
            None,
            false,
        )
        .unwrap();
        let clip_id = instance.role_clip_ids["hero"][0].clone();
        let placeholder = composition
            .graphic_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .unwrap();
        assert_eq!(placeholder.placeholder_label.as_deref(), Some("Média à associer : Image héros"));
        assert_eq!(placeholder.box_style.width_percent, Some(72.0));
        assert_eq!(placeholder.box_style.height_percent, Some(38.0));
        assert_eq!(placeholder.as_motion_layer().text, "Média à associer : Image héros");
        composition.validate().unwrap();
    }

    #[test]
    fn template_update_removes_a_split_suffix_from_the_original_macro_role() {
        let mut composition = portrait_composition();
        let first = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            2_000_000,
            &Map::new(),
            None,
        )
        .unwrap();
        let original_id = first.role_clip_ids["question_label"][0].clone();
        let mut split = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == original_id)
            .unwrap()
            .clone();
        let original = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == original_id)
            .unwrap();
        let original_duration_us = original.duration_us;
        original.duration_us /= 2;
        split.clip_id = "template-test-split-suffix".into();
        split.start_us = original.start_us + original.duration_us;
        split.duration_us = original_duration_us - original.duration_us;
        composition.text_clips.push(split);
        composition.attach_split_clip_to_linked_group(&original_id, "template-test-split-suffix");

        assert!(
            composition.template_instances[0]
                .member_clip_ids
                .contains(&"template-test-split-suffix".to_owned())
        );
        assert!(
            composition.template_instances[0].role_clip_ids["question_label"]
                .contains(&"template-test-split-suffix".to_owned())
        );
        composition.validate().unwrap();

        let updated = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            2_000_000,
            &Map::new(),
            Some(&first.instance_id),
        )
        .unwrap();

        assert!(
            !composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "template-test-split-suffix")
        );
        assert_eq!(updated.member_clip_ids.len(), 15);
        assert_eq!(composition.linked_clip_groups[0].len(), 15);
        composition.validate().unwrap();
    }

    #[test]
    fn invalid_quiz_parameters_leave_the_composition_unchanged() {
        let mut composition = portrait_composition();
        let original = composition.clone();
        let parameters = json!({ "options": ["A", "B"], "correctIndex": 2 })
            .as_object()
            .unwrap()
            .clone();

        assert!(
            apply_template(
                &mut composition,
                "quiz-scanner-dynamic",
                0,
                &parameters,
                None,
            )
            .is_err()
        );
        assert_eq!(composition, original);
    }

    #[test]
    fn quiz_template_recipe_keeps_vertical_layout_and_preserves_manual_keyframes() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "template-test-project",
            "Vertical template test",
            CompositionAspectRatio::Portrait9x16,
        );
        composition.assets.push(CompositionAsset {
            asset_id: "clue-image".into(),
            kind: CompositionAssetKind::Image,
            name: "clue.png".into(),
            path: "C:/fixture/clue.png".into(),
            sha256: "a".repeat(64),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        let parameters = json!({ "clueImage": "clue-image" })
            .as_object()
            .unwrap()
            .clone();
        let instance = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            0,
            &parameters,
            None,
        )
        .unwrap();

        let clip_for_role = |role: &str| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == instance.role_clip_ids[role][0])
                .unwrap()
        };
        let question = clip_for_role("question_text");
        assert_eq!((question.x_percent, question.y_percent), (50.0, 18.0));
        assert_eq!(question.font_size_px, 42.0);
        assert_eq!(
            question.alignment,
            crate::editing_studio::TextAlignment::Center
        );
        assert_eq!(
            question.box_style.as_ref().unwrap().width_percent,
            Some(88.0)
        );

        let clue_frame = clip_for_role("clue_frame");
        assert_eq!((clue_frame.x_percent, clue_frame.y_percent), (50.0, 38.0));
        let clue_box = clue_frame.box_style.as_ref().unwrap();
        assert_eq!(clue_box.width_percent, Some(80.0));
        assert_eq!(clue_box.height_percent, Some(29.0));

        let first_option = clip_for_role("option_text");
        assert_eq!(
            (first_option.x_percent, first_option.y_percent),
            (50.0, 48.0)
        );
        assert_eq!(
            first_option.alignment,
            crate::editing_studio::TextAlignment::Center
        );
        assert_eq!(
            first_option.box_style.as_ref().unwrap().width_percent,
            Some(84.0)
        );

        let clue_media_id = &instance.role_clip_ids["clue_media"][0];
        let custom_keyframe_id = "custom-clue-rotation";
        composition
            .keyframes
            .push(crate::editing_studio::CompositionKeyframe {
                keyframe_id: custom_keyframe_id.into(),
                clip_id: clue_media_id.clone(),
                property: AnimationProperty::RotationDegrees,
                frame: 12,
                value: 7.0,
                interpolation: crate::editing_studio::KeyframeInterpolation::default(),
            });

        let updated = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            0,
            &parameters,
            Some(&instance.instance_id),
        )
        .unwrap();
        assert_eq!(updated.member_clip_ids, instance.member_clip_ids);
        assert!(composition.keyframes.iter().any(|keyframe| {
            keyframe.keyframe_id == custom_keyframe_id
                && keyframe.property == AnimationProperty::RotationDegrees
                && keyframe.frame == 12
                && (keyframe.value - 7.0).abs() < 0.001
        }));
        composition.validate().unwrap();
    }

    #[test]
    fn quiz_template_still_rejects_unsupported_aspect_ratios_without_mutation() {
        let mut composition = Composition::blank("template-test-project", "Square template test");
        composition.width = 1080;
        composition.height = 1080;
        composition.aspect_ratio = None;
        let original = composition.clone();

        assert!(
            apply_template(
                &mut composition,
                "quiz-scanner-dynamic",
                0,
                &Map::new(),
                None,
            )
            .is_err()
        );
        assert_eq!(composition, original);
    }

    fn motion_manifests() -> Vec<crate::editing_studio::TemplateManifest> {
        crate::editing_studio::bundled_manifests()
            .unwrap()
            .into_iter()
            .filter(|manifest| manifest.category == "motion")
            .collect()
    }

    #[test]
    fn motion_templates_are_bounded_decomposable_and_support_both_ratios() {
        let manifests = motion_manifests();
        assert!(
            !manifests.is_empty(),
            "Le catalogue motion doit être enregistré dans BUILTIN_MANIFESTS."
        );
        for manifest in &manifests {
            let [shortest, longest] = manifest.duration_seconds_range;
            assert!(
                shortest >= 2 && shortest <= longest && longest <= 30,
                "{} sort des bornes motion.",
                manifest.id
            );
            assert!(
                ["16:9", "9:16"]
                    .iter()
                    .all(|ratio| manifest.supported_aspect_ratios.iter().any(|r| r == ratio)),
                "{} doit couvrir les deux formats de composition.",
                manifest.id
            );
            assert!(
                manifest.timeline_recipe.tracks.len() <= 5,
                "{} dépasse les 5 pistes sémantiques.",
                manifest.id
            );
            assert!(
                manifest
                    .timeline_recipe
                    .tracks
                    .first()
                    .is_some_and(|track| track.name == "V_Fond"),
                "{} doit ouvrir sa recette sur la piste V_Fond.",
                manifest.id
            );
        }
    }

    #[test]
    fn motion_templates_apply_in_both_ratios_with_supported_procedural_patterns() {
        for manifest in motion_manifests() {
            for ratio in [
                CompositionAspectRatio::Landscape16x9,
                CompositionAspectRatio::Portrait9x16,
            ] {
                let mut composition =
                    Composition::blank_with_aspect_ratio("motion-test-project", "Motion", ratio);
                let instance = apply_template(&mut composition, &manifest.id, 0, &Map::new(), None)
                    .unwrap_or_else(|error| panic!("{} ({ratio:?}) : {error}", manifest.id));
                composition.validate().unwrap();
                assert_eq!(
                    instance.member_clip_ids.len(),
                    instance.role_clip_ids.values().map(Vec::len).sum::<usize>()
                );
                assert!(instance.is_collapsed);
                let patterned = composition
                    .text_clips
                    .iter()
                    .filter_map(|clip| clip.box_style.as_ref()?.procedural_pattern.clone())
                    .collect::<Vec<_>>();
                // Les gabarits de données VD4 composent des cartes sans motif procédural.
                const CARD_ONLY: [&str; 6] = [
                    "bento-spec-scorecard",
                    "data-chart-reveal",
                    "map-route-callout",
                    "press-clipping-highlight",
                    "ranking-comic-panel-flow",
                    "ui-social-chat-mockup",
                ];
                assert!(
                    !patterned.is_empty() || CARD_ONLY.contains(&manifest.id.as_str()),
                    "{} ne pose aucun motif procédural.",
                    manifest.id
                );
                for pattern in patterned {
                    assert!(
                        crate::editing_studio::is_supported_procedural_motion_pattern(&pattern),
                        "{} pose un motif inconnu.",
                        manifest.id
                    );
                }
            }
        }
    }

    #[test]
    fn motion_template_update_preserves_collapsed_state_and_hidden_backdrop() {
        let manifest = motion_manifests().remove(0);
        let mut composition = Composition::blank_with_aspect_ratio(
            "motion-test-project",
            "Motion",
            CompositionAspectRatio::Landscape16x9,
        );
        let instance =
            apply_template(&mut composition, &manifest.id, 0, &Map::new(), None).unwrap();
        let backdrop_track_id = instance.track_ids["V_Fond"].clone();
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == backdrop_track_id)
            .unwrap()
            .visible = false;
        let mut updated = instance.clone();
        updated.is_collapsed = false;
        composition.template_instances = vec![updated.clone()];

        let parameters = json!({ "durationSeconds": 8 }).as_object().unwrap().clone();
        let reapplied = apply_template(
            &mut composition,
            &manifest.id,
            0,
            &parameters,
            Some(&instance.instance_id),
        )
        .unwrap();

        assert!(!reapplied.is_collapsed);
        assert_eq!(
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == backdrop_track_id)
                .map(|track| track.visible),
            Some(false),
            "Le repli Overlay doit survivre à une mise à jour paramétrique."
        );
        assert_eq!(reapplied.duration_us, 8_000_000);
        composition.validate().unwrap();
    }

    #[test]
    fn apply_template_component_poses_one_brick_without_its_backdrop() {
        let manifest = motion_manifests().remove(0);
        let brick = manifest
            .timeline_recipe
            .tracks
            .iter()
            .find(|track| track.name != "V_Fond")
            .unwrap()
            .name
            .clone();
        let mut composition = Composition::blank_with_aspect_ratio(
            "motion-test-project",
            "Motion",
            CompositionAspectRatio::Landscape16x9,
        );
        let before_tracks = composition.tracks.len();

        let clip_ids = apply_template_component(
            &mut composition,
            &manifest.id,
            &brick,
            None,
            1_500_000,
            &Map::new(),
        )
        .unwrap();

        assert!(!clip_ids.is_empty());
        composition.validate().unwrap();
        assert!(composition.template_instances.is_empty());
        assert_eq!(composition.tracks.len(), before_tracks + 1);
        assert!(
            composition
                .tracks
                .iter()
                .any(|track| track.name == format!("brique/{}/{}", manifest.id, brick))
        );
        assert!(
            composition
                .text_clips
                .iter()
                .all(|clip| clip.start_us >= 1_500_000)
        );
        assert_eq!(
            composition
                .text_clips
                .iter()
                .map(|clip| clip.start_us)
                .min()
                .unwrap(),
            1_500_000,
            "La brique doit démarrer exactement à l'instant demandé."
        );
        if clip_ids.len() >= 2 {
            assert_eq!(composition.linked_clip_groups.len(), 1);
        }

        let reused = apply_template_component(
            &mut composition,
            &manifest.id,
            &brick,
            None,
            6_000_000,
            &Map::new(),
        )
        .unwrap();
        assert_eq!(reused.len(), clip_ids.len());
        assert_eq!(composition.tracks.len(), before_tracks + 1);
        composition.validate().unwrap();
    }

    #[test]
    fn apply_template_component_rejects_unknown_bricks_and_locked_targets() {
        let manifest = motion_manifests().remove(0);
        let mut composition = Composition::blank_with_aspect_ratio(
            "motion-test-project",
            "Motion",
            CompositionAspectRatio::Landscape16x9,
        );
        let original = composition.clone();
        assert!(
            apply_template_component(
                &mut composition,
                &manifest.id,
                "V_Inexistante",
                None,
                0,
                &Map::new(),
            )
            .is_err()
        );
        assert_eq!(composition, original);

        composition.tracks[0].locked = true;
        let locked_id = composition.tracks[0].track_id.clone();
        assert!(
            apply_template_component(
                &mut composition,
                &manifest.id,
                &manifest.timeline_recipe.tracks[1].name,
                Some(&locked_id),
                0,
                &Map::new(),
            )
            .is_err()
        );
    }

    #[test]
    fn integer_parameters_can_fill_a_text_template() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "template-test-project",
            "Template test",
            CompositionAspectRatio::Portrait9x16,
        );
        let instance =
            apply_template(&mut composition, "title-card-basic", 0, &Map::new(), None).unwrap();
        let manifest = crate::editing_studio::find_manifest("title-card-basic").unwrap();
        let recipe = manifest
            .timeline_recipe
            .clips
            .iter()
            .find(|clip| clip.role == "title_text")
            .unwrap();
        let mut parameters = Map::new();
        parameters.insert("durationSeconds".into(), json!(9));
        let resolved = crate::editing_studio::resolve_parameters(&manifest, &parameters).unwrap();
        let clip = build_recipe_clip(
            &composition,
            &manifest,
            recipe,
            &resolved,
            "integer-token".into(),
            &instance.track_ids["V_Titre"],
            0,
            3_000_000,
            "9:16",
        );
        assert!(clip.is_ok());

        let mut manifest_with_number = manifest.clone();
        manifest_with_number
            .timeline_recipe
            .clips
            .iter_mut()
            .find(|clip| clip.role == "title_text")
            .unwrap()
            .text_template = "T{{durationSeconds}}".into();
        let recipe = manifest_with_number
            .timeline_recipe
            .clips
            .iter()
            .find(|clip| clip.role == "title_text")
            .unwrap();
        let generated = build_recipe_clip(
            &composition,
            &manifest_with_number,
            recipe,
            &resolved,
            "integer-token".into(),
            &instance.track_ids["V_Titre"],
            0,
            3_000_000,
            "9:16",
        )
        .unwrap();
        match generated {
            GeneratedTemplateClip::Text { clip, .. } => assert_eq!(clip.text, "T9"),
            _ => panic!("Le rôle titre doit rester un calque texte."),
        }
    }

    #[test]
    fn unknown_procedural_motion_patterns_are_rejected() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "motion-test-project",
            "Motion",
            CompositionAspectRatio::Landscape16x9,
        );
        composition.text_clips.push(TextClip {
            clip_id: "bad-pattern".into(),
            track_id: composition.tracks[0].track_id.clone(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "X".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: Some(TextClipBoxStyle {
                procedural_pattern: Some("not_a_real_pattern".into()),
                ..TextClipBoxStyle::default()
            }),
        });
        assert!(composition.validate().is_err());
    }

    #[test]
    fn prune_empty_template_tracks_keeps_referenced_and_occupied_tracks() {
        let manifest = motion_manifests().remove(0);
        let mut composition = Composition::blank_with_aspect_ratio(
            "motion-test-project",
            "Motion",
            CompositionAspectRatio::Landscape16x9,
        );
        let before_tracks = composition.tracks.len();
        let clip_ids = apply_template_component(
            &mut composition,
            &manifest.id,
            &manifest.timeline_recipe.tracks[1].name,
            None,
            0,
            &Map::new(),
        )
        .unwrap();
        assert_eq!(composition.tracks.len(), before_tracks + 1);

        composition.text_clips.clear();
        composition.keyframes.clear();
        for group in &mut composition.linked_clip_groups {
            group.clear();
        }
        composition.linked_clip_groups.clear();
        let _ = clip_ids;
        composition.prune_empty_template_tracks();
        assert_eq!(composition.tracks.len(), before_tracks);
        assert!(!composition.tracks.is_empty());
    }

    #[test]
    fn track_pooling_allows_dropping_many_templates_with_compact_tracks() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "pool-test-project",
            "Pool test",
            CompositionAspectRatio::Landscape16x9,
        );
        let ids = [
            "tech-terminal-punch",
            "agent-tree-minimal",
            "product-tilt-sphere",
            "neural-metric-explainer",
            "epic-chronology-glow",
        ];
        let mut tracks_after_first_pass = 0;
        for slot in 0..15 {
            let template_id = ids[slot % ids.len()];
            let start_us = (slot as i64) * 25_000_000;
            apply_template(&mut composition, template_id, start_us, &Map::new(), None)
                .unwrap_or_else(|e| panic!("slot {slot} ({template_id}): {e}"));
            if slot + 1 == ids.len() {
                tracks_after_first_pass = composition.tracks.len();
            }
        }
        assert_eq!(composition.template_instances.len(), 15);
        assert!(
            composition.tracks.len() <= super::super::MAX_COMPOSITION_TRACKS,
            "tracks exceeded {}: {}",
            super::super::MAX_COMPOSITION_TRACKS,
            composition.tracks.len()
        );
        // Les dix instances suivantes réutilisent le pool : aucune piste neuve.
        assert_eq!(
            composition.tracks.len(),
            tracks_after_first_pass,
            "expected pooled reuse to keep tracks compact, got {:?}",
            composition
                .tracks
                .iter()
                .map(|track| track.name.as_str())
                .collect::<Vec<_>>()
        );
        composition.validate().unwrap();
    }

    #[test]
    fn consecutive_template_insertions_fill_more_than_32_tracks() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "wide-track-test-project",
            "Wide track test",
            CompositionAspectRatio::Landscape16x9,
        );
        let ids = [
            "tech-terminal-punch",
            "agent-tree-minimal",
            "product-tilt-sphere",
            "neural-metric-explainer",
            "epic-chronology-glow",
        ];
        // Tous les gabarits partent au même instant : aucune piste déjà occupée
        // ne peut être recyclée, donc le montage dépasse largement l'ancien plafond.
        for slot in 0..40 {
            let template_id = ids[slot % ids.len()];
            apply_template(&mut composition, template_id, 0, &Map::new(), None)
                .unwrap_or_else(|e| panic!("slot {slot} ({template_id}): {e}"));
        }
        assert_eq!(composition.template_instances.len(), 40);
        assert!(
            composition.tracks.len() > 32,
            "expected the widened track budget to accept the montage, got {}",
            composition.tracks.len()
        );
        composition.validate().unwrap();
    }

    #[test]
    fn pooled_track_reuses_a_template_track_outside_its_occupancy() {
        let mut composition = portrait_composition();
        while composition.tracks.len() < 14 {
            composition.add_track();
        }
        let early_track_id = composition.tracks[1].track_id.clone();
        composition.tracks[1].name = "template/early/role".into();
        composition.text_clips.push(TextClip {
            clip_id: "early-clip".into(),
            track_id: early_track_id.clone(),
            start_us: 0,
            duration_us: 4_000_000,
            text: "Early".into(),
            font_size_px: 48.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });

        let assigned = std::collections::BTreeMap::new();
        let overlapping = resolve_pooled_template_track(
            &composition,
            "template/other/role",
            0,
            4_000_000,
            &assigned,
            None,
        );
        assert_ne!(overlapping.as_deref(), Some(early_track_id.as_str()));

        // La même piste reste recyclable dès que l'intervalle demandé est libre.
        let pooled = resolve_pooled_template_track(
            &composition,
            "template/other/role",
            8_000_000,
            12_000_000,
            &assigned,
            None,
        );
        assert_eq!(pooled.as_deref(), Some(early_track_id.as_str()));
    }

    #[test]
    fn vector_rig_bezier_and_auto_shrink_compile_cleanly() {
        let manifest_json = serde_json::json!({
            "id": "rig-test-scene",
            "version": 1,
            "kind": "scene",
            "category": "motion",
            "name": "Rig Test",
            "description": "Test VectorRig + Bezier + AutoShrink",
            "durationSecondsDefault": 6,
            "durationSecondsRange": [5, 15],
            "supportedAspectRatios": ["16:9", "9:16"],
            "skillId": "fable-kinetic-tech",
            "toneTags": ["tech"],
            "intentTags": ["split"],
            "parameters": [
                { "key": "headline", "type": "text", "label": "Titre", "default": "Texte tres long pour verifier auto shrink sur une ligne", "maxChars": 120 }
            ],
            "timelineRecipe": {
                "tracks": [
                    { "name": "V_Fond", "kind": "video" },
                    { "name": "V_Titre", "kind": "video" }
                ],
                "clips": [
                    {
                        "role": "background",
                        "kind": "text",
                        "track": "V_Fond",
                        "offsetUs": 0,
                        "durationUs": 6000000,
                        "textTemplate": "",
                        "style": {
                            "fontSizePx": 8,
                            "xPercent": 50,
                            "yPercent": 50,
                            "boxStyle": {
                                "widthPercent": 100,
                                "heightPercent": 100,
                                "vectorRig": {
                                    "version": 1,
                                    "elements": [
                                        { "kind": "split_backdrop", "split_percent": 50, "orientation": "horizontal", "left_color": "#C6FF33", "right_color": "#FFFFFF" },
                                        { "kind": "bars", "x": 10, "y": 70, "w": 80, "h": 12, "count": 8, "mode": "waveform", "fill": "accent" }
                                    ]
                                }
                            }
                        }
                    },
                    {
                        "role": "headline",
                        "kind": "text",
                        "track": "V_Titre",
                        "offsetUs": 0,
                        "durationUs": 6000000,
                        "parameterKey": "headline",
                        "textTemplate": "{{headline}}",
                        "style": {
                            "fontSizePx": 96,
                            "autoShrinkMinPx": 24,
                            "uppercase": true,
                            "xPercent": 50,
                            "yPercent": 50,
                            "colorHex": "#101216",
                            "boxStyle": { "widthPercent": 50 }
                        },
                        "keyframes": [
                            { "property": "scale_x", "offsetUs": 0, "value": 0.8, "interpolation": "spring_overshoot" },
                            { "property": "scale_x", "offsetUs": 300000, "value": 1.0 }
                        ]
                    }
                ]
            }
        });
        let manifest: super::super::TemplateManifest =
            serde_json::from_value(manifest_json).unwrap();
        super::super::validate_manifest(&manifest).unwrap();

        let composition = Composition::blank_with_aspect_ratio(
            "rig-test",
            "Rig",
            CompositionAspectRatio::Landscape16x9,
        );
        let style = manifest.timeline_recipe.clips[1].effective_style_for("16:9");
        let computed = super::compute_auto_shrunk_font_size(
            "TEXTE TRES LONG POUR VERIFIER AUTO SHRINK SUR UNE LIGNE",
            style.font_size_px.unwrap(),
            style.auto_shrink_min_px,
            style.box_style.as_ref().and_then(|b| b.width_percent),
            f64::from(composition.width),
        );
        assert!((24.0..96.0).contains(&computed), "got {computed}");
        let kf = super::compile_keyframe(
            &composition,
            &manifest.timeline_recipe.clips[1].keyframes[0],
            "c1",
            1_000_000,
        )
        .unwrap();
        assert!(matches!(
            kf.interpolation,
            super::KeyframeInterpolation::CubicBezier { .. }
        ));
        composition.validate().unwrap();
    }
}
