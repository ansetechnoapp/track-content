//! Studio Assets, Presets, Séquences narratives, Skills & Banques libres (ex-`studio_lot1a`).
//!
//! Regroupe les endpoints RPC dédiés à :
//! - Séquences narratives (`composition.sequences`) : création, ajout, réordonnancement ↑/↓, retrait, renommage, suppression
//! - Banques libres (`crate::sites`) : statut clé API, recherche Pixabay/Pexels, téléchargement, suivi de tâche
//! - Presets texte (`TextPresetKind`) : catalogue fidèle et insertion avec `TextTreatment`
//! - Skills Montage Vidéo (`SkillSection::VideoMontage`) : CRUD, corbeille douce, restauration, consigne agent
//! - Templates Briques (`apply_template_component`) et Styles web
//! - Lecteur central : cadrage (`Ajuster`/`Remplir`/`Flou`/`Couleur unie`), coupe au curseur et restauration (Annuler)

use super::studio_data::{mutate_composition, required_str};
use crate::editing_studio::{
    CanvasBackgroundMode, Composition, CompositionSequence, MediaFitMode, SkillInput,
    SkillSection, SkillTargetContext, StudioStore, TextPresetKind, apply_template_component,
    build_skill_copy_prompt, clip_skill_target_context, create_skill, hard_delete_skill,
    is_backdrop_track_name, list_skills_section, load_template_catalog, parse_color, parse_section,
    restore_all_skills, scale_video_time_us, soft_delete_skill, update_skill,
};
use crate::sites::{self, SiteRequest};
use serde_json::{Map, Value, json};

const WEB_TEXT_MOTION_TEMPLATES_JSON: &str =
    include_str!("../../resources/editing-studio/text-motion-templates.json");

pub fn text_presets_catalog_json() -> Value {
    json!([
        {
            "kind": "default",
            "label": "Texte par défaut",
            "sample": "T",
            "previewText": "Votre texte",
            "fontSizePx": 72,
            "colorHex": "#FFFFFF",
            "bgHex": null,
            "borderHex": null,
            "pill": false,
            "outlineHex": null
        },
        {
            "kind": "main_title",
            "label": "Titre principal",
            "sample": "TITRE PRINCIPAL",
            "previewText": "TITRE PRINCIPAL",
            "fontSizePx": 88,
            "colorHex": "#FFFFFF",
            "bgHex": null,
            "borderHex": null,
            "pill": false,
            "outlineHex": "#101719"
        },
        {
            "kind": "subtitle",
            "label": "Sous-titre bas",
            "sample": "Sous-titre",
            "previewText": "Sous-titre",
            "fontSizePx": 46,
            "colorHex": "#FFFFFF",
            "bgHex": "#101719CC",
            "borderHex": null,
            "pill": false,
            "outlineHex": null
        },
        {
            "kind": "accent_badge",
            "label": "Badge accent",
            "sample": "POINT CLÉ",
            "previewText": "POINT CLÉ",
            "fontSizePx": 50,
            "colorHex": "#0F1418",
            "bgHex": "#00C1CD",
            "borderHex": null,
            "pill": true,
            "outlineHex": null
        },
        {
            "kind": "framed_callout",
            "label": "Carton encadré",
            "sample": "À retenir",
            "previewText": "À retenir",
            "fontSizePx": 54,
            "colorHex": "#FFFFFF",
            "bgHex": "#12181EE0",
            "borderHex": "#00C1CD",
            "pill": false,
            "outlineHex": null
        },
        {
            "kind": "highlight_yellow",
            "label": "Surligné impact",
            "sample": "MOT CLÉ",
            "previewText": "MOT CLÉ",
            "fontSizePx": 68,
            "colorHex": "#FFD34E",
            "bgHex": null,
            "borderHex": null,
            "pill": false,
            "outlineHex": "#0D1117"
        }
    ])
}

pub fn parse_text_preset_kind(raw: &str) -> Option<TextPresetKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "default" => Some(TextPresetKind::Default),
        "main_title" => Some(TextPresetKind::MainTitle),
        "subtitle" => Some(TextPresetKind::Subtitle),
        "accent_badge" => Some(TextPresetKind::AccentBadge),
        "framed_callout" => Some(TextPresetKind::FramedCallout),
        "highlight_yellow" => Some(TextPresetKind::HighlightYellow),
        _ => None,
    }
}

pub fn load_template_bricks() -> Value {
    let Ok(catalog) = load_template_catalog() else {
        return json!([]);
    };
    let mut bricks = Vec::new();
    for manifest in catalog.visible_manifests() {
        if !matches!(manifest.category.as_str(), "motion" | "title" | "quiz") {
            continue;
        }
        for track in &manifest.timeline_recipe.tracks {
            if is_backdrop_track_name(&track.name) {
                continue;
            }
            let clip_count = manifest
                .timeline_recipe
                .clips
                .iter()
                .filter(|clip| clip.track == track.name)
                .count();
            if clip_count == 0 {
                continue;
            }
            bricks.push(json!({
                "templateId": manifest.id,
                "templateName": manifest.name,
                "category": manifest.category,
                "trackName": track.name,
                "clipCount": clip_count,
                "durationSeconds": manifest.duration_seconds_default,
                "supportedAspectRatios": manifest.supported_aspect_ratios,
            }));
        }
    }
    json!(bricks)
}

