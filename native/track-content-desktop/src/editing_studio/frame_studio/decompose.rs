//! Moteur 0 € & Zéro IA Locale : pur Rust (baguette chroma, masque boîte/polygone, gomme diffusion) + pont Google Flow CEF + import de calques.

use super::{
    FrameCanvasDocument, FrameLayer, FrameLayerGrade, FrameLayerKind, StageSemanticRole,
    cloud, creative_cloud, creative_quota, ephemeral_media, new_layer_id, parse_hex_rgba, store,
};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameStudioRuntimeProbe {
    pub zero_local_ai: bool,
    pub zero_cost_policy: bool,
    pub native_rust_ready: bool,
    pub google_flow_cef_ready: bool,
    pub gemini_vision_free_ready: bool,
    pub gemini_image_api_free_tier_available: bool,
    pub cloud_layered_endpoint_ready: bool,
    pub poof_cutout_ready: bool,
    pub cf_flux_ready: bool,
    pub cf_neurons_remaining_for_images: f64,
    pub cf_stt_reserved_neurons: f64,
    pub cloudinary_ready: bool,
    pub imagekit_ready: bool,
    pub cloudinary_tx_remaining: u32,
    pub imagekit_units_remaining: u32,
    pub commercial_notice_fr: String,
    pub recommended_free_strategy: String,
    pub summary_fr: String,
}

pub fn probe_frame_studio_runtime() -> FrameStudioRuntimeProbe {
    let gemini_vision_free_ready = cloud::has_gemini_api_key();
    let cloud_layered_endpoint_ready = std::env::var("FRAME_STUDIO_LAYERED_API_URL")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let recommended_free_strategy = if gemini_vision_free_ready {
        "gemini_vision_free".to_owned()
    } else {
        "google_flow_cef".to_owned()
    };
    let creative = creative_cloud::creative_readiness();
    FrameStudioRuntimeProbe {
        zero_local_ai: true,
        zero_cost_policy: true,
        native_rust_ready: true,
        google_flow_cef_ready: true,
        gemini_vision_free_ready,
        gemini_image_api_free_tier_available: false,
        cloud_layered_endpoint_ready,
        poof_cutout_ready: creative.poof_cutout_ready,
        cf_flux_ready: creative.cf_flux_ready,
        cf_neurons_remaining_for_images: creative.neurons_remaining_for_images,
        cf_stt_reserved_neurons: creative_quota::CF_STT_RESERVED_NEURONS,
        cloudinary_ready: creative.cloudinary_ready,
        imagekit_ready: creative.imagekit_ready,
        cloudinary_tx_remaining: creative.cloudinary_tx_remaining,
        imagekit_units_remaining: creative.imagekit_units_remaining,
        commercial_notice_fr: "Poof et Cloudflare Flux sont facultatifs : vérifiez leurs conditions d'usage commercial avant de publier.".to_owned(),
        recommended_free_strategy,
        summary_fr: if gemini_vision_free_ready {
            "0 EUR · Zéro IA locale : Gemini Vision Free (v1beta) + Google Flow CEF + Pur Rust prêts.".to_owned()
        } else {
            "0 EUR · Zéro IA locale : Google Flow CEF (Nano Banana 3 gratuit) + Pur Rust prêts.".to_owned()
        },
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecomposeRequest {
    pub doc_id: String,
    #[serde(default = "default_strategy")]
    pub strategy: String,
    #[serde(default = "default_native_mode")]
    pub native_mode: String,
    #[serde(default)]
    pub chroma_hex: Option<String>,
    #[serde(default = "default_tolerance")]
    pub tolerance: f32,
    #[serde(default = "default_feather")]
    pub feather_px: u32,
    #[serde(default)]
    pub subject_bbox_norm: Option<[f32; 4]>,
    #[serde(default)]
    pub polygon_norm: Option<Vec<[f32; 2]>>,
    #[serde(default = "default_true")]
    pub allow_native_preview: bool,
    #[serde(default)]
    pub allow_paid_image_api: bool,
    #[serde(default)]
    pub subject_label: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

fn default_strategy() -> String {
    "native_rust".to_owned()
}
fn default_native_mode() -> String {
    "mask_box".to_owned()
}
fn default_tolerance() -> f32 {
    48.0
}
fn default_feather() -> u32 {
    4
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecomposeResult {
    pub ok: bool,
    pub strategy_used: String,
    pub fallback_reason: Option<String>,
    pub clean_plate_path: Option<String>,
    pub subject_layer_path: Option<String>,
    pub flow_handoff_path: Option<String>,
    pub document: FrameCanvasDocument,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportLayerSpec {
    #[serde(default)]
    pub name: Option<String>,
    pub path: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub z_depth: Option<f32>,
    #[serde(default)]
    pub behind_characters: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportLayersRequest {
    pub doc_id: String,
    #[serde(default)]
    pub clean_plate_path: Option<String>,
    #[serde(default)]
    pub auto_chroma_key: bool,
    #[serde(default)]
    pub chroma_hex: Option<String>,
    #[serde(default = "default_tolerance")]
    pub tolerance: f32,
    #[serde(default)]
    pub layers: Vec<ImportLayerSpec>,
    #[serde(default)]
    pub dry_run: bool,
}

pub fn write_flow_handoff_json(
    doc: &FrameCanvasDocument,
    doc_dir: &Path,
    clean_plate_prompt: Option<&str>,
    subject_prompt: Option<&str>,
    subject_label: Option<&str>,
) -> Result<PathBuf, String> {
    let label = subject_label.unwrap_or("main subject");
    let clean_prompt = clean_plate_prompt
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "Recreate the exact background scene without the {label}. Preserve lighting, perspective, textures, and color grading cleanly. High detail clean plate, no text, no watermark."
            )
        });
    let subj_prompt = subject_prompt
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "Isolate only the {label} from this frame on a solid uniform #00FF00 chroma green background (or transparent PNG RGBA). Preserve exact edges, hair, pose, and lighting."
            )
        });
    let path = doc_dir.join("flow-handoff-prompt.json");
    let payload = serde_json::json!({
        "schemaVersion": "flow-handoff.v1",
        "docId": doc.doc_id,
        "projectId": doc.project_id,
        "sourceFramePath": doc.source_frame_path,
        "targetImportDir": doc_dir.to_string_lossy(),
        "flowUrl": "https://labs.google/fx/tools/flow",
        "prompts": {
            "cleanPlate": clean_prompt,
            "subjectCutout": subj_prompt
        },
        "importCommand": format!(
            "track-content-desktop --compact editing-studio frame-studio import-layers <request.json>"
        )
    });
    let bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|e| format!("Sérialisation flow-handoff impossible : {e}"))?;
    std::fs::write(&path, bytes)
        .map_err(|e| format!("Écriture flow-handoff-prompt.json impossible : {e}"))?;
    Ok(path)
}

