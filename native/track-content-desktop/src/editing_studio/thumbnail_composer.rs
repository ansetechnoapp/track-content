//! Studio Miniature YouTube 1280×720 (`Frame sélectionnée`).
//!
//! Exporte une miniature PNG/JPG 1280×720 de façon déterministe soit à partir
//! d'un rendu Canvas UI v2 (`image_data_base64`), soit directement en mode
//! headless CLI depuis une image source locale (`source_image_path`).

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::stage_worlds::{find_stage_world_preset, parse_hex_color};
use tc_core::agent_runtime_contract::validate_id;

pub const THUMBNAIL_SCHEMA_VERSION: &str = "frame-review-thumbnail-export.v1";
const MAX_BASE64_DECODED_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_WIDTH: u32 = 1280;
const DEFAULT_HEIGHT: u32 = 720;

fn default_schema_version() -> String {
    THUMBNAIL_SCHEMA_VERSION.to_owned()
}

fn default_format() -> String {
    "png".to_owned()
}

fn default_width() -> u32 {
    DEFAULT_WIDTH
}

fn default_height() -> u32 {
    DEFAULT_HEIGHT
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_light_x() -> f32 {
    72.0
}

fn default_light_y() -> f32 {
    24.0
}

fn default_light_radius() -> f32 {
    48.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThumbnailExportRequest {
    #[serde(default = "default_schema_version")]
    pub schema_version: String,
    pub project_id: String,
    #[serde(default)]
    pub source_image_path: Option<String>,
    #[serde(default)]
    pub image_data_base64: Option<String>,
    #[serde(default)]
    pub output_name: Option<String>,
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub world_id: Option<String>,
    #[serde(default)]
    pub background_blur_px: f32,
    #[serde(default = "default_one_f32")]
    pub contrast: f32,
    #[serde(default = "default_one_f32")]
    pub saturation: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub light_color_hex: Option<String>,
    #[serde(default = "default_light_x")]
    pub light_x_percent: f32,
    #[serde(default = "default_light_y")]
    pub light_y_percent: f32,
    #[serde(default)]
    pub light_intensity: f32,
    #[serde(default = "default_light_radius")]
    pub light_radius_percent: f32,
    #[serde(default)]
    pub headline: Option<String>,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub accent_color_hex: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub cutout_subject: bool,
    #[serde(default)]
    pub cutout_outline_hex: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThumbnailExportResult {
    pub ok: bool,
    pub dry_run: bool,
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub file_size_bytes: u64,
    pub sha256: String,
    pub preset: Option<String>,
    pub world_id: Option<String>,
    #[serde(default)]
    pub subject_cutout_backend: Option<String>,
}

fn check_f32(val: f32, min: f32, max: f32, label: &str) -> Result<(), String> {
    if !val.is_finite() || !(min..=max).contains(&val) {
        return Err(format!("{label} invalide ({val}) : attendu dans [{min}, {max}]."));
    }
    Ok(())
}

pub fn sanitize_slug(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err("output_name ne doit contenir aucun séparateur de chemin ni '..'.".to_owned());
    }
    let slug: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else if c.is_whitespace() {
                '-'
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    let cleaned = slug.trim_matches(|c| c == '-' || c == '_').to_owned();
    if cleaned.is_empty() {
        return Err("output_name est vide après normalisation.".to_owned());
    }
    Ok(cleaned)
}

pub fn validate_thumbnail_request(req: &ThumbnailExportRequest) -> Result<(), String> {
    if req.schema_version != THUMBNAIL_SCHEMA_VERSION {
        return Err(format!(
            "schema_version invalide : '{}' (attendu '{THUMBNAIL_SCHEMA_VERSION}').",
            req.schema_version
        ));
    }
    validate_id(&req.project_id, "project_id")?;

    let has_source = req
        .source_image_path
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    let has_b64 = req
        .image_data_base64
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if !has_source && !has_b64 {
        return Err(
            "Au moins 'source_image_path' ou 'image_data_base64' est requis.".to_owned(),
        );
    }

    if let Some(name) = req.output_name.as_deref().filter(|s| !s.trim().is_empty()) {
        sanitize_slug(name)?;
    }

    let fmt = req.format.trim().to_ascii_lowercase();
    if !matches!(fmt.as_str(), "png" | "jpg") {
        return Err(format!("format invalide : '{}' (attendu 'png' ou 'jpg').", req.format));
    }

    if !(320..=3840).contains(&req.width) || !(180..=2160).contains(&req.height) {
        return Err(format!(
            "Dimensions invalides : {}x{} (attendu 320..=3840 × 180..=2160).",
            req.width, req.height
        ));
    }

    if let Some(preset) = req.preset.as_deref().filter(|s| !s.trim().is_empty())
        && !matches!(
            preset,
            "documentary_punch" | "tech_neon" | "editorial_clean" | "custom"
        )
    {
        return Err(format!("preset inconnu : '{preset}'."));
    }

    if let Some(wid) = req.world_id.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && find_stage_world_preset(wid).is_none()
    {
        return Err(format!("world_id inconnu : '{wid}'."));
    }

    check_f32(req.background_blur_px, 0.0, 24.0, "background_blur_px")?;
    check_f32(req.contrast, 0.5, 2.0, "contrast")?;
    check_f32(req.saturation, 0.0, 2.0, "saturation")?;
    check_f32(req.vignette, 0.0, 1.0, "vignette")?;
    check_f32(req.light_x_percent, 0.0, 100.0, "light_x_percent")?;
    check_f32(req.light_y_percent, 0.0, 100.0, "light_y_percent")?;
    check_f32(req.light_intensity, 0.0, 1.5, "light_intensity")?;
    check_f32(req.light_radius_percent, 8.0, 120.0, "light_radius_percent")?;

    if let Some(hex) = req.light_color_hex.as_deref().filter(|s| !s.trim().is_empty())
        && parse_hex_color(hex).is_none()
    {
        return Err(format!("light_color_hex invalide : '{hex}'."));
    }
    if let Some(hex) = req.accent_color_hex.as_deref().filter(|s| !s.trim().is_empty())
        && parse_hex_color(hex).is_none()
    {
        return Err(format!("accent_color_hex invalide : '{hex}'."));
    }
    if let Some(h) = req.headline.as_deref()
        && h.chars().count() > 120
    {
        return Err("headline dépasse 120 caractères.".to_owned());
    }
    if let Some(b) = req.badge.as_deref()
        && b.chars().count() > 40
    {
        return Err("badge dépasse 40 caractères.".to_owned());
    }

    Ok(())
}

fn decode_base64_bounded(raw: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let payload = match raw.trim().split_once(";base64,") {
        Some((_, rest)) => rest,
        None => raw.trim(),
    };
    let clean: Vec<u8> = payload
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() || !clean.len().is_multiple_of(4) {
        return Err("image_data_base64 invalide (longueur base64 incorrecte).".to_owned());
    }
    let estimated = (clean.len() / 4) * 3;
    if estimated > max_bytes.saturating_add(3) {
        return Err(format!(
            "image_data_base64 dépasse la limite autorisée de {max_bytes} octets."
        ));
    }
    let mut out = Vec::with_capacity(estimated);
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0]).ok_or_else(|| "Caractère base64 invalide.".to_owned())?;
        let b = val(chunk[1]).ok_or_else(|| "Caractère base64 invalide.".to_owned())?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2]).ok_or_else(|| "Caractère base64 invalide.".to_owned())?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3]).ok_or_else(|| "Caractère base64 invalide.".to_owned())?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return Err("Padding base64 invalide.".to_owned());
        }
        if out.len() > max_bytes {
            return Err(format!(
                "image_data_base64 dépasse la limite autorisée de {max_bytes} octets."
            ));
        }
    }
    Ok(out)
}

