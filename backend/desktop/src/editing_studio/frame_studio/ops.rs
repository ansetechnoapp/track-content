//! Opérations chirurgicales sur `FrameCanvasDocument` : `open_frame_document_at` & `apply_frame_patch`.

use super::{
    FRAME_CANVAS_SCHEMA_VERSION, FrameCameraPreview, FrameCanvasDocument, FrameComponentSpec,
    FrameLayer, FrameLayerGrade, FrameLayerKind, FrameTextSpec, FrameVectorSpec, OverscanReport,
    StageSemanticRole, decompose, new_doc_id, new_layer_id, now_ms, parse_hex_rgba, store,
};
use base64::Engine;
use image::Rgba;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenFrameRequest {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub composition_id: String,
    #[serde(default)]
    pub timecode_sec: f64,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

pub fn open_frame_document_at(req: &OpenFrameRequest) -> Result<FrameCanvasDocument, String> {
    let doc_id = new_doc_id();
    let project_id = if req.project_id.trim().is_empty() {
        "default".to_owned()
    } else {
        req.project_id.trim().to_owned()
    };
    let composition_id = if req.composition_id.trim().is_empty() {
        "main".to_owned()
    } else {
        req.composition_id.trim().to_owned()
    };
    let timecode_us = (req.timecode_sec.max(0.0) * 1_000_000.0).round() as i64;
    let doc_dir = store::frame_doc_media_dir(&project_id, &doc_id)?;
    let frame_dest = doc_dir.join("source_frame.png");

    let (width, height) = if let Some(src) = req.source_path.as_deref().filter(|s| !s.trim().is_empty()) {
        let p = Path::new(src);
        if !p.is_file() {
            return Err(format!("Image source introuvable : {src}"));
        }
        // Le format vient du contenu, pas de l'extension : `source_frame.png` est toujours un vrai PNG.
        let img = image::ImageReader::open(p)
            .and_then(|reader| reader.with_guessed_format())
            .map_err(|e| format!("Lecture image source impossible : {e}"))?
            .decode()
            .map_err(|e| format!("Image source illisible (PNG, JPEG, WebP ou BMP attendu) : {e}"))?
            .to_rgba8();
        img.save(&frame_dest).map_err(|e| format!("Écriture frame source impossible : {e}"))?;
        img.dimensions()
    } else if let Some(dims) = capture_real_frame_from_store(&project_id, &composition_id, timecode_us, &frame_dest) {
        dims
    } else {
        // Dernier recours : canevas sombre 1280×720 si aucune composition n'existe.
        let img = image::RgbaImage::from_pixel(1280, 720, Rgba([15, 23, 42, 255]));
        img.save(&frame_dest).map_err(|e| format!("Création frame initiale impossible : {e}"))?;
        (1280, 720)
    };

    let now = now_ms();
    let source_str = frame_dest.to_string_lossy().to_string();
    let mut doc = FrameCanvasDocument {
        schema_version: FRAME_CANVAS_SCHEMA_VERSION.to_owned(),
        doc_id,
        project_id,
        composition_id,
        timecode_us,
        width,
        height,
        title: req
            .title
            .clone()
            .unwrap_or_else(|| format!("Instant t = {:.1}s", req.timecode_sec.max(0.0))),
        source_frame_path: source_str.clone(),
        clean_plate_path: None,
        flow_handoff_path: None,
        vision_analysis_summary: None,
        strategy_used: "native_rust".to_owned(),
        layers: vec![FrameLayer {
            layer_id: "layer_base".to_owned(),
            name: "Image de base".to_owned(),
            kind: FrameLayerKind::BackgroundCleanPlate,
            role: StageSemanticRole::Background,
            z_depth: -0.65,
            visible: true,
            locked: false,
            opacity: 1.0,
            blend_mode: "normal".to_owned(),
            clip_to_below: false,
            behind_characters: true,
            x_norm: 0.0,
            y_norm: 0.0,
            w_norm: 1.0,
            h_norm: 1.0,
            scale_x: 1.08,
            scale_y: 1.08,
            rotation_deg: 0.0,
            asset_path: Some(source_str),
            mask_path: None,
            text: None,
            vector: None,
            component: None,
            grade: FrameLayerGrade::default(),
        }],
        camera_preview: FrameCameraPreview::default(),
        overscan: OverscanReport::default(),
        parallax_grid_verified: false,
        last_inspect_path: None,
        materialized_clip_ids: Vec::new(),
        materialized_subproject_id: None,
        revision: 1,
        created_at_ms: now,
        updated_at_ms: now,
    };
    doc.recompute_overscan();
    store::save_document(&doc)?;
    Ok(doc)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FramePatchRequest {
    pub doc_id: String,
    #[serde(default)]
    pub dry_run: bool,
    pub ops: Vec<FramePatchOp>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FramePatchOp {
    AddLayer {
        layer: Box<FrameLayer>,
        #[serde(default)]
        placement: Option<String>,
        #[serde(default)]
        safe_margin_pct: Option<f32>,
    },
    UpdateLayer {
        layer_id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        visible: Option<bool>,
        #[serde(default)]
        locked: Option<bool>,
        #[serde(default)]
        opacity: Option<f32>,
        #[serde(default)]
        z_depth: Option<f32>,
        #[serde(default)]
        blend_mode: Option<String>,
        #[serde(default)]
        clip_to_below: Option<bool>,
        #[serde(default)]
        behind_characters: Option<bool>,
        #[serde(default)]
        x_norm: Option<f32>,
        #[serde(default)]
        y_norm: Option<f32>,
        #[serde(default)]
        w_norm: Option<f32>,
        #[serde(default)]
        h_norm: Option<f32>,
        #[serde(default)]
        scale_x: Option<f32>,
        #[serde(default)]
        scale_y: Option<f32>,
        #[serde(default)]
        rotation_deg: Option<f32>,
        #[serde(default)]
        text: Option<Box<FrameTextSpec>>,
        #[serde(default)]
        vector: Option<Box<FrameVectorSpec>>,
        #[serde(default)]
        component: Option<Box<FrameComponentSpec>>,
    },
    RemoveLayer {
        layer_id: String,
    },
    ReorderLayers {
        ordered_layer_ids: Vec<String>,
    },
    ChromaCutoutLayer {
        layer_id: String,
        chroma_hex: String,
        #[serde(default = "default_tol")]
        tolerance: f32,
    },
    RemoveZoneInpaint {
        layer_id: String,
        #[serde(default)]
        boxes_norm: Vec<[f32; 4]>,
        #[serde(default)]
        mask_png_base64: Option<String>,
        #[serde(default = "default_dilate")]
        dilate_px: u32,
    },
    SetCameraPreview {
        camera: FrameCameraPreview,
    },
    ApplyNicheTokens {
        accent_hex: String,
        surface_hex: String,
        text_hex: String,
    },
}

fn default_tol() -> f32 {
    48.0
}
fn default_dilate() -> u32 {
    4
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FramePatchResult {
    pub ok: bool,
    pub dry_run: bool,
    pub applied_ops: usize,
    pub document: FrameCanvasDocument,
}

fn apply_semantic_placement(layer: &mut FrameLayer, placement: &str, margin_pct: f32) {
    let m = (margin_pct / 100.0).clamp(0.02, 0.25);
    match placement {
        "behind_subject" => {
            layer.behind_characters = true;
            layer.z_depth = 0.20;
            layer.x_norm = 0.12;
            layer.y_norm = 0.16;
            layer.w_norm = 0.76;
            layer.h_norm = 0.24;
        }
        "in_front_of_subject" => {
            layer.behind_characters = false;
            layer.z_depth = 0.80;
        }
        "top_left_safe" => {
            layer.x_norm = m;
            layer.y_norm = m;
        }
        "top_right_safe" => {
            layer.x_norm = (1.0 - layer.w_norm - m).max(0.0);
            layer.y_norm = m;
        }
        "bottom_left_safe" => {
            layer.x_norm = m;
            layer.y_norm = (1.0 - layer.h_norm - m).max(0.0);
        }
        "bottom_right_safe" => {
            layer.x_norm = (1.0 - layer.w_norm - m).max(0.0);
            layer.y_norm = (1.0 - layer.h_norm - m).max(0.0);
        }
        "centered" => {
            layer.x_norm = ((1.0 - layer.w_norm) * 0.5).max(0.0);
            layer.y_norm = ((1.0 - layer.h_norm) * 0.5).max(0.0);
        }
        _ => {}
    }
}

pub fn apply_frame_patch(req: &FramePatchRequest) -> Result<FramePatchResult, String> {
    let mut doc = store::load_document(&req.doc_id)?;
    let doc_dir = store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?;
    let mut applied = 0usize;

    for op in &req.ops {
        match op {
            FramePatchOp::AddLayer {
                layer,
                placement,
                safe_margin_pct,
            } => {
                let mut l = (**layer).clone();
                if l.layer_id.trim().is_empty() {
                    l.layer_id = new_layer_id("lyr");
                }
                if let Some(p) = placement.as_deref() {
                    apply_semantic_placement(&mut l, p, safe_margin_pct.unwrap_or(6.0));
                }
                if l.behind_characters {
                    if let Some(subj_idx) = doc
                        .layers
                        .iter()
                        .position(|x| x.role == StageSemanticRole::Character)
                    {
                        doc.layers.insert(subj_idx, l);
                    } else {
                        doc.layers.push(l);
                    }
                } else {
                    doc.layers.push(l);
                }
                applied += 1;
            }
            FramePatchOp::UpdateLayer {
                layer_id,
                name,
                visible,
                locked,
                opacity,
                z_depth,
                blend_mode,
                clip_to_below,
                behind_characters,
                x_norm,
                y_norm,
                w_norm,
                h_norm,
                scale_x,
                scale_y,
                rotation_deg,
                text,
                vector,
                component,
            } => {
                let target = doc
                    .layers
                    .iter_mut()
                    .find(|l| l.layer_id == *layer_id)
                    .ok_or_else(|| format!("Calque introuvable : {layer_id}"))?;
                if let Some(v) = name {
                    target.name = v.clone();
                }
                if let Some(v) = visible {
                    target.visible = *v;
                }
                if let Some(v) = locked {
                    target.locked = *v;
                }
                if let Some(v) = opacity {
                    target.opacity = v.clamp(0.0, 1.0);
                }
                if let Some(v) = z_depth {
                    target.z_depth = v.clamp(-1.0, 1.0);
                }
                if let Some(v) = blend_mode {
                    target.blend_mode = v.clone();
                }
                if let Some(v) = clip_to_below {
                    target.clip_to_below = *v;
                }
                if let Some(v) = behind_characters {
                    target.behind_characters = *v;
                }
                if let Some(v) = x_norm {
                    target.x_norm = *v;
                }
                if let Some(v) = y_norm {
                    target.y_norm = *v;
                }
                if let Some(v) = w_norm {
                    target.w_norm = v.max(0.01);
                }
                if let Some(v) = h_norm {
                    target.h_norm = v.max(0.01);
                }
                if let Some(v) = scale_x {
                    target.scale_x = v.max(0.05);
                }
                if let Some(v) = scale_y {
                    target.scale_y = v.max(0.05);
                }
                if let Some(v) = rotation_deg {
                    target.rotation_deg = *v;
                }
                if let Some(v) = text {
                    target.text = Some((**v).clone());
                }
                if let Some(v) = vector {
                    target.vector = Some((**v).clone());
                }
                if let Some(v) = component {
                    target.component = Some((**v).clone());
                }
                applied += 1;
            }
            FramePatchOp::RemoveLayer { layer_id } => {
                doc.layers.retain(|l| l.layer_id != *layer_id);
                applied += 1;
            }
            FramePatchOp::ReorderLayers { ordered_layer_ids } => {
                let mut reordered = Vec::with_capacity(doc.layers.len());
                for id in ordered_layer_ids {
                    if let Some(pos) = doc.layers.iter().position(|l| l.layer_id == *id) {
                        reordered.push(doc.layers.remove(pos));
                    }
                }
                reordered.append(&mut doc.layers);
                doc.layers = reordered;
                applied += 1;
            }
            FramePatchOp::ChromaCutoutLayer {
                layer_id,
                chroma_hex,
                tolerance,
            } => {
                let target = doc
                    .layers
                    .iter_mut()
                    .find(|l| l.layer_id == *layer_id)
                    .ok_or_else(|| format!("Calque introuvable : {layer_id}"))?;
                let src_path = target
                    .asset_path
                    .clone()
                    .unwrap_or_else(|| doc.source_frame_path.clone());
                if !req.dry_run {
                    let mut img = image::open(&src_path)
                        .map_err(|e| format!("Lecture image chroma impossible : {e}"))?
                        .to_rgba8();
                    let key = parse_hex_rgba(chroma_hex);
                    let tol = tolerance.max(1.0);
                    for p in img.pixels_mut() {
                        let dr = f32::from(p[0]) - f32::from(key[0]);
                        let dg = f32::from(p[1]) - f32::from(key[1]);
                        let db = f32::from(p[2]) - f32::from(key[2]);
                        if (dr * dr + dg * dg + db * db).sqrt() <= tol {
                            *p = Rgba([0, 0, 0, 0]);
                        }
                    }
                    let out = doc_dir.join(format!("layer_{}_chroma_v{}.png", layer_id, doc.revision + 1));
                    img.save(&out).map_err(|e| format!("Sauvegarde chroma impossible : {e}"))?;
                    target.asset_path = Some(out.to_string_lossy().to_string());
                }
                applied += 1;
            }
            FramePatchOp::RemoveZoneInpaint {
                layer_id,
                boxes_norm,
                mask_png_base64,
                dilate_px,
            } => {
                let target = doc
                    .layers
                    .iter_mut()
                    .find(|l| l.layer_id == *layer_id)
                    .ok_or_else(|| format!("Calque introuvable : {layer_id}"))?;
                let src_path = target
                    .asset_path
                    .clone()
                    .unwrap_or_else(|| doc.source_frame_path.clone());
                if !req.dry_run {
                    let img = image::open(&src_path)
                        .map_err(|e| format!("Lecture image inpaint impossible : {e}"))?
                        .to_rgba8();
                    let (w, h) = img.dimensions();
                    let mut mask = vec![false; (w as usize) * (h as usize)];
                    for [bx, by, bw, bh] in boxes_norm {
                        let x0 = (bx.clamp(0.0, 1.0) * w as f32) as u32;
                        let y0 = (by.clamp(0.0, 1.0) * h as f32) as u32;
                        let x1 = ((bx + bw).clamp(0.0, 1.0) * w as f32).min(w as f32) as u32;
                        let y1 = ((by + bh).clamp(0.0, 1.0) * h as f32).min(h as f32) as u32;
                        for y in y0..y1 {
                            for x in x0..x1 {
                                mask[(y * w + x) as usize] = true;
                            }
                        }
                    }
                    if let Some(b64) = mask_png_base64.as_deref().filter(|s| !s.trim().is_empty()) {
                        let clean_b64 = b64.split(',').next_back().unwrap_or(b64);
                        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(clean_b64)
                            && let Ok(mask_img) = image::load_from_memory(&bytes)
                        {
                            let resized = mask_img.to_luma8();
                            let (mw, mh) = resized.dimensions();
                            for y in 0..h {
                                let my = ((y as f32 / h.max(1) as f32) * mh as f32) as u32;
                                for x in 0..w {
                                    let mx = ((x as f32 / w.max(1) as f32) * mw as f32) as u32;
                                    if resized.get_pixel(mx.min(mw.saturating_sub(1)), my.min(mh.saturating_sub(1)))[0] > 32 {
                                        mask[(y * w + x) as usize] = true;
                                    }
                                }
                            }
                        }
                    }
                    let cleaned = decompose::inpaint_zone_native_rust(&img, &mask, *dilate_px, 6);
                    let out = doc_dir.join(format!("layer_{}_clean_v{}.png", layer_id, doc.revision + 1));
                    cleaned.save(&out).map_err(|e| format!("Sauvegarde inpaint impossible : {e}"))?;
                    target.asset_path = Some(out.to_string_lossy().to_string());
                }
                applied += 1;
            }
            FramePatchOp::SetCameraPreview { camera } => {
                doc.camera_preview = camera.clone();
                applied += 1;
            }
            FramePatchOp::ApplyNicheTokens {
                accent_hex,
                surface_hex,
                text_hex,
            } => {
                for l in &mut doc.layers {
                    if let Some(comp) = &mut l.component {
                        comp.accent_hex = Some(accent_hex.clone());
                        comp.surface_hex = Some(surface_hex.clone());
                        comp.text_hex = Some(text_hex.clone());
                    }
                    if let Some(txt) = &mut l.text {
                        txt.color_hex = text_hex.clone();
                    }
                }
                applied += 1;
            }
        }
    }

    if !req.dry_run {
        doc.touch_mutation(true);
        store::save_document(&doc)?;
    }
    Ok(FramePatchResult {
        ok: true,
        dry_run: req.dry_run,
        applied_ops: applied,
        document: doc,
    })
}

fn capture_real_frame_from_store(
    project_id: &str,
    composition_id: &str,
    timecode_us: i64,
    frame_dest: &Path,
) -> Option<(u32, u32)> {
    let store = crate::editing_studio::StudioStore::open().ok()?;
    let comps = store.list_compositions(project_id).ok()?;
    let comp = comps
        .iter()
        .find(|c| c.composition_id == composition_id)
        .or_else(|| {
            if composition_id.is_empty() || composition_id == "main" {
                comps.first()
            } else {
                None
            }
        })?;

    // 1. Si un VideoClip visible (piste visible) couvre timecode_us, extraire la vraie frame via ffmpeg.
    if let Some(video_clip) = comp.video_clips.iter().find(|vc| {
        let on_visible_track = comp
            .tracks
            .iter()
            .find(|t| t.track_id == vc.track_id)
            .map(|t| t.visible)
            .unwrap_or(true);
        on_visible_track
            && !comp.disabled_clip_ids.contains(&vc.clip_id)
            && timecode_us >= vc.start_us
            && timecode_us < vc.start_us.saturating_add(vc.duration_us)
    }) && let Some(asset) = comp.assets.iter().find(|a| a.asset_id == video_clip.asset_id)
    {
        let offset_us = (timecode_us - video_clip.start_us).max(0);
        let src_us = video_clip.source_in_us.saturating_add(offset_us);
        let ts_sec = format!("{:.3}", src_us as f64 / 1_000_000.0);
        let args = vec![
            "-y".to_owned(),
            "-ss".to_owned(),
            ts_sec,
            "-i".to_owned(),
            asset.path.clone(),
            "-frames:v".to_owned(),
            "1".to_owned(),
            "-q:v".to_owned(),
            "2".to_owned(),
            frame_dest.to_string_lossy().to_string(),
        ];
        if crate::worker::run_scheduled_media_command("ffmpeg", &args, 64 * 1024).is_ok()
            && frame_dest.is_file()
        {
            return Some(image::image_dimensions(frame_dest).unwrap_or((comp.width, comp.height)));
        }
    }

    // 2. Sinon capturer la composition via preview_capture.
    let opts = crate::editing_studio::preview_capture::PreviewCaptureOptions {
        project_id: project_id.to_owned(),
        composition_id: comp.composition_id.clone(),
        timecode_sec: Some((timecode_us.max(0) as f64) / 1_000_000.0),
        contact_sheet_count: None,
        width: Some(comp.width.clamp(320, 1920)),
        output_path: Some(frame_dest.to_path_buf()),
        start_sec: None,
        end_sec: None,
    };
    if crate::editing_studio::preview_capture::capture_composition_preview_from_store(&store, &opts)
        .is_ok()
        && frame_dest.is_file()
    {
        return Some(image::image_dimensions(frame_dest).unwrap_or((comp.width, comp.height)));
    }
    None
}