fn color_distance(a: Rgba<u8>, b: [u8; 4]) -> f32 {
    let dr = f32::from(a[0]) - f32::from(b[0]);
    let dg = f32::from(a[1]) - f32::from(b[1]);
    let db = f32::from(a[2]) - f32::from(b[2]);
    (dr * dr + dg * dg + db * db).sqrt()
}

fn point_in_polygon(px: f32, py: f32, poly: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let xi = poly[i][0];
        let yi = poly[i][1];
        let xj = poly[j][0];
        let yj = poly[j][1];
        let intersect = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Diffusion multi-passes pur Rust pour combler les trous (0 trou noir garanti).
pub fn inpaint_zone_native_rust(
    img: &RgbaImage,
    mask: &[bool],
    dilate_px: u32,
    passes: u32,
) -> RgbaImage {
    let (w, h) = img.dimensions();
    let total = (w as usize) * (h as usize);
    let mut expanded = mask.to_vec();
    for _ in 0..dilate_px.min(12) {
        let prev = expanded.clone();
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if prev[idx] {
                    continue;
                }
                let hit = (x > 0 && prev[idx - 1])
                    || (x + 1 < w && prev[idx + 1])
                    || (y > 0 && prev[idx - w as usize])
                    || (y + 1 < h && prev[idx + w as usize]);
                if hit {
                    expanded[idx] = true;
                }
            }
        }
    }

    let mut out = img.clone();
    // Initialisation avec la moyenne des pixels valides pour éviter tout noir.
    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut valid_count = 0u64;
    for i in 0..total {
        if !expanded[i] {
            let x = (i as u32) % w;
            let y = (i as u32) / w;
            let p = out.get_pixel(x, y);
            sum_r += u64::from(p[0]);
            sum_g += u64::from(p[1]);
            sum_b += u64::from(p[2]);
            valid_count += 1;
        }
    }
    let avg = if valid_count > 0 {
        Rgba([
            (sum_r / valid_count) as u8,
            (sum_g / valid_count) as u8,
            (sum_b / valid_count) as u8,
            255,
        ])
    } else {
        Rgba([28, 32, 42, 255])
    };
    for i in 0..total {
        if expanded[i] {
            let x = (i as u32) % w;
            let y = (i as u32) / w;
            out.put_pixel(x, y, avg);
        }
    }

    for _ in 0..passes.clamp(2, 16) {
        let prev = out.clone();
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if !expanded[idx] {
                    continue;
                }
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                let mut c = 0u32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && nx < w as i32 && ny >= 0 && ny < h as i32 {
                            let p = prev.get_pixel(nx as u32, ny as u32);
                            sr += u32::from(p[0]);
                            sg += u32::from(p[1]);
                            sb += u32::from(p[2]);
                            c += 1;
                        }
                    }
                }
                if c > 0 {
                    out.put_pixel(x, y, Rgba([(sr / c) as u8, (sg / c) as u8, (sb / c) as u8, 255]));
                }
            }
        }
    }
    out
}

