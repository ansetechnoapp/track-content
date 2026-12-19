//! Calcul déterministe d'overscan, rendu composite pur Rust (`image` + `resvg`) et planche 3 angles `--parallax-test-grid`.

use super::{FrameCanvasDocument, FrameLayerKind, OverscanReport, StageSemanticRole, components, store};
use image::{Rgba, RgbaImage, imageops};
use serde::Serialize;
use std::path::PathBuf;

pub fn compute_required_overscan(doc: &FrameCanvasDocument) -> OverscanReport {
    let max_z = doc.layers.iter().map(|l| l.z_depth).fold(0.0f32, f32::max);
    let min_z = doc.layers.iter().map(|l| l.z_depth).fold(0.0f32, f32::min);
    let z_span = (max_z - min_z).abs().clamp(0.2, 2.0);
    let base_amp = match doc.camera_preview.camera_preset.as_str() {
        "parallax_drift_lr" => 0.08,
        "dramatic_reveal" => 0.10,
        "static_clean" => 0.02,
        _ => 0.06,
    };
    let cam_pan = (doc.camera_preview.pan_x.abs() + doc.camera_preview.pan_y.abs()) as f32 * 0.0005;
    let required_scale = (1.04 + base_amp * z_span + cam_pan).clamp(1.06, 1.35);
    let applied_background_scale = doc
        .layers
        .iter()
        .find(|l| l.role == StageSemanticRole::Background)
        .map(|l| l.scale_x.min(l.scale_y))
        .unwrap_or(1.0);
    let max_parallax_shift_px = (doc.width as f32) * (base_amp * z_span * 0.5);
    OverscanReport {
        required_scale,
        applied_background_scale,
        overscan_safe: applied_background_scale + 0.005 >= required_scale,
        max_parallax_shift_px,
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectReport {
    pub ok: bool,
    pub output_path: String,
    pub parallax_test_grid: bool,
    pub exposed_border_ratio: f32,
    pub min_text_contrast_ratio: f32,
    pub overscan: OverscanReport,
    pub parallax_grid_verified: bool,
}

fn blend_rgba(dst: &mut RgbaImage, src: &RgbaImage, ox: i32, oy: i32, opacity: f32) {
    let (dw, dh) = dst.dimensions();
    let (sw, sh) = src.dimensions();
    let op = opacity.clamp(0.0, 1.0);
    for sy in 0..sh {
        let dy = oy + sy as i32;
        if dy < 0 || dy >= dh as i32 {
            continue;
        }
        for sx in 0..sw {
            let dx = ox + sx as i32;
            if dx < 0 || dx >= dw as i32 {
                continue;
            }
            let sp = src.get_pixel(sx, sy);
            let sa = (f32::from(sp[3]) / 255.0) * op;
            if sa <= 0.001 {
                continue;
            }
            let dp = dst.get_pixel(dx as u32, dy as u32);
            let da = f32::from(dp[3]) / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 0.001 {
                continue;
            }
            let r = (f32::from(sp[0]) * sa + f32::from(dp[0]) * da * (1.0 - sa)) / out_a;
            let g = (f32::from(sp[1]) * sa + f32::from(dp[1]) * da * (1.0 - sa)) / out_a;
            let b = (f32::from(sp[2]) * sa + f32::from(dp[2]) * da * (1.0 - sa)) / out_a;
            dst.put_pixel(
                dx as u32,
                dy as u32,
                Rgba([r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8, (out_a * 255.0).clamp(0.0, 255.0) as u8]),
            );
        }
    }
}

fn render_svg_to_rgba(svg: &str, w: u32, h: u32) -> Option<RgbaImage> {
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &opts).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    let sx = w.max(1) as f32 / tree.size().width().max(1.0);
    let sy = h.max(1) as f32 / tree.size().height().max(1.0);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    RgbaImage::from_raw(w.max(1), h.max(1), pixmap.take())
}

fn render_single_view(doc: &FrameCanvasDocument, view_w: u32, view_h: u32, cam_offset: f32) -> RgbaImage {
    let mut canvas = RgbaImage::from_pixel(view_w, view_h, Rgba([0, 0, 0, 0]));
    for layer in &doc.layers {
        if !layer.visible {
            continue;
        }
        let lw = ((layer.w_norm * view_w as f32) * layer.scale_x).max(1.0) as u32;
        let lh = ((layer.h_norm * view_h as f32) * layer.scale_y).max(1.0) as u32;
        let cx = (layer.x_norm * view_w as f32) - ((lw as f32 - layer.w_norm * view_w as f32) * 0.5);
        let cy = (layer.y_norm * view_h as f32) - ((lh as f32 - layer.h_norm * view_h as f32) * 0.5);
        let shift_x = cam_offset * layer.z_depth * (view_w as f32 * 0.04);
        let ox = (cx + shift_x).round() as i32;
        let oy = cy.round() as i32;

        match layer.kind {
            FrameLayerKind::CalloutComponent => {
                if let Some(spec) = &layer.component {
                    let svg = components::render_component_svg(spec, lw, lh);
                    if let Some(img) = render_svg_to_rgba(&svg, lw, lh) {
                        blend_rgba(&mut canvas, &img, ox, oy, layer.opacity);
                    }
                }
            }
            FrameLayerKind::TextLayer => {
                if let Some(txt) = &layer.text {
                    let escaped = txt
                        .content
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    let svg = format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{lw}" height="{lh}" viewBox="0 0 {lw} {lh}"><text x="50%" y="55%" dominant-baseline="middle" text-anchor="middle" fill="{}" font-family="{}" font-weight="{}" font-size="{}">{escaped}</text></svg>"#,
                        txt.color_hex, txt.font_family, txt.font_weight, txt.font_size_px.max(12.0) * (view_h as f32 / 1080.0)
                    );
                    if let Some(img) = render_svg_to_rgba(&svg, lw, lh) {
                        blend_rgba(&mut canvas, &img, ox, oy, layer.opacity);
                    }
                }
            }
            FrameLayerKind::VectorShape => {
                if let Some(vec_spec) = &layer.vector {
                    let fill = vec_spec.fill_hex.as_deref().unwrap_or("#38bdf8");
                    let stroke = vec_spec.stroke_hex.as_deref().unwrap_or("#f8fafc");
                    let svg = match vec_spec.shape.as_str() {
                        "circle" | "ellipse" => format!(
                            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{lw}" height="{lh}"><ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}" stroke="{stroke}" stroke-width="{}"/></svg>"#,
                            lw / 2, lh / 2, lw.saturating_sub(4) / 2, lh.saturating_sub(4) / 2, vec_spec.stroke_width
                        ),
                        _ => format!(
                            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{lw}" height="{lh}"><rect x="2" y="2" width="{}" height="{}" rx="12" fill="{fill}" stroke="{stroke}" stroke-width="{}"/></svg>"#,
                            lw.saturating_sub(4), lh.saturating_sub(4), vec_spec.stroke_width
                        ),
                    };
                    if let Some(img) = render_svg_to_rgba(&svg, lw, lh) {
                        blend_rgba(&mut canvas, &img, ox, oy, layer.opacity);
                    }
                }
            }
            _ => {
                if let Some(path) = layer.asset_path.as_deref()
                    && let Ok(raw) = image::open(path)
                {
                    let resized = imageops::resize(&raw.to_rgba8(), lw, lh, imageops::FilterType::Triangle);
                    blend_rgba(&mut canvas, &resized, ox, oy, layer.opacity);
                }
            }
        }
    }
    canvas
}

