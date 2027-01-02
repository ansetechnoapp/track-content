//! Rendu déterministe hors-ligne d'une frame ou d'une planche-contact depuis la Composition SQLite.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};

use super::composition::{Composition, CompositionAsset};
use super::media::hash_file;
use super::preview_text::{HorizontalAlign, rasterize_text};
use super::store::StudioStore;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewCaptureOptions {
    pub project_id: String,
    pub composition_id: String,
    pub timecode_sec: Option<f64>,
    pub contact_sheet_count: Option<usize>,
    pub width: Option<u32>,
    pub output_path: Option<PathBuf>,
    /// Début de la plage capturée, en secondes (défaut : 0).
    #[serde(default)]
    pub start_sec: Option<f64>,
    /// Fin de la plage capturée, en secondes (défaut : durée de la composition).
    #[serde(default)]
    pub end_sec: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewCaptureFrameInfo {
    pub timecode_sec: f64,
    pub active_visual_clip_ids: Vec<String>,
    pub active_visual_asset_names: Vec<String>,
    pub active_text_clip_ids: Vec<String>,
    pub visible_script_text_overlay: bool,
    pub missing_asset_paths: Vec<String>,
    /// Clips vidéo dont la vraie image est dessinée.
    #[serde(default)]
    pub decoded_video_clip_ids: Vec<String>,
    /// Clips vidéo présents mais illisibles, remplacés par un bandeau.
    #[serde(default)]
    pub placeholder_video_clip_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewCaptureReport {
    pub project_id: String,
    pub composition_id: String,
    pub revision: u64,
    pub mode: String,
    pub output_path: String,
    pub sha256: String,
    pub byte_len: u64,
    pub width: u32,
    pub height: u32,
    pub composition_duration_sec: f64,
    pub missing_asset_count: usize,
    pub visible_script_text_overlay_frames: usize,
    #[serde(default)]
    pub decoded_video_frame_count: usize,
    #[serde(default)]
    pub placeholder_video_frame_count: usize,
    /// LiveScenes visibles sur la capture dont le MP4 ne reflète pas encore la recette.
    #[serde(default)]
    pub unbaked_live_scene_clip_ids: Vec<String>,
    /// Parmi elles, celles dont la capture montre les vraies images, retouches comprises.
    #[serde(default)]
    pub live_rasterized_clip_ids: Vec<String>,
    /// LiveScenes dont les vraies images n'ont pas pu être produites, avec la cause.
    #[serde(default)]
    pub live_raster_warnings: Vec<String>,
    pub frames: Vec<PreviewCaptureFrameInfo>,
}

pub fn capture_composition_preview_from_store(
    store: &StudioStore,
    options: &PreviewCaptureOptions,
) -> Result<PreviewCaptureReport, String> {
    if options.timecode_sec.is_some() && options.contact_sheet_count.is_some() {
        return Err("timecode_sec et contact_sheet_count sont mutuellement exclusifs.".into());
    }
    let comp = store
        .list_compositions(&options.project_id)?
        .into_iter()
        .find(|c| c.composition_id == options.composition_id)
        .ok_or_else(|| format!("Composition introuvable : {}", options.composition_id))?;

    let dur_us = comp.duration_us().max(0);
    let dur_sec = dur_us as f64 / 1_000_000.0;
    let comp_w = comp.width.max(1) as f64;
    let comp_h = comp.height.max(1) as f64;
    let range = capture_range_us(options, dur_us)?;
    let frame_us = (1_000_000 * i64::from(comp.fps_den.max(1))) / i64::from(comp.fps_num.max(1));

    let (mode, timecodes_us, out_w, out_h, cols, tile_w, tile_h) =
        if let Some(count) = options.contact_sheet_count {
            let n = count.clamp(2, 12);
            let total_w = options.width.unwrap_or(1440).clamp(320, 1920);
            let cols = if n >= 3 { 3 } else { 2 };
            let rows = n.div_ceil(cols);
            let gutter = 8u32;
            let tw = ((total_w.saturating_sub(gutter * (cols as u32 + 1))) / cols as u32).max(80);
            let th = ((tw as f64 * (comp_h / comp_w)).round() as u32).max(45);
            let full_w = cols as u32 * tw + (cols as u32 + 1) * gutter;
            let full_h = rows as u32 * (th + CONTACT_LABEL_H) + (rows as u32 + 1) * gutter;
            let tcs = match range {
                Some((start, end)) => compute_range_timecodes(start, end, frame_us, n),
                None => compute_contact_sheet_timecodes(dur_us, n),
            };
            ("contact_sheet", tcs, full_w, full_h, cols, tw, th)
        } else {
            let tc_sec = options.timecode_sec.unwrap_or(0.0).max(0.0);
            let mut tc_us = ((tc_sec * 1_000_000.0).round() as i64).min(dur_us);
            if let Some((start, end)) = range {
                tc_us = tc_us.clamp(start, (end - frame_us).max(start));
            }
            let fw = options.width.unwrap_or(960).clamp(320, 1920);
            let fh = ((fw as f64 * (comp_h / comp_w)).round() as u32).max(180);
            ("single_frame", vec![tc_us], fw, fh, 1, fw, fh)
        };

    let output_path = resolve_output_path(store, options, mode)?;
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de créer le dossier de capture : {e}"))?;
    }

    let mut canvas = if mode == "contact_sheet" {
        RgbaImage::from_pixel(out_w, out_h, Rgba([11, 14, 20, 255]))
    } else {
        RgbaImage::new(out_w, out_h)
    };

    let live = rasterize_visible_live_scenes(&comp, &timecodes_us);
    let mut frames = Vec::with_capacity(timecodes_us.len());
    let mut missing_asset_count = 0usize;
    let mut visible_script_text_overlay_frames = 0usize;

    for (idx, tc_us) in timecodes_us.iter().copied().enumerate() {
        let (tile_img, info) = render_frame_at(&comp, tc_us, tile_w, tile_h, &live.frames);
        missing_asset_count += info.missing_asset_paths.len();
        if info.visible_script_text_overlay {
            visible_script_text_overlay_frames += 1;
        }
        if mode == "contact_sheet" {
            let gutter = 8u32;
            let col = (idx % cols) as u32;
            let row = (idx / cols) as u32;
            let x0 = gutter + col * (tile_w + gutter);
            let y0 = gutter + row * (tile_h + CONTACT_LABEL_H + gutter);
            image::imageops::overlay(&mut canvas, &tile_img, x0 as i64, y0 as i64);
            let label = format!(
                "#{:02} · {} · {}",
                idx + 1,
                format_tc(info.timecode_sec),
                info.active_visual_asset_names
                    .first()
                    .map(String::as_str)
                    .unwrap_or("-")
            );
            // Sous la vignette : le bandeau ne doit jamais masquer les sous-titres.
            overlay_caption_bar(&mut canvas, x0, y0 + tile_h, tile_w, CONTACT_LABEL_H, &label);
        } else {
            canvas = tile_img;
        }
        frames.push(info);
    }

    canvas
        .save(&output_path)
        .map_err(|e| format!("Impossible d'enregistrer le PNG : {e}"))?;
    let byte_len = fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0);
    let sha256 = hash_file(&output_path)?;

    let decoded_video_frame_count = frames.iter().map(|f| f.decoded_video_clip_ids.len()).sum();
    let placeholder_video_frame_count = frames
        .iter()
        .map(|f| f.placeholder_video_clip_ids.len())
        .sum();
    let unbaked_live_scene_clip_ids = visible_unbaked_live_scenes(&comp, &frames);

    Ok(PreviewCaptureReport {
        project_id: options.project_id.clone(),
        composition_id: options.composition_id.clone(),
        revision: comp.revision,
        mode: mode.to_owned(),
        output_path: output_path.to_string_lossy().into_owned(),
        sha256,
        byte_len,
        width: out_w,
        height: out_h,
        composition_duration_sec: dur_sec,
        missing_asset_count,
        visible_script_text_overlay_frames,
        decoded_video_frame_count,
        placeholder_video_frame_count,
        unbaked_live_scene_clip_ids,
        live_rasterized_clip_ids: live.clip_ids,
        live_raster_warnings: live.warnings,
        frames,
    })
}