pub fn load_web_styles() -> Value {
    serde_json::from_str::<Value>(WEB_TEXT_MOTION_TEMPLATES_JSON).unwrap_or_else(|_| json!([]))
}

pub fn load_video_montage_skills_payload() -> Value {
    build_skills_section_payload(SkillSection::VideoMontage)
        .unwrap_or_else(|_| json!({ "section": "video_montage", "items": [], "softDeletedIds": [] }))
}

pub fn sourcing_providers_status() -> Value {
    let pixabay_saved = sites::api_key_saved("pixabay").unwrap_or(false);
    let pexels_saved = sites::api_key_saved("pexels").unwrap_or(false);
    json!({
        "pixabay": { "keySaved": pixabay_saved },
        "pexels": { "keySaved": pexels_saved }
    })
}

// ── 1. Framing (Ajuster / Remplir / Flou d'arrière-plan / Couleur unie) ──────

pub fn handle_composition_set_framing(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let mode = required_str(params, "mode")?;
    let selected_clip_id = params
        .get("clipId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let color = params
        .get("color")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());

    let (fit_mode, background_mode) = match mode {
        "fit" => (MediaFitMode::Contain, CanvasBackgroundMode::None),
        "fill" => (MediaFitMode::Cover, CanvasBackgroundMode::None),
        "blur" => (MediaFitMode::Contain, CanvasBackgroundMode::Blur),
        "solid_color" => (MediaFitMode::Contain, CanvasBackgroundMode::SolidColor),
        other => {
            return Err((
                "invalid_framing_mode",
                format!("Mode de cadrage inconnu : {other}"),
            ));
        }
    };

    mutate_composition(project_id, composition_id, |composition| {
        let target_ids = resolve_framing_target_clips(composition, selected_clip_id);
        if target_ids.is_empty() {
            return Err(
                "Ajoute une vidéo, une image ou un Quiz pour modifier son cadrage.".to_owned(),
            );
        }
        for target_id in &target_ids {
            if let Some(track_id) = composition.track_id_for_clip(target_id)
                && composition.track_is_locked(track_id)
            {
                return Err(
                    "Déverrouille la piste ciblée avant de modifier le cadrage.".to_owned(),
                );
            }
        }
        for target_id in &target_ids {
            composition.set_media_fit_mode(target_id, fit_mode)?;
            composition.set_canvas_background_mode(target_id, background_mode)?;
            if background_mode == CanvasBackgroundMode::SolidColor
                && let Some(hex) = color
            {
                if parse_color(hex).is_none() {
                    return Err("La couleur de fond doit utiliser le format #RRGGBB.".to_owned());
                }
                composition.set_canvas_background_color(target_id, hex)?;
            }
        }
        composition.validate()
    })
}

fn resolve_framing_target_clips(
    composition: &Composition,
    selected_clip_id: Option<&str>,
) -> Vec<String> {
    if let Some(clip_id) = selected_clip_id {
        let is_visual = composition.video_clips.iter().any(|c| c.clip_id == clip_id)
            || composition.image_clips.iter().any(|c| c.clip_id == clip_id)
            || composition.quiz_clips.iter().any(|c| c.clip_id == clip_id);
        if is_visual {
            return vec![clip_id.to_owned()];
        }
    }
    composition
        .video_clips
        .iter()
        .map(|c| c.clip_id.clone())
        .chain(composition.image_clips.iter().map(|c| c.clip_id.clone()))
        .chain(composition.quiz_clips.iter().map(|c| c.clip_id.clone()))
        .collect()
}

// ── 2. Split at Playhead & Undo Restore (Aperçu agrandi + Montage) ───────────

pub fn handle_composition_split_at_playhead(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let selected_clip_id = params
        .get("clipId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let mut split_count = 0usize;
    let mut new_clip_ids: Vec<String> = Vec::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        const MIN_SPLIT_PART_US: i64 = 100_000;
        // Parité CapCut : couper un clip membre d'un groupe lié coupe tout le groupe sous la tête de lecture.
        let targets: Vec<String> = if let Some(ref clip_id) = selected_clip_id {
            composition.expand_linked_group_ids(&[clip_id.clone()])
        } else {
            collect_clips_spanning_playhead(composition, playhead_us, MIN_SPLIT_PART_US)
        };
        if targets.is_empty() {
            return Err("Aucun clip à couper sous la tête de lecture.".to_owned());
        }
        let mut split_pairs: Vec<(String, String)> = Vec::new();
        for target_id in targets {
            if let Some(track_id) = composition.track_id_for_clip(&target_id)
                && composition.track_is_locked(track_id)
            {
                if selected_clip_id.as_deref() == Some(target_id.as_str()) {
                    return Err("La piste de ce clip est verrouillée.".to_owned());
                }
                continue;
            }
            if let Some(created_id) =
                split_single_clip(composition, &target_id, playhead_us, MIN_SPLIT_PART_US)
            {
                split_count += 1;
                split_pairs.push((target_id, created_id.clone()));
                new_clip_ids.push(created_id);
            }
        }
        if split_count == 0 {
            return Err(
                "Place la tête de lecture à l’intérieur d’un clip (au moins 0,1 s des bords)."
                    .to_owned(),
            );
        }
        // Les moitiés gauches restent dans le groupe existant ; les moitiés droites forment un nouveau groupe indépendant.
        composition.split_linked_groups_for_pairs(&split_pairs);
        composition.validate()
    })?;
    response["splitCount"] = json!(split_count);
    response["createdClipIds"] = json!(new_clip_ids);
    Ok(response)
}

