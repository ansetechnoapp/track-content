//! Voie 1 (Lots MC4 + MC4.1) : Éclatement 1-clic d'un clip Motion Craft en vrais calques natifs
//! Track Content (`ImageClip`, `TextClip`, `GraphicClip`, `ClipTransformGroup`),
//! répartis sur des pistes dédiées sans chevauchement, avec fond mat préservé et échec atomique
//! si un média requis manque.

use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::animation::{AnimationProperty, CompositionKeyframe, KeyframeInterpolation};
use super::composition::{
    ClipTransformGroup, Composition, CompositionAssetKind, CompositionTrack, GraphicClip,
    ImageClip, TextAlignment, TextClip, TextClipBoxStyle,
    import_composition_asset_with_id_from_store,
};
use super::write_guard::commit_agent_write;
use super::motion_craft::{
    load_target_composition,
    MotionCraftComponentId, resolve_design_tokens, resolve_media_path_for_browser,
};
use super::motion_craft_recipes::{
    MotionCraftClipRecipe, resolve_recipe_in_composition, scene_window,
};
use super::store::StudioStore;
use super::timeline_edit::TimelineEdit;
use crate::niche_forge::store_skills::DesignTokens;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionCraftUnpackRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub clip_id: String,
    /// Vrai par défaut : éclater une scène ne détruit jamais l'original sans demande explicite.
    #[serde(default = "default_true")]
    pub keep_source_clip: bool,
    #[serde(default)]
    pub group_layers: bool,
    /// Geste humain dans le Studio : pas de réservation ni de point de retour agent.
    #[serde(skip)]
    pub from_studio_ui: bool,
}

fn default_true() -> bool {
    true
}

fn intervals_overlap(a_start: i64, a_dur: i64, b_start: i64, b_dur: i64) -> bool {
    let a_end = a_start.saturating_add(a_dur.max(0));
    let b_end = b_start.saturating_add(b_dur.max(0));
    a_start < b_end && b_start < a_end
}

fn track_is_free_for_range(comp: &Composition, track_id: &str, start_us: i64, duration_us: i64) -> bool {
    let video_busy = comp
        .video_clips
        .iter()
        .any(|c| c.track_id == track_id && intervals_overlap(c.start_us, c.duration_us, start_us, duration_us));
    let img_busy = comp
        .image_clips
        .iter()
        .any(|c| c.track_id == track_id && intervals_overlap(c.start_us, c.duration_us, start_us, duration_us));
    let txt_busy = comp
        .text_clips
        .iter()
        .any(|c| c.track_id == track_id && intervals_overlap(c.start_us, c.duration_us, start_us, duration_us));
    let gfx_busy = comp
        .graphic_clips
        .iter()
        .any(|c| c.track_id == track_id && intervals_overlap(c.start_us, c.duration_us, start_us, duration_us));
    !(video_busy || img_busy || txt_busy || gfx_busy)
}

/// Alloue une piste sans aucun chevauchement temporel sur `[start_us, start_us + duration_us]`.
/// Empêche l'empilement illisible de 7 clips au même instant sur une seule piste.
fn allocate_free_track(
    comp: &mut Composition,
    prefix: &str,
    start_us: i64,
    duration_us: i64,
    prepend: bool,
) -> String {
    for idx in 1..=16usize {
        let name = if idx == 1 {
            prefix.to_owned()
        } else {
            format!("{prefix} {idx}")
        };
        if let Some(existing) = comp.tracks.iter().find(|t| t.name == name) {
            if track_is_free_for_range(comp, &existing.track_id, start_us, duration_us) {
                return existing.track_id.clone();
            }
            continue;
        }
        let tid = format!("track_mcl_{}", uuid::Uuid::new_v4().simple());
        let track = CompositionTrack {
            track_id: tid.clone(),
            name,
            locked: false,
            visible: true,
            muted: false,
        };
        if prepend {
            comp.tracks.insert(0, track);
        } else {
            comp.tracks.push(track);
        }
        return tid;
    }
    comp.tracks
        .first()
        .map(|t| t.track_id.clone())
        .unwrap_or_else(|| "track-1".to_owned())
}

fn box_offset_percent(params: &Value, box_id: &str, comp_w: u32, comp_h: u32) -> (f32, f32) {
    let Some(off) = params.get("boxOffsets").and_then(|v| v.get(box_id)) else {
        return (0.0, 0.0);
    };
    let dx = off.get("dx").and_then(Value::as_f64).unwrap_or(0.0);
    let dy = off.get("dy").and_then(Value::as_f64).unwrap_or(0.0);
    let w = f64::from(comp_w.max(1));
    let h = f64::from(comp_h.max(1));
    (((dx / w) * 100.0) as f32, ((dy / h) * 100.0) as f32)
}

fn clamp_pct(v: f32) -> f32 {
    v.clamp(2.0, 98.0)
}

#[allow(clippy::too_many_arguments)]
fn push_text(
    comp: &mut Composition,
    start_us: i64,
    duration_us: i64,
    text: String,
    font_size_px: f32,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
    alignment: TextAlignment,
    bold: bool,
    box_style: Option<TextClipBoxStyle>,
    created_ids: &mut Vec<String>,
) {
    if text.trim().is_empty() || duration_us < 100_000 {
        return;
    }
    let snippet: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(10)
        .collect();
    let track_label = if snippet.is_empty() {
        "MC · Texte".to_owned()
    } else {
        format!("MC · {snippet}")
    };
    let track_id = allocate_free_track(comp, &track_label, start_us, duration_us, true);
    let cid = format!("mcl_txt_{}", uuid::Uuid::new_v4().simple());
    comp.text_clips.push(TextClip {
        clip_id: cid.clone(),
        track_id,
        start_us: start_us.max(0),
        duration_us,
        text,
        font_size_px: font_size_px.clamp(12.0, 220.0),
        color_hex: color_hex.to_owned(),
        x_percent: clamp_pct(x_percent),
        y_percent: clamp_pct(y_percent),
        alignment,
        bold,
        box_style,
    });
    created_ids.push(cid);
}

