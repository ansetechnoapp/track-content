//! Shared builder for a custom motion gabarit.
//!
//! The Studio editor and the `editing-studio template save-custom` command both
//! turn a selection of native text layers into one reusable `TemplateManifest`.
//! The pure construction lives here so neither path can drift from the other;
//! only disk/DB persistence stays with each caller.

use std::collections::{BTreeMap, HashSet};

use super::{
    Composition, TemplateManifest, TemplateParameter, TemplateParameterKind,
    TemplateRecipeBoxStyle, TemplateRecipeClip, TemplateRecipeClipKind, TemplateRecipeStyle,
    TemplateRecipeTrack, TemplateRecipeTrackKind, TemplateTimelineRecipe,
};

pub(crate) const MOTION_CATEGORY: &str = "motion";
pub(crate) const MOTION_MINIMUM_SECONDS: u32 = 5;
pub(crate) const MOTION_MAXIMUM_SECONDS: u32 = 30;
/// `V_Fond` garde la première des cinq pistes sémantiques d'un gabarit motion.
pub(crate) const MOTION_MAXIMUM_COMPONENT_TRACKS: usize = 4;
pub(crate) const BACKDROP_TRACK_NAME: &str = "V_Fond";
pub(crate) const BACKDROP_ROLE: &str = "fond";
pub(crate) const BACKDROP_DEFAULT_COLOR: &str = "#101216";
pub(crate) const BACKDROP_PROCEDURAL_PATTERN: &str = "paper_grain_backdrop";

/// Normalizes an identifier to the lowercase ASCII slug used by manifests.
pub(crate) fn motion_slug(value: &str) -> String {
    let mut slug = String::new();
    let mut pending_separator = false;
    for ch in value.trim().to_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            if pending_separator && !slug.is_empty() {
                slug.push('-');
            }
            pending_separator = false;
            slug.push(ch);
        } else if !slug.is_empty() {
            pending_separator = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    slug
}