fn collect_clips_spanning_playhead(
    composition: &Composition,
    playhead_us: i64,
    min_part_us: i64,
) -> Vec<String> {
    let spans = |start_us: i64, duration_us: i64| {
        playhead_us >= start_us.saturating_add(min_part_us)
            && playhead_us <= start_us.saturating_add(duration_us).saturating_sub(min_part_us)
    };
    let mut out = Vec::new();
    for c in &composition.video_clips {
        if spans(c.start_us, c.duration_us) {
            out.push(c.clip_id.clone());
        }
    }
    for c in &composition.image_clips {
        if spans(c.start_us, c.duration_us) {
            out.push(c.clip_id.clone());
        }
    }
    for c in &composition.text_clips {
        if spans(c.start_us, c.duration_us) {
            out.push(c.clip_id.clone());
        }
    }
    for c in &composition.graphic_clips {
        if spans(c.start_us, c.duration_us) {
            out.push(c.clip_id.clone());
        }
    }
    for c in &composition.audio_clips {
        if spans(c.start_us, c.duration_us) {
            out.push(c.clip_id.clone());
        }
    }
    out
}

fn split_single_clip(
    composition: &mut Composition,
    clip_id: &str,
    playhead_us: i64,
    min_part_us: i64,
) -> Option<String> {
    let new_id = format!("split-{}", uuid::Uuid::new_v4().simple());

    if let Some(index) = composition
        .video_clips
        .iter()
        .position(|c| c.clip_id == clip_id)
    {
        let orig = composition.video_clips[index].clone();
        let left_dur = playhead_us.saturating_sub(orig.start_us);
        let right_dur = orig.duration_us.saturating_sub(left_dur);
        if left_dur < min_part_us || right_dur < min_part_us {
            return None;
        }
        let rate = composition.video_playback_rate(clip_id);
        let source_offset = scale_video_time_us(left_dur, rate);
        composition.video_clips[index].duration_us = left_dur;
        let mut right = orig;
        right.clip_id = new_id.clone();
        right.start_us = playhead_us;
        right.source_in_us = right.source_in_us.saturating_add(source_offset);
        right.duration_us = right_dur;
        composition.video_clips.push(right);
        copy_clip_metadata_on_split(composition, clip_id, &new_id);
        return Some(new_id);
    }

    if let Some(index) = composition
        .image_clips
        .iter()
        .position(|c| c.clip_id == clip_id)
    {
        let orig = composition.image_clips[index].clone();
        let left_dur = playhead_us.saturating_sub(orig.start_us);
        let right_dur = orig.duration_us.saturating_sub(left_dur);
        if left_dur < min_part_us || right_dur < min_part_us {
            return None;
        }
        composition.image_clips[index].duration_us = left_dur;
        let mut right = orig;
        right.clip_id = new_id.clone();
        right.start_us = playhead_us;
        right.duration_us = right_dur;
        right.design_frame_id = None;
        composition.image_clips.push(right);
        copy_clip_metadata_on_split(composition, clip_id, &new_id);
        return Some(new_id);
    }

    if let Some(index) = composition
        .text_clips
        .iter()
        .position(|c| c.clip_id == clip_id)
    {
        let orig = composition.text_clips[index].clone();
        let left_dur = playhead_us.saturating_sub(orig.start_us);
        let right_dur = orig.duration_us.saturating_sub(left_dur);
        if left_dur < min_part_us || right_dur < min_part_us {
            return None;
        }
        composition.text_clips[index].duration_us = left_dur;
        let mut right = orig;
        right.clip_id = new_id.clone();
        right.start_us = playhead_us;
        right.duration_us = right_dur;
        composition.text_clips.push(right);
        copy_clip_metadata_on_split(composition, clip_id, &new_id);
        return Some(new_id);
    }

    if let Some(index) = composition
        .graphic_clips
        .iter()
        .position(|c| c.clip_id == clip_id)
    {
        let orig = composition.graphic_clips[index].clone();
        let left_dur = playhead_us.saturating_sub(orig.start_us);
        let right_dur = orig.duration_us.saturating_sub(left_dur);
        if left_dur < min_part_us || right_dur < min_part_us {
            return None;
        }
        composition.graphic_clips[index].duration_us = left_dur;
        let mut right = orig;
        right.clip_id = new_id.clone();
        right.start_us = playhead_us;
        right.duration_us = right_dur;
        composition.graphic_clips.push(right);
        copy_clip_metadata_on_split(composition, clip_id, &new_id);
        return Some(new_id);
    }

    if let Some(index) = composition
        .audio_clips
        .iter()
        .position(|c| c.clip_id == clip_id)
    {
        let orig = composition.audio_clips[index].clone();
        let left_dur = playhead_us.saturating_sub(orig.start_us);
        let right_dur = orig.duration_us.saturating_sub(left_dur);
        if left_dur < min_part_us || right_dur < min_part_us {
            return None;
        }
        composition.audio_clips[index].duration_us = left_dur;
        composition.audio_clips[index].fade_out_us =
            composition.audio_clips[index].fade_out_us.min(left_dur);
        let mut right = orig;
        right.clip_id = new_id.clone();
        right.start_us = playhead_us;
        right.source_in_us = right.source_in_us.saturating_add(left_dur);
        right.duration_us = right_dur;
        right.fade_in_us = 0;
        right.fade_out_us = right.fade_out_us.min(right_dur);
        composition.audio_clips.push(right);
        copy_clip_metadata_on_split(composition, clip_id, &new_id);
        return Some(new_id);
    }

    None
}

