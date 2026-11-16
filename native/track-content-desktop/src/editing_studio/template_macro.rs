use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value, json};

use super::animation::{
    AnimationProperty, CompositionKeyframe, KeyframeInterpolation, us_to_frame,
};
use super::composition::{
    AudioClip, AudioClipKind, Composition, CompositionAspectRatio, CompositionTrack, ImageClip,
    MediaFitMode, TextAlignment, TextClip, TextClipBoxStyle, VideoClip,
};
use super::template_manifest::{
    TemplateManifest, TemplateParameterKind, TemplateRecipeClip, TemplateRecipeClipKind,
    TemplateRecipeKeyframe, aspect_ratio_allowed, find_manifest, parameter_object,
    resolve_parameters,
};
use super::text_audio::{TextRole, TextTreatment};

pub use super::composition::TemplateInstanceMetadata;

pub fn apply_template(
    composition: &mut Composition,
    template_id: &str,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
) -> Result<TemplateInstanceMetadata, String> {
    let mut candidate = composition.clone();
    let metadata = apply_template_inner(
        &mut candidate,
        template_id,
        start_us,
        provided_parameters,
        requested_instance_id,
    )?;
    candidate.validate()?;
    *composition = candidate;
    Ok(metadata)
}

fn apply_template_inner(
    composition: &mut Composition,
    template_id: &str,
    start_us: i64,
    provided_parameters: &Map<String, Value>,
    requested_instance_id: Option<&str>,
) -> Result<TemplateInstanceMetadata, String> {
    let manifest = find_manifest(template_id)?;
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
        if previous.template_id != manifest.id || previous.template_version != manifest.version {
            return Err(
                "Une mise à jour doit conserver le même manifeste et la même version.".into(),
            );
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

    let mut merged_parameters = previous
        .as_ref()
        .map(|instance| {
            instance
                .parameters
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<Map<String, Value>>()
        })
        .unwrap_or_default();
    for (key, value) in provided_parameters {
        merged_parameters.insert(key.clone(), value.clone());
    }
    let parameters = resolve_parameters(&manifest, &merged_parameters)?;
    let duration_seconds = parameters
        .get("durationSeconds")
        .and_then(Value::as_u64)
        .and_then(|seconds| u32::try_from(seconds).ok())
        .unwrap_or(manifest.duration_seconds_default);
    let [minimum_duration, maximum_duration] = manifest.duration_seconds_range;
    if !(minimum_duration..=maximum_duration).contains(&duration_seconds) {
        return Err("La durée demandée est hors des limites du template.".into());
    }
    let duration_us = i64::from(duration_seconds) * 1_000_000;
    if start_us.saturating_add(duration_us) > super::MAX_COMPOSITION_DURATION_US {
        return Err("Le template dépasserait les six heures autorisées.".into());
    }

    let mut track_ids = BTreeMap::new();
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
        let existing = retained_id.or_else(|| {
            composition
                .tracks
                .iter()
                .find(|track| track.name == stable_name && !track.locked && track.visible)
                .map(|track| track.track_id.clone())
        });
        let track_id = if let Some(track_id) = existing {
            track_id
        } else {
            if composition.tracks.len() >= super::MAX_COMPOSITION_TRACKS {
                return Err("La composition a atteint sa limite de 32 pistes.".into());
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
        Some(instance) => legacy_generated_keyframe_ids(composition, &manifest, instance)?,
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
    let scale =
        duration_us as f64 / (i64::from(manifest.duration_seconds_default) * 1_000_000) as f64;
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
        let offset_us = ((recipe.offset_us as f64) * scale).round() as i64;
        let requested_clip_duration = ((recipe.duration_us as f64) * scale).round() as i64;
        let clip_duration_us = requested_clip_duration.min(duration_us.saturating_sub(offset_us));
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
        {
            continue;
        }
        let generated_clip = build_recipe_clip(
            composition,
            &manifest,
            recipe,
            &parameters,
            clip_id,
            track_id,
            clip_start_us,
            clip_duration_us,
            scale,
            aspect_ratio_key,
        )?;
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
    let old_member_ids = old_members.iter().map(String::as_str).collect::<HashSet<_>>();
    composition.keyframes.retain(|keyframe| {
        if old_generated_keyframe_ids.contains(&keyframe.keyframe_id) {
            return false;
        }
        if old_member_ids.contains(keyframe.clip_id.as_str()) {
            return can_preserve_custom_keyframes && desired_ids.contains(keyframe.clip_id.as_str());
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
        let clip_id = generated_clip.clip_id().to_owned();
        let role = generated_clip.role().to_owned();
        member_clip_ids.push(clip_id.clone());
        role_clip_ids.entry(role).or_default().push(clip_id);
        match generated_clip {
            GeneratedTemplateClip::Text {
                clip,
                keyframes,
                line_height_px,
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
                treatment.line_height = line_height_px
                    .unwrap_or(clip.font_size_px * 1.08)
                    / clip.font_size_px.max(1.0);
                treatment.max_width_percent = max_width_percent.unwrap_or(84.0);
                composition
                    .text_audio
                    .treatments
                    .retain(|existing| existing.clip_id != clip.clip_id);
                composition.text_audio.treatments.push(treatment);
                composition.text_clips.push(clip);
                generated_keyframes.extend(keyframes);
            }
            GeneratedTemplateClip::Image {
                clip, keyframes, ..
            } => {
                composition.image_clips.push(clip);
                generated_keyframes.extend(keyframes);
            }
            GeneratedTemplateClip::Video {
                clip, keyframes, ..
            } => {
                let id = clip.clip_id.clone();
                composition.video_clips.push(clip);
                composition.set_video_fit_mode(&id, MediaFitMode::Contain)?;
                generated_keyframes.extend(keyframes);
            }
            GeneratedTemplateClip::Audio {
                clip, keyframes, ..
            } => {
                composition.audio_clips.push(clip);
                generated_keyframes.extend(keyframes);
            }
        }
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
        start_us,
        duration_us,
        is_collapsed: true,
    };
    composition.template_instances.push(metadata.clone());
    composition.normalize_linked_clip_groups();
    Ok(metadata)
}

fn legacy_generated_keyframe_ids(
    composition: &Composition,
    manifest: &TemplateManifest,
    instance: &TemplateInstanceMetadata,
) -> Result<HashSet<String>, String> {
    let mut generated_ids = HashSet::new();
    let mut role_indices = HashMap::<String, usize>::new();
    let time_scale = instance.duration_us as f64
        / (i64::from(manifest.duration_seconds_default) * 1_000_000) as f64;

    for recipe in &manifest.timeline_recipe.clips {
        if let Some(expected_index) = recipe.list_index {
            let (list_key, template_index) = first_list_token(&recipe.text_template)
                .ok_or_else(|| format!("Le rôle « {} » a perdu son placeholder de liste.", recipe.role))?;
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
        {
            continue;
        }

        for expected in compile_keyframes(composition, recipe, &clip_id, time_scale)? {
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
            Self::Image { clip, .. } => &clip.clip_id,
            Self::Video { clip, .. } => &clip.clip_id,
            Self::Audio { clip, .. } => &clip.clip_id,
        }
    }

    fn role(&self) -> &str {
        match self {
            Self::Text { role, .. }
            | Self::Image { role, .. }
            | Self::Video { role, .. }
            | Self::Audio { role, .. } => role,
        }
    }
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
    time_scale: f64,
    aspect_ratio: &str,
) -> Result<GeneratedTemplateClip, String> {
    let mut keyframes = compile_keyframes(composition, recipe, &clip_id, time_scale)?;
    let style = recipe.effective_style_for(aspect_ratio);
    match recipe.kind {
        TemplateRecipeClipKind::Text => {
            let text = render_text_template(&recipe.text_template, parameters)?;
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
            Ok(GeneratedTemplateClip::Text {
                role: recipe.role.clone(),
                clip: TextClip {
                    clip_id,
                    track_id: track_id.to_owned(),
                    start_us,
                    duration_us,
                    text,
                    font_size_px: style.font_size_px.unwrap_or(32.0),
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
            rendered.push_str(value.as_str().ok_or_else(|| {
                format!("Le paramètre « {token} » ne peut pas remplir un texte.")
            })?);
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
            let pattern = parameters
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("Le paramètre de drapeau « {key} » est absent ou invalide."))?;
            match pattern {
                "none" => None,
                "ghana" | "senegal" | "nigeria" => Some(pattern.to_owned()),
                _ => return Err(format!("Le motif de drapeau « {pattern} » n’est pas pris en charge.")),
            }
        }
        None => None,
    };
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
    })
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
    let target_width = width * f64::from(box_style.and_then(|style| style.width_percent).unwrap_or(100.0)) / 100.0;
    let target_height = height * f64::from(box_style.and_then(|style| style.height_percent).unwrap_or(100.0)) / 100.0;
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
    time_scale: f64,
) -> Result<Vec<CompositionKeyframe>, String> {
    recipe
        .keyframes
        .iter()
        .map(|keyframe| compile_keyframe(composition, keyframe, clip_id, time_scale))
        .collect()
}

fn compile_keyframe(
    composition: &Composition,
    keyframe: &TemplateRecipeKeyframe,
    clip_id: &str,
    time_scale: f64,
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
    Ok(CompositionKeyframe {
        keyframe_id: uuid::Uuid::new_v4().to_string(),
        clip_id: clip_id.to_owned(),
        property,
        frame: us_to_frame(
            composition,
            ((keyframe.offset_us as f64) * time_scale).round() as i64,
        ),
        value: keyframe.value,
        interpolation: KeyframeInterpolation::default(),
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
    use super::apply_template;
    use crate::editing_studio::{
        AnimationProperty, Composition, CompositionAspectRatio, CompositionAsset,
        CompositionAssetKind,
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
        assert_eq!((first_option.x_percent, first_option.y_percent), (50.0, 48.0));
        composition.validate().unwrap();
    }

    #[test]
    fn title_card_basic_keeps_its_portrait_layout() {
        let mut composition = portrait_composition();
        let instance = apply_template(
            &mut composition,
            "title-card-basic",
            0,
            &Map::new(),
            None,
        )
        .unwrap();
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

        assert_eq!((title.x_percent, title.y_percent, title.font_size_px), (50.0, 42.0, 72.0));
        assert_eq!(
            (subtitle.x_percent, subtitle.y_percent, subtitle.font_size_px),
            (50.0, 56.0, 31.0)
        );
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
    fn quiz_template_accepts_landscape_and_positions_split_screen() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "template-test-project",
            "Landscape template test",
            CompositionAspectRatio::Landscape16x9,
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
        let clue_frame = clip_for_role("clue_frame");
        assert_eq!(clue_frame.x_percent, 25.0);
        assert_eq!(clue_frame.y_percent, 51.0);
        let clue_box = clue_frame.box_style.as_ref().unwrap();
        assert_eq!(clue_box.width_percent, Some(40.0));
        assert_eq!(clue_box.height_percent, Some(58.0));
        assert_eq!(clue_box.background_color_hex, None);
        assert_eq!(clue_box.border_color_hex.as_deref(), Some("#F8C84E"));

        let question = clip_for_role("question_text");
        assert_eq!(question.x_percent, 73.0);
        assert_eq!(question.y_percent, 23.0);
        assert_eq!(question.font_size_px, 36.0);
        assert_eq!(question.color_hex, "#F7FBFF");
        assert_eq!(question.alignment, crate::editing_studio::TextAlignment::Left);
        let treatment = composition
            .text_audio
            .treatments
            .iter()
            .find(|treatment| treatment.clip_id == question.clip_id)
            .unwrap();
        assert!((treatment.line_height - 1.08).abs() < 0.0001);
        assert_eq!(treatment.max_width_percent, 44.0);

        let first_option = clip_for_role("option_text");
        assert_eq!(first_option.x_percent, 73.0);
        assert_eq!(first_option.y_percent, 40.0);
        assert_eq!(first_option.alignment, crate::editing_studio::TextAlignment::Left);
        let option_box = first_option.box_style.as_ref().unwrap();
        assert_eq!(option_box.width_percent, Some(43.0));
        assert_eq!(option_box.height_percent, Some(8.0));
        let option_treatment = composition
            .text_audio
            .treatments
            .iter()
            .find(|treatment| treatment.clip_id == first_option.clip_id)
            .unwrap();
        assert_eq!(option_treatment.max_width_percent, 43.0);
        assert!((option_treatment.line_height - 1.08).abs() < 0.0001);

        let explanation = clip_for_role("explanation_text");
        assert_eq!(explanation.x_percent, 73.0);
        assert_eq!(explanation.y_percent, 91.0);
        assert_eq!(
            explanation.box_style.as_ref().unwrap().height_percent,
            Some(10.0)
        );

        let clue_media_id = &instance.role_clip_ids["clue_media"][0];
        let clue_media = composition
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == *clue_media_id)
            .unwrap();
        assert!(composition.keyframes.iter().any(|keyframe| {
            keyframe.clip_id == clue_media.clip_id
                && keyframe.property == AnimationProperty::PositionX
                && (keyframe.value + 480.0).abs() < 0.001
        }));
        assert!(composition.keyframes.iter().any(|keyframe| {
            keyframe.clip_id == clue_media.clip_id
                && keyframe.property == AnimationProperty::ScaleX
                && (keyframe.value - 0.36).abs() < 0.001
        }));
        let landscape_keyframe_count = composition
            .keyframes
            .iter()
            .filter(|keyframe| keyframe.clip_id == clue_media.clip_id)
            .count();
        // Simulate a composition saved by the pre-ownership format, which had
        // recipe animation keys but no media-style transform keys or owner IDs.
        composition.template_instances[0]
            .generated_keyframe_ids
            .clear();
        composition.template_instances[0].tracks_generated_keyframes = false;
        composition
            .keyframes
            .retain(|keyframe| keyframe.clip_id != clue_media.clip_id);
        let custom_keyframe_id = "custom-clue-rotation";
        composition.keyframes.push(crate::editing_studio::CompositionKeyframe {
            keyframe_id: custom_keyframe_id.into(),
            clip_id: clue_media.clip_id.clone(),
            property: AnimationProperty::RotationDegrees,
            frame: 12,
            value: 7.0,
            interpolation: crate::editing_studio::KeyframeInterpolation::default(),
        });
        composition.validate().unwrap();

        composition.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
        let portrait_instance = apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            0,
            &parameters,
            Some(&instance.instance_id),
        )
        .unwrap();
        assert_eq!(portrait_instance.member_clip_ids, instance.member_clip_ids);
        let portrait_question = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == portrait_instance.role_clip_ids["question_text"][0])
            .unwrap();
        assert_eq!((portrait_question.x_percent, portrait_question.y_percent), (50.0, 18.0));
        let portrait_question_treatment = composition
            .text_audio
            .treatments
            .iter()
            .find(|treatment| treatment.clip_id == portrait_question.clip_id)
            .unwrap();
        assert!((portrait_question_treatment.line_height - 1.08).abs() < 0.0001);
        assert_eq!(portrait_question_treatment.max_width_percent, 88.0);
        assert_eq!(
            composition
                .keyframes
                .iter()
                .filter(|keyframe| {
                    keyframe.clip_id == portrait_question.clip_id
                        && keyframe.property == AnimationProperty::Opacity
                })
                .count(),
            2,
            "The legacy recipe fade should be replaced without accumulating duplicate keys."
        );
        let portrait_clue_media = composition
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == *clue_media_id)
            .unwrap();
        let portrait_image_keyframes = composition
            .keyframes
            .iter()
            .filter(|keyframe| keyframe.clip_id == portrait_clue_media.clip_id)
            .collect::<Vec<_>>();
        assert_eq!(portrait_image_keyframes.len(), landscape_keyframe_count + 1);
        assert!(portrait_image_keyframes.iter().any(|keyframe| {
            keyframe.keyframe_id == custom_keyframe_id
                && keyframe.property == AnimationProperty::RotationDegrees
                && keyframe.frame == 12
                && (keyframe.value - 7.0).abs() < 0.001
        }));
        assert!(portrait_image_keyframes.iter().any(|keyframe| {
            keyframe.property == AnimationProperty::PositionY
                && (keyframe.value + 230.4).abs() < 0.001
        }));
        assert!(portrait_image_keyframes.iter().any(|keyframe| {
            keyframe.property == AnimationProperty::ScaleX
                && (keyframe.value - 0.76).abs() < 0.001
        }));
        assert!(portrait_instance.tracks_generated_keyframes);
        assert_eq!(
            portrait_instance.generated_keyframe_ids.len(),
            composition
                .keyframes
                .iter()
                .filter(|keyframe| portrait_instance.member_clip_ids.contains(&keyframe.clip_id))
                .filter(|keyframe| keyframe.keyframe_id != custom_keyframe_id)
                .count()
        );
        composition.validate().unwrap();
    }

    #[test]
    fn quiz_template_still_rejects_unsupported_aspect_ratios_without_mutation() {
        let mut composition = Composition::blank("template-test-project", "Square template test");
        composition.width = 1080;
        composition.height = 1080;
        composition.aspect_ratio = None;
        let original = composition.clone();

        assert!(apply_template(
            &mut composition,
            "quiz-scanner-dynamic",
            0,
            &Map::new(),
            None,
        )
        .is_err());
        assert_eq!(composition, original);
    }
}