fn apply_headless_grading(rgba: &mut RgbaImage, req: &ThumbnailExportRequest) {
    let world = req
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(find_stage_world_preset)
        .map(|w| w.config);

    let eff_contrast = (req.contrast + world.as_ref().map_or(0.0, |w| w.contrast)).clamp(0.4, 2.2);
    let eff_sat = (req.saturation + world.as_ref().map_or(0.0, |w| w.saturation)).clamp(0.0, 2.2);
    let eff_vignette = req
        .vignette
        .max(world.as_ref().map_or(0.0, |w| w.vignette))
        .clamp(0.0, 1.0);
    let eff_warmth = world.as_ref().map_or(0.0, |w| w.warmth);

    let light_rgb = req
        .light_color_hex
        .as_deref()
        .and_then(parse_hex_color)
        .unwrap_or((255, 207, 135));
    let has_light = req.light_intensity > 0.005;

    let img_height = rgba.height();
    let w = rgba.width().max(1) as f32;
    let h = img_height.max(1) as f32;
    let lx = (req.light_x_percent / 100.0) * w;
    let ly = (req.light_y_percent / 100.0) * h;
    let lrad = ((req.light_radius_percent / 100.0) * w.max(h)).max(1.0);
    let has_headline = req.headline.as_deref().is_some_and(|s| !s.trim().is_empty());
    let accent_rgb = req
        .accent_color_hex
        .as_deref()
        .and_then(parse_hex_color)
        .unwrap_or((250, 204, 21));

    for (x, y, px) in rgba.enumerate_pixels_mut() {
        let mut r = f32::from(px[0]) / 255.0;
        let mut g = f32::from(px[1]) / 255.0;
        let mut b = f32::from(px[2]) / 255.0;

        // Contrast
        r = ((r - 0.5) * eff_contrast + 0.5).clamp(0.0, 1.0);
        g = ((g - 0.5) * eff_contrast + 0.5).clamp(0.0, 1.0);
        b = ((b - 0.5) * eff_contrast + 0.5).clamp(0.0, 1.0);

        // Saturation (Rec.709)
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = (luma + (r - luma) * eff_sat).clamp(0.0, 1.0);
        g = (luma + (g - luma) * eff_sat).clamp(0.0, 1.0);
        b = (luma + (b - luma) * eff_sat).clamp(0.0, 1.0);

        // Warmth tint
        if eff_warmth.abs() > 0.005 {
            r = (r + eff_warmth * 0.08).clamp(0.0, 1.0);
            b = (b - eff_warmth * 0.08).clamp(0.0, 1.0);
        }

        // Radial light halo (screen blend)
        if has_light {
            let dx = x as f32 - lx;
            let dy = y as f32 - ly;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < lrad {
                let falloff = (1.0 - dist / lrad).powi(2) * req.light_intensity.min(1.0);
                let lr = f32::from(light_rgb.0) / 255.0 * falloff;
                let lg = f32::from(light_rgb.1) / 255.0 * falloff;
                let lb = f32::from(light_rgb.2) / 255.0 * falloff;
                r = 1.0 - (1.0 - r) * (1.0 - lr);
                g = 1.0 - (1.0 - g) * (1.0 - lg);
                b = 1.0 - (1.0 - b) * (1.0 - lb);
            }
        }

        // Vignette
        if eff_vignette > 0.005 {
            let nx = (x as f32 / w - 0.5) * 2.0;
            let ny = (y as f32 / h - 0.5) * 2.0;
            let d = (nx * nx + ny * ny).sqrt().clamp(0.0, 1.42);
            let vig = ((d - 0.45) / 0.97).clamp(0.0, 1.0).powi(2) * eff_vignette * 0.78;
            let keep = (1.0 - vig).clamp(0.12, 1.0);
            r *= keep;
            g *= keep;
            b *= keep;
        }

        // Lower headline readability band + 6px accent bar in headless mode
        if has_headline {
            let yf = y as f32 / h;
            if yf >= 0.78 {
                let band_t = ((yf - 0.78) / 0.22).clamp(0.0, 1.0) * 0.62;
                let keep = 1.0 - band_t;
                r *= keep;
                g *= keep;
                b *= keep;
            }
            if y >= img_height.saturating_sub(6) {
                r = f32::from(accent_rgb.0) / 255.0;
                g = f32::from(accent_rgb.1) / 255.0;
                b = f32::from(accent_rgb.2) / 255.0;
            }
        }

        px[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[3] = 255;
    }
}

pub fn resolve_project_thumbnails_dir(project_id: &str) -> Result<PathBuf, String> {
    if let Ok(db) = crate::storage::Database::open()
        && let Ok(mut active) = db.list_project_registry(false)
    {
        if let Ok(archived) = db.list_project_registry(true) {
            active.extend(archived);
        }
        if let Some(row) = active.into_iter().find(|r| r.project_id == project_id)
            && let Ok(root) = crate::project_root::discover_canonical_project_root()
        {
            return Ok(root.join(&row.folder_id).join("thumbnails"));
        }
    }
    let slug = sanitize_slug(project_id).unwrap_or_else(|_| "default".to_owned());
    let local_root = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    Ok(local_root
        .join("TrackContent")
        .join("Desktop")
        .join("thumbnails")
        .join(slug))
}

pub fn export_thumbnail_to_dir(
    req: &ThumbnailExportRequest,
    output_dir: &Path,
    dry_run: bool,
) -> Result<ThumbnailExportResult, String> {
    validate_thumbnail_request(req)?;
    let eff_dry_run = dry_run || req.dry_run;
    let fmt = req.format.trim().to_ascii_lowercase();
    let slug = match req.output_name.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(name) => sanitize_slug(name)?,
        None => "thumbnail-youtube".to_owned(),
    };
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let output_path = output_dir.join(format!("{slug}-{unix_ms}.{fmt}"));

    let has_b64 = req
        .image_data_base64
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());

    if eff_dry_run {
        if has_b64 {
            let b64 = req.image_data_base64.as_deref().unwrap_or_default();
            decode_base64_bounded(b64, MAX_BASE64_DECODED_BYTES)?;
        } else if let Some(src) = req.source_image_path.as_deref() {
            let p = Path::new(src.trim());
            if !p.is_file() {
                return Err(format!("Image source introuvable : {}", p.display()));
            }
        }
        return Ok(ThumbnailExportResult {
            ok: true,
            dry_run: true,
            output_path: output_path.display().to_string(),
            width: req.width,
            height: req.height,
            format: fmt,
            file_size_bytes: 0,
            sha256: String::new(),
            preset: req.preset.clone(),
            world_id: req.world_id.clone(),
            subject_cutout_backend: None,
        });
    }

    let mut subject_cutout_backend: Option<String> = None;
    let mut rgba = if has_b64 {
        let bytes = decode_base64_bounded(
            req.image_data_base64.as_deref().unwrap_or_default(),
            MAX_BASE64_DECODED_BYTES,
        )?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("Décodage image_data_base64 impossible : {e}"))?;
        let resized = if img.width() == req.width && img.height() == req.height {
            img
        } else {
            img.resize_to_fill(req.width, req.height, FilterType::Lanczos3)
        };
        resized.to_rgba8()
    } else {
        let src = req.source_image_path.as_deref().unwrap_or_default().trim();
        let p = Path::new(src);
        if !p.is_file() {
            return Err(format!("Image source introuvable : {}", p.display()));
        }
        let img = image::open(p)
            .map_err(|e| format!("Lecture image source '{}' impossible : {e}", p.display()))?;
        let mut buf = img
            .resize_to_fill(req.width, req.height, FilterType::Lanczos3)
            .to_rgba8();
        if req.background_blur_px > 0.1 {
            buf = image::imageops::blur(&buf, req.background_blur_px * 0.6);
        }
        apply_headless_grading(&mut buf, req);
        if req.cutout_subject {
            let mask_res = crate::editing_studio::subject_mask::extract_subject_mask(p, 0, None)?;
            let cutout_img = image::open(&mask_res.cutout_path)
                .map_err(|e| format!("Lecture cutout ONNX impossible : {e}"))?
                .resize_to_fill(req.width, req.height, FilterType::Lanczos3)
                .to_rgba8();
            image::imageops::overlay(&mut buf, &cutout_img, 0, 0);
            subject_cutout_backend = Some(mask_res.backend);
        }
        buf
    };

    // Ensure exact output dimensions
    if rgba.width() != req.width || rgba.height() != req.height {
        rgba = DynamicImage::ImageRgba8(rgba)
            .resize_to_fill(req.width, req.height, FilterType::Lanczos3)
            .to_rgba8();
    }

    let mut encoded = Vec::new();
    if fmt == "jpg" {
        let rgb = DynamicImage::ImageRgba8(rgba).to_rgb8();
        let mut encoder = JpegEncoder::new_with_quality(&mut encoded, 92);
        encoder
            .encode_image(&rgb)
            .map_err(|e| format!("Encodage JPEG impossible : {e}"))?;
    } else {
        DynamicImage::ImageRgba8(rgba)
            .write_to(&mut Cursor::new(&mut encoded), ImageFormat::Png)
            .map_err(|e| format!("Encodage PNG impossible : {e}"))?;
    }

    let sha256 = format!("{:x}", Sha256::digest(&encoded));
    let file_size_bytes = encoded.len() as u64;
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("Création dossier miniatures impossible : {e}"))?;
    fs::write(&output_path, &encoded)
        .map_err(|e| format!("Écriture miniature impossible : {e}"))?;

    Ok(ThumbnailExportResult {
        ok: true,
        dry_run: false,
        output_path: output_path.display().to_string(),
        width: req.width,
        height: req.height,
        format: fmt,
        file_size_bytes,
        sha256,
        preset: req.preset.clone(),
        world_id: req.world_id.clone(),
        subject_cutout_backend,
    })
}