fn copy_clip_metadata_on_split(composition: &mut Composition, original_id: &str, split_id: &str) {
    crate::editing_studio::motion_craft_recipes::share_recipe_after_split(
        composition,
        original_id,
        split_id,
    );
    if let Some(&rate) = composition.video_playback_rates.get(original_id) {
        composition
            .video_playback_rates
            .insert(split_id.to_owned(), rate);
    }
    if let Some(&fit) = composition.video_fit_modes.get(original_id) {
        composition.video_fit_modes.insert(split_id.to_owned(), fit);
    }
    if let Some(&fit) = composition.visual_fit_modes.get(original_id) {
        composition
            .visual_fit_modes
            .insert(split_id.to_owned(), fit);
    }
    if let Some(&bg) = composition.canvas_background_modes.get(original_id) {
        composition
            .canvas_background_modes
            .insert(split_id.to_owned(), bg);
    }
    if let Some(color) = composition.canvas_background_colors.get(original_id).cloned() {
        composition
            .canvas_background_colors
            .insert(split_id.to_owned(), color);
    }
    if composition.source_audio_muted_clip_ids.contains(original_id) {
        composition
            .source_audio_muted_clip_ids
            .insert(split_id.to_owned());
    }
    if let Some(effects) = composition.clip_effects.get(original_id).cloned() {
        let cloned = effects
            .into_iter()
            .map(|mut eff| {
                eff.effect_id = format!("eff-{}", uuid::Uuid::new_v4().simple());
                eff
            })
            .collect();
        composition.clip_effects.insert(split_id.to_owned(), cloned);
    }
    if let Some(&blend) = composition.clip_blend_modes.get(original_id) {
        composition
            .clip_blend_modes
            .insert(split_id.to_owned(), blend);
    }
    for seq in &mut composition.sequences {
        if let Some(pos) = seq.clip_ids.iter().position(|id| id == original_id) {
            seq.clip_ids.insert(pos + 1, split_id.to_owned());
        }
    }
    composition.attach_split_clip_to_template_instances(original_id, split_id);
}

pub fn handle_composition_restore(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let raw_snapshot = params.get("composition").ok_or((
        "invalid_params",
        "Paramètre composition requis pour restaurer l’état précédent.".to_owned(),
    ))?;
    let mut restored: Composition = serde_json::from_value(raw_snapshot.clone())
        .map_err(|error| ("invalid_snapshot", format!("Instantané invalide : {error}")))?;
    if restored.project_id != project_id {
        return Err((
            "project_mismatch",
            "L’instantané n’appartient pas au projet actif.".to_owned(),
        ));
    }
    let mut store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    if let Some(current) = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?
        .into_iter()
        .find(|c| c.composition_id == restored.composition_id)
    {
        restored.revision = current.revision;
    }
    restored
        .validate()
        .map_err(|error| ("composition_invalid", error))?;
    let saved = store
        .save_composition(&restored)
        .map_err(|error| ("composition_save_failed", error))?;
    Ok(json!({ "composition": saved }))
}

// ── 3. Séquences (ORDRE NARRATIF — composition.sequences) ────────────────────