pub fn build_native_layers(
    doc: &mut FrameCanvasDocument,
    doc_dir: &Path,
    mode: &str,
    chroma_hex: Option<&str>,
    tolerance: f32,
    feather_px: u32,
    subject_bbox_norm: Option<[f32; 4]>,
    polygon_norm: Option<&[[f32; 2]]>,
    subject_label: Option<&str>,
) -> Result<(String, String), String> {
    let src_img = image::open(&doc.source_frame_path)
        .map_err(|e| format!("Lecture image source impossible ({}): {e}", doc.source_frame_path))?
        .to_rgba8();
    let (w, h) = src_img.dimensions();
    let total = (w as usize) * (h as usize);
    let mut subject_mask = vec![false; total];
    let mut subject_img = RgbaImage::new(w, h);

    match mode {
        "chroma_wand" => {
            let key = parse_hex_rgba(chroma_hex.unwrap_or("#00ff00"));
            let tol = tolerance.max(1.0);
            for y in 0..h {
                for x in 0..w {
                    let p = *src_img.get_pixel(x, y);
                    let dist = color_distance(p, key);
                    let idx = (y * w + x) as usize;
                    if dist > tol {
                        subject_mask[idx] = true;
                        let alpha = ((dist - tol) / (tol * 0.35 + 1.0)).clamp(0.0, 1.0);
                        subject_img.put_pixel(x, y, Rgba([p[0], p[1], p[2], (alpha * 255.0) as u8]));
                    } else {
                        subject_img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    }
                }
            }
        }
        "polygon" if polygon_norm.is_some_and(|p| p.len() >= 3) => {
            let poly = polygon_norm.unwrap_or(&[]);
            for y in 0..h {
                let ny = y as f32 / h.max(1) as f32;
                for x in 0..w {
                    let nx = x as f32 / w.max(1) as f32;
                    let idx = (y * w + x) as usize;
                    if point_in_polygon(nx, ny, poly) {
                        subject_mask[idx] = true;
                        subject_img.put_pixel(x, y, *src_img.get_pixel(x, y));
                    } else {
                        subject_img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    }
                }
            }
        }
        _ => {
            let [bx, by, bw, bh] = subject_bbox_norm.unwrap_or([0.28, 0.14, 0.44, 0.78]);
            let x0 = (bx.clamp(0.0, 1.0) * w as f32) as u32;
            let y0 = (by.clamp(0.0, 1.0) * h as f32) as u32;
            let x1 = ((bx + bw).clamp(0.0, 1.0) * w as f32) as u32;
            let y1 = ((by + bh).clamp(0.0, 1.0) * h as f32) as u32;
            let feather = feather_px.max(1) as f32;
            for y in 0..h {
                for x in 0..w {
                    let idx = (y * w + x) as usize;
                    if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
                        subject_mask[idx] = true;
                        let edge = ((x - x0).min(x1 - x).min(y - y0).min(y1 - y) as f32 / feather).clamp(0.0, 1.0);
                        let p = *src_img.get_pixel(x, y);
                        subject_img.put_pixel(x, y, Rgba([p[0], p[1], p[2], (edge * 255.0) as u8]));
                    } else {
                        subject_img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    }
                }
            }
        }
    }

    let clean_plate = inpaint_zone_native_rust(&src_img, &subject_mask, 4, 6);
    install_cutout_layers(doc, doc_dir, &clean_plate, &subject_img, subject_label)
}

