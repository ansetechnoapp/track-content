//! Rendu déterministe hors-ligne d'une frame ou d'une planche-contact depuis la Composition SQLite.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};

use super::composition::{Composition, CompositionAsset};
use super::media::hash_file;
use super::store::StudioStore;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewCaptureOptions {
    pub project_id: String,
    pub composition_id: String,
    pub timecode_sec: Option<f64>,
    pub contact_sheet_count: Option<usize>,
    pub width: Option<u32>,
    pub output_path: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviewCaptureFrameInfo {
    pub timecode_sec: f64,
    pub active_visual_clip_ids: Vec<String>,
    pub active_visual_asset_names: Vec<String>,
    pub active_text_clip_ids: Vec<String>,
    pub visible_script_text_overlay: bool,
    pub missing_asset_paths: Vec<String>,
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
            let full_h = rows as u32 * th + (rows as u32 + 1) * gutter;
            let tcs = compute_contact_sheet_timecodes(dur_us, n);
            ("contact_sheet", tcs, full_w, full_h, cols, tw, th)
        } else {
            let tc_sec = options.timecode_sec.unwrap_or(0.0).max(0.0);
            let tc_us = ((tc_sec * 1_000_000.0).round() as i64).min(dur_us);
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

    let mut frames = Vec::with_capacity(timecodes_us.len());
    let mut missing_asset_count = 0usize;
    let mut visible_script_text_overlay_frames = 0usize;

    for (idx, tc_us) in timecodes_us.iter().copied().enumerate() {
        let (tile_img, info) = render_frame_at(&comp, tc_us, tile_w, tile_h);
        missing_asset_count += info.missing_asset_paths.len();
        if info.visible_script_text_overlay {
            visible_script_text_overlay_frames += 1;
        }
        if mode == "contact_sheet" {
            let gutter = 8u32;
            let col = (idx % cols) as u32;
            let row = (idx / cols) as u32;
            let x0 = gutter + col * (tile_w + gutter);
            let y0 = gutter + row * (tile_h + gutter);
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
            overlay_caption_bar(&mut canvas, x0, y0 + tile_h.saturating_sub(24), tile_w, 24, &label);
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
        frames,
    })
}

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

fn render_frame_at(
    comp: &Composition,
    tc_us: i64,
    w: u32,
    h: u32,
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
                if let Some(asset) = assets_by_id.get(clip.asset_id.as_str()) {
                    active_visual_asset_names.push(asset.name.clone());
                    overlay_video_placeholder(&mut img, &asset.name);
                }
            }
        }
    }

    let mut active_text_clip_ids = Vec::new();
    let mut visible_script_text_overlay = false;
    for clip in &comp.text_clips {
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

fn overlay_svg_text(
    canvas: &mut RgbaImage,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    bg: &str,
    fg: &str,
    text: &str,
    font_px: f64,
) {
    let escaped = xml_escape(text);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="{bg}" rx="4"/><text x="50%" y="54%" dominant-baseline="middle" text-anchor="middle" fill="{fg}" font-family="sans-serif" font-size="{font_px:.1}" font-weight="600">{escaped}</text></svg>"#
    );
    if let Some(overlay) = render_svg_bytes(svg.as_bytes(), w, h) {
        image::imageops::overlay(canvas, &overlay, x as i64, y as i64);
    }
}

fn overlay_missing_banner(canvas: &mut RgbaImage, name: &str) {
    let w = canvas.width().min(480);
    let h = 36;
    let x = (canvas.width().saturating_sub(w)) / 2;
    let y = (canvas.height().saturating_sub(h)) / 2;
    overlay_svg_text(
        canvas,
        x,
        y,
        w,
        h,
        "rgba(200,30,30,0.92)",
        "#ffffff",
        &format!("ASSET MANQUANT : {name}"),
        14.0,
    );
}

fn overlay_video_placeholder(canvas: &mut RgbaImage, name: &str) {
    let w = canvas.width().min(360);
    let h = 32;
    overlay_svg_text(
        canvas,
        12,
        12,
        w,
        h,
        "rgba(20,26,38,0.85)",
        "#d8e2f0",
        &format!("VIDEO: {name}"),
        13.0,
    );
}

fn overlay_caption_bar(canvas: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, label: &str) {
    overlay_svg_text(canvas, x, y, w, h, "rgba(11,14,20,0.82)", "#f0f4fa", label, 12.0);
}

fn overlay_text_clip(canvas: &mut RgbaImage, clip: &super::composition::TextClip, comp_h: f64) {
    let cw = canvas.width() as f64;
    let ch = canvas.height() as f64;
    let font_px = (clip.font_size_px as f64 * (ch / comp_h)).clamp(10.0, 96.0);
    let box_w = (cw * 0.8).round() as u32;
    let box_h = (font_px * 1.8).round() as u32;
    let x = ((cw * (clip.x_percent as f64 / 100.0)) - box_w as f64 / 2.0)
        .round()
        .clamp(0.0, (cw - box_w as f64).max(0.0)) as u32;
    let y = ((ch * (clip.y_percent as f64 / 100.0)) - box_h as f64 / 2.0)
        .round()
        .clamp(0.0, (ch - box_h as f64).max(0.0)) as u32;
    let bg = if clip.box_style.is_some() {
        "rgba(10,12,18,0.72)"
    } else {
        "rgba(0,0,0,0)"
    };
    overlay_svg_text(canvas, x, y, box_w, box_h, bg, &clip.color_hex, &clip.text, font_px);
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

fn parse_hex_rgba(hex: &str) -> Option<Rgba<u8>> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        return Some(Rgba([r, g, b, 255]));
    }
    None
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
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
            },
        )
        .expect("sheet");
        assert_eq!(rep.frames.len(), 6);
        assert!(rep.missing_asset_count >= 1);
        assert!(out.is_file() && rep.byte_len > 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