#[allow(clippy::too_many_arguments)]
fn push_graphic(
    comp: &mut Composition,
    track_prefix: &str,
    prepend: bool,
    start_us: i64,
    duration_us: i64,
    label: String,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
    box_style: TextClipBoxStyle,
    created_ids: &mut Vec<String>,
) {
    if duration_us < 100_000 {
        return;
    }
    let track_id = allocate_free_track(comp, track_prefix, start_us, duration_us, prepend);
    let cid = format!("mcl_gfx_{}", uuid::Uuid::new_v4().simple());
    comp.graphic_clips.push(GraphicClip {
        clip_id: cid.clone(),
        track_id,
        start_us: start_us.max(0),
        duration_us,
        label,
        color_hex: color_hex.to_owned(),
        x_percent: clamp_pct(x_percent),
        y_percent: clamp_pct(y_percent),
        box_style,
        placeholder_label: None,
    });
    created_ids.push(cid);
}

/// Zoom lent d'une image : la variation `slow_zoom` est réservée aux clips vidéo,
/// on écrit donc la même progression (+5 %) en images clés éditables.
fn push_slow_zoom_keyframes(comp: &mut Composition, clip_id: &str, duration_us: i64) {
    let last_frame = (i128::from(duration_us - 1) * i128::from(comp.fps_num)
        / (i128::from(comp.fps_den.max(1)) * 1_000_000)) as u32;
    if last_frame == 0 {
        return;
    }
    for property in [AnimationProperty::ScaleX, AnimationProperty::ScaleY] {
        for (frame, value) in [(0, 1.0), (last_frame, 1.05)] {
            comp.keyframes.push(CompositionKeyframe {
                keyframe_id: format!("mcl_key_{}", uuid::Uuid::new_v4().simple()),
                clip_id: clip_id.to_owned(),
                property,
                frame,
                value,
                interpolation: KeyframeInterpolation::Linear,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn import_image_layer(
    store: Option<&StudioStore>,
    comp: &mut Composition,
    project_id: &str,
    track_prefix: &str,
    raw_path: &str,
    start_us: i64,
    duration_us: i64,
    slow_zoom: bool,
    created_ids: &mut Vec<String>,
) -> Result<bool, String> {
    if duration_us < 100_000 || raw_path.trim().is_empty() {
        return Ok(false);
    }
    let resolved = resolve_media_path_for_browser(raw_path, Some(project_id), true)?;
    let lower = resolved.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(".mp4") || lower.ends_with(".webm") || lower.ends_with(".mov") {
        return Ok(false);
    }
    let asset_id = uuid::Uuid::new_v4().to_string();
    let asset = if let Some(st) = store {
        import_composition_asset_with_id_from_store(
            st,
            project_id,
            &comp.composition_id,
            &resolved,
            CompositionAssetKind::Image,
            &asset_id,
        )?
    } else {
        let bytes = std::fs::read(&resolved)
            .map_err(|e| format!("Lecture image '{}' impossible : {e}", resolved.display()))?;
        super::composition::CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Image,
            name: resolved
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("image.png")
                .to_owned(),
            path: resolved.to_string_lossy().to_string(),
            sha256: format!("{:x}", Sha256::digest(&bytes)),
            duration_us,
            width: comp.width,
            height: comp.height,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: Some(resolved.to_string_lossy().to_string()),
        }
    };
    let track_id = allocate_free_track(comp, track_prefix, start_us, duration_us, false);
    comp.assets.push(asset);
    let cid = format!("mcl_img_{}", uuid::Uuid::new_v4().simple());
    comp.image_clips.push(ImageClip {
        clip_id: cid.clone(),
        asset_id,
        track_id,
        start_us: start_us.max(0),
        duration_us,
        design_frame_id: None,
        scene_id: None,
        auto_timing: false,
    });
    if slow_zoom {
        push_slow_zoom_keyframes(comp, &cid, duration_us);
    }
    created_ids.push(cid);
    Ok(true)
}

fn override_color(ov: &Value, key: &str) -> Option<String> {
    ov.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|color| {
            color.starts_with('#') && color.is_ascii() && super::parse_color(color).is_some()
        })
        .map(str::to_owned)
}

/// Applique la retouche humaine d'un élément à son calque natif : `(texte, x %, y %, taille, couleur)`.
/// Rend `None` si l'élément est masqué dans la scène : il ne doit pas réapparaître à l'éclatement.
#[allow(clippy::too_many_arguments)]
fn apply_element_override(
    ov: &Value,
    canvas_w: f64,
    canvas_h: f64,
    base_x_pct: f64,
    base_y_pct: f64,
    base_font_px: f64,
    base_color: &str,
    base_text: &str,
) -> Option<(String, f64, f64, f64, String)> {
    if ov.get("hidden").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let num = |key: &str| ov.get(key).and_then(Value::as_f64);
    let text = ov
        .get("text")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(base_text);
    Some((
        text.to_owned(),
        (base_x_pct + num("dx").unwrap_or(0.0) * 100.0 / canvas_w.max(1.0)).clamp(2.0, 98.0),
        (base_y_pct + num("dy").unwrap_or(0.0) * 100.0 / canvas_h.max(1.0)).clamp(2.0, 98.0),
        num("fontSizePx")
            .filter(|size| *size > 6.0)
            .unwrap_or(base_font_px),
        override_color(ov, "color").unwrap_or_else(|| base_color.to_owned()),
    ))
}

/// Ce que l'éclatement doit savoir de la scène source pour placer un élément retouché.
struct UnpackScene<'a> {
    elements: Option<&'a serde_json::Map<String, Value>>,
    width: f64,
    height: f64,
    start_us: i64,
    duration_us: i64,
    source_in_sec: f64,
}

impl UnpackScene<'_> {
    /// Fenêtre `startSec` / `durationSec` choisie par l'humain, ramenée dans le clip.
    /// `None` si elle tombe entièrement hors de la partie que montre le clip.
    fn override_window(&self, ov: &Value) -> Option<(i64, i64)> {
        let to_us = |sec: f64| (sec * 1_000_000.0).round() as i64;
        let start_sec = ov.get("startSec").and_then(Value::as_f64).unwrap_or(0.0);
        let from = to_us(start_sec - self.source_in_sec);
        let to = ov
            .get("durationSec")
            .and_then(Value::as_f64)
            .map_or(self.duration_us, |dur| from.saturating_add(to_us(dur)));
        let from = from.clamp(0, self.duration_us);
        let to = to.clamp(0, self.duration_us);
        (to - from >= 100_000).then_some((self.start_us + from, to - from))
    }

    /// `push_text` pour un élément retouchable de la scène, désigné par son `data-tc-id`.
    #[allow(clippy::too_many_arguments)]
    fn push_element(
        &self,
        comp: &mut Composition,
        element_id: &str,
        (start_us, duration_us): (i64, i64),
        text: String,
        font_size_px: f32,
        color_hex: &str,
        (x_percent, y_percent): (f32, f32),
        alignment: TextAlignment,
        bold: bool,
        created_ids: &mut Vec<String>,
    ) {
        let Some(ov) = self.elements.and_then(|elements| elements.get(element_id)) else {
            push_text(
                comp,
                start_us,
                duration_us,
                text,
                font_size_px,
                color_hex,
                x_percent,
                y_percent,
                alignment,
                bold,
                None,
                created_ids,
            );
            return;
        };
        let Some((text, x, y, font, color)) = apply_element_override(
            ov,
            self.width,
            self.height,
            f64::from(x_percent),
            f64::from(y_percent),
            f64::from(font_size_px),
            color_hex,
            &text,
        ) else {
            return;
        };
        let (start_us, duration_us) =
            if ov.get("startSec").is_some() || ov.get("durationSec").is_some() {
                let Some(window) = self.override_window(ov) else {
                    return;
                };
                window
            } else {
                (start_us, duration_us)
            };
        let box_style = override_color(ov, "bgColor").map(|color| TextClipBoxStyle {
            background_color_hex: Some(color),
            ..Default::default()
        });
        push_text(
            comp,
            start_us,
            duration_us,
            text,
            font as f32,
            &color,
            x as f32,
            y as f32,
            alignment,
            bold,
            box_style,
            created_ids,
        );
    }

    /// Matérialise un élément ajouté par l'humain : texte, badge ou image.
    fn push_added(
        &self,
        store: Option<&StudioStore>,
        comp: &mut Composition,
        project_id: &str,
        added: &Value,
        text_color: &str,
        created_ids: &mut Vec<String>,
    ) -> Result<(), String> {
        let num =
            |key: &str, default: f64| added.get(key).and_then(Value::as_f64).unwrap_or(default);
        let kind = added.get("kind").and_then(Value::as_str).unwrap_or("text");
        let base_font = if kind == "badge" { 26.0 } else { 54.0 };
        let Some((text, x, y, font, color)) = apply_element_override(
            added,
            self.width,
            self.height,
            num("xPct", 50.0),
            num("yPct", 50.0),
            base_font,
            text_color,
            "",
        ) else {
            return Ok(());
        };
        let Some((start_us, duration_us)) = self.override_window(added) else {
            return Ok(());
        };
        match kind {
            "text" | "badge" => {
                let box_style = override_color(added, "bgColor").map(|color| TextClipBoxStyle {
                    background_color_hex: Some(color),
                    corner_radius_px: Some(num("borderRadiusPx", 10.0).clamp(0.0, 100.0) as f32),
                    padding_x_px: Some(18.0),
                    padding_y_px: Some(8.0),
                    ..Default::default()
                });
                push_text(
                    comp,
                    start_us,
                    duration_us,
                    text,
                    font as f32,
                    &color,
                    x as f32,
                    y as f32,
                    TextAlignment::Center,
                    true,
                    box_style,
                    created_ids,
                );
            }
            "image" => {
                let Some(raw_path) =
                    added
                        .get("imagePath")
                        .and_then(Value::as_str)
                        .filter(|path| {
                            resolve_media_path_for_browser(path, Some(project_id), true).is_ok()
                        })
                else {
                    return Ok(());
                };
                let before = created_ids.len();
                import_image_layer(
                    store,
                    comp,
                    project_id,
                    "Motion · Image ajoutée",
                    raw_path,
                    start_us,
                    duration_us,
                    false,
                    created_ids,
                )?;
                if let Some(clip_id) = created_ids.get(before) {
                    // L'image native remplit le cadre : on la ramène dans la boîte choisie dans la scène.
                    let scale = (num("widthPx", 420.0) / self.width)
                        .min(num("heightPx", 260.0) / self.height)
                        .clamp(0.02, 1.0);
                    for (property, value) in [
                        (
                            AnimationProperty::PositionX,
                            (x - 50.0) / 100.0 * f64::from(comp.width),
                        ),
                        (
                            AnimationProperty::PositionY,
                            (y - 50.0) / 100.0 * f64::from(comp.height),
                        ),
                        (AnimationProperty::ScaleX, scale),
                        (AnimationProperty::ScaleY, scale),
                    ] {
                        comp.keyframes.push(CompositionKeyframe {
                            keyframe_id: format!("mcl_key_{}", uuid::Uuid::new_v4().simple()),
                            clip_id: clip_id.clone(),
                            property,
                            frame: 0,
                            value,
                            interpolation: KeyframeInterpolation::Linear,
                        });
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Premier `data-tc-id` d'une scène `custom_html` : l'élément que représente son calque de titre.
fn first_custom_html_id(html: &str) -> Option<&str> {
    let rest = html.split_once("data-tc-id=")?.1;
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    rest[1..].split(quote).next().filter(|id| !id.is_empty())
}

#[allow(clippy::too_many_arguments)]
pub fn unpack_recipe_into_composition(
    store: Option<&StudioStore>,
    comp: &mut Composition,
    project_id: &str,
    source_clip_id: &str,
    start_us: i64,
    duration_us: i64,
    recipe: &MotionCraftClipRecipe,
    tokens: &DesignTokens,
    keep_source_clip: bool,
    group_layers: bool,
) -> Result<Vec<String>, String> {
    let comp_w = comp.width.max(1);
    let comp_h = comp.height.max(1);
    let p = &recipe.params;
    let mut created_ids = Vec::new();
    let overrides = recipe.scene_overrides.as_ref();
    let scene = UnpackScene {
        elements: overrides
            .and_then(|ov| ov.get("elements"))
            .and_then(Value::as_object),
        width: f64::from(recipe.width.max(1)),
        height: f64::from(recipe.height.max(1)),
        start_us,
        duration_us,
        source_in_sec: recipe.source_in_sec,
    };
    let whole_clip = (start_us, duration_us);

    // 1. Optional human B-roll backdrop OR matte editorial canvas backdrop (jamais de fond transparent/cassé)
    let mut has_bg_media = false;
    if let Some(media_path) = p
        .pointer("/backdrop/mediaPath")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        let kb = p
            .pointer("/backdrop/kenBurns")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        has_bg_media = import_image_layer(
            store,
            comp,
            project_id,
            "Motion · Fond",
            media_path,
            start_us,
            duration_us,
            kb,
            &mut created_ids,
        )?;
    }

    // 2. Component-specific native layers (ordre visuel propre : textes au-dessus, graphiques au milieu, médias/fond dessous)
    match recipe.component {
        MotionCraftComponentId::CleanTypoPunch => {
            if let Some(kicker) = p.get("kicker").and_then(Value::as_str) {
                let (dx, dy) = box_offset_percent(p, "kicker", comp_w, comp_h);
                scene.push_element(
                    comp,
                    "kicker",
                    whole_clip,
                    kicker.to_owned(),
                    26.0,
                    &tokens.text_muted_hex,
                    (50.0 + dx, 28.0 + dy),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(lines) = p.get("lines").and_then(Value::as_array) {
                let count = lines.len().max(1);
                for (i, line) in lines.iter().take(3).enumerate() {
                    let Some(txt) = line.as_str() else { continue };
                    let line_id = format!("line_{i}");
                    let (dx, dy) = box_offset_percent(p, &line_id, comp_w, comp_h);
                    let delay_us = (i as i64) * 220_000;
                    let c_start = start_us + delay_us.min(duration_us / 3);
                    let c_dur = (start_us + duration_us - c_start).max(150_000);
                    let base_y = 48.0 + (i as f32 - (count as f32 - 1.0) / 2.0) * 14.0;
                    scene.push_element(
                        comp,
                        &line_id,
                        (c_start, c_dur),
                        txt.to_owned(),
                        72.0,
                        &tokens.text_primary_hex,
                        (50.0 + dx, base_y + dy),
                        TextAlignment::Center,
                        true,
                        &mut created_ids,
                    );
                }
            }
        }
        MotionCraftComponentId::UiZoomSpotlight => {
            if let Some(slides) = p.get("slides").and_then(Value::as_array) {
                let total_sec = (duration_us as f64) / 1_000_000.0;
                let slot_sec = total_sec / (slides.len().max(1) as f64);
                for (i, slide) in slides.iter().enumerate() {
                    let s_start_sec = slide
                        .get("startSec")
                        .and_then(Value::as_f64)
                        .unwrap_or(i as f64 * slot_sec);
                    let s_dur_sec = slide
                        .get("durationSec")
                        .and_then(Value::as_f64)
                        .unwrap_or(slot_sec);
                    let s_start = start_us + (s_start_sec * 1_000_000.0).round() as i64;
                    let s_dur = ((s_dur_sec * 1_000_000.0).round() as i64)
                        .min((start_us + duration_us - s_start).max(150_000))
                        .max(150_000);

                    if let Some(img_path) = slide.get("imagePath").and_then(Value::as_str) {
                        import_image_layer(
                            store, comp, project_id, "Motion · Médias", img_path, s_start, s_dur, true, &mut created_ids,
                        )?;
                    }
                    if let Some(rect) = slide.get("targetRectPx").and_then(Value::as_object) {
                        let rx = rect.get("x").and_then(Value::as_f64).unwrap_or(400.0);
                        let ry = rect.get("y").and_then(Value::as_f64).unwrap_or(280.0);
                        let rw = rect.get("w").and_then(Value::as_f64).unwrap_or(200.0);
                        let rh = rect.get("h").and_then(Value::as_f64).unwrap_or(70.0);
                        let cx_pct = (((rx + rw * 0.5) / 1920.0) * 100.0) as f32;
                        let cy_pct = (((ry + rh * 0.5) / 1080.0) * 100.0) as f32;
                        let w_pct = ((rw / 1920.0) * 100.0).clamp(4.0, 90.0) as f32;
                        let h_pct = ((rh / 1080.0) * 100.0).clamp(4.0, 90.0) as f32;
                        push_graphic(
                            comp, "Motion · Graphique", true, s_start, s_dur,
                            format!("Surligneur UI #{}", i + 1), "#F59E0B", cx_pct, cy_pct,
                            TextClipBoxStyle {
                                width_percent: Some(w_pct),
                                height_percent: Some(h_pct),
                                border_color_hex: Some("#F59E0B".to_owned()),
                                border_width_px: Some(5.0),
                                corner_radius_px: Some(24.0),
                                ..Default::default()
                            },
                            &mut created_ids,
                        );
                        if let Some(note) = slide.get("handNote").and_then(Value::as_str) {
                            push_text(
                                comp, s_start, s_dur, note.to_owned(),
                                22.0, "#111318", cx_pct, (cy_pct - h_pct * 0.65 - 4.0).max(8.0),
                                TextAlignment::Center, true,
                                Some(TextClipBoxStyle {
                                    background_color_hex: Some("#F59E0B".to_owned()),
                                    corner_radius_px: Some(8.0),
                                    padding_x_px: Some(12.0),
                                    padding_y_px: Some(5.0),
                                    ..Default::default()
                                }),
                                &mut created_ids,
                            );
                        }
                    }
                    if let Some(label) = slide.get("label").and_then(Value::as_str) {
                        push_text(
                            comp, s_start, s_dur, label.to_owned(),
                            26.0, &tokens.text_primary_hex, 24.0, 88.0, TextAlignment::Left, true, None, &mut created_ids,
                        );
                    }
                    if let Some(dt) = slide.get("sourceDate").and_then(Value::as_str) {
                        push_text(
                            comp, s_start, s_dur, dt.to_owned(),
                            18.0, &tokens.text_muted_hex, 84.0, 88.0, TextAlignment::Right, true,
                            Some(TextClipBoxStyle {
                                background_color_hex: Some(tokens.surface_bg_hex.clone()),
                                border_color_hex: Some(tokens.border_subtle_hex.clone()),
                                border_width_px: Some(1.0),
                                corner_radius_px: Some(16.0),
                                padding_x_px: Some(14.0),
                                padding_y_px: Some(6.0),
                                ..Default::default()
                            }),
                            &mut created_ids,
                        );
                    }
                }
            }
        }
        MotionCraftComponentId::KineticStatHero => {
            if let Some(eyebrow) = p.get("eyebrow").and_then(Value::as_str) {
                let (dx, dy) = box_offset_percent(p, "eyebrow", comp_w, comp_h);
                scene.push_element(
                    comp,
                    "eyebrow",
                    whole_clip,
                    eyebrow.to_owned(),
                    24.0,
                    &tokens.text_muted_hex,
                    (50.0 + dx, 18.0 + dy),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            let val = p.get("targetValue").and_then(Value::as_f64).unwrap_or(0.0).round() as i64;
            let prefix = p.get("prefix").and_then(Value::as_str).unwrap_or("");
            let suffix = p.get("suffix").and_then(Value::as_str).unwrap_or("");
            let (dx, dy) = box_offset_percent(p, "stat_num", comp_w, comp_h);
            scene.push_element(
                comp,
                "stat_num",
                whole_clip,
                format!("{prefix}{val}{suffix}"),
                124.0,
                &tokens.text_primary_hex,
                (50.0 + dx, 39.0 + dy),
                TextAlignment::Center,
                true,
                &mut created_ids,
            );
            if let Some(unit) = p.get("unitLabel").and_then(Value::as_str) {
                let (udx, udy) = box_offset_percent(p, "stat_unit", comp_w, comp_h);
                scene.push_element(
                    comp,
                    "stat_unit",
                    whole_clip,
                    unit.to_owned(),
                    30.0,
                    &tokens.accent_primary_hex,
                    (50.0 + udx, 58.0 + udy),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(dt) = p.get("sourceDate").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "date_pill",
                    whole_clip,
                    dt.to_owned(),
                    18.0,
                    &tokens.text_muted_hex,
                    (50.0, 69.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(brands) = p.get("brands").and_then(Value::as_array) {
                let n = brands.len().max(1);
                for (i, b) in brands.iter().take(4).enumerate() {
                    let name = b.get("name").and_then(Value::as_str).unwrap_or("");
                    let col = b.get("colorHex").and_then(Value::as_str).unwrap_or(&tokens.border_subtle_hex);
                    let x = 50.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 18.0;
                    push_text(
                        comp, start_us, duration_us, name.to_owned(),
                        22.0, &tokens.text_primary_hex, x, 82.0, TextAlignment::Center, true,
                        Some(TextClipBoxStyle {
                            background_color_hex: Some(tokens.surface_bg_hex.clone()),
                            border_color_hex: Some(col.to_owned()),
                            border_width_px: Some(2.0),
                            corner_radius_px: Some(10.0),
                            padding_x_px: Some(16.0),
                            padding_y_px: Some(8.0),
                            ..Default::default()
                        }),
                        &mut created_ids,
                    );
                }
            }
        }
        MotionCraftComponentId::ProportionalBarDuel => {
            if let Some(src) = p.get("sourceTag").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "source_tag",
                    whole_clip,
                    src.to_owned(),
                    20.0,
                    &tokens.text_muted_hex,
                    (24.0, 12.0),
                    TextAlignment::Left,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(title) = p.get("title").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "title",
                    whole_clip,
                    title.to_owned(),
                    40.0,
                    &tokens.text_primary_hex,
                    (36.0, 21.0),
                    TextAlignment::Left,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(items) = p.get("items").and_then(Value::as_array) {
                let max_val = items.iter().filter_map(|it| it.get("value").and_then(Value::as_f64)).fold(1.0f64, f64::max);
                let step_y = if items.len() <= 3 { 19.0 } else { 14.5 };
                for (i, it) in items.iter().take(5).enumerate() {
                    let reveal_us = (it.get("revealAtSec").and_then(Value::as_f64).unwrap_or(0.25 + i as f64 * 0.6) * 1_000_000.0).round() as i64;
                    let c_start = start_us + reveal_us.clamp(0, duration_us.saturating_sub(200_000));
                    let c_dur = (start_us + duration_us - c_start).max(150_000);
                    let y = 36.0 + (i as f32) * step_y;
                    let name = it.get("name").and_then(Value::as_str).unwrap_or("");
                    let disp = it.get("displayValue").and_then(Value::as_str).unwrap_or("");
                    let col = it.get("colorHex").and_then(Value::as_str).unwrap_or(&tokens.accent_primary_hex);
                    let pct_w = ((it.get("value").and_then(Value::as_f64).unwrap_or(0.0) / max_val) * 76.0).clamp(12.0, 76.0) as f32;
                    push_text(comp, c_start, c_dur, format!("{name} — {disp}"), 26.0, &tokens.text_primary_hex, 28.0, y, TextAlignment::Left, true, None, &mut created_ids);
                    push_graphic(
                        comp, "Motion · Graphique", false, c_start, c_dur, format!("Barre {name}"), col,
                        12.0 + pct_w * 0.5, y + 6.5,
                        TextClipBoxStyle {
                            width_percent: Some(pct_w),
                            height_percent: Some(4.2),
                            background_color_hex: Some(col.to_owned()),
                            corner_radius_px: Some(8.0),
                            ..Default::default()
                        },
                        &mut created_ids,
                    );
                }
            }
        }
        MotionCraftComponentId::StackedUiCards => {
            if let Some(eyebrow) = p.get("eyebrow").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "eyebrow",
                    whole_clip,
                    eyebrow.to_owned(),
                    22.0,
                    &tokens.text_muted_hex,
                    (50.0, 14.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(title) = p.get("title").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "title",
                    whole_clip,
                    title.to_owned(),
                    42.0,
                    &tokens.text_primary_hex,
                    (50.0, 23.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(cards) = p.get("cards").and_then(Value::as_array) {
                let n = cards.len().clamp(1, 4);
                let col_span = 80.0 / (n as f32);
                for (i, c) in cards.iter().take(4).enumerate() {
                    let reveal_us = (c.get("revealAtSec").and_then(Value::as_f64).unwrap_or(0.2 + i as f64 * 0.6) * 1_000_000.0).round() as i64;
                    let c_start = start_us + reveal_us.clamp(0, duration_us.saturating_sub(200_000));
                    let c_dur = (start_us + duration_us - c_start).max(150_000);
                    let cx = 10.0 + col_span * (i as f32 + 0.5);
                    let col = c.get("colorHex").and_then(Value::as_str).unwrap_or(&tokens.accent_primary_hex);
                    let name = c.get("name").and_then(Value::as_str).unwrap_or("");
                    let title = c.get("title").and_then(Value::as_str).unwrap_or(name);
                    let metric = c.get("metric").and_then(Value::as_str).unwrap_or("");
                    let detail = c.get("detail").and_then(Value::as_str).unwrap_or("");
                    push_graphic(
                        comp, "Motion · Graphique", false, c_start, c_dur, format!("Carte {name}"), col, cx, 57.0,
                        TextClipBoxStyle {
                            width_percent: Some((col_span - 3.0).clamp(16.0, 36.0)),
                            height_percent: Some(42.0),
                            background_color_hex: Some(tokens.surface_bg_hex.clone()),
                            border_color_hex: Some(col.to_owned()),
                            border_width_px: Some(2.0),
                            corner_radius_px: Some(14.0),
                            ..Default::default()
                        },
                        &mut created_ids,
                    );
                    let body = [name, title, metric, detail]
                        .into_iter()
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join("\n");
                    push_text(comp, c_start, c_dur, body, 24.0, &tokens.text_primary_hex, cx, 57.0, TextAlignment::Center, true, None, &mut created_ids);
                }
            }
        }
        MotionCraftComponentId::WorkflowPipelineFlow => {
            if let Some(title) = p.get("title").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "title",
                    whole_clip,
                    title.to_owned(),
                    42.0,
                    &tokens.text_primary_hex,
                    (50.0, 18.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(nodes) = p.get("nodes").and_then(Value::as_array) {
                let n = nodes.len().clamp(1, 6);
                let step = 84.0 / (n as f32);
                for (i, nd) in nodes.iter().take(6).enumerate() {
                    let cx = 8.0 + step * (i as f32 + 0.5);
                    let lbl = nd.get("label").and_then(Value::as_str).unwrap_or("");
                    let sub = nd.get("sublabel").and_then(Value::as_str).unwrap_or("");
                    let text = if sub.is_empty() { lbl.to_owned() } else { format!("{lbl}\n{sub}") };
                    push_text(
                        comp, start_us, duration_us, text, 22.0, &tokens.text_primary_hex, cx, 46.0, TextAlignment::Center, true,
                        Some(TextClipBoxStyle {
                            background_color_hex: Some(tokens.surface_bg_hex.clone()),
                            border_color_hex: Some(tokens.accent_primary_hex.clone()),
                            border_width_px: Some(2.0),
                            corner_radius_px: Some(12.0),
                            padding_x_px: Some(12.0),
                            padding_y_px: Some(10.0),
                            ..Default::default()
                        }),
                        &mut created_ids,
                    );
                }
            }
            if let Some(banner) = p.get("conclusionBanner").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "conclusion",
                    whole_clip,
                    banner.to_owned(),
                    26.0,
                    &tokens.text_primary_hex,
                    (50.0, 78.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
        }
        MotionCraftComponentId::SplitVerdictMatrix => {
            if let Some(title) = p.get("title").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "title",
                    whole_clip,
                    title.to_owned(),
                    42.0,
                    &tokens.text_primary_hex,
                    (50.0, 16.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(rows) = p.get("rows").and_then(Value::as_array) {
                for (i, r) in rows.iter().take(5).enumerate() {
                    let feat = r.get("feature").and_then(Value::as_str).unwrap_or("");
                    push_text(comp, start_us, duration_us, feat.to_owned(), 24.0, &tokens.text_primary_hex, 24.0, 32.0 + (i as f32) * 12.0, TextAlignment::Left, true, None, &mut created_ids);
                }
            }
        }
        MotionCraftComponentId::ChapterCardClean => {
            let lbl = p
                .get("chapterLabel")
                .and_then(Value::as_str)
                .unwrap_or("CHAPITRE");
            let num = p
                .get("chapterNumber")
                .and_then(Value::as_str)
                .unwrap_or("01");
            scene.push_element(
                comp,
                "chapter_pill",
                whole_clip,
                format!("{lbl} · {num}"),
                24.0,
                &tokens.accent_primary_hex,
                (50.0, 30.0),
                TextAlignment::Center,
                true,
                &mut created_ids,
            );
            if let Some(title) = p.get("title").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "chapter_title",
                    whole_clip,
                    title.to_owned(),
                    64.0,
                    &tokens.text_primary_hex,
                    (50.0, 48.0),
                    TextAlignment::Center,
                    true,
                    &mut created_ids,
                );
            }
            if let Some(sub) = p.get("subtitle").and_then(Value::as_str) {
                scene.push_element(
                    comp,
                    "chapter_sub",
                    whole_clip,
                    sub.to_owned(),
                    26.0,
                    &tokens.text_muted_hex,
                    (50.0, 64.0),
                    TextAlignment::Center,
                    false,
                    &mut created_ids,
                );
            }
        }
        MotionCraftComponentId::CustomHtml => {
            let fallback_title = p
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Scène HTML / GSAP Libre");
            let first_id = p
                .get("html")
                .and_then(Value::as_str)
                .and_then(first_custom_html_id)
                .unwrap_or("title");
            scene.push_element(
                comp,
                first_id,
                whole_clip,
                fallback_title.to_owned(),
                48.0,
                &tokens.text_primary_hex,
                (50.0, 50.0),
                TextAlignment::Center,
                true,
                &mut created_ids,
            );
        }
    }

    // 3. Optional human speaker overlay as native badge clip
    if let Some(sp) = p.get("speakerOverlay").and_then(Value::as_object)
        && sp.get("enabled").and_then(Value::as_bool).unwrap_or(true)
        && let Some(name) = sp.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
    {
        let role = sp.get("role").and_then(Value::as_str).unwrap_or("");
        let pos_x = if sp.get("position").and_then(Value::as_str) == Some("bottom_right") {
            82.0
        } else {
            18.0
        };
        let label = if role.is_empty() {
            name.to_owned()
        } else {
            format!("{name} · {role}")
        };
        push_text(
            comp, start_us, duration_us, label, 20.0, &tokens.text_primary_hex, pos_x, 84.0,
            TextAlignment::Center, true,
            Some(TextClipBoxStyle {
                background_color_hex: Some(tokens.surface_bg_hex.clone()),
                border_color_hex: Some(tokens.accent_primary_hex.clone()),
                border_width_px: Some(2.0),
                corner_radius_px: Some(24.0),
                padding_x_px: Some(16.0),
                padding_y_px: Some(8.0),
                ..Default::default()
            }),
            &mut created_ids,
        );
    }

    // 4. Éléments ajoutés par l'humain dans la scène (texte, badge, image)
    if let Some(added) = overrides
        .and_then(|ov| ov.get("added"))
        .and_then(Value::as_array)
    {
        for item in added {
            scene.push_added(
                store,
                comp,
                project_id,
                item,
                &tokens.text_primary_hex,
                &mut created_ids,
            )?;
        }
    }

    // 5. Fond mat éditorial si aucun B-roll photo (placé tout en bas de la pile de pistes)
    if !has_bg_media && recipe.component != MotionCraftComponentId::UiZoomSpotlight {
        push_graphic(
            comp, "Motion · Fond", false, start_us, duration_us,
            "Fond éditorial".to_owned(), &tokens.canvas_bg_hex, 50.0, 50.0,
            TextClipBoxStyle {
                width_percent: Some(100.0),
                height_percent: Some(100.0),
                background_color_hex: Some(tokens.canvas_bg_hex.clone()),
                ..Default::default()
            },
            &mut created_ids,
        );
    }

    if !keep_source_clip && comp.video_clips.iter().any(|c| c.clip_id == source_clip_id) {
        comp.apply_timeline_edit(&TimelineEdit::Delete {
            clip_id: source_clip_id.to_owned(),
            ripple: false,
        })?;
    }

    if group_layers && created_ids.len() >= 2 {
        comp.transform_groups.push(ClipTransformGroup {
            group_id: format!("mc_grp_{}", uuid::Uuid::new_v4().simple()),
            name: format!("Motion Craft · {}", recipe.component.as_str()),
            member_clip_ids: created_ids.clone(),
        });
    }

    Ok(created_ids)
}

pub fn unpack_motion_craft_clip_on_timeline(
    req: &MotionCraftUnpackRequest,
) -> Result<Value, String> {
    let mut store = StudioStore::open()?;
    let mut comp =
        load_target_composition(&store, &req.project_id, req.composition_id.as_deref())?;

    let vclip = comp
        .video_clips
        .iter()
        .find(|c| c.clip_id == req.clip_id)
        .cloned()
        .ok_or_else(|| format!("Clip vidéo introuvable : {}", req.clip_id))?;

    let mut recipe = resolve_recipe_in_composition(&comp, &req.project_id, &req.clip_id)
    .ok_or_else(|| {
        format!(
            "Aucune recette Motion Craft trouvée pour le clip '{}'. Enregistrez ou recalculez d'abord sa recette dans l'onglet Scène.",
            req.clip_id
        )
    })?;

    recipe.source_in_sec =
        scene_window(&recipe, vclip.source_in_us, vclip.duration_us).source_in_sec;

    let tokens = resolve_design_tokens(
        recipe.channel_id.as_deref(),
        recipe.design_tokens_override.as_ref(),
    )?;

    let created_ids = unpack_recipe_into_composition(
        Some(&store),
        &mut comp,
        &req.project_id,
        &req.clip_id,
        vclip.start_us,
        vclip.duration_us,
        &recipe,
        &tokens,
        req.keep_source_clip,
        req.group_layers,
    )?;

    comp.validate()?;
    let saved = if req.from_studio_ui {
        store.save_composition(&comp)?
    } else {
        commit_agent_write(&mut store, &comp, "Scène éclatée en calques")?
    };

    Ok(json!({
        "ok": true,
        "unpacked": true,
        "sourceClipId": req.clip_id,
        "keptSourceClip": req.keep_source_clip,
        "createdClipIds": created_ids,
        "createdCount": created_ids.len(),
        "compositionId": saved.composition_id,
        "revision": saved.revision,
        "composition": saved,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn unpack_generates_non_overlapping_tracks_and_fails_safely_on_missing_image() {
        let dir = std::env::temp_dir().join(format!("tc_mc41_unp_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let cap_png = dir.join("zapier_10k.png");
        fs::write(&cap_png, b"PNG_BYTES").unwrap();

        let mut comp = Composition::blank("proj_mc4", "Demo");
        let tokens = DesignTokens::default();
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "src", "kind": "video", "name": "old.mp4",
                "path": "C:/data/old.mp4", "sha256": "a".repeat(64), "duration_us": 4_000_000,
                "width": 1920, "height": 1080, "fps_num": 30, "fps_den": 1
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "old_mc_clip", "track_id": track_id, "asset_id": "src",
                "start_us": 1_000_000, "duration_us": 4_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        comp.source_audio_muted_clip_ids.insert("old_mc_clip".to_owned());
        comp.clip_visual_variations.insert(
            "old_mc_clip".to_owned(),
            serde_json::from_value(json!({ "slow_zoom": true })).unwrap(),
        );

        // 1. Missing image must fail atomically WITHOUT deleting source clip!
        let broken_recipe = MotionCraftClipRecipe {
            component: MotionCraftComponentId::UiZoomSpotlight,
            duration_sec: 4.0,
            fps: 30,
            aspect_ratio: "16:9".to_owned(),
            width: 1920,
            height: 1080,
            channel_id: None,
            params: json!({
                "slides": [{ "imagePath": dir.join("does_not_exist.png").to_string_lossy().to_string() }]
            }),
            scene_overrides: None,
            design_tokens_override: None,
            linked_sfx_clip_ids: Vec::new(),
            output_mp4_path: String::new(),
            cache_key: "k0".to_owned(),
            updated_at_ms: 0,
            source_in_sec: 0.0,
            scene_duration_sec: None,
            mp4_dirty: false,
        };
        assert!(
            unpack_recipe_into_composition(
                None, &mut comp, "proj_mc4", "old_mc_clip", 1_000_000, 4_000_000,
                &broken_recipe, &tokens, false, false,
            )
            .is_err()
        );
        assert_eq!(comp.video_clips.len(), 1, "source clip preserved on error");

        // 2. Valid unpack places every overlapping text clip on its own track (zero stacking!)
        let recipe = MotionCraftClipRecipe {
            component: MotionCraftComponentId::UiZoomSpotlight,
            duration_sec: 4.0,
            fps: 30,
            aspect_ratio: "16:9".to_owned(),
            width: 1920,
            height: 1080,
            channel_id: None,
            params: json!({
                "slides": [{
                    "imagePath": cap_png.to_string_lossy().to_string(),
                    "label": "Zapier · 10 000 tâches",
                    "sourceDate": "23.12.2026",
                    "handNote": "129 $ / 10K",
                    "targetRectPx": { "x": 640, "y": 320, "w": 220, "h": 80 }
                }],
                "speakerOverlay": { "enabled": true, "name": "Kore", "role": "BenchLab" }
            }),
            scene_overrides: None,
            design_tokens_override: None,
            linked_sfx_clip_ids: Vec::new(),
            output_mp4_path: String::new(),
            cache_key: "k1".to_owned(),
            updated_at_ms: 0,
            source_in_sec: 0.0,
            scene_duration_sec: None,
            mp4_dirty: false,
        };

        let created = unpack_recipe_into_composition(
            None, &mut comp, "proj_mc4", "old_mc_clip", 1_000_000, 4_000_000,
            &recipe, &tokens, false, true,
        )
        .expect("unpack ui_zoom_spotlight");

        assert!(created.len() >= 5);
        assert_eq!(comp.image_clips.len(), 1);
        assert_eq!(comp.graphic_clips.len(), 1);
        assert!(comp.text_clips.len() >= 3);
        let unique_txt_tracks: std::collections::HashSet<&str> =
            comp.text_clips.iter().map(|t| t.track_id.as_str()).collect();
        assert_eq!(unique_txt_tracks.len(), comp.text_clips.len(), "no overlapping texts on same track");
        assert!(comp.video_clips.is_empty());
        assert_eq!(comp.keyframes.len(), 4, "slow zoom on the capture");
        comp.validate().expect("unpacked composition validates");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpack_respects_scene_overrides_and_keeps_source_by_default() {
        let req: MotionCraftUnpackRequest = serde_json::from_value(json!({
            "projectId": "p", "clipId": "c"
        }))
        .unwrap();
        assert!(
            req.keep_source_clip,
            "l'original est gardé sans demande explicite"
        );

        let dir =
            std::env::temp_dir().join(format!("tc_ls4b_unp_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let logo = dir.join("logo.png");
        fs::write(&logo, b"PNG_BYTES").unwrap();

        let recipe: MotionCraftClipRecipe = serde_json::from_value(json!({
            "component": "clean_typo_punch", "durationSec": 4.0, "fps": 30,
            "aspectRatio": "16:9", "width": 1920, "height": 1080,
            "params": { "kicker": "BENCHLAB", "lines": ["Ligne masquée", "Ligne d'origine"] },
            "sceneOverrides": {
                "elements": {
                    "line_0": { "hidden": true },
                    "line_1": { "text": "Ligne corrigée", "dx": 192, "dy": -108, "color": "#F59E0B", "fontSizePx": 90 }
                },
                "added": [
                    { "id": "a1", "kind": "badge", "text": "PRO", "xPct": 20, "yPct": 30, "dx": 96, "dy": 54,
                      "bgColor": "#22C55E", "startSec": 1.0, "durationSec": 2.0 },
                    { "id": "a2", "kind": "text", "text": "Caché", "hidden": true },
                    { "id": "a3", "kind": "image", "imagePath": logo.to_string_lossy() },
                    { "id": "a4", "kind": "image", "imagePath": dir.join("absente.png").to_string_lossy() }
                ]
            }
        }))
        .unwrap();
        let unpack = |recipe: &MotionCraftClipRecipe| {
            let mut comp = Composition::blank("proj_ls4b", "Demo");
            unpack_recipe_into_composition(
                None,
                &mut comp,
                "proj_ls4b",
                "src",
                1_000_000,
                4_000_000,
                recipe,
                &DesignTokens::default(),
                true,
                false,
            )
            .expect("éclatement");
            comp.validate().expect("composition valide");
            comp
        };
        let comp = unpack(&recipe);
        let find = |text: &str| comp.text_clips.iter().find(|t| t.text == text);

        assert!(find("Ligne masquée").is_none() && find("Caché").is_none());
        assert!(find("Ligne d'origine").is_none());
        assert!(find("BENCHLAB").is_some());
        let line = find("Ligne corrigée").expect("texte retouché");
        assert_eq!(line.color_hex, "#F59E0B");
        assert_eq!(line.font_size_px, 90.0);
        // Position d'origine de la 2e ligne : (50 %, 55 %) ; +192 px = +10 %, -108 px = -10 %.
        assert!((line.x_percent - 60.0).abs() < 0.01, "{}", line.x_percent);
        assert!((line.y_percent - 45.0).abs() < 0.01, "{}", line.y_percent);
        let badge = find("PRO").expect("badge ajouté");
        assert!((badge.x_percent - 25.0).abs() < 0.01 && (badge.y_percent - 35.0).abs() < 0.01);
        assert_eq!((badge.start_us, badge.duration_us), (2_000_000, 2_000_000));
        assert_eq!(
            badge
                .box_style
                .as_ref()
                .and_then(|s| s.background_color_hex.as_deref()),
            Some("#22C55E")
        );
        assert_eq!(
            comp.image_clips.len(),
            1,
            "seule l'image présente sur le disque est posée"
        );

        // Seconde moitié d'un clip coupé à 2,5 s : le badge (1 s à 3 s) n'y dure plus que 0,5 s.
        let mut second_half = recipe.clone();
        second_half.source_in_sec = 2.5;
        let comp = unpack(&second_half);
        let badge = comp.text_clips.iter().find(|t| t.text == "PRO").unwrap();
        assert_eq!((badge.start_us, badge.duration_us), (1_000_000, 500_000));
        let _ = fs::remove_dir_all(&dir);
    }
}