/// Enregistre le fond et le sujet sous un nom versionné, puis remplace les calques précédents.
/// Un plan déjà matérialisé garde ainsi ses propres images.
fn install_cutout_layers(
    doc: &mut FrameCanvasDocument,
    doc_dir: &Path,
    clean_plate: &RgbaImage,
    subject_img: &RgbaImage,
    subject_label: Option<&str>,
) -> Result<(String, String), String> {
    let clean_path = doc_dir.join(format!("clean_plate_v{}.png", doc.revision + 1));
    let subj_path = doc_dir.join(format!("subject_cutout_v{}.png", doc.revision + 1));
    clean_plate
        .save(&clean_path)
        .map_err(|e| format!("Sauvegarde clean plate impossible : {e}"))?;
    subject_img
        .save(&subj_path)
        .map_err(|e| format!("Sauvegarde sujet impossible : {e}"))?;

    let clean_str = clean_path.to_string_lossy().to_string();
    let subj_str = subj_path.to_string_lossy().to_string();
    doc.clean_plate_path = Some(clean_str.clone());
    doc.layers.retain(|l| l.layer_id != "layer_bg_clean" && l.layer_id != "layer_subject");

    let bg_scale = doc.overscan.required_scale.max(1.12);
    doc.layers.insert(
        0,
        FrameLayer {
            layer_id: "layer_bg_clean".to_owned(),
            name: "Clean Plate (Fond)".to_owned(),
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
            scale_x: bg_scale,
            scale_y: bg_scale,
            rotation_deg: 0.0,
            asset_path: Some(clean_str.clone()),
            mask_path: None,
            text: None,
            vector: None,
            component: None,
            grade: FrameLayerGrade::default(),
        },
    );
    doc.layers.push(FrameLayer {
        layer_id: "layer_subject".to_owned(),
        name: subject_label.unwrap_or("Sujet principal").to_owned(),
        kind: FrameLayerKind::SubjectCutout,
        role: StageSemanticRole::Character,
        z_depth: 0.55,
        visible: true,
        locked: false,
        opacity: 1.0,
        blend_mode: "normal".to_owned(),
        clip_to_below: false,
        behind_characters: false,
        x_norm: 0.0,
        y_norm: 0.0,
        w_norm: 1.0,
        h_norm: 1.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotation_deg: 0.0,
        asset_path: Some(subj_str.clone()),
        mask_path: None,
        text: None,
        vector: None,
        component: None,
        grade: FrameLayerGrade::default(),
    });
    Ok((clean_str, subj_str))
}

/// Repli commun : consigne Google Flow et, si autorisé, découpage pur Rust.
fn prepare_flow_and_native(
    doc: &mut FrameCanvasDocument,
    doc_dir: &Path,
    req: &DecomposeRequest,
) -> Result<(String, Option<(String, String)>), String> {
    let handoff = write_flow_handoff_json(doc, doc_dir, None, None, req.subject_label.as_deref())?;
    let handoff = handoff.to_string_lossy().to_string();
    doc.flow_handoff_path = Some(handoff.clone());
    let layers = if req.allow_native_preview && !req.dry_run {
        Some(build_native_layers(
            doc,
            doc_dir,
            &req.native_mode,
            req.chroma_hex.as_deref(),
            req.tolerance,
            req.feather_px,
            req.subject_bbox_norm,
            req.polygon_norm.as_deref(),
            req.subject_label.as_deref(),
        )?)
    } else {
        None
    };
    Ok((handoff, layers))
}