pub fn export_project_thumbnail(
    req: &ThumbnailExportRequest,
    dry_run: bool,
) -> Result<ThumbnailExportResult, String> {
    let dir = resolve_project_thumbnails_dir(&req.project_id)?;
    export_thumbnail_to_dir(req, &dir, dry_run)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn sample_png_bytes(w: u32, h: u32) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, Rgba([42, 118, 210, 255]));
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .expect("encode sample png");
        out
    }

    fn encode_b64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0];
            let b1 = *chunk.get(1).unwrap_or(&0);
            let b2 = *chunk.get(2).unwrap_or(&0);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[(b2 & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    fn base_req() -> ThumbnailExportRequest {
        ThumbnailExportRequest {
            schema_version: THUMBNAIL_SCHEMA_VERSION.to_owned(),
            project_id: "proj-thumb-test".to_owned(),
            source_image_path: None,
            image_data_base64: None,
            output_name: Some("episode-01".to_owned()),
            format: "png".to_owned(),
            width: 1280,
            height: 720,
            preset: Some("documentary_punch".to_owned()),
            world_id: Some("doc_old_paper".to_owned()),
            background_blur_px: 2.0,
            contrast: 1.15,
            saturation: 1.1,
            vignette: 0.4,
            light_color_hex: Some("#ffcf87".to_owned()),
            light_x_percent: 72.0,
            light_y_percent: 24.0,
            light_intensity: 0.45,
            light_radius_percent: 48.0,
            headline: Some("LE MYSTERE RESOLU".to_owned()),
            badge: Some("ENQUETE".to_owned()),
            accent_color_hex: Some("#facc15".to_owned()),
            dry_run: false,
            cutout_subject: false,
            cutout_outline_hex: None,
        }
    }

    #[test]
    fn thumbnail_request_validation_rejects_bad_schema_and_bounds() {
        let mut bad_schema = base_req();
        bad_schema.image_data_base64 = Some(encode_b64(&sample_png_bytes(8, 8)));
        bad_schema.schema_version = "wrong.v1".to_owned();
        assert!(validate_thumbnail_request(&bad_schema).is_err());

        let mut bad_blur = base_req();
        bad_blur.image_data_base64 = Some(encode_b64(&sample_png_bytes(8, 8)));
        bad_blur.background_blur_px = 42.0;
        assert!(validate_thumbnail_request(&bad_blur).is_err());

        let mut bad_path_name = base_req();
        bad_path_name.image_data_base64 = Some(encode_b64(&sample_png_bytes(8, 8)));
        bad_path_name.output_name = Some("../escape".to_owned());
        assert!(validate_thumbnail_request(&bad_path_name).is_err());

        let no_source = base_req();
        assert!(validate_thumbnail_request(&no_source).is_err());
    }

    #[test]
    fn thumbnail_export_dry_run_creates_no_file() {
        let root = std::env::temp_dir().join(format!(
            "tc-thumb-dry-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let out_dir = root.join("thumbnails");
        let mut req = base_req();
        req.image_data_base64 = Some(encode_b64(&sample_png_bytes(16, 9)));

        let res = export_thumbnail_to_dir(&req, &out_dir, true).expect("dry run ok");
        assert!(res.ok && res.dry_run);
        assert_eq!(res.file_size_bytes, 0);
        assert!(res.sha256.is_empty());
        assert!(!out_dir.exists());
        assert!(!Path::new(&res.output_path).exists());
    }

    #[test]
    fn thumbnail_export_from_source_image_writes_1280x720_png_with_sha256() {
        let root = std::env::temp_dir().join(format!(
            "tc-thumb-src-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).expect("mkdir");
        let src_path = root.join("frame.png");
        fs::write(&src_path, sample_png_bytes(160, 90)).expect("write src");
        let out_dir = root.join("thumbnails");

        let mut req = base_req();
        req.source_image_path = Some(src_path.display().to_string());
        req.background_blur_px = 1.5;

        let res = export_thumbnail_to_dir(&req, &out_dir, false).expect("export ok");
        assert!(res.ok && !res.dry_run);
        assert_eq!(res.width, 1280);
        assert_eq!(res.height, 720);
        assert_eq!(res.format, "png");
        assert_eq!(res.sha256.len(), 64);
        assert!(res.file_size_bytes > 100);

        let written = image::open(&res.output_path).expect("reopen exported png");
        assert_eq!(written.width(), 1280);
        assert_eq!(written.height(), 720);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn thumbnail_export_from_base64_writes_jpg_and_sanitizes_name() {
        let root = std::env::temp_dir().join(format!(
            "tc-thumb-b64-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let out_dir = root.join("thumbnails");

        let mut req = base_req();
        req.image_data_base64 = Some(format!(
            "data:image/png;base64,{}",
            encode_b64(&sample_png_bytes(64, 36))
        ));
        req.output_name = Some("Ma Miniature: Ep 04!".to_owned());
        req.format = "jpg".to_owned();
        req.width = 640;
        req.height = 360;

        let res = export_thumbnail_to_dir(&req, &out_dir, false).expect("export jpg ok");
        assert!(res.ok && !res.dry_run);
        assert_eq!(res.format, "jpg");
        assert!(res.output_path.ends_with(".jpg"));
        assert!(res.output_path.contains("Ma-Miniature_-Ep-04"));
        assert_eq!(res.sha256.len(), 64);

        let written = image::open(&res.output_path).expect("reopen exported jpg");
        assert_eq!(written.width(), 640);
        assert_eq!(written.height(), 360);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn thumbnail_export_with_cutout_subject_sets_backend_and_writes_png() {
        let root = std::env::temp_dir().join("tc_thumb_cutout_test");
        let _ = fs::create_dir_all(&root);
        let src_path = root.join("subject.png");
        let src_img = RgbaImage::from_pixel(64, 64, image::Rgba([220, 80, 40, 255]));
        src_img.save(&src_path).expect("save src");

        let mut req = base_req();
        req.source_image_path = Some(src_path.display().to_string());
        req.cutout_subject = true;
        req.format = "png".to_owned();
        let res = export_thumbnail_to_dir(&req, &root, false).expect("export with cutout");
        assert!(res.subject_cutout_backend.is_some());
        assert!(Path::new(&res.output_path).is_file());
        let _ = fs::remove_dir_all(&root);
    }
}
