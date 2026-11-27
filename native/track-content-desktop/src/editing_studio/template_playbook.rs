use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::TextAlignment;
use super::template_manifest::{
    TemplateBeatMarker, TemplateKeyframeInterpolation, TemplateManifest, TemplateParameter,
    TemplateParameterKind, TemplateRecipeBoxStyle, TemplateRecipeClip, TemplateRecipeClipKind,
    TemplateRecipeKeyframe, TemplateRecipeStyle, TemplateRecipeTrack, TemplateRecipeTrackKind,
    TemplateReferenceLink, validate_manifest,
};
use super::template_timing::{map_clip_span, map_keyframe_offset};
use serde_json::Value;

/// Playbooks livrés avec le binaire, indépendants du dossier `templates-hub/` hors Git.
const BUILTIN_PLAYBOOKS: &[(&str, &str)] = &[(
    "motion-scenes-collection",
    include_str!(
        "../../resources/editing-studio/template-playbooks/motion-scenes-collection.v1.json"
    ),
)];

const CHAPTER_BADGE_TRACK: &str = "T_Chapitre";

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
    #[serde(default)]
    target_duration_seconds: Option<u32>,
    #[serde(default)]
    target_duration_us: Option<i64>,
    aspect_ratios: Vec<String>,
    #[serde(default)]
    show_beat_title_badges: bool,
    beats: Vec<PlaybookBeat>,
}