pub fn handle_sequence_create(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Séquence narrative");
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let sequence_id = format!("seq-{}", uuid::Uuid::new_v4().simple());
    let returned_id = sequence_id.clone();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        if clip_ids.is_empty() {
            return Err("Sélectionne au moins un clip pour créer une séquence narrative.".to_owned());
        }
        let mut ordered_clips = Vec::new();
        for clip_id in &clip_ids {
            if !composition.clip_exists(clip_id) {
                return Err("Un clip sélectionné n’existe plus dans le montage.".to_owned());
            }
            if !ordered_clips.contains(clip_id) {
                ordered_clips.push(clip_id.clone());
            }
        }
        // Sort initial selection chronologically before repacking contiguously.
        ordered_clips.sort_by_key(|clip_id| {
            composition
                .clip_timing_on_track(clip_id)
                .map_or(0, |(start, _, _)| start)
        });
        repack_sequence_clips(composition, &ordered_clips)?;
        composition.sequences.push(CompositionSequence {
            sequence_id,
            name: name.to_owned(),
            clip_ids: ordered_clips,
        });
        composition.validate()
    })?;
    response["sequenceId"] = json!(returned_id);
    Ok(response)
}

pub fn handle_sequence_add_clip(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let sequence_id = required_str(params, "sequenceId")?;
    let clip_id = required_str(params, "clipId")?;

    mutate_composition(project_id, composition_id, |composition| {
        if !composition.clip_exists(clip_id) {
            return Err("Le clip à ajouter n’existe plus dans ce montage.".to_owned());
        }
        if composition
            .sequences
            .iter()
            .any(|seq| seq.clip_ids.iter().any(|id| id == clip_id))
        {
            return Err(
                "Ce clip appartient déjà à une séquence narrative.".to_owned(),
            );
        }
        let seq_index = composition
            .sequences
            .iter()
            .position(|seq| seq.sequence_id == sequence_id)
            .ok_or_else(|| "Séquence introuvable.".to_owned())?;
        let mut next_ids = composition.sequences[seq_index].clip_ids.clone();
        next_ids.push(clip_id.to_owned());
        repack_sequence_clips(composition, &next_ids)?;
        composition.sequences[seq_index].clip_ids = next_ids;
        composition.validate()
    })
}

pub fn handle_sequence_reorder_clip(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let sequence_id = required_str(params, "sequenceId")?;
    let clip_id = required_str(params, "clipId")?;
    let target_index = params
        .get("targetIndex")
        .and_then(Value::as_u64)
        .ok_or(("invalid_params", "Paramètre targetIndex requis.".to_owned()))?
        as usize;

    mutate_composition(project_id, composition_id, |composition| {
        let seq_index = composition
            .sequences
            .iter()
            .position(|seq| seq.sequence_id == sequence_id)
            .ok_or_else(|| "Séquence introuvable.".to_owned())?;
        let mut next_ids = composition.sequences[seq_index].clip_ids.clone();
        let Some(current_index) = next_ids.iter().position(|id| id == clip_id) else {
            return Err("Ce clip n’appartient pas à la séquence demandée.".to_owned());
        };
        let clamped_target = target_index.min(next_ids.len().saturating_sub(1));
        if current_index != clamped_target {
            let moved = next_ids.remove(current_index);
            next_ids.insert(clamped_target, moved);
            repack_sequence_clips(composition, &next_ids)?;
            composition.sequences[seq_index].clip_ids = next_ids;
        }
        composition.validate()
    })
}

pub fn handle_sequence_remove_clip(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let sequence_id = required_str(params, "sequenceId")?;
    let clip_id = required_str(params, "clipId")?;

    mutate_composition(project_id, composition_id, |composition| {
        let seq_index = composition
            .sequences
            .iter()
            .position(|seq| seq.sequence_id == sequence_id)
            .ok_or_else(|| "Séquence introuvable.".to_owned())?;
        let mut next_ids = composition.sequences[seq_index].clip_ids.clone();
        next_ids.retain(|id| id != clip_id);
        if next_ids.is_empty() {
            composition.sequences.remove(seq_index);
        } else {
            repack_sequence_clips(composition, &next_ids)?;
            composition.sequences[seq_index].clip_ids = next_ids;
        }
        composition.validate()
    })
}

pub fn handle_sequence_rename(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let sequence_id = required_str(params, "sequenceId")?;
    let name = required_str(params, "name")?;

    mutate_composition(project_id, composition_id, |composition| {
        let seq = composition
            .sequences
            .iter_mut()
            .find(|seq| seq.sequence_id == sequence_id)
            .ok_or_else(|| "Séquence introuvable.".to_owned())?;
        seq.name = name.to_owned();
        composition.validate()
    })
}

pub fn handle_sequence_delete(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let sequence_id = required_str(params, "sequenceId")?;

    mutate_composition(project_id, composition_id, |composition| {
        composition
            .sequences
            .retain(|seq| seq.sequence_id != sequence_id);
        composition.validate()
    })
}

fn repack_sequence_clips(composition: &mut Composition, clip_ids: &[String]) -> Result<(), String> {
    if clip_ids.is_empty() {
        return Ok(());
    }
    let anchor_start_us = clip_ids
        .iter()
        .filter_map(|clip_id| composition.clip_timing_on_track(clip_id).map(|(s, _, _)| s))
        .min()
        .unwrap_or(0)
        .max(0);
    let mut cursor = anchor_start_us;
    for clip_id in clip_ids {
        let Some((_, duration_us, track_id)) = composition.clip_timing_on_track(clip_id) else {
            return Err("Un clip de la séquence est introuvable.".to_owned());
        };
        if composition.track_is_locked(track_id) {
            return Err("Déverrouille la piste du clip pour réorganiser la séquence.".to_owned());
        }
        set_clip_start_us(composition, clip_id, cursor);
        cursor = cursor.saturating_add(duration_us);
    }
    Ok(())
}