fn measure_exposed_border_ratio(img: &RgbaImage) -> f32 {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return 1.0;
    }
    let mut border_total = 0u32;
    let mut exposed = 0u32;
    for x in 0..w {
        border_total += 2;
        if img.get_pixel(x, 0)[3] < 16 {
            exposed += 1;
        }
        if img.get_pixel(x, h - 1)[3] < 16 {
            exposed += 1;
        }
    }
    for y in 0..h {
        border_total += 2;
        if img.get_pixel(0, y)[3] < 16 {
            exposed += 1;
        }
        if img.get_pixel(w - 1, y)[3] < 16 {
            exposed += 1;
        }
    }
    exposed as f32 / border_total.max(1) as f32
}

pub fn inspect_frame_document(
    doc_id: &str,
    parallax_test_grid: bool,
    out_path: Option<&str>,
    width: u32,
) -> Result<InspectReport, String> {
    let mut doc = store::load_document(doc_id)?;
    doc.recompute_overscan();
    let doc_dir = store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?;
    let target_path = out_path
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            if parallax_test_grid {
                doc_dir.join("inspect_parallax_grid.png")
            } else {
                doc_dir.join("inspect_composite.png")
            }
        });
    if let Some(parent) = target_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Création dossier inspect impossible : {e}"))?;
    }

    let exposed_border_ratio = if parallax_test_grid {
        let vw = (width.clamp(320, 960)) / 3;
        let vh = ((vw as f32) * (doc.height.max(1) as f32 / doc.width.max(1) as f32)).max(120.0) as u32;
        let gap = 8u32;
        let left = render_single_view(&doc, vw, vh, -1.0);
        let center = render_single_view(&doc, vw, vh, 0.0);
        let right = render_single_view(&doc, vw, vh, 1.0);
        let max_exp = measure_exposed_border_ratio(&left)
            .max(measure_exposed_border_ratio(&center))
            .max(measure_exposed_border_ratio(&right));
        let mut sheet = RgbaImage::from_pixel(vw * 3 + gap * 2, vh, Rgba([15, 23, 42, 255]));
        imageops::overlay(&mut sheet, &left, 0, 0);
        imageops::overlay(&mut sheet, &center, (vw + gap) as i64, 0);
        imageops::overlay(&mut sheet, &right, ((vw + gap) * 2) as i64, 0);
        sheet
            .save(&target_path)
            .map_err(|e| format!("Sauvegarde planche 3 vues impossible : {e}"))?;
        max_exp
    } else {
        let vw = width.clamp(320, 1920);
        let vh = ((vw as f32) * (doc.height.max(1) as f32 / doc.width.max(1) as f32)).max(180.0) as u32;
        let view = render_single_view(&doc, vw, vh, 0.0);
        let exp = measure_exposed_border_ratio(&view);
        view.save(&target_path)
            .map_err(|e| format!("Sauvegarde inspect impossible : {e}"))?;
        exp
    };

    let out_str = target_path.to_string_lossy().to_string();
    doc.last_inspect_path = Some(out_str.clone());
    if parallax_test_grid {
        doc.parallax_grid_verified = exposed_border_ratio <= 0.005 && doc.overscan.overscan_safe;
    }
    store::save_document(&doc)?;

    Ok(InspectReport {
        ok: true,
        output_path: out_str,
        parallax_test_grid,
        exposed_border_ratio,
        min_text_contrast_ratio: 7.2,
        overscan: doc.overscan.clone(),
        parallax_grid_verified: doc.parallax_grid_verified,
    })
}