impl Playbook {
    fn resolved_target_duration_us(&self) -> Result<i64, String> {
        if let Some(duration_us) = self.target_duration_us {
            if !(100_000..=super::MAX_COMPOSITION_DURATION_US).contains(&duration_us) {
                return Err("La durée cible du montage est hors limites.".into());
            }
            return Ok(duration_us);
        }
        self.target_duration_seconds
            .map(|seconds| i64::from(seconds) * 1_000_000)
            .ok_or_else(|| {
                "Le montage doit déclarer targetDurationUs ou targetDurationSeconds.".into()
            })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaybookBeat {
    order: usize,
    template_id: String,
    template_version: u32,
    #[serde(default)]
    duration_seconds: Option<u32>,
    #[serde(default)]
    duration_us: Option<i64>,
    #[serde(default)]
    overlap_us: Option<i64>,
    intent: String,
}

impl PlaybookBeat {
    fn resolved_duration_us(&self) -> Result<i64, String> {
        if let Some(duration_us) = self.duration_us {
            return Ok(duration_us);
        }
        self.duration_seconds
            .map(|seconds| i64::from(seconds) * 1_000_000)
            .ok_or_else(|| "La scène doit déclarer durationUs ou durationSeconds.".into())
    }
}

/// Charge et compile les playbooks embarqués. Toute erreur casse le catalogue : un playbook
/// livré avec le binaire ne doit jamais échouer silencieusement.
pub(super) fn load_builtin_playbooks(
    sources: &[TemplateManifest],
) -> Result<(Vec<TemplateManifest>, HashSet<String>), String> {
    let mut candidates = Vec::with_capacity(BUILTIN_PLAYBOOKS.len());
    for (expected_id, source) in BUILTIN_PLAYBOOKS {
        let playbook: Playbook = serde_json::from_str(source)
            .map_err(|error| format!("Le playbook intégré {expected_id} est invalide : {error}"))?;
        if playbook.id != *expected_id {
            return Err("Les playbooks intégrés doivent avoir des identifiants uniques.".into());
        }
        candidates.push(((*expected_id).to_owned(), playbook));
    }
    compile_playbook_candidates(candidates, sources, true)
}

pub(super) fn load_playbooks(
    hub: &Path,
    sources: &[TemplateManifest],
) -> (Vec<TemplateManifest>, HashSet<String>) {
    let mut candidates: Vec<(std::path::PathBuf, Playbook)> = Vec::new();
    let Ok(entries) = fs::read_dir(hub.join("playbooks")) else {
        return (Vec::new(), HashSet::new());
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
        match candidates
            .iter()
            .position(|(_, current)| current.id == playbook.id)
        {
            Some(index) if playbook.version > candidates[index].1.version => {
                candidates[index] = (path, playbook);
            }
            Some(_) => {}
            None => candidates.push((path, playbook)),
        }
    }
    candidates.sort_by(|left, right| left.1.id.cmp(&right.1.id));
    let candidates = candidates
        .into_iter()
        .map(|(path, playbook)| (path.display().to_string(), playbook))
        .collect();
    compile_playbook_candidates(candidates, sources, false).unwrap_or_default()
}

fn compile_playbook_candidates(
    candidates: Vec<(String, Playbook)>,
    sources: &[TemplateManifest],
    strict: bool,
) -> Result<(Vec<TemplateManifest>, HashSet<String>), String> {
    let by_id = sources
        .iter()
        .map(|manifest| (manifest.id.as_str(), manifest))
        .collect::<HashMap<_, _>>();
    let mut ids: HashSet<_> = by_id.keys().map(|id| (*id).to_owned()).collect();
    let mut playbooks = Vec::new();
    let mut members = HashSet::new();
    for (origin, playbook) in candidates {
        if ids.contains(&playbook.id) {
            continue;
        }
        match compile_playbook(&playbook, &by_id) {
            Ok(manifest) => {
                ids.insert(manifest.id.clone());
                members.extend(playbook.beats.iter().map(|beat| beat.template_id.clone()));
                playbooks.push(manifest);
            }
            Err(error) if strict => return Err(format!("Playbook {origin} : {error}")),
            Err(error) => eprintln!("Playbook {origin} : {error}"),
        }
    }
    Ok((playbooks, members))
}

fn compile_playbook(
    playbook: &Playbook,
    sources: &HashMap<&str, &TemplateManifest>,
) -> Result<TemplateManifest, String> {
    let target_duration_us = playbook.resolved_target_duration_us()?;
    if playbook.beats.is_empty()
        || !(100_000..=super::MAX_COMPOSITION_DURATION_US).contains(&target_duration_us)
    {
        return Err("Le montage doit déclarer des scènes et une durée valide.".into());
    }
    let target_duration_seconds = ((target_duration_us + 500_000) / 1_000_000).max(1) as u32;
    let mut manifest = TemplateManifest {
        id: playbook.id.clone(),
        version: playbook.version,
        name: playbook.title.clone(),
        description: playbook.description.clone(),
        category: "motion".into(),
        kind: Some("playbook".into()),
        duration_seconds_default: target_duration_seconds,
        duration_seconds_range: [target_duration_seconds; 2],
        duration_us_default: Some(target_duration_us),
        duration_us_range: Some([target_duration_us, target_duration_us]),
        supported_aspect_ratios: playbook.aspect_ratios.clone(),
        skill_id: playbook.skill_id.clone(),
        skill_version: playbook.skill_version.clone(),
        skill_sha256: playbook.skill_sha256.clone(),
        board_sha256: playbook.board_sha256.clone(),
        reference: playbook.reference.clone(),
        ..TemplateManifest::default()
    };
    let mut elapsed_us = 0_i64;
    let mut chapter_badges: Vec<(usize, String, i64, i64)> = Vec::new();
    let mut beats = playbook.beats.iter().collect::<Vec<_>>();
    beats.sort_by_key(|beat| beat.order);
    for (index, beat) in beats.into_iter().enumerate() {
        if beat.order != index + 1 {
            return Err("Les numéros de scène du montage doivent se suivre à partir de 1.".into());
        }
        let source = match sources.get(beat.template_id.as_str()).copied() {
            Some(current) if current.version == beat.template_version => current.clone(),
            Some(current) if current.version > beat.template_version => {
                super::template_manifest::find_manifest_version(
                    &beat.template_id,
                    beat.template_version,
                )
                .ok_or_else(|| {
                    format!(
                        "Scène « {} » v{} indisponible.",
                        beat.template_id, beat.template_version
                    )
                })?
            }
            _ => {
                return Err(format!(
                    "Scène « {} » v{} indisponible.",
                    beat.template_id, beat.template_version
                ));
            }
        };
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
        let beat_duration_us = beat.resolved_duration_us()?;
        let overlap_us = beat.overlap_us.unwrap_or(0);
        if overlap_us < 0 || overlap_us >= beat_duration_us {
            return Err(format!(
                "Chevauchement invalide pour la scène « {} ».",
                source.id
            ));
        }
        let [minimum_us, maximum_us] = source.duration_range_us();
        if !(minimum_us..=maximum_us).contains(&beat_duration_us) {
            return Err(format!(
                "Durée de la scène « {} » hors de sa plage.",
                source.id
            ));
        }
        let offset_us = elapsed_us.saturating_sub(overlap_us);
        let beat_end_us = offset_us
            .checked_add(beat_duration_us)
            .filter(|end| *end <= target_duration_us)
            .ok_or("Les scènes dépassent la durée déclarée du montage.")?;
        elapsed_us = beat_end_us;

        if playbook.show_beat_title_badges {
            chapter_badges.push((beat.order, source.name.clone(), offset_us, beat_duration_us));
        }

        let prefix = format!("scene{}_", beat.order);
        append_scene(&mut manifest, &source, &prefix, offset_us, beat_duration_us)?;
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
    if elapsed_us != target_duration_us {
        return Err("La somme des scènes doit couvrir la durée déclarée du montage.".into());
    }
    if playbook.show_beat_title_badges && !chapter_badges.is_empty() {
        append_chapter_badges(&mut manifest, &chapter_badges);
    }
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Ajoute une piste de chapitre au-dessus de toutes les scènes : une pilule `N · Titre`
/// reste affichée pendant toute la durée du beat correspondant.
fn append_chapter_badges(manifest: &mut TemplateManifest, badges: &[(usize, String, i64, i64)]) {
    manifest.timeline_recipe.tracks.push(TemplateRecipeTrack {
        name: CHAPTER_BADGE_TRACK.to_owned(),
        kind: TemplateRecipeTrackKind::Video,
    });
    for (order, title, offset_us, duration_us) in badges {
        let parameter_key = format!("scene{order}_chapterBadge");
        let role = format!("scene{order}_chapter_badge");
        let badge_text = format!("{order} · {title}");
        let duration_us = *duration_us;
        manifest.parameters.push(TemplateParameter {
            key: parameter_key.clone(),
            kind: TemplateParameterKind::Text,
            label: "Repère scène (nombre + titre)".into(),
            default: Value::String(badge_text.clone()),
            required: true,
            target_clip_role: Some(role.clone()),
            max_chars: Some(90),
            min_items: None,
            max_items: None,
            minimum: None,
            maximum: None,
            min_number: None,
            max_number: None,
            options: None,
            optional_media_fallback: None,
        });
        let style = TemplateRecipeStyle {
            font_size_px: Some(16.0),
            line_height: Some(20.0),
            color_hex: Some("#F8FAFC".into()),
            x_percent: Some(50.0),
            y_percent: Some(3.5),
            align: Some(TextAlignment::Center),
            bold: Some(true),
            auto_shrink_min_px: Some(12.0),
            box_style: Some(TemplateRecipeBoxStyle {
                width_percent: Some(46.0),
                height_percent: Some(4.2),
                background_color_hex: Some("#10131A".into()),
                border_color_hex: Some("#38BDF8".into()),
                border_width_px: Some(1.0),
                corner_radius_px: Some(12.0),
                padding_x_px: Some(14.0),
                padding_y_px: Some(4.0),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut aspect_ratio_styles = BTreeMap::new();
        aspect_ratio_styles.insert(
            "9:16".to_owned(),
            TemplateRecipeStyle {
                font_size_px: Some(18.0),
                line_height: Some(22.0),
                x_percent: Some(50.0),
                y_percent: Some(3.0),
                box_style: Some(TemplateRecipeBoxStyle {
                    width_percent: Some(74.0),
                    height_percent: Some(3.2),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        let keyframes = if duration_us > 250_000 {
            vec![
                TemplateRecipeKeyframe {
                    property: "opacity".into(),
                    offset_us: 0,
                    value: 0.0,
                    interpolation: Some(TemplateKeyframeInterpolation::Preset("ease_out".into())),
                    timing_anchor: None,
                },
                TemplateRecipeKeyframe {
                    property: "opacity".into(),
                    offset_us: 250_000,
                    value: 1.0,
                    interpolation: Some(TemplateKeyframeInterpolation::Preset("ease_out".into())),
                    timing_anchor: None,
                },
            ]
        } else {
            Vec::new()
        };
        manifest.timeline_recipe.clips.push(TemplateRecipeClip {
            role,
            label: Some(badge_text),
            kind: TemplateRecipeClipKind::Text,
            track: CHAPTER_BADGE_TRACK.to_owned(),
            offset_us: *offset_us,
            duration_us,
            text_template: format!("{{{{{parameter_key}}}}}"),
            parameter_key: Some(parameter_key),
            list_index: None,
            source_in_us: 0,
            audio_kind: None,
            style,
            aspect_ratio_styles,
            keyframes,
            timing_anchor: None,
        });
    }
}

fn append_scene(
    manifest: &mut TemplateManifest,
    source: &TemplateManifest,
    prefix: &str,
    offset_us: i64,
    duration_us: i64,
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
            let name = format!("{kind_label}_{semantic_name}");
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
        if parameter.key == "durationSeconds" || parameter.key == "durationUs" {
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
    let scene_duration_us = duration_us;
    let source_default_duration_us = source.default_duration_us().max(1);
    for mut clip in source.timeline_recipe.clips.iter().cloned() {
        let (relative_start, relative_duration) = map_clip_span(
            clip.offset_us,
            clip.duration_us,
            source_default_duration_us,
            scene_duration_us,
            clip.timing_anchor.unwrap_or_default(),
        );
        let source_clip_duration_us = clip.duration_us;
        prefix_string(&mut clip.role, prefix);
        clip.track = tracks[&(clip.track.as_str(), clip.kind)].clone();
        clip.offset_us = offset_us + relative_start;
        clip.duration_us = relative_duration;
        if let Some(key) = &mut clip.parameter_key {
            prefix_string(key, prefix);
        }
        clip.text_template = scope_tokens(&clip.text_template, prefix, duration_us)?;
        clip.aspect_ratio_styles
            .retain(|ratio, _| manifest.supported_aspect_ratios.contains(ratio));
        for style in std::iter::once(&mut clip.style).chain(clip.aspect_ratio_styles.values_mut()) {
            scope_style(style, prefix, duration_us)?;
        }
        for keyframe in &mut clip.keyframes {
            keyframe.offset_us = map_keyframe_offset(
                keyframe.offset_us,
                source_clip_duration_us,
                clip.duration_us,
                keyframe.timing_anchor.unwrap_or_default(),
            );
        }
        manifest.timeline_recipe.clips.push(clip);
    }
    Ok(())
}

fn scope_style(
    style: &mut TemplateRecipeStyle,
    prefix: &str,
    duration_us: i64,
) -> Result<(), String> {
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
            widget.html_template = scope_tokens(&widget.html_template, prefix, duration_us)?;
        }
        if let Some(code_motion) = &mut box_style.code_motion
            && code_motion.entry_source.contains("{{")
        {
            code_motion.entry_source =
                scope_tokens(&code_motion.entry_source, prefix, duration_us)?;
        }
    }
    Ok(())
}

fn prefix_string(value: &mut String, prefix: &str) {
    value.insert_str(0, prefix);
}

fn scope_tokens(mut input: &str, prefix: &str, duration_us: i64) -> Result<String, String> {
    let mut output = String::with_capacity(input.len());
    while let Some((literal, token_start)) = input.split_once("{{") {
        let (token, rest) = token_start
            .split_once("}}")
            .ok_or("Un paramètre de texte n’est pas fermé.")?;
        output.push_str(literal);
        if token == "durationSeconds" {
            output.push_str(&(((duration_us + 500_000) / 1_000_000).max(1)).to_string());
        } else if token == "durationUs" {
            output.push_str(&duration_us.to_string());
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
    const COLLECTION_ID: &str = "motion-scenes-collection";
    const COLLECTION_MEMBERS: [&str; 6] = [
        "agent-tree-minimal",
        "epic-chronology-glow",
        "product-tilt-sphere",
        "tech-terminal-punch",
        "title-card-basic",
        "neural-metric-explainer",
    ];

    #[test]
    fn playbook_supports_exact_microsecond_beats_like_1_6s() {
        let path = fable_hub().join("manifests/fable-css-wave-card.v3.json");
        let source: TemplateManifest =
            serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let playbook: Playbook = serde_json::from_value(json!({
            "id": "microsecond-playbook",
            "version": 1,
            "title": "Microsecondes",
            "description": "Deux beats exacts",
            "targetDurationUs": 4_000_000,
            "aspectRatios": ["16:9"],
            "beats": [
                { "order": 1, "templateId": source.id, "templateVersion": source.version, "durationUs": 1_600_000, "intent": "hook" },
                { "order": 2, "templateId": source.id, "templateVersion": source.version, "durationUs": 2_400_000, "intent": "proof" }
            ]
        })).unwrap();
        let sources = HashMap::from([(source.id.as_str(), &source)]);
        let manifest = compile_playbook(&playbook, &sources).unwrap();
        assert_eq!(manifest.default_duration_us(), 4_000_000);
        assert_eq!(manifest.duration_us_range, Some([4_000_000, 4_000_000]));
        assert_eq!(manifest.beat_markers[0].offset_us, 0);
        assert_eq!(manifest.beat_markers[1].offset_us, 1_600_000);
        assert_eq!(
            scope_tokens("{{durationSeconds}}/{{durationUs}}", "scene1_", 4_000_000).unwrap(),
            "4/4000000"
        );
    }

    fn fable_hub() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates-hub")
    }

    fn fable_sources() -> Vec<TemplateManifest> {
        let mut latest = std::collections::BTreeMap::<String, TemplateManifest>::new();
        for entry in fs::read_dir(fable_hub().join("manifests")).unwrap() {
            let path = entry.unwrap().path();
            if !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("fable-") && name.ends_with(".json"))
            {
                continue;
            }
            let manifest: TemplateManifest =
                serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
            validate_manifest(&manifest).unwrap();
            if latest
                .get(&manifest.id)
                .is_none_or(|current| current.version < manifest.version)
            {
                latest.insert(manifest.id.clone(), manifest);
            }
        }
        latest.into_values().collect()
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
        // Matching component roles share a track across scenes, while kind prefixes keep types separate.
        assert_eq!(manifest.timeline_recipe.tracks.len(), 29);
        let mut component_kind_by_track = HashMap::new();
        for clip in &manifest.timeline_recipe.clips {
            if let Some(existing) = component_kind_by_track.insert(clip.track.as_str(), clip.kind) {
                assert_eq!(
                    existing, clip.kind,
                    "mixed component types in {}",
                    clip.track
                );
            }
            let expected_prefix = match clip.kind {
                TemplateRecipeClipKind::Text => "T_",
                TemplateRecipeClipKind::Graphic => "G_",
                TemplateRecipeClipKind::Image => "I_",
                TemplateRecipeClipKind::Video => "V_",
                TemplateRecipeClipKind::Audio => "A_",
            };
            assert!(clip.track.starts_with(expected_prefix), "{}", clip.track);
        }
        assert_eq!(
            manifest
                .timeline_recipe
                .clips
                .iter()
                .filter(|clip| clip.track.ends_with("_Fond"))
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
            let css_title = timeline
                .text_clips
                .iter()
                .find(|clip| clip.text == "a css animation")
                .unwrap();
            let css_title_style = timeline
                .text_audio
                .treatments
                .iter()
                .find(|treatment| treatment.clip_id == css_title.clip_id)
                .unwrap();
            assert_eq!(css_title_style.font_family.as_deref(), Some("Impact"));
            assert_eq!(css_title_style.letter_spacing_px, -0.4);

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
    fn builtin_motion_collection_compiles_all_six_scenes_with_numbered_title_badges() {
        let sources = crate::editing_studio::bundled_manifests().unwrap();
        let (playbooks, members) = load_builtin_playbooks(&sources).unwrap();
        assert_eq!(members.len(), COLLECTION_MEMBERS.len());
        for id in COLLECTION_MEMBERS {
            assert!(members.contains(id), "membre {id} absent du playbook");
        }
        assert!(!members.contains("quiz-scanner-dynamic"));
        let manifest = playbooks
            .into_iter()
            .find(|pack| pack.id == COLLECTION_ID)
            .expect("le playbook intégré doit compiler");
        assert_eq!(manifest.duration_seconds_default, 46);
        assert_eq!(manifest.supported_aspect_ratios, ["16:9", "9:16"]);
        assert_eq!(manifest.kind.as_deref(), Some("playbook"));
        assert_eq!(
            manifest
                .timeline_recipe
                .tracks
                .last()
                .map(|track| track.name.as_str()),
            Some("T_Chapitre")
        );
        let sections: Vec<_> = manifest
            .beat_markers
            .iter()
            .map(|beat| beat.offset_us)
            .collect();
        assert_eq!(
            sections,
            [0, 8_000_000, 18_000_000, 26_000_000, 34_000_000, 38_000_000]
        );
        let expected_badges = [
            ("1 · Arbre d'agents minimaliste", 8_000_000_i64),
            ("2 · Chronologie épique lumineuse", 10_000_000),
            ("3 · Produit en tilt 3D et mosaïque sphérique", 8_000_000),
            ("4 · Terminal technique", 8_000_000),
            ("5 · Titre à deux niveaux", 4_000_000),
            ("6 · Vulgarisation par métrique neuronale", 8_000_000),
        ];
        for ratio in [
            CompositionAspectRatio::Landscape16x9,
            CompositionAspectRatio::Portrait9x16,
        ] {
            let mut timeline =
                Composition::blank_with_aspect_ratio("collection-test", "Collection", ratio);
            let inserted =
                apply_template_manifest(&mut timeline, manifest.clone(), 0, &Map::new(), None)
                    .unwrap();
            timeline.validate().unwrap();
            let chapter_track = inserted.track_ids["T_Chapitre"].clone();
            let mut badges: Vec<(i64, String, i64)> = timeline
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == chapter_track)
                .map(|clip| (clip.start_us, clip.text.clone(), clip.duration_us))
                .collect();
            badges.sort_by_key(|(start_us, _, _)| *start_us);
            let badges: Vec<(String, i64)> = badges
                .into_iter()
                .map(|(_, text, duration_us)| (text, duration_us))
                .collect();
            let expected: Vec<(String, i64)> = expected_badges
                .iter()
                .map(|(text, duration_us)| ((*text).to_owned(), *duration_us))
                .collect();
            assert_eq!(badges, expected);

            let overrides = json!({
                "scene1_chapterBadge": "1 · Arbre minimal",
                "scene4_hookTitle": "Terminal vérifié",
                "scene5_title": "Titre vérifié",
            });
            apply_template_manifest(
                &mut timeline,
                manifest.clone(),
                0,
                overrides.as_object().unwrap(),
                Some(&inserted.instance_id),
            )
            .unwrap();
            for expected_text in ["1 · Arbre minimal", "Terminal vérifié", "Titre vérifié"] {
                assert!(
                    timeline
                        .text_clips
                        .iter()
                        .any(|clip| clip.text == expected_text),
                    "« {expected_text} » n’atteint aucun calque natif"
                );
            }
            let saved = serde_json::to_string(&timeline).unwrap();
            let restored: Composition = serde_json::from_str(&saved).unwrap();
            restored.validate().unwrap();
            assert!(
                restored
                    .text_clips
                    .iter()
                    .any(|clip| clip.text == "1 · Arbre minimal")
            );
        }
    }

    #[test]
    fn catalog_visible_manifests_hides_bundled_members_and_exposes_collection() {
        let visible: Vec<String> = crate::editing_studio::load_template_catalog()
            .unwrap()
            .visible_manifests()
            .into_iter()
            .filter(|manifest| matches!(manifest.category.as_str(), "motion" | "title"))
            .map(|manifest| manifest.id)
            .collect();
        for id in COLLECTION_MEMBERS {
            assert!(
                !visible.iter().any(|visible_id| visible_id == id),
                "la carte unitaire {id} doit être masquée par le playbook"
            );
        }
        let known: Vec<&str> = visible
            .iter()
            .map(String::as_str)
            .filter(|id| COLLECTION_MEMBERS.contains(id) || *id == COLLECTION_ID || *id == FABLE_ID)
            .collect();
        assert!(known.contains(&COLLECTION_ID));
        assert!(known.len() <= 2, "cartes inattendues : {known:?}");
        assert!(
            known
                .iter()
                .all(|id| *id == COLLECTION_ID || *id == FABLE_ID)
        );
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