fn set_clip_start_us(composition: &mut Composition, clip_id: &str, start_us: i64) {
    if let Some(clip) = composition.video_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
    } else if let Some(clip) = composition.image_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
    } else if let Some(clip) = composition.text_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
    } else if let Some(clip) = composition.graphic_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
    } else if let Some(clip) = composition.quiz_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
    } else if let Some(clip) = composition.audio_clips.iter_mut().find(|c| c.clip_id == clip_id) {
        clip.start_us = start_us;
    }
}

// ── 4. Template Briques (apply_template_component) ───────────────────────────

pub fn handle_template_apply_component(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let template_id = required_str(params, "templateId")?;
    let track_name = required_str(params, "trackName")?;
    let start_us = params
        .get("startUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let target_track_id = params
        .get("targetTrackId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let create_track_on_drop = params
        .get("createTrackOnDrop")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let parameters: Map<String, Value> = params
        .get("parameters")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let mut created_ids = Vec::new();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let created_track_id = if create_track_on_drop {
            Some(
                composition
                    .add_track()
                    .ok_or_else(crate::editing_studio::track_limit_reached_message)?,
            )
        } else {
            None
        };
        let resolved_target_track = created_track_id.as_deref().or(target_track_id);
        created_ids = apply_template_component(
            composition,
            template_id,
            track_name,
            resolved_target_track,
            start_us,
            &parameters,
        )?;
        Ok(())
    })?;
    response["createdClipIds"] = json!(created_ids);
    Ok(response)
}

// ── 5. Skills Montage Vidéo (CRUD + Corbeille douce + Consigne agent) ────────

fn section_from_params(params: &Value) -> Result<SkillSection, (&'static str, String)> {
    let raw = params
        .get("section")
        .and_then(Value::as_str)
        .unwrap_or("video_montage");
    parse_section(raw).map_err(|error| ("invalid_section", error))
}

fn build_skills_section_payload(section: SkillSection) -> Result<Value, (&'static str, String)> {
    let snapshot =
        list_skills_section(section).map_err(|error| ("skills_load_failed", error))?;
    Ok(json!({
        "section": section,
        "label": section.label(),
        "items": snapshot.merged_skills,
        "softDeletedIds": snapshot.soft_deleted_ids.into_iter().collect::<Vec<_>>(),
        "permanentlyDeletedCount": snapshot.permanently_deleted_ids.len(),
    }))
}

fn parse_skill_input(params: &Value) -> SkillInput {
    let str_field = |key: &str| {
        params
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    SkillInput {
        name_fr: str_field("name_fr"),
        category_fr: str_field("category_fr"),
        summary_fr: str_field("summary_fr"),
        intent_fr: str_field("intent_fr"),
        use_when_fr: str_field("use_when_fr"),
        not_when_fr: str_field("not_when_fr"),
        entry_command: str_field("entry_command"),
        prompt_template_fr: str_field("prompt_template_fr"),
        markdown_guide: str_field("markdown_guide"),
    }
}

pub fn handle_skills_list(params: &Value) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    build_skills_section_payload(section)
}

pub fn handle_skills_sync_agent_standard(params: &Value) -> Result<Value, (&'static str, String)> {
    let dry_run = params
        .get("dryRun")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let section_filter = params
        .get("section")
        .and_then(Value::as_str)
        .map(parse_section)
        .transpose()
        .map_err(|error| ("invalid_section", error))?;
    let out_dir = params
        .get("outDir")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(std::path::Path::new);
    let report = crate::editing_studio::sync_agent_standard_skills(dry_run, section_filter, out_dir)
        .map_err(|error| ("skills_sync_failed", error))?;
    Ok(json!(report))
}

pub fn handle_skills_create(params: &Value) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    let input = parse_skill_input(params);
    let created = create_skill(section, &input).map_err(|error| ("skill_create_failed", error))?;
    let mut payload = build_skills_section_payload(section)?;
    payload["created"] = json!(created);
    Ok(payload)
}

pub fn handle_skills_update(params: &Value) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    let skill_id = required_str(params, "id")?;
    let input = parse_skill_input(params);
    let updated =
        update_skill(section, skill_id, &input).map_err(|error| ("skill_update_failed", error))?;
    let mut payload = build_skills_section_payload(section)?;
    payload["updated"] = json!(updated);
    Ok(payload)
}

pub fn handle_skills_soft_delete(params: &Value) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    let skill_id = required_str(params, "id")?;
    let deleted = params
        .get("deleted")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    soft_delete_skill(section, skill_id, deleted)
        .map_err(|error| ("skill_soft_delete_failed", error))?;
    build_skills_section_payload(section)
}