pub struct CloudCutoutOutcome {
    pub fallback_reason: Option<String>,
    pub flow_handoff_path: Option<String>,
    pub layers: Option<(String, String)>,
}

fn install_cloud_cutout(
    doc: &mut FrameCanvasDocument,
    doc_dir: &Path,
    cutout: RgbaImage,
    subject_label: Option<&str>,
) -> Result<(String, String), String> {
    // Format lu dans le contenu : une archive JPEG est copiée sous le nom `source_frame.png`.
    let source = std::fs::read(&doc.source_frame_path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| image::load_from_memory(&bytes).map_err(|e| e.to_string()))
        .map_err(|e| format!("Lecture image source impossible : {e}"))?
        .to_rgba8();
    let (w, h) = source.dimensions();
    let cutout = if cutout.dimensions() == (w, h) {
        cutout
    } else {
        image::imageops::resize(&cutout, w, h, image::imageops::FilterType::Lanczos3)
    };
    if !creative_cloud::subject_mask(&cutout).contains(&true) {
        return Err("Le détourage cloud n'a trouvé aucun sujet dans cette image.".to_owned());
    }
    let clean_plate = creative_cloud::clean_plate_from_alpha_mask(&source, &cutout);
    let paths = install_cutout_layers(doc, doc_dir, &clean_plate, &cutout, subject_label)?;
    // L'image d'origine, opaque, masquerait le fond reconstruit.
    for layer in doc.layers.iter_mut().filter(|l| l.layer_id == "layer_base") {
        layer.visible = false;
    }
    Ok(paths)
}

/// Applique un détourage cloud (`None` : simulation). Tout échec bascule vers Flow et le pur Rust.
pub fn apply_cloud_cutout(
    doc: &mut FrameCanvasDocument,
    doc_dir: &Path,
    req: &DecomposeRequest,
    cutout: Result<Option<RgbaImage>, String>,
) -> Result<CloudCutoutOutcome, String> {
    let installed = cutout.and_then(|cutout| {
        cutout
            .map(|cutout| install_cloud_cutout(doc, doc_dir, cutout, req.subject_label.as_deref()))
            .transpose()
    });
    match installed {
        Ok(layers) => Ok(CloudCutoutOutcome {
            fallback_reason: None,
            flow_handoff_path: None,
            layers,
        }),
        Err(reason) => {
            let (handoff, layers) = prepare_flow_and_native(doc, doc_dir, req)?;
            Ok(CloudCutoutOutcome {
                fallback_reason: Some(reason),
                flow_handoff_path: Some(handoff),
                layers,
            })
        }
    }
}