/// Vraies images des LiveScenes dont le MP4 est périmé, par clip et par instant de capture.
#[derive(Default)]
pub(super) struct LiveRasters {
    pub(super) frames: HashMap<(String, i64), RgbaImage>,
    clip_ids: Vec<String>,
    warnings: Vec<String>,
}

/// Une seule ouverture du navigateur par scène, pour tous les instants où elle est visible.
pub(super) fn rasterize_visible_live_scenes(comp: &Composition, timecodes_us: &[i64]) -> LiveRasters {
    let mut rasters = LiveRasters::default();
    for clip in &comp.video_clips {
        let hidden = comp.disabled_clip_ids.contains(&clip.clip_id)
            || !comp
                .tracks
                .iter()
                .any(|track| track.track_id == clip.track_id && track.visible);
        let times: Vec<i64> = timecodes_us
            .iter()
            .copied()
            .filter(|tc| *tc >= clip.start_us && *tc < clip.start_us + clip.duration_us)
            .collect();
        if hidden || times.is_empty() {
            continue;
        }
        let offsets: Vec<i64> = times.iter().map(|tc| tc - clip.start_us).collect();
        match super::motion_craft::rasterize_dirty_live_scene(comp, clip, &offsets) {
            Ok(Some(images)) => {
                rasters.clip_ids.push(clip.clip_id.clone());
                rasters.frames.extend(
                    times
                        .into_iter()
                        .zip(images)
                        .map(|(tc, image)| ((clip.clip_id.clone(), tc), image)),
                );
            }
            Ok(None) => {}
            Err(error) => rasters.warnings.push(format!("{} : {error}", clip.clip_id)),
        }
    }
    rasters
}

fn visible_unbaked_live_scenes(
    comp: &Composition,
    frames: &[PreviewCaptureFrameInfo],
) -> Vec<String> {
    let visible: HashSet<&str> = frames
        .iter()
        .flat_map(|frame| &frame.active_visual_clip_ids)
        .map(String::as_str)
        .collect();
    let mut unbaked = Vec::new();
    for clip in &comp.video_clips {
        if !visible.contains(clip.clip_id.as_str()) {
            continue;
        }
        // Un clip à la fois : une scène invérifiable est signalée sans masquer l'état des autres.
        let window = Some((clip.start_us, clip.start_us + clip.duration_us));
        let is_unbaked = match super::motion_craft::find_dirty_live_scene_clip_ids(
            &comp.project_id,
            comp,
            window,
        ) {
            Ok(dirty) => dirty.contains(&clip.clip_id),
            Err(_) => comp.motion_craft_recipes.contains_key(&clip.clip_id),
        };
        if is_unbaked {
            unbaked.push(clip.clip_id.clone());
        }
    }
    unbaked
}