pub fn handle_skills_restore_all(params: &Value) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    restore_all_skills(section).map_err(|error| ("skill_restore_failed", error))?;
    build_skills_section_payload(section)
}

pub fn handle_skills_hard_delete(params: &Value) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    let skill_id = required_str(params, "id")?;
    hard_delete_skill(section, skill_id).map_err(|error| ("skill_hard_delete_failed", error))?;
    build_skills_section_payload(section)
}

pub fn handle_skills_copy_prompt(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let section = section_from_params(params)?;
    let skill_id = required_str(params, "skillId")?;
    let composition_id = required_str(params, "compositionId")?;
    let playhead_us = params
        .get("playheadUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let selected_clip_ids: Vec<String> = params
        .get("selectedClipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let snapshot =
        list_skills_section(section).map_err(|error| ("skills_load_failed", error))?;
    let skill = snapshot
        .merged_skills
        .iter()
        .find(|item| item.id == skill_id)
        .ok_or(("skill_not_found", format!("Skill introuvable : {skill_id}")))?;

    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let composition = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or(("composition_not_found", "Composition introuvable.".to_owned()))?;

    let target = if selected_clip_ids.len() > 1 {
        let bounds = selected_clip_ids
            .iter()
            .filter_map(|id| composition.clip_timing_on_track(id).map(|(s, d, _)| (s, s + d)))
            .fold(None, |acc: Option<(i64, i64)>, (s, e)| {
                Some(acc.map_or((s, e), |(a, b)| (a.min(s), b.max(e))))
            });
        if let Some((start_us, end_us)) = bounds {
            SkillTargetContext::MultipleClips {
                count: selected_clip_ids.len(),
                start_us,
                end_us,
            }
        } else {
            SkillTargetContext::None
        }
    } else if let Some(single_id) = selected_clip_ids.first() {
        clip_skill_target_context(&composition, single_id).unwrap_or(SkillTargetContext::None)
    } else {
        SkillTargetContext::None
    };

    let prompt = build_skill_copy_prompt(
        section,
        skill,
        &target,
        project_id,
        playhead_us,
        &composition,
    );
    Ok(json!({
        "prompt": prompt,
        "skillId": skill.id,
        "skillName": skill.name_fr,
    }))
}

// ── 6. Banques libres (Pixabay / Pexels via crate::sites) ────────────────────

pub fn handle_sourcing_status() -> Result<Value, (&'static str, String)> {
    Ok(sourcing_providers_status())
}

pub fn handle_sourcing_search(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err(("no_active_project", "Sélectionne d’abord un projet actif.".to_owned()));
    }
    let provider = match params.get("provider").and_then(Value::as_str).unwrap_or("pixabay") {
        "pexels" => "pexels",
        _ => "pixabay",
    };
    let media_type = match params.get("mediaType").and_then(Value::as_str).unwrap_or("videos") {
        "photos" => "photos",
        _ => "videos",
    };
    let query = required_str(params, "query")?;
    if !sites::api_key_saved(provider).unwrap_or(false) {
        return Err((
            "api_key_missing",
            format!(
                "Aucune clé API enregistrée pour {provider}. Ajoute-la dans la vue Sites."
            ),
        ));
    }

    let request = SiteRequest {
        schema_version: 1,
        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
        project_id: project_id.to_owned(),
        provider: provider.to_owned(),
        action: "media.search".to_owned(),
        params: json!({
            "media_type": media_type,
            "query": query,
            "per_page": 20
        }),
    };
    let result = sites::submit_request(request).map_err(|error| ("sites_search_failed", error))?;
    let job = result["job"].clone();
    Ok(json!({
        "requestId": job["request_id"],
        "status": job["status"],
        "statusMessage": job["status_message"],
        "cacheHit": result["cache_hit"],
        "items": extract_sourcing_items(&job["outputs"]),
    }))
}

pub fn handle_sourcing_download(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err(("no_active_project", "Sélectionne d’abord un projet actif.".to_owned()));
    }
    let provider = match params.get("provider").and_then(Value::as_str).unwrap_or("pixabay") {
        "pexels" => "pexels",
        _ => "pixabay",
    };
    let source_request_id = required_str(params, "sourceRequestId")?;
    let media_id = required_str(params, "mediaId")?;

    let request = SiteRequest {
        schema_version: 1,
        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
        project_id: project_id.to_owned(),
        provider: provider.to_owned(),
        action: "media.download".to_owned(),
        params: json!({
            "source_request_id": source_request_id,
            "media_id": media_id
        }),
    };
    let result =
        sites::submit_request(request).map_err(|error| ("sites_download_failed", error))?;
    let job = result["job"].clone();
    Ok(json!({
        "requestId": job["request_id"],
        "status": job["status"],
        "statusMessage": job["status_message"],
        "localPath": job["outputs"]["path"],
    }))
}