pub fn decompose_frame_document(req: &DecomposeRequest) -> Result<DecomposeResult, String> {
    let mut doc = store::load_document(&req.doc_id)?;
    let doc_dir = store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?;
    let mut fallback_reason = None;
    let mut flow_handoff_path = None;
    let mut clean_plate_path = doc.clean_plate_path.clone();
    let mut subject_layer_path = None;
    let mut strategy_used = req.strategy.clone();

    match req.strategy.as_str() {
        "gemini_image_paid" | "layered_rest" => {
            if !req.allow_paid_image_api && req.strategy == "gemini_image_paid" {
                return Err("BILLING_REQUIRED_BLOCKED: L'API Gemini Image (Nano Banana 3) n'a pas de Free Tier. Activez explicitement allowPaidImageApi=true ou utilisez google_flow_cef (gratuit) / gemini_vision_free (gratuit).".to_owned());
            }
            if let Err(err) = cloud::try_paid_image_or_layered(&doc, &doc_dir, &req.strategy, req.allow_paid_image_api) {
                if err.starts_with("BILLING_REQUIRED_BLOCKED") {
                    return Err(err);
                }
                fallback_reason = Some(err);
                strategy_used = "google_flow_cef".to_owned();
                let hf = write_flow_handoff_json(&doc, &doc_dir, None, None, req.subject_label.as_deref())?;
                flow_handoff_path = Some(hf.to_string_lossy().to_string());
                doc.flow_handoff_path = flow_handoff_path.clone();
            }
        }
        "gemini_vision_free" => {
            match cloud::analyze_frame_with_gemini_vision_free(&doc) {
                Ok(analysis) => {
                    doc.vision_analysis_summary = Some(format!(
                        "{} (placement recommandé: {})",
                        analysis.subject_label, analysis.safe_title_placement
                    ));
                    let hf = write_flow_handoff_json(
                        &doc,
                        &doc_dir,
                        Some(&analysis.flow_clean_plate_prompt),
                        Some(&analysis.flow_subject_prompt),
                        Some(&analysis.subject_label),
                    )?;
                    flow_handoff_path = Some(hf.to_string_lossy().to_string());
                    doc.flow_handoff_path = flow_handoff_path.clone();
                    if req.allow_native_preview && !req.dry_run {
                        let (cp, sp) = build_native_layers(
                            &mut doc,
                            &doc_dir,
                            "mask_box",
                            None,
                            req.tolerance,
                            req.feather_px,
                            Some(analysis.subject_bbox_norm),
                            None,
                            Some(&analysis.subject_label),
                        )?;
                        clean_plate_path = Some(cp);
                        subject_layer_path = Some(sp);
                    }
                }
                Err(err) => {
                    fallback_reason = Some(err);
                    strategy_used = "google_flow_cef".to_owned();
                    let (hf, layers) = prepare_flow_and_native(&mut doc, &doc_dir, req)?;
                    flow_handoff_path = Some(hf);
                    if let Some((cp, sp)) = layers {
                        clean_plate_path = Some(cp);
                        subject_layer_path = Some(sp);
                    }
                }
            }
        }
        "google_flow_cef" => {
            let (hf, layers) = prepare_flow_and_native(&mut doc, &doc_dir, req)?;
            flow_handoff_path = Some(hf);
            if let Some((cp, sp)) = layers {
                clean_plate_path = Some(cp);
                subject_layer_path = Some(sp);
            }
        }
        "poof_cutout_free" | "auto_cloud_cutout" | "cloudinary_cutout_free" | "imagekit_cutout_free" => {
            let source = PathBuf::from(&doc.source_frame_path);
            let poof = || {
                if req.dry_run {
                    creative_cloud::check_poof_ready().map(|()| None)
                } else {
                    creative_cloud::remove_background_with_poof(&source).map(Some)
                }
            };
            let mut skipped = None;
            let cutout = if req.strategy == "poof_cutout_free" {
                poof()
            } else {
                ephemeral_media::cutout_with_ephemeral_cascade(&source, &req.strategy, req.dry_run, poof).map(|found| {
                    strategy_used = found.strategy.to_owned();
                    skipped = found.skipped;
                    found.image
                })
            };
            let outcome = apply_cloud_cutout(&mut doc, &doc_dir, req, cutout)?;
            if outcome.fallback_reason.is_some() {
                strategy_used = "google_flow_cef".to_owned();
            }
            // Sur un succès de la cascade, dit pourquoi un moteur prioritaire a été passé.
            fallback_reason = outcome.fallback_reason.or(skipped);
            flow_handoff_path = outcome.flow_handoff_path;
            if let Some((cp, sp)) = outcome.layers {
                clean_plate_path = Some(cp);
                subject_layer_path = Some(sp);
            }
        }
        _ => {
            strategy_used = "native_rust".to_owned();
            if !req.dry_run {
                let (cp, sp) = build_native_layers(
                    &mut doc,
                    &doc_dir,
                    &req.native_mode,
                    req.chroma_hex.as_deref(),
                    req.tolerance,
                    req.feather_px,
                    req.subject_bbox_norm,
                    req.polygon_norm.as_deref(),
                    req.subject_label.as_deref(),
                )?;
                clean_plate_path = Some(cp);
                subject_layer_path = Some(sp);
            }
        }
    }

    doc.strategy_used = strategy_used.clone();
    if !req.dry_run {
        doc.touch_mutation(true);
        store::save_document(&doc)?;
    }
    Ok(DecomposeResult {
        ok: true,
        strategy_used,
        fallback_reason,
        clean_plate_path,
        subject_layer_path,
        flow_handoff_path,
        document: doc,
    })
}

