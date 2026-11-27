use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::template_manifest::{
    TemplateBeatMarker, TemplateManifest, TemplateRecipeClipKind, TemplateRecipeStyle,
    TemplateRecipeTrack, TemplateRecipeTrackKind, TemplateReferenceLink, validate_manifest,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Playbook {
    id: String,
    version: u32,
    title: String,
    description: String,
    skill_id: Option<String>,
    #[serde(default)]
    skill_version: Option<String>,
    #[serde(default)]
    skill_sha256: Option<String>,
    board_sha256: Option<String>,
    reference: Option<TemplateReferenceLink>,
    target_duration_seconds: u32,
    aspect_ratios: Vec<String>,
    beats: Vec<PlaybookBeat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaybookBeat {
    order: usize,
    template_id: String,
    template_version: u32,
    duration_seconds: u32,
    intent: String,
}

pub(super) fn load_playbooks(
    hub: &Path,
    sources: &[TemplateManifest],
) -> (Vec<TemplateManifest>, HashSet<String>) {
    let by_id = sources
        .iter()
        .map(|manifest| (manifest.id.as_str(), manifest))
        .collect::<HashMap<_, _>>();
    let mut ids: HashSet<_> = by_id.keys().map(|id| (*id).to_owned()).collect();
    let mut playbooks = Vec::new();
    let mut members = HashSet::new();
    let Ok(entries) = fs::read_dir(hub.join("playbooks")) else {
        return (playbooks, members);
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();
    for path in paths {
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(playbook) = serde_json::from_str::<Playbook>(&source) else {
            continue;
        };
        if ids.contains(&playbook.id) {
            continue;
        }
        match compile_playbook(&playbook, &by_id) {
            Ok(manifest) => {
                ids.insert(manifest.id.clone());
                members.extend(playbook.beats.into_iter().map(|beat| beat.template_id));
                playbooks.push(manifest);
            }
            Err(error) => eprintln!("Playbook {} : {error}", path.display()),
        }
    }
    (playbooks, members)
}

fn compile_playbook(
    playbook: &Playbook,
    sources: &HashMap<&str, &TemplateManifest>,
) -> Result<TemplateManifest, String> {
    let max_seconds = (super::MAX_COMPOSITION_DURATION_US / 1_000_000) as u32;
    if playbook.beats.is_empty() || !(1..=max_seconds).contains(&playbook.target_duration_seconds) {
        return Err("Le montage doit déclarer des scènes et une durée valide.".into());
    }
    let mut manifest = TemplateManifest {
        id: playbook.id.clone(),
        version: playbook.version,
        name: playbook.title.clone(),
        description: playbook.description.clone(),
        category: "motion".into(),
        kind: Some("playbook".into()),
        duration_seconds_default: playbook.target_duration_seconds,
        duration_seconds_range: [playbook.target_duration_seconds; 2],
        supported_aspect_ratios: playbook.aspect_ratios.clone(),
        skill_id: playbook.skill_id.clone(),
        skill_version: playbook.skill_version.clone(),
        skill_sha256: playbook.skill_sha256.clone(),
        board_sha256: playbook.board_sha256.clone(),
        reference: playbook.reference.clone(),
        ..TemplateManifest::default()
    };
    let mut elapsed_seconds = 0_u32;
    let mut beats = playbook.beats.iter().collect::<Vec<_>>();
    beats.sort_by_key(|beat| beat.order);
    for (index, beat) in beats.into_iter().enumerate() {
        if beat.order != index + 1 {
            return Err("Les numéros de scène du montage doivent se suivre à partir de 1.".into());
        }
        let source = sources
            .get(beat.template_id.as_str())
            .filter(|source| source.version == beat.template_version)
            .ok_or_else(|| {
                format!(
                    "Scène « {} » v{} indisponible.",
                    beat.template_id, beat.template_version
                )
            })?;
        if !matches!(source.category.as_str(), "motion" | "title")
            || playbook
                .aspect_ratios
                .iter()
                .any(|ratio| !source.supported_aspect_ratios.contains(ratio))
        {
            return Err(format!(
                "Scène « {} » incompatible avec les formats du montage.",
                source.id
            ));
        }
        let [minimum, maximum] = source.duration_seconds_range;
        if !(minimum..=maximum).contains(&beat.duration_seconds) {
            return Err(format!(
                "Durée de la scène « {} » hors de sa plage.",
                source.id
            ));
        }
        let offset_us = i64::from(elapsed_seconds) * 1_000_000;
        elapsed_seconds = elapsed_seconds
            .checked_add(beat.duration_seconds)
            .filter(|elapsed| *elapsed <= playbook.target_duration_seconds)
            .ok_or("Les scènes dépassent la durée déclarée du montage.")?;

        let prefix = format!("scene{}_", beat.order);
        append_scene(
            &mut manifest,
            source,
            &prefix,
            offset_us,
            beat.duration_seconds,
        )?;
        manifest.beat_markers.push(TemplateBeatMarker {
            id: format!("scene{}-{}", beat.order, source.id),
            label: if beat.intent.trim().is_empty() {
                source.name.clone()
            } else {
                format!("{} / {}", source.name, beat.intent)
            },
            offset_us,
        });
        for (target, tags) in [
            (&mut manifest.tone_tags, &source.tone_tags),
            (&mut manifest.intent_tags, &source.intent_tags),
        ] {
            for tag in tags {
                if !target.contains(tag) && target.len() < 32 {
                    target.push(tag.clone());
                }
            }
        }
        if manifest.board_sha256.is_some() && manifest.board_sha256 == source.board_sha256 {
            if manifest.board_focus.is_none() {
                manifest.board_focus = source.board_focus;
            }
            for url in &source.board_urls {
                if !manifest.board_urls.contains(url) && manifest.board_urls.len() < 12 {
                    manifest.board_urls.push(url.clone());
                }
            }
        }
    }
    if elapsed_seconds != playbook.target_duration_seconds {
        return Err("La somme des scènes doit couvrir la durée déclarée du montage.".into());
    }
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn append_scene(
    manifest: &mut TemplateManifest,
    source: &TemplateManifest,
    prefix: &str,
    offset_us: i64,
    duration_seconds: u32,
) -> Result<(), String> {
    let mut tracks = HashMap::new();
    for track in &source.timeline_recipe.tracks {
        let mut component_kinds: Vec<TemplateRecipeClipKind> = source
            .timeline_recipe
            .clips
            .iter()
            .filter(|clip| clip.track == track.name)
            .map(|clip| clip.kind)
            .collect();
        component_kinds.sort_by_key(|kind| *kind as u8);
        component_kinds.dedup();
        if component_kinds.is_empty() {
            component_kinds.push(match track.kind {
                TemplateRecipeTrackKind::Video => TemplateRecipeClipKind::Video,
                TemplateRecipeTrackKind::Audio => TemplateRecipeClipKind::Audio,
            });
        }
        for component_kind in component_kinds {
            let kind_label = match component_kind {
                TemplateRecipeClipKind::Text => "T",
                TemplateRecipeClipKind::Graphic => "G",
                TemplateRecipeClipKind::Image => "I",
                TemplateRecipeClipKind::Video => "V",
                TemplateRecipeClipKind::Audio => "A",
            };
            let semantic_name = track
                .name
                .split_once('_')
                .filter(|(prefix, _)| matches!(*prefix, "T" | "G" | "I" | "V" | "A"))
                .map_or(track.name.as_str(), |(_, remainder)| remainder);
            let name = if matches!(track.name.as_str(), "V_Fond" | "G_Fond")
                && component_kind == TemplateRecipeClipKind::Graphic
            {
                "V_Fond".to_owned()
            } else {
                format!("{prefix}{kind_label}_{semantic_name}")
            };
            tracks.insert((track.name.as_str(), component_kind), name.clone());
            if !manifest
                .timeline_recipe
                .tracks
                .iter()
                .any(|track| track.name == name)
            {
                manifest.timeline_recipe.tracks.push(TemplateRecipeTrack {
                    name,
                    kind: track.kind,
                });
            }
        }
    }
    for mut parameter in source.parameters.iter().cloned() {
        // Le minutage est fixé par le playbook. Seuls les champs modifiables sont exposés.
        if parameter.key == "durationSeconds" {
            continue;
        }
        prefix_string(&mut parameter.key, prefix);
        if let Some(role) = &mut parameter.target_clip_role
            && role != "timeline_duration"
        {
            prefix_string(role, prefix);
        }
        manifest.parameters.push(parameter);
    }
    let scale = |time: i64| {
        (time * i64::from(duration_seconds) + i64::from(source.duration_seconds_default) / 2)
            / i64::from(source.duration_seconds_default)
    };
    for mut clip in source.timeline_recipe.clips.iter().cloned() {
        prefix_string(&mut clip.role, prefix);
        clip.track = tracks[&(clip.track.as_str(), clip.kind)].clone();
        let relative_start = scale(clip.offset_us);
        clip.duration_us = scale(clip.offset_us + clip.duration_us) - relative_start;
        clip.offset_us = offset_us + relative_start;
        if let Some(key) = &mut clip.parameter_key {
            prefix_string(key, prefix);
        }
        clip.text_template = scope_tokens(&clip.text_template, prefix, duration_seconds)?;
        clip.aspect_ratio_styles
            .retain(|ratio, _| manifest.supported_aspect_ratios.contains(ratio));
        for style in std::iter::once(&mut clip.style).chain(clip.aspect_ratio_styles.values_mut()) {
            scope_style(style, prefix, duration_seconds)?;
        }
        for keyframe in &mut clip.keyframes {
            keyframe.offset_us = scale(keyframe.offset_us).min(clip.duration_us);
        }
        manifest.timeline_recipe.clips.push(clip);
    }
    Ok(())
}

fn scope_style(style: &mut TemplateRecipeStyle, prefix: &str, seconds: u32) -> Result<(), String> {
    if let Some(key) = &mut style.color_parameter {
        prefix_string(key, prefix);
    }
    if let Some(box_style) = &mut style.box_style {
        for key in [
            &mut box_style.background_color_parameter,
            &mut box_style.border_color_parameter,
            &mut box_style.procedural_flag_pattern_parameter,
            &mut box_style.procedural_pattern_parameter,
        ]
        .into_iter()
        .flatten()
        {
            prefix_string(key, prefix);
        }
        if let Some(widget) = &mut box_style.html_widget {
            widget.html_template = scope_tokens(&widget.html_template, prefix, seconds)?;
        }
    }
    Ok(())
}

fn prefix_string(value: &mut String, prefix: &str) {
    value.insert_str(0, prefix);
}

fn scope_tokens(mut input: &str, prefix: &str, seconds: u32) -> Result<String, String> {
    let mut output = String::with_capacity(input.len());
    while let Some((literal, token_start)) = input.split_once("{{") {
        let (token, rest) = token_start
            .split_once("}}")
            .ok_or("Un paramètre de texte n’est pas fermé.")?;
        output.push_str(literal);
        if token == "durationSeconds" {
            output.push_str(&seconds.to_string());
        } else {
            output.push_str("{{");
            output.push_str(prefix);
            output.push_str(token);
            output.push_str("}}");
        }
        input = rest;
    }
    output.push_str(input);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        Composition, CompositionAspectRatio, template_macro::apply_template_manifest,
    };
    use serde_json::{Map, Value, json};

    const FABLE_ID: &str = "fable-5-2-reel-playbook";

    fn fable_hub() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates-hub")
    }

    fn fable_sources() -> Vec<TemplateManifest> {
        fs::read_dir(fable_hub().join("manifests"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("fable-") && name.ends_with(".v1.json"))
            })
            .map(|path| {
                let source = fs::read_to_string(path).unwrap();
                let manifest = serde_json::from_str(&source).unwrap();
                validate_manifest(&manifest).unwrap();
                manifest
            })
            .collect()
    }

    #[test]
    fn fable_playbook_inserts_seven_editable_scenes_in_one_group() {
        let (playbooks, members) = load_playbooks(&fable_hub(), &fable_sources());
        let manifest = playbooks
            .into_iter()
            .find(|pack| pack.id == FABLE_ID)
            .unwrap();
        let focus = manifest.board_focus.unwrap();
        assert_eq!((focus.index, focus.columns, focus.rows), (4, 4, 4));
        assert_eq!(
            members.iter().filter(|id| id.starts_with("fable-")).count(),
            7
        );
        let sections: Vec<_> = manifest
            .beat_markers
            .iter()
            .map(|beat| beat.offset_us)
            .collect();
        assert_eq!(
            sections,
            [
                0, 4_000_000, 8_000_000, 12_000_000, 16_000_000, 20_000_000, 24_000_000
            ]
        );
        // Each visual track keeps one component kind across the assembled scenes.
        assert!(manifest.timeline_recipe.tracks.len() >= 9);
        let mut component_kind_by_track = HashMap::new();
        for clip in &manifest.timeline_recipe.clips {
            if let Some(existing) = component_kind_by_track.insert(clip.track.as_str(), clip.kind) {
                assert_eq!(
                    existing, clip.kind,
                    "mixed component types in {}",
                    clip.track
                );
            }
            if clip.track != "V_Fond" {
                let expected_prefix = match clip.kind {
                    TemplateRecipeClipKind::Text => "_T_",
                    TemplateRecipeClipKind::Graphic => "_G_",
                    TemplateRecipeClipKind::Image => "_I_",
                    TemplateRecipeClipKind::Video => "_V_",
                    TemplateRecipeClipKind::Audio => "_A_",
                };
                assert!(clip.track.contains(expected_prefix), "{}", clip.track);
            }
        }
        assert_eq!(
            manifest
                .timeline_recipe
                .clips
                .iter()
                .filter(|clip| clip.track == "V_Fond")
                .count(),
            7
        );
        let track_count = manifest.timeline_recipe.tracks.len();
        for ratio in [
            CompositionAspectRatio::Portrait9x16,
            CompositionAspectRatio::Landscape16x9,
        ] {
            let mut timeline =
                Composition::blank_with_aspect_ratio("playbook-test", "Fable", ratio);
            let base_tracks = timeline.tracks.len();
            let start = 2_000_000;
            let inserted =
                apply_template_manifest(&mut timeline, manifest.clone(), start, &Map::new(), None)
                    .unwrap();
            assert_eq!(timeline.template_instances.len(), 1);
            assert_eq!(timeline.tracks.len(), base_tracks + track_count);
            assert!(inserted.is_collapsed);
            assert_eq!(inserted.duration_us, 28_000_000);
            assert_eq!(timeline.duration_us(), 30_000_000);
            assert!(!timeline.keyframes.is_empty());
            assert_eq!(
                inserted.member_clip_ids.len(),
                manifest.timeline_recipe.clips.len()
            );

            let first_title = &inserted.role_clip_ids["scene1_hook_headline"][0];
            let other_scene = &inserted.role_clip_ids["scene3_scene_title"][0];
            let other_text = "Légende retouchée dans la timeline";
            timeline
                .text_clips
                .iter_mut()
                .find(|clip| &clip.clip_id == other_scene)
                .unwrap()
                .text = other_text.to_owned();
            let overrides = json!({
                "scene1_hookTop": "Annonce en français",
                "scene2_prompt": "Vérifier la mise en page",
                "scene2_heroWord": "Démo",
            });
            let updated = apply_template_manifest(
                &mut timeline,
                manifest.clone(),
                start,
                overrides.as_object().unwrap(),
                Some(&inserted.instance_id),
            )
            .unwrap();
            assert_eq!(updated.member_clip_ids, inserted.member_clip_ids);
            assert_eq!(timeline.template_instances.len(), 1);
            let saved = serde_json::to_string(&timeline).unwrap();
            let restored: Composition = serde_json::from_str(&saved).unwrap();
            restored.validate().unwrap();
            let text = |id: &str| {
                restored
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == id)
                    .unwrap()
                    .text
                    .as_str()
            };
            assert_eq!(text(first_title), "ANNONCE EN FRANÇAIS");
            assert_eq!(text(other_scene), other_text);
            assert!(
                restored
                    .text_clips
                    .iter()
                    .any(|clip| clip.text.contains("Vérifier la mise en page"))
            );
            assert!(
                restored
                    .text_clips
                    .iter()
                    .any(|clip| clip.text.to_lowercase().contains("démo"))
            );
        }
    }

    #[test]
    fn unavailable_playbook_member_does_not_hide_working_scenes() {
        let sources: Vec<_> = fable_sources()
            .into_iter()
            .filter(|source| source.id != "fable-hook-split")
            .collect();
        let (playbooks, members) = load_playbooks(&fable_hub(), &sources);
        assert!(!playbooks.iter().any(|pack| pack.id == FABLE_ID));
        assert!(!members.contains("fable-css-wave-card"));
    }

    #[test]
    fn every_fable_text_parameter_reaches_a_native_clip() {
        let (playbooks, _) = load_playbooks(&fable_hub(), &fable_sources());
        let manifest = playbooks
            .into_iter()
            .find(|pack| pack.id == FABLE_ID)
            .unwrap();
        let values: Map<String, Value> = manifest
            .parameters
            .iter()
            .filter(|parameter| parameter.kind == super::super::TemplateParameterKind::Text)
            .enumerate()
            .map(|(index, parameter)| (parameter.key.clone(), json!(format!("X{index:02}X"))))
            .collect();
        let mut timeline = Composition::blank_with_aspect_ratio(
            "playbook-text-test",
            "Fable",
            CompositionAspectRatio::Portrait9x16,
        );
        apply_template_manifest(&mut timeline, manifest, 0, &values, None).unwrap();
        for (key, value) in values {
            let edited = value.as_str().unwrap();
            assert!(
                timeline
                    .text_clips
                    .iter()
                    .any(|clip| clip.text.contains(edited)),
                "Le champ {key} ne modifie aucun calque texte natif."
            );
        }
    }
}