pub fn handle_sourcing_poll(params: &Value) -> Result<Value, (&'static str, String)> {
    let request_id = required_str(params, "requestId")?;
    let data = sites::show_job(request_id).map_err(|error| ("sites_poll_failed", error))?;
    let job = data["job"].clone();
    Ok(json!({
        "requestId": job["request_id"],
        "status": job["status"],
        "statusMessage": job["status_message"],
        "localPath": job["outputs"]["path"],
        "items": extract_sourcing_items(&job["outputs"]),
    }))
}

fn extract_sourcing_items(outputs: &Value) -> Value {
    let Some(items) = outputs.get("items").and_then(Value::as_array) else {
        return json!([]);
    };
    let mapped: Vec<Value> = items
        .iter()
        .filter_map(|item| {
            let media_id = item.get("id")?.as_str()?;
            let mime_type = item
                .get("mime_type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let thumbnail_url = item
                .get("thumbnail_url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .or_else(|| {
                    (!mime_type.starts_with("video/"))
                        .then(|| {
                            item.get("preview_url")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|url| {
                                    !url.is_empty() && !url.to_ascii_lowercase().ends_with(".mp4")
                                })
                        })
                        .flatten()
                });
            Some(json!({
                "mediaId": media_id,
                "title": item.get("title").and_then(Value::as_str).unwrap_or_default(),
                "tags": item.get("tags").and_then(Value::as_str),
                "mimeType": mime_type,
                "durationSeconds": item.get("duration_seconds").and_then(Value::as_u64),
                "width": item.get("width").and_then(Value::as_u64),
                "height": item.get("height").and_then(Value::as_u64),
                "creator": item.get("creator").and_then(Value::as_str),
                "thumbnailUrl": thumbnail_url,
                "sourceUrl": item.get("source_url").and_then(Value::as_str),
            }))
        })
        .collect();
    json!(mapped)
}

#[cfg(test)]
mod tests {
    use super::split_single_clip;
    use crate::editing_studio::motion_craft_recipes::{
        MotionCraftClipRecipe, SceneWindow, scene_window,
    };
    use crate::editing_studio::{
        AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, VideoClip,
    };

    #[test]
    fn split_live_scene_preserves_scene_window_and_partitions_sfx() {
        let mut comp = Composition::blank("proj_split", "Split LiveScene");
        let video_track = comp.tracks[0].track_id.clone();
        let audio_track = comp.add_track().expect("audio track");
        comp.assets.push(CompositionAsset {
            asset_id: "ls-vid".into(),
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
            asset_id: "sfx-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "whoosh.wav".into(),
            path: "C:/fixture/whoosh.wav".into(),
            sha256: "1".repeat(64),
            duration_us: 1_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "ls-1".into(),
            asset_id: "ls-vid".into(),
            track_id: video_track,
            start_us: 0,
            source_in_us: 0,
            duration_us: 4_000_000,
        });
        comp.audio_clips.push(AudioClip {
            clip_id: "sfx-early".into(),
            asset_id: "sfx-asset".into(),
            track_id: audio_track.clone(),
            kind: AudioClipKind::Effect,
            start_us: 500_000,
            source_in_us: 0,
            duration_us: 400_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        comp.audio_clips.push(AudioClip {
            clip_id: "sfx-late".into(),
            asset_id: "sfx-asset".into(),
            track_id: audio_track,
            kind: AudioClipKind::Effect,
            start_us: 2_500_000,
            source_in_us: 0,
            duration_us: 400_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        let recipe: MotionCraftClipRecipe = serde_json::from_value(serde_json::json!({
            "component": "clean_typo_punch",
            "durationSec": 4.0,
            "fps": 30,
            "aspectRatio": "16:9",
            "width": 1920,
            "height": 1080,
            "params": { "lines": ["Split"] },
            "linkedSfxClipIds": ["sfx-early", "sfx-late"],
            "cacheKey": "abc"
        }))
        .unwrap();
        comp.motion_craft_recipes.insert("ls-1".into(), recipe);

        let right_id =
            split_single_clip(&mut comp, "ls-1", 2_000_000, 100_000).expect("split succeeds");
        let left = comp.video_clips.iter().find(|c| c.clip_id == "ls-1").unwrap();
        let right = comp.video_clips.iter().find(|c| c.clip_id == right_id).unwrap();
        let left_rec = &comp.motion_craft_recipes["ls-1"];
        let right_rec = &comp.motion_craft_recipes[&right_id];

        assert_eq!(
            scene_window(left_rec, left.source_in_us, left.duration_us),
            SceneWindow {
                source_in_sec: 0.0,
                duration_sec: 2.0,
                scene_duration_sec: Some(4.0),
            }
        );
        assert_eq!(
            scene_window(right_rec, right.source_in_us, right.duration_us),
            SceneWindow {
                source_in_sec: 2.0,
                duration_sec: 2.0,
                scene_duration_sec: Some(4.0),
            }
        );
        assert_eq!(left_rec.linked_sfx_clip_ids, vec!["sfx-early".to_owned()]);
        assert_eq!(right_rec.linked_sfx_clip_ids, vec!["sfx-late".to_owned()]);
    }
}