/// Builds the reusable gabarit of a selection of text layers. Every selected ID
/// must be an existing `TextClip`; media, quiz or unknown IDs are refused.
pub(crate) fn build_motion_template_manifest(
    composition: &Composition,
    selected: &HashSet<String>,
    template_id: &str,
    name: &str,
) -> Result<TemplateManifest, String> {
    let slug = motion_slug(template_id);
    if slug.len() < 3 {
        return Err(
            "Le nom du gabarit doit contenir au moins trois lettres ou chiffres non accentués."
                .into(),
        );
    }
    let mut clips = composition
        .text_clips
        .iter()
        .filter(|clip| selected.contains(&clip.clip_id))
        .collect::<Vec<_>>();
    let non_text_selected = selected.len().saturating_sub(clips.len());
    if non_text_selected > 0 {
        return Err(format!(
            "Un gabarit motion se compose uniquement de calques texte : {non_text_selected} \
             calque(s) média à retirer de la sélection."
        ));
    }
    if clips.is_empty() {
        return Err(
            "Un gabarit motion se construit à partir d'au moins un calque texte sélectionné."
                .into(),
        );
    }
    clips.sort_by_key(|clip| (clip.start_us, clip.clip_id.as_str()));
    let component_track_count = clips
        .iter()
        .map(|clip| clip.track_id.as_str())
        .collect::<HashSet<_>>()
        .len();
    if component_track_count > MOTION_MAXIMUM_COMPONENT_TRACKS {
        return Err(format!(
            "Un gabarit motion garde {MOTION_MAXIMUM_COMPONENT_TRACKS} pistes de briques au plus : \
             la sélection en occupe {component_track_count}."
        ));
    }
    let origin_us = clips.first().map(|clip| clip.start_us).unwrap_or(0);
    let end_us = clips
        .iter()
        .map(|clip| clip.start_us.saturating_add(clip.duration_us))
        .max()
        .unwrap_or(0);
    let span_us = (end_us - origin_us).max(1);
    if span_us > i64::from(MOTION_MAXIMUM_SECONDS) * 1_000_000 {
        return Err(format!(
            "La sélection dépasse {MOTION_MAXIMUM_SECONDS} secondes : un gabarit motion reste sous cette limite."
        ));
    }
    let default_seconds = ((span_us + 999_999) / 1_000_000).clamp(
        i64::from(MOTION_MINIMUM_SECONDS),
        i64::from(MOTION_MAXIMUM_SECONDS),
    ) as u32;

    // Le fond est toujours généré : c'est lui que le mode « overlay transparent » retire.
    let mut tracks = vec![TemplateRecipeTrack {
        name: BACKDROP_TRACK_NAME.to_owned(),
        kind: TemplateRecipeTrackKind::Video,
    }];
    let mut parameters = vec![TemplateParameter {
        key: "backgroundColor".to_owned(),
        kind: TemplateParameterKind::ColorHex,
        label: "Fond".to_owned(),
        default: serde_json::Value::String(BACKDROP_DEFAULT_COLOR.to_owned()),
        required: false,
        target_clip_role: Some(BACKDROP_ROLE.to_owned()),
        max_chars: None,
        min_items: None,
        max_items: None,
        minimum: None,
        maximum: None,
    }];
    let mut recipe_clips = vec![TemplateRecipeClip {
        role: BACKDROP_ROLE.to_owned(),
        label: Some("Fond de scène".to_owned()),
        kind: TemplateRecipeClipKind::Text,
        track: BACKDROP_TRACK_NAME.to_owned(),
        offset_us: 0,
        duration_us: i64::from(default_seconds) * 1_000_000,
        text_template: String::new(),
        parameter_key: None,
        list_index: None,
        source_in_us: 0,
        audio_kind: None,
        style: TemplateRecipeStyle {
            font_size_px: Some(8.0),
            line_height: None,
            color_hex: Some("#FFFFFF".to_owned()),
            color_parameter: None,
            x_percent: Some(50.0),
            y_percent: Some(50.0),
            align: Some(super::TextAlignment::Center),
            font_weight: None,
            bold: None,
            box_style: Some(TemplateRecipeBoxStyle {
                width_percent: Some(100.0),
                height_percent: Some(100.0),
                background_color_parameter: Some("backgroundColor".to_owned()),
                procedural_pattern: Some(BACKDROP_PROCEDURAL_PATTERN.to_owned()),
                ..TemplateRecipeBoxStyle::default()
            }),
            ..TemplateRecipeStyle::default()
        },
        aspect_ratio_styles: BTreeMap::new(),
        keyframes: Vec::new(),
    }];
    let mut track_names = BTreeMap::<String, String>::new();
    for (index, clip) in clips.iter().enumerate() {
        let track_name = track_names.get(&clip.track_id).cloned().unwrap_or_else(|| {
            let generated = format!("Piste {}", tracks.len());
            tracks.push(TemplateRecipeTrack {
                name: generated.clone(),
                kind: TemplateRecipeTrackKind::Video,
            });
            track_names.insert(clip.track_id.clone(), generated.clone());
            generated
        });
        let role = format!("calque-{}", index + 1);
        let key = format!("calque{}", index + 1);
        let color_key = format!("couleur{}", index + 1);
        let color_is_reusable = super::composition::parse_color(&clip.color_hex).is_some();
        // Un calque purement graphique (cadre, particules) n'a pas de texte à exposer.
        let text_is_editable = !clip.text.trim().is_empty();
        if text_is_editable {
            let text_label = clip.text.trim().chars().take(48).collect::<String>();
            parameters.push(TemplateParameter {
                key: key.clone(),
                kind: TemplateParameterKind::Text,
                label: text_label,
                default: serde_json::Value::String(clip.text.clone()),
                required: false,
                target_clip_role: Some(role.clone()),
                max_chars: Some(clip.text.chars().count().max(400)),
                min_items: None,
                max_items: None,
                minimum: None,
                maximum: None,
            });
        }
        if color_is_reusable {
            parameters.push(TemplateParameter {
                key: color_key.clone(),
                kind: TemplateParameterKind::ColorHex,
                label: format!("Couleur du calque {}", index + 1),
                default: serde_json::Value::String(clip.color_hex.clone()),
                required: false,
                target_clip_role: Some(role.clone()),
                max_chars: None,
                min_items: None,
                max_items: None,
                minimum: None,
                maximum: None,
            });
        }
        let box_style = clip.box_style.as_ref().map(|style| TemplateRecipeBoxStyle {
            width_percent: style.width_percent,
            height_percent: style.height_percent,
            background_color_hex: style.background_color_hex.clone(),
            background_color_parameter: None,
            border_color_hex: style.border_color_hex.clone(),
            border_color_parameter: None,
            border_width_px: style.border_width_px,
            corner_radius_px: style.corner_radius_px,
            padding_x_px: style.padding_x_px,
            padding_y_px: style.padding_y_px,
            procedural_flag_pattern_parameter: None,
            procedural_pattern: style.procedural_pattern.clone(),
            procedural_pattern_parameter: None,
            vector_rig: style.vector_rig.clone(),
            html_widget: style.html_widget.clone(),
        });
        recipe_clips.push(TemplateRecipeClip {
            role,
            label: None,
            kind: TemplateRecipeClipKind::Text,
            track: track_name,
            offset_us: clip.start_us - origin_us,
            duration_us: clip.duration_us,
            text_template: if text_is_editable {
                format!("{{{{{key}}}}}")
            } else {
                String::new()
            },
            parameter_key: None,
            list_index: None,
            source_in_us: 0,
            audio_kind: None,
            style: TemplateRecipeStyle {
                font_size_px: Some(clip.font_size_px),
                line_height: None,
                color_hex: Some(clip.color_hex.clone()),
                color_parameter: color_is_reusable.then(|| color_key.clone()),
                x_percent: Some(clip.x_percent),
                y_percent: Some(clip.y_percent),
                align: Some(clip.alignment),
                font_weight: None,
                bold: Some(clip.bold),
                box_style,
                ..TemplateRecipeStyle::default()
            },
            aspect_ratio_styles: BTreeMap::new(),
            keyframes: Vec::new(),
        });
    }

    Ok(TemplateManifest {
        schema: None,
        id: slug.clone(),
        version: 1,
        category: MOTION_CATEGORY.to_owned(),
        name: if name.trim().is_empty() {
            slug
        } else {
            name.trim().to_owned()
        },
        description: format!(
            "Gabarit motion personnel de {} calques texte, créé dans le Studio de montage.",
            clips.len()
        ),
        duration_seconds_default: default_seconds,
        duration_seconds_range: [MOTION_MINIMUM_SECONDS, MOTION_MAXIMUM_SECONDS],
        supported_aspect_ratios: vec!["16:9".into(), "9:16".into()],
        parameters,
        timeline_recipe: TemplateTimelineRecipe {
            tracks,
            clips: recipe_clips,
        },
        ..TemplateManifest::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{CompositionTrack, TextAlignment, TextClip};

    fn text_layer(clip_id: &str, track_id: &str, start_us: i64) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: track_id.into(),
            start_us,
            duration_us: 2_000_000,
            text: format!("Titre {clip_id}"),
            font_size_px: 48.0,
            color_hex: "#F7FBFF".into(),
            x_percent: 50.0,
            y_percent: 40.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        }
    }

    fn fixture() -> Composition {
        let mut composition = Composition::blank("project-a", "Montage");
        composition
            .text_clips
            .push(text_layer("calque-1", "track-t1", 1_000_000));
        composition
    }

    fn selection(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn a_valid_selection_becomes_a_motion_manifest() {
        let manifest = build_motion_template_manifest(
            &fixture(),
            &selection(&["calque-1"]),
            "mon-gabarit",
            "Mon gabarit",
        )
        .expect("the selection builds a manifest");
        assert_eq!(manifest.id, "mon-gabarit");
        assert_eq!(manifest.category, MOTION_CATEGORY);
        assert_eq!(manifest.duration_seconds_default, MOTION_MINIMUM_SECONDS);
        assert_eq!(manifest.timeline_recipe.tracks[0].name, BACKDROP_TRACK_NAME);
        assert_eq!(manifest.timeline_recipe.clips[1].offset_us, 0);
    }

    #[test]
    fn invalid_ids_empty_selections_and_media_layers_are_refused() {
        let composition = fixture();
        let error =
            build_motion_template_manifest(&composition, &selection(&["calque-1"]), "ab", "")
                .unwrap_err();
        assert!(error.contains("au moins trois lettres"));
        let error =
            build_motion_template_manifest(&composition, &HashSet::new(), "mon-gabarit", "")
                .unwrap_err();
        assert!(error.contains("au moins un calque texte"));
        let error = build_motion_template_manifest(
            &composition,
            &selection(&["calque-1", "rush-inconnu"]),
            "mon-gabarit",
            "",
        )
        .unwrap_err();
        assert!(error.contains("uniquement de calques texte"));
    }

    #[test]
    fn too_many_tracks_and_too_long_selections_are_refused() {
        let mut composition = fixture();
        let mut ids = vec!["calque-1".to_owned()];
        for index in 2..=(MOTION_MAXIMUM_COMPONENT_TRACKS + 1) {
            let track_id = format!("track-t{index}");
            composition.tracks.push(CompositionTrack {
                track_id: track_id.clone(),
                name: format!("Piste {index}"),
                locked: false,
                visible: true,
                muted: false,
            });
            let clip_id = format!("calque-{index}");
            composition
                .text_clips
                .push(text_layer(&clip_id, &track_id, 0));
            ids.push(clip_id);
        }
        let selected = ids.iter().map(String::as_str).collect::<Vec<_>>();
        let error =
            build_motion_template_manifest(&composition, &selection(&selected), "mon-gabarit", "")
                .unwrap_err();
        assert!(error.contains("pistes de briques au plus"));

        let mut long = fixture();
        long.text_clips[0].start_us = 0;
        long.text_clips
            .push(text_layer("calque-loin", "track-t1", 40_000_000));
        let error = build_motion_template_manifest(
            &long,
            &selection(&["calque-1", "calque-loin"]),
            "mon-gabarit",
            "",
        )
        .unwrap_err();
        assert!(error.contains("dépasse 30 secondes"));
    }
}