pub(super) const CONTACT_LABEL_H: u32 = 24;

fn compute_contact_sheet_timecodes(dur_us: i64, n: usize) -> Vec<i64> {
    if dur_us <= 0 || n <= 1 {
        return vec![0; n];
    }
    let start = (dur_us as f64 * 0.05).min(2_000_000.0);
    let end = (dur_us as f64 - 1_000_000.0).max(start);
    (0..n)
        .map(|i| {
            let t = i as f64 / (n - 1) as f64;
            (start + t * (end - start)).round() as i64
        })
        .collect()
}

/// Plage demandée, bornée à la composition ; `None` sans `start_sec` ni `end_sec`.
fn capture_range_us(
    options: &PreviewCaptureOptions,
    dur_us: i64,
) -> Result<Option<(i64, i64)>, String> {
    if options.start_sec.is_none() && options.end_sec.is_none() {
        return Ok(None);
    }
    let to_us = |sec: f64| -> Result<i64, String> {
        if !sec.is_finite() || sec < 0.0 {
            return Err("start_sec et end_sec doivent être des nombres positifs.".into());
        }
        Ok((sec * 1_000_000.0).round() as i64)
    };
    let start = options.start_sec.map(to_us).transpose()?.unwrap_or(0);
    let end = options
        .end_sec
        .map(to_us)
        .transpose()?
        .unwrap_or(dur_us)
        .min(dur_us);
    if start >= end {
        return Err("La plage de capture est vide : start_sec doit précéder end_sec.".into());
    }
    Ok(Some((start, end)))
}

/// Instants répartis de `start` à la dernière frame avant `end` (borne exclue).
fn compute_range_timecodes(start: i64, end: i64, frame_us: i64, n: usize) -> Vec<i64> {
    let last = (end - frame_us).max(start);
    let steps = n.saturating_sub(1).max(1) as f64;
    (0..n)
        .map(|i| start + ((last - start) as f64 * i as f64 / steps).round() as i64)
        .collect()
}

fn resolve_output_path(
    store: &StudioStore,
    options: &PreviewCaptureOptions,
    mode: &str,
) -> Result<PathBuf, String> {
    if let Some(p) = &options.output_path {
        return Ok(p.clone());
    }
    let cid8: String = options.composition_id.chars().take(8).collect();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let filename = format!("preview-{cid8}-{mode}-{ts}.png");
    if let Ok(project) = store.active_project(&options.project_id)
        && let Some(canonical_root) = store.canonical_project_root.as_ref()
    {
        return Ok(canonical_root
            .join(&project.folder_id)
            .join("docs")
            .join("agent-captures")
            .join(filename));
    }
    Ok(store.desktop_root.join("agent-snapshots").join(filename))
}