pub fn import_layers_into_document(req: &ImportLayersRequest) -> Result<FrameCanvasDocument, String> {
    let mut doc = store::load_document(&req.doc_id)?;
    let _ = req.layers.iter().filter(|l| l.kind.is_some()).count();
    let doc_dir = store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?;

    if let Some(cp) = req.clean_plate_path.as_deref().filter(|s| !s.trim().is_empty()) {
        let src = Path::new(cp);
        if !src.is_file() {
            return Err(format!("Clean plate introuvable : {cp}"));
        }
        let dest = doc_dir.join(format!("imported_clean_v{}.png", doc.revision + 1));
        std::fs::copy(src, &dest).map_err(|e| format!("Copie clean plate impossible : {e}"))?;
        let dest_str = dest.to_string_lossy().to_string();
        doc.clean_plate_path = Some(dest_str.clone());
        doc.layers.retain(|l| l.kind != FrameLayerKind::BackgroundCleanPlate);
        let bg_scale = doc.overscan.required_scale.max(1.12);
        doc.layers.insert(
            0,
            FrameLayer {
                layer_id: "layer_bg_clean".to_owned(),
                name: "Clean Plate (Importé)".to_owned(),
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
                scale_x: bg_scale,
                scale_y: bg_scale,
                rotation_deg: 0.0,
                asset_path: Some(dest_str),
                mask_path: None,
                text: None,
                vector: None,
                component: None,
                grade: FrameLayerGrade::default(),
            },
        );
    }

    for (idx, spec) in req.layers.iter().enumerate() {
        let src = Path::new(&spec.path);
        if !src.is_file() {
            return Err(format!("Calque PNG introuvable : {}", spec.path));
        }
        let mut img = image::open(src)
            .map_err(|e| format!("Ouverture calque impossible ({}): {e}", spec.path))?
            .to_rgba8();
        if req.auto_chroma_key {
            let key = parse_hex_rgba(req.chroma_hex.as_deref().unwrap_or("#00ff00"));
            let tol = req.tolerance.max(1.0);
            for p in img.pixels_mut() {
                if color_distance(*p, key) <= tol {
                    *p = Rgba([0, 0, 0, 0]);
                }
            }
        }
        let dest = doc_dir.join(format!("imported_layer_{idx}_v{}.png", doc.revision + 1));
        img.save(&dest).map_err(|e| format!("Sauvegarde calque importé impossible : {e}"))?;
        let role = match spec.role.as_deref() {
            Some("background") => StageSemanticRole::Background,
            Some("prop") => StageSemanticRole::Prop,
            Some("title") => StageSemanticRole::Title,
            _ => StageSemanticRole::Character,
        };
        let z_depth = spec.z_depth.unwrap_or(match role {
            StageSemanticRole::Background => -0.65,
            StageSemanticRole::Prop => 0.1,
            StageSemanticRole::Character => 0.55,
            StageSemanticRole::Title => 0.35,
        });
        doc.layers.push(FrameLayer {
            layer_id: new_layer_id("imp"),
            name: spec.name.clone().unwrap_or_else(|| format!("Calque importé {}", idx + 1)),
            kind: FrameLayerKind::SubjectCutout,
            role,
            z_depth: z_depth.clamp(-1.0, 1.0),
            visible: true,
            locked: false,
            opacity: 1.0,
            blend_mode: "normal".to_owned(),
            clip_to_below: false,
            behind_characters: spec.behind_characters.unwrap_or(false),
            x_norm: 0.0,
            y_norm: 0.0,
            w_norm: 1.0,
            h_norm: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            asset_path: Some(dest.to_string_lossy().to_string()),
            mask_path: None,
            text: None,
            vector: None,
            component: None,
            grade: FrameLayerGrade::default(),
        });
    }

    doc.strategy_used = "imported_layers".to_owned();
    if !req.dry_run {
        doc.touch_mutation(true);
        store::save_document(&doc)?;
    }
    Ok(doc)
}
