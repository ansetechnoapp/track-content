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
                .is_some_and(|track| track.locked || !track.visible)
        {
            return Err(format!(
                "La piste du rôle « {} » est verrouillée ou masquée.",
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
        composition
            .keyframes
            .retain(|keyframe| keyframe.clip_id != *clip_id);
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
                clip, keyframes, ..
            } => {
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

enum GeneratedTemplateClip {
    Text {
        role: String,
        clip: TextClip,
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
) -> Result<GeneratedTemplateClip, String> {
    let keyframes = compile_keyframes(composition, recipe, &clip_id, time_scale)?;
    match recipe.kind {
        TemplateRecipeClipKind::Text => {
            let text = render_text_template(&recipe.text_template, parameters)?;
            let style = &recipe.style;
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
    Ok(TextClipBoxStyle {
        width_percent: style.width_percent,
        height_percent: style.height_percent,
        background_color_hex,
        border_color_hex,
        border_width_px: style.border_width_px,
        corner_radius_px: style.corner_radius_px,
        padding_x_px: style.padding_x_px,
        padding_y_px: style.padding_y_px,
        procedural_flag_pattern: None,
    })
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
    use crate::editing_studio::{Composition, CompositionAspectRatio};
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
        assert_eq!(composition.text_clips.len(), 11);
        assert_eq!(instance.member_clip_ids.len(), composition.text_clips.len());
        assert_eq!(composition.linked_clip_groups.len(), 1);
        assert_eq!(
            composition.linked_clip_groups[0].len(),
            instance.member_clip_ids.len()
        );
        assert_eq!(composition.template_instances, vec![instance]);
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
        assert_eq!(updated.member_clip_ids.len(), 11);
        assert_eq!(composition.linked_clip_groups[0].len(), 11);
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
    fn quiz_template_rejects_landscape_without_mutating_the_composition() {
        let mut composition = Composition::blank_with_aspect_ratio(
            "template-test-project",
            "Landscape template test",
            CompositionAspectRatio::Landscape16x9,
        );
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
}