pub(super) fn render_frame_at(
    comp: &Composition,
    tc_us: i64,
    w: u32,
    h: u32,
    live_frames: &HashMap<(String, i64), RgbaImage>,
) -> (RgbaImage, PreviewCaptureFrameInfo) {
    let mut img = paint_stage_background(comp, w, h);

    let track_order: HashMap<&str, (usize, bool, &str)> = comp
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| (t.track_id.as_str(), (i, t.visible, t.name.as_str())))
        .collect();
    let disabled: HashSet<&str> = comp.disabled_clip_ids.iter().map(String::as_str).collect();
    let assets_by_id: HashMap<&str, &CompositionAsset> = comp
        .assets
        .iter()
        .map(|a| (a.asset_id.as_str(), a))
        .collect();

    enum VisualLayer<'a> {
        Image(&'a super::composition::ImageClip),
        Video(&'a super::composition::VideoClip),
    }
    let mut visuals: Vec<(usize, VisualLayer<'_>)> = Vec::new();
    for clip in &comp.image_clips {
        if disabled.contains(clip.clip_id.as_str()) {
            continue;
        }
        let Some(&(order, visible, _)) = track_order.get(clip.track_id.as_str()) else {
            continue;
        };
        if visible && tc_us >= clip.start_us && tc_us < clip.start_us + clip.duration_us {
            visuals.push((order, VisualLayer::Image(clip)));
        }
    }
    for clip in &comp.video_clips {
        if disabled.contains(clip.clip_id.as_str()) {
            continue;
        }
        let Some(&(order, visible, _)) = track_order.get(clip.track_id.as_str()) else {
            continue;
        };
        if visible && tc_us >= clip.start_us && tc_us < clip.start_us + clip.duration_us {
            visuals.push((order, VisualLayer::Video(clip)));
        }
    }
    visuals.sort_by_key(|(order, _)| *order);

    let mut active_visual_clip_ids = Vec::new();
    let mut active_visual_asset_names = Vec::new();
    let mut missing_asset_paths = Vec::new();
    let mut decoded_video_clip_ids = Vec::new();
    let mut placeholder_video_clip_ids = Vec::new();

    for (_, layer) in visuals {
        match layer {
            VisualLayer::Image(clip) => {
                active_visual_clip_ids.push(clip.clip_id.clone());
                if let Some(asset) = assets_by_id.get(clip.asset_id.as_str()) {
                    active_visual_asset_names.push(asset.name.clone());
                    if let Some(loaded) = load_image_asset(Path::new(&asset.path), w, h) {
                        compose_fitted(&mut img, &loaded);
                    } else {
                        missing_asset_paths.push(asset.path.clone());
                        overlay_missing_banner(&mut img, &asset.name);
                    }
                }
            }
            VisualLayer::Video(clip) => {
                active_visual_clip_ids.push(clip.clip_id.clone());
                let live_frame = live_frames.get(&(clip.clip_id.clone(), tc_us));
                if let Some(asset) = assets_by_id.get(clip.asset_id.as_str()) {
                    active_visual_asset_names.push(asset.name.clone());
                }
                if let Some(frame) = live_frame {
                    compose_fitted(&mut img, frame);
                } else if let Some(asset) = assets_by_id.get(clip.asset_id.as_str()) {
                    let path = Path::new(&asset.path);
                    let media_us = clip.source_in_us.max(0) + (tc_us - clip.start_us).max(0);
                    if let Some(frame) =
                        decode_video_frame_at(path, media_us as f64 / 1_000_000.0, w, h)
                    {
                        compose_fitted(&mut img, &frame);
                        decoded_video_clip_ids.push(clip.clip_id.clone());
                    } else if path.is_file() {
                        overlay_video_placeholder(&mut img, &asset.name);
                        placeholder_video_clip_ids.push(clip.clip_id.clone());
                    } else {
                        missing_asset_paths.push(asset.path.clone());
                        overlay_missing_banner(&mut img, &asset.name);
                    }
                }
            }
        }
    }

    let mut active_text_clip_ids = Vec::new();
    let mut visible_script_text_overlay = false;
    let mut texts: Vec<&super::composition::TextClip> = comp.text_clips.iter().collect();
    texts.sort_by_key(|clip| track_order.get(clip.track_id.as_str()).map(|entry| entry.0));
    for clip in texts {
        if disabled.contains(clip.clip_id.as_str()) {
            continue;
        }
        let Some(&(_, visible, track_name)) = track_order.get(clip.track_id.as_str()) else {
            continue;
        };
        if visible && tc_us >= clip.start_us && tc_us < clip.start_us + clip.duration_us {
            active_text_clip_ids.push(clip.clip_id.clone());
            if track_name.eq_ignore_ascii_case("script") {
                visible_script_text_overlay = true;
            }
            overlay_text_clip(&mut img, clip, comp.height.max(1) as f64);
        }
    }

    if let Some(sw) = comp.stage_world.as_ref()
        && sw.vignette > 0.0
    {
        apply_vignette(&mut img, sw.vignette.clamp(0.0, 1.0));
    }

    (
        img,
        PreviewCaptureFrameInfo {
            timecode_sec: tc_us as f64 / 1_000_000.0,
            active_visual_clip_ids,
            active_visual_asset_names,
            active_text_clip_ids,
            visible_script_text_overlay,
            missing_asset_paths,
            decoded_video_clip_ids,
            placeholder_video_clip_ids,
        },
    )
}

fn paint_stage_background(comp: &Composition, w: u32, h: u32) -> RgbaImage {
    let top = comp
        .stage_world
        .as_ref()
        .and_then(|sw| parse_hex_rgba(&sw.background_hex))
        .unwrap_or(Rgba([13, 15, 20, 255]));
    let bot = comp
        .stage_world
        .as_ref()
        .and_then(|sw| sw.gradient_hex.as_deref())
        .and_then(parse_hex_rgba)
        .unwrap_or(top);
    let mut img = RgbaImage::new(w, h);
    for y in 0..h {
        let t = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
        let px = Rgba([
            (top[0] as f32 + t * (bot[0] as f32 - top[0] as f32)) as u8,
            (top[1] as f32 + t * (bot[1] as f32 - top[1] as f32)) as u8,
            (top[2] as f32 + t * (bot[2] as f32 - top[2] as f32)) as u8,
            255,
        ]);
        for x in 0..w {
            img.put_pixel(x, y, px);
        }
    }
    img
}

fn load_image_asset(path: &Path, target_w: u32, target_h: u32) -> Option<RgbaImage> {
    if !path.is_file() {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext == "svg" {
        let bytes = fs::read(path).ok()?;
        return render_svg_bytes(&bytes, target_w, target_h);
    }
    image::open(path).ok().map(|d| d.to_rgba8())
}

/// Vraie image d'une vidéo à un instant donné, réduite à la taille de la vignette.
fn decode_video_frame_at(
    path: &Path,
    media_time_sec: f64,
    target_w: u32,
    target_h: u32,
) -> Option<RgbaImage> {
    if !path.is_file() {
        return None;
    }
    let ffmpeg = super::motion_craft::local_ffmpeg_exe();
    let decode = |time_sec: f64| {
        let output = crate::system_command::background_command(&ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss"])
            .arg(format!("{time_sec:.3}"))
            .arg("-i")
            .arg(path)
            .args(["-frames:v", "1", "-vf"])
            .arg(format!(
                "scale='min({target_w},iw)':'min({target_h},ih)':force_original_aspect_ratio=decrease"
            ))
            .args(["-f", "image2pipe", "-vcodec", "png", "-"])
            .output()
            .ok()?;
        if !output.status.success() || output.stdout.is_empty() {
            return None;
        }
        image::load_from_memory(&output.stdout)
            .ok()
            .map(|decoded| decoded.to_rgba8())
    };
    // Tout à la fin d'un MP4, FFmpeg peut ne rendre aucune image : on recule une fois.
    decode(media_time_sec).or_else(|| decode((media_time_sec - 0.15).max(0.0)))
}

fn compose_fitted(canvas: &mut RgbaImage, src: &RgbaImage) {
    let (cw, ch) = (canvas.width() as f64, canvas.height() as f64);
    let (sw, sh) = (src.width().max(1) as f64, src.height().max(1) as f64);
    let scale = (cw / sw).min(ch / sh);
    let nw = (sw * scale).round().max(1.0) as u32;
    let nh = (sh * scale).round().max(1.0) as u32;
    let resized = image::imageops::resize(src, nw, nh, FilterType::Triangle);
    let ox = ((cw - nw as f64) / 2.0).round() as i64;
    let oy = ((ch - nh as f64) / 2.0).round() as i64;
    image::imageops::overlay(canvas, &resized, ox, oy);
}

fn render_svg_bytes(bytes: &[u8], w: u32, h: u32) -> Option<RgbaImage> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &opt).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    let sx = w as f32 / tree.size().width().max(1.0);
    let sy = h as f32 / tree.size().height().max(1.0);
    let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    RgbaImage::from_raw(w, h, pixmap.take())
}

/// Bandeau d'annotation de l'aperçu : fond plein et texte centré.
fn overlay_banner(
    canvas: &mut RgbaImage,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    bg: Rgba<u8>,
    fg: Rgba<u8>,
    text: &str,
    font_px: u32,
) {
    let rect = BoxRect {
        x: i64::from(x),
        y: i64::from(y),
        w: i64::from(w),
        h: i64::from(h),
    };
    paint_box(canvas, rect, 4.0, Some(bg), None, 0.0);
    if let Some(mask) = rasterize_text(text, font_px, false, HorizontalAlign::Center, w) {
        let tx = rect.x + (rect.w - i64::from(mask.width)) / 2;
        let ty = rect.y + (rect.h - i64::from(mask.height)) / 2;
        for (index, coverage) in mask.coverage.iter().enumerate() {
            let index = index as u32;
            blend_pixel(
                canvas,
                tx + i64::from(index % mask.width),
                ty + i64::from(index / mask.width),
                fg,
                *coverage,
            );
        }
    }
}

#[derive(Clone, Copy)]
struct BoxRect {
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}

fn blend_pixel(canvas: &mut RgbaImage, x: i64, y: i64, color: Rgba<u8>, coverage: u8) {
    if x < 0 || y < 0 || x >= i64::from(canvas.width()) || y >= i64::from(canvas.height()) {
        return;
    }
    let alpha = u32::from(coverage) * u32::from(color[3]) / 255;
    if alpha == 0 {
        return;
    }
    let pixel = canvas.get_pixel_mut(x as u32, y as u32);
    for channel in 0..3 {
        pixel[channel] = ((u32::from(color[channel]) * alpha
            + u32::from(pixel[channel]) * (255 - alpha))
            / 255) as u8;
    }
    pixel[3] = pixel[3].max(alpha as u8);
}

/// Rectangle arrondi, avec fond et bordure facultatifs.
fn paint_box(
    canvas: &mut RgbaImage,
    rect: BoxRect,
    radius: f64,
    fill: Option<Rgba<u8>>,
    border: Option<Rgba<u8>>,
    border_width: f64,
) {
    let radius = radius.clamp(0.0, rect.w.min(rect.h) as f64 / 2.0);
    for row in 0..rect.h {
        for col in 0..rect.w {
            let px = col as f64 + 0.5;
            let py = row as f64 + 0.5;
            let dx = (radius - px).max(px - (rect.w as f64 - radius)).max(0.0);
            let dy = (radius - py).max(py - (rect.h as f64 - radius)).max(0.0);
            let corner = dx.hypot(dy);
            if corner > radius + 0.5 {
                continue;
            }
            let edge = px
                .min(py)
                .min(rect.w as f64 - px)
                .min(rect.h as f64 - py);
            let on_border = border_width > 0.0
                && (edge < border_width || (corner > 0.0 && corner > radius - border_width));
            let color = if on_border { border.or(fill) } else { fill };
            if let Some(color) = color {
                blend_pixel(canvas, rect.x + col, rect.y + row, color, 255);
            }
        }
    }
}

fn overlay_missing_banner(canvas: &mut RgbaImage, name: &str) {
    let w = canvas.width().min(480);
    let h = 36;
    let x = (canvas.width().saturating_sub(w)) / 2;
    let y = (canvas.height().saturating_sub(h)) / 2;
    overlay_banner(
        canvas,
        x,
        y,
        w,
        h,
        Rgba([200, 30, 30, 235]),
        Rgba([255, 255, 255, 255]),
        &format!("ASSET MANQUANT : {name}"),
        14,
    );
}

fn overlay_video_placeholder(canvas: &mut RgbaImage, name: &str) {
    let w = canvas.width().min(360);
    let h = 32;
    overlay_banner(
        canvas,
        12,
        12,
        w,
        h,
        Rgba([20, 26, 38, 217]),
        Rgba([216, 226, 240, 255]),
        &format!("VIDEO: {name}"),
        13,
    );
}

pub(super) fn overlay_caption_bar(canvas: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, label: &str) {
    overlay_banner(
        canvas,
        x,
        y,
        w,
        h,
        Rgba([11, 14, 20, 209]),
        Rgba([240, 244, 250, 255]),
        label,
        12,
    );
}

/// Reproduit le placement du Studio : bloc centré sur `x_percent`/`y_percent`, taille
/// issue de `box_style`, `alignment` appliqué au texte à l'intérieur du bloc.
fn overlay_text_clip(canvas: &mut RgbaImage, clip: &super::composition::TextClip, comp_h: f64) {
    let cw = f64::from(canvas.width());
    let ch = f64::from(canvas.height());
    let scale = ch / comp_h;
    let style = clip.box_style.as_ref();
    let font_px = (f64::from(clip.font_size_px) * scale).round().max(6.0) as u32;
    let padding = |value: Option<f32>, plain: f64| {
        let px = match style {
            Some(_) => f64::from(value.unwrap_or(0.0)),
            None => plain,
        };
        (px * scale).round().max(0.0)
    };
    let pad_x = padding(style.and_then(|s| s.padding_x_px), 10.0);
    let pad_y = padding(style.and_then(|s| s.padding_y_px), 4.0);
    let fixed_width = style
        .and_then(|s| s.width_percent)
        .map(|percent| (cw * f64::from(percent) / 100.0).round().max(1.0));
    let max_text = (fixed_width.unwrap_or(cw * 0.9) - 2.0 * pad_x).max(1.0) as u32;
    let align = match clip.alignment {
        super::TextAlignment::Left => HorizontalAlign::Left,
        super::TextAlignment::Center => HorizontalAlign::Center,
        super::TextAlignment::Right => HorizontalAlign::Right,
    };
    let mask = rasterize_text(&clip.text, font_px, clip.bold, align, max_text);
    let (text_w, text_h) = mask
        .as_ref()
        .map_or((0.0, 0.0), |m| (f64::from(m.width), f64::from(m.height)));
    let box_w = fixed_width.unwrap_or(text_w + 2.0 * pad_x);
    let min_h = style
        .and_then(|s| s.height_percent)
        .map_or(0.0, |percent| ch * f64::from(percent) / 100.0);
    let box_h = (text_h + 2.0 * pad_y).max(min_h).round();
    let rect = BoxRect {
        x: (cw * f64::from(clip.x_percent) / 100.0 - box_w / 2.0).round() as i64,
        y: (ch * f64::from(clip.y_percent) / 100.0 - box_h / 2.0).round() as i64,
        w: box_w as i64,
        h: box_h as i64,
    };

    if let Some(style) = style {
        paint_box(
            canvas,
            rect,
            f64::from(style.corner_radius_px.unwrap_or(0.0)) * scale,
            style.background_color_hex.as_deref().and_then(parse_hex_rgba),
            style.border_color_hex.as_deref().and_then(parse_hex_rgba),
            f64::from(style.border_width_px.unwrap_or(0.0)) * scale,
        );
    }

    let Some(mask) = mask else {
        return;
    };
    let color = parse_hex_rgba(&clip.color_hex).unwrap_or(Rgba([255, 255, 255, 255]));
    let free = rect.w - 2 * pad_x as i64 - i64::from(mask.width);
    let left = rect.x
        + pad_x as i64
        + match align {
            HorizontalAlign::Left => 0,
            HorizontalAlign::Center => free / 2,
            HorizontalAlign::Right => free,
        };
    let top = rect.y + (rect.h - i64::from(mask.height)) / 2;
    for (index, coverage) in mask.coverage.iter().enumerate() {
        let index = index as u32;
        blend_pixel(
            canvas,
            left + i64::from(index % mask.width),
            top + i64::from(index / mask.width),
            color,
            *coverage,
        );
    }
}

fn apply_vignette(img: &mut RgbaImage, strength: f32) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let cx = w / 2.0;
    let cy = h / 2.0;
    let max_d = (cx * cx + cy * cy).sqrt().max(1.0);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let dx = x as f32 - cx;
        let dy = y as f32 - cy;
        let d = (dx * dx + dy * dy).sqrt() / max_d;
        let factor = (1.0 - strength * 0.55 * (d * d)).clamp(0.25, 1.0);
        px[0] = (px[0] as f32 * factor) as u8;
        px[1] = (px[1] as f32 * factor) as u8;
        px[2] = (px[2] as f32 * factor) as u8;
    }
}

/// `#RRGGBB` ou `#RRGGBBAA`.
fn parse_hex_rgba(hex: &str) -> Option<Rgba<u8>> {
    let h = hex.trim().trim_start_matches('#');
    if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&h[index..index + 2], 16).ok();
    let alpha = if h.len() == 8 { channel(6)? } else { 255 };
    Some(Rgba([channel(0)?, channel(2)?, channel(4)?, alpha]))
}

fn format_tc(sec: f64) -> String {
    let mins = (sec / 60.0).floor() as u32;
    let rem = sec - mins as f64 * 60.0;
    format!("{mins:02}:{rem:04.1}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{
        CompositionTrack, ImageClip, TextClip, import_composition_asset_with_id_from_store,
    };

    fn write_solid_png(path: &Path, w: u32, h: u32, rgb: [u8; 3]) {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
        img.save(path).expect("save png");
    }

    #[test]
    fn preview_capture_single_frame_renders_real_asset_and_detects_visible_script_track() {
        let dir = std::env::temp_dir().join(format!("vs2_cap1_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("mkdir");
        let desktop_root = dir.join("app").join("desktop");
        fs::create_dir_all(&desktop_root).expect("mkdir desktop");
        let mut store = StudioStore::from_root(&desktop_root).expect("open store");
        let project = crate::storage::ProjectRegistryProjection {
            folder_id: "00000001".to_owned(),
            project_id: format!("projet-{}", uuid::Uuid::new_v4()),
            title: "Test Capture".to_owned(),
            draft_id: None,
            archived: false,
            link_status: Default::default(),
            observed_capcut_title: None,
            link_issue: None,
        };
        store
            .database
            .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
            .expect("ensure project");

        let mut comp = Composition::blank(&project.project_id, "Main");
        let png_path = dir.join("green.png");
        write_solid_png(&png_path, 200, 200, [0, 200, 0]);
        let asset_id = uuid::Uuid::new_v4().to_string();
        let asset = import_composition_asset_with_id_from_store(
            &store,
            &project.project_id,
            &comp.composition_id,
            &png_path,
            super::super::composition::CompositionAssetKind::Image,
            &asset_id,
        )
        .expect("import");
        let img_track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(asset);
        comp.image_clips.push(ImageClip {
            clip_id: "c1".into(),
            asset_id,
            track_id: img_track_id,
            start_us: 0,
            duration_us: 5_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        comp.tracks.push(CompositionTrack {
            track_id: "script-track".into(),
            name: "Script".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        comp.text_clips.push(TextClip {
            clip_id: "t1".into(),
            track_id: "script-track".into(),
            start_us: 0,
            duration_us: 5_000_000,
            text: "TEST SCRIPT".into(),
            font_size_px: 48.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 80.0,
            box_style: None,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
        });
        let saved = store.save_composition(&comp).expect("save");

        let out1 = dir.join("frame1.png");
        let rep1 = capture_composition_preview_from_store(
            &store,
            &PreviewCaptureOptions {
                project_id: project.project_id.clone(),
                composition_id: saved.composition_id.clone(),
                timecode_sec: Some(1.0),
                contact_sheet_count: None,
                width: Some(640),
                output_path: Some(out1.clone()),
                start_sec: None,
                end_sec: None,
            },
        )
        .expect("capture 1");
        assert!(out1.is_file() && rep1.byte_len > 0);
        assert_eq!(rep1.missing_asset_count, 0);
        assert_eq!(rep1.visible_script_text_overlay_frames, 1);
        let decoded = image::open(&out1).expect("open png").to_rgba8();
        let center = decoded.get_pixel(decoded.width() / 2, decoded.height() / 2);
        assert!(center[1] > 150 && center[0] < 50, "center={center:?}");

        let mut comp2 = saved;
        comp2.tracks.last_mut().expect("script").visible = false;
        let saved2 = store.save_composition(&comp2).expect("save 2");
        let out2 = dir.join("frame2.png");
        let rep2 = capture_composition_preview_from_store(
            &store,
            &PreviewCaptureOptions {
                project_id: project.project_id,
                composition_id: saved2.composition_id,
                timecode_sec: Some(1.0),
                contact_sheet_count: None,
                width: Some(640),
                output_path: Some(out2),
                start_sec: None,
                end_sec: None,
            },
        )
        .expect("capture 2");
        assert_eq!(rep2.visible_script_text_overlay_frames, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_capture_contact_sheet_renders_6_tiles_and_reports_missing_asset() {
        let dir = std::env::temp_dir().join(format!("vs2_cap6_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("mkdir");
        let desktop_root = dir.join("app").join("desktop");
        fs::create_dir_all(&desktop_root).expect("mkdir desktop");
        let mut store = StudioStore::from_root(&desktop_root).expect("open store");
        let project = crate::storage::ProjectRegistryProjection {
            folder_id: "00000001".to_owned(),
            project_id: format!("projet-{}", uuid::Uuid::new_v4()),
            title: "Test Sheet".to_owned(),
            draft_id: None,
            archived: false,
            link_status: Default::default(),
            observed_capcut_title: None,
            link_issue: None,
        };
        store
            .database
            .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
            .expect("ensure project");

        let mut comp = Composition::blank(&project.project_id, "Sheet");
        let p1 = dir.join("a.png");
        let p2 = dir.join("b.png");
        write_solid_png(&p1, 100, 100, [20, 120, 220]);
        write_solid_png(&p2, 100, 100, [220, 120, 20]);
        let id1 = uuid::Uuid::new_v4().to_string();
        let id2 = uuid::Uuid::new_v4().to_string();
        let a1 = import_composition_asset_with_id_from_store(
            &store,
            &project.project_id,
            &comp.composition_id,
            &p1,
            super::super::composition::CompositionAssetKind::Image,
            &id1,
        )
        .expect("a1");
        let a2 = import_composition_asset_with_id_from_store(
            &store,
            &project.project_id,
            &comp.composition_id,
            &p2,
            super::super::composition::CompositionAssetKind::Image,
            &id2,
        )
        .expect("a2");
        let _ = fs::remove_file(&a2.path);
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(a1);
        comp.assets.push(a2);
        comp.image_clips.push(ImageClip {
            clip_id: "c1".into(),
            asset_id: id1,
            track_id: track_id.clone(),
            start_us: 0,
            duration_us: 9_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        comp.image_clips.push(ImageClip {
            clip_id: "c2".into(),
            asset_id: id2,
            track_id,
            start_us: 9_000_000,
            duration_us: 9_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        let saved = store.save_composition(&comp).expect("save");

        let out = dir.join("sheet.png");
        let rep = capture_composition_preview_from_store(
            &store,
            &PreviewCaptureOptions {
                project_id: project.project_id,
                composition_id: saved.composition_id,
                timecode_sec: None,
                contact_sheet_count: Some(6),
                width: Some(1440),
                output_path: Some(out.clone()),
                start_sec: None,
                end_sec: None,
            },
        )
        .expect("sheet");
        assert_eq!(rep.frames.len(), 6);
        // 2 rangées de (vignette 264 px + bandeau 24 px) et 3 gouttières de 8 px.
        assert_eq!(rep.height, 600);
        assert!(rep.missing_asset_count >= 1);
        assert!(out.is_file() && rep.byte_len > 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn preview_capture_draws_white_text_and_bounds_timecodes_to_range() {
        let dir = std::env::temp_dir().join(format!("vs3_text_{}", uuid::Uuid::new_v4()));
        let desktop_root = dir.join("app").join("desktop");
        fs::create_dir_all(&desktop_root).expect("mkdir desktop");
        let mut store = StudioStore::from_root(&desktop_root).expect("open store");
        let project = crate::storage::ProjectRegistryProjection {
            folder_id: "00000001".to_owned(),
            project_id: format!("projet-{}", uuid::Uuid::new_v4()),
            title: "Test Texte".to_owned(),
            draft_id: None,
            archived: false,
            link_status: Default::default(),
            observed_capcut_title: None,
            link_issue: None,
        };
        store
            .database
            .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
            .expect("ensure project");

        let mut comp = Composition::blank(&project.project_id, "Texte");
        comp.text_clips.push(TextClip {
            clip_id: "t1".into(),
            track_id: comp.tracks[0].track_id.clone(),
            start_us: 0,
            duration_us: 60_000_000,
            text: "BLANC SUR NOIR\nDEUX LIGNES".into(),
            font_size_px: 96.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            box_style: Some(crate::editing_studio::TextClipBoxStyle {
                width_percent: Some(100.0),
                height_percent: Some(100.0),
                background_color_hex: Some("#000000".into()),
                ..Default::default()
            }),
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: true,
        });
        let saved = store.save_composition(&comp).expect("save");

        let out = dir.join("text.png");
        let mut options = PreviewCaptureOptions {
            project_id: project.project_id,
            composition_id: saved.composition_id,
            timecode_sec: None,
            contact_sheet_count: None,
            width: Some(640),
            output_path: Some(out.clone()),
            start_sec: None,
            end_sec: None,
        };
        capture_composition_preview_from_store(&store, &options).expect("capture");
        let decoded = image::open(&out).expect("open png").to_rgba8();
        let bright = decoded.pixels().filter(|p| p[0] > 200 && p[1] > 200).count();
        assert!(bright > 200, "texte absent : {bright} pixels clairs");

        options.contact_sheet_count = Some(4);
        options.start_sec = Some(10.0);
        options.end_sec = Some(30.0);
        let report = capture_composition_preview_from_store(&store, &options).expect("sheet");
        let times: Vec<f64> = report.frames.iter().map(|f| f.timecode_sec).collect();
        assert_eq!(times.len(), 4);
        assert_eq!(times[0], 10.0);
        assert!(times.iter().all(|t| (10.0..30.0).contains(t)), "{times:?}");

        options.start_sec = Some(30.0);
        assert!(capture_composition_preview_from_store(&store, &options).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_capture_decodes_real_video_frame_instead_of_placeholder() {
        let dir = std::env::temp_dir().join(format!("ls4c_cap_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("mkdir");
        let mp4 = dir.join("vert.mp4");
        let made = crate::system_command::background_command(
            super::super::motion_craft::local_ffmpeg_exe(),
        )
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("color=c=0x00D040:s=160x90:d=1")
        .args(["-pix_fmt", "yuv420p"])
        .arg(&mp4)
        .output()
        .expect("ffmpeg");
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );
        let broken = dir.join("illisible.mp4");
        fs::write(&broken, b"pas une video").expect("write");

        let capture = |path: &Path, tc_us: i64, source_in_us: i64| {
            let mut comp = Composition::blank("proj_ls4c_cap", "Capture");
            comp.assets.push(
                serde_json::from_value(serde_json::json!({
                    "asset_id": "a1", "kind": "video", "name": "vert.mp4", "path": path,
                    "sha256": "", "duration_us": 1_000_000
                }))
                .expect("asset"),
            );
            comp.video_clips.push(super::super::composition::VideoClip {
                clip_id: "v1".into(),
                asset_id: "a1".into(),
                track_id: comp.tracks[0].track_id.clone(),
                start_us: 0,
                duration_us: 1_000_000,
                source_in_us,
            });
            render_frame_at(&comp, tc_us, 320, 180, &HashMap::new())
        };

        // Milieu du clip, puis toute dernière fraction de seconde (repli de 0,15 s).
        for (tc_us, source_in_us) in [(400_000, 0), (500_000, 499_000)] {
            let (img, info) = capture(&mp4, tc_us, source_in_us);
            assert_eq!(info.decoded_video_clip_ids, vec!["v1"]);
            assert!(info.placeholder_video_clip_ids.is_empty());
            assert!(info.missing_asset_paths.is_empty());
            let [r, g, b, _] = img.get_pixel(160, 90).0.map(i32::from);
            assert!(g > r + 80 && g > b + 80, "pixel central : {r},{g},{b}");
        }

        let (_, info) = capture(&broken, 400_000, 0);
        assert_eq!(info.placeholder_video_clip_ids, vec!["v1"]);
        assert!(info.missing_asset_paths.is_empty());

        let missing = dir.join("absent.mp4");
        let (_, info) = capture(&missing, 400_000, 0);
        assert_eq!(info.missing_asset_paths, vec![missing.to_string_lossy()]);
        assert!(info.decoded_video_clip_ids.is_empty());
        assert!(info.placeholder_video_clip_ids.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
