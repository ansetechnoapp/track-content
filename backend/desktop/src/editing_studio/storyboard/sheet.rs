//! Rendu statique déterministe du Storyboard :
//! - Cartes d'intention dessinées nativement par le logiciel quand aucun média n'existe.
//! - Extraction 1..N frames fixes sur A-roll / B-roll vidéo (via `background_command`, zéro Edge)
//!   avec incrustation visuelle des modifications prévues (zoom/cadre, texte, GFX, ambiance).
//! - Planches-contacts PNG paginées 4×3 multi-ratios (`16:9`, `9:16`, `1:1`) avec bandeau 64 px
//!   et empreinte versionnée `hash8` pour l'auto-audit multimodal des agents.
//! - Construction du manifeste d'animatique sans modifier la `Composition`.

use image::{Rgba, RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

use super::{
    HOOK_WINDOW_US, StoryboardAnimaticPlan, StoryboardAnimaticSlide, StoryboardPlanView,
    StoryboardVideoOverlaySpec, compute_plans_aggregate_hash, truncate_chars,
};
use crate::editing_studio::{AudioClipKind, Composition, ScriptVisualDocument};

pub const SHEET_LABEL_HEIGHT_PX: u32 = 64;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardSheetPage {
    pub page_index: usize,
    pub plan_ids: Vec<String>,
    pub output_path: String,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardSheetReport {
    pub project_id: String,
    pub composition_id: String,
    pub aspect_ratio: String,
    pub plan_fingerprints_hash: String,
    pub total_plans: usize,
    pub pages: Vec<StoryboardSheetPage>,
}

fn sanitize_filename_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "default".to_owned()
    } else {
        cleaned
    }
}

pub fn storyboard_cache_dir(project_id: &str) -> PathBuf {
    let safe_id = sanitize_filename_segment(project_id);
    let base = crate::desktop_data::root()
        .map(|root| root.join("cache").join("storyboard").join(&safe_id))
        .unwrap_or_else(|_| {
            std::env::temp_dir()
                .join("track-content-storyboard")
                .join(&safe_id)
        });
    let _ = fs::create_dir_all(&base);
    base
}

/// Rend ou récupère depuis le cache SHA-256 l'image statique composite d'un plan
/// (y compris une frame A-roll / B-roll vidéo habillée de ses modifications visuelles,
/// ou une carte d'intention dessinée nativement par Rust).
pub fn ensure_plan_composite_preview(
    cache_dir: &Path,
    plan: &StoryboardPlanView,
    width: u32,
    height: u32,
) -> Result<PathBuf, String> {
    let _ = fs::create_dir_all(cache_dir);
    let mut hasher = Sha256::new();
    hasher.update(plan.fingerprint.as_bytes());
    hasher.update(format!("{width}x{height}:nonblack-v2").as_bytes());
    let key = format!("{:x}", hasher.finalize());
    let dest = cache_dir.join(format!("plan_{}_{}.png", plan.sequence, &key[..12]));
    if dest.is_file() {
        return Ok(dest);
    }

    let img = render_plan_tile_image(plan, width.max(160), height.max(90));
    img.save(&dest)
        .map_err(|e| format!("Écriture vignette storyboard impossible : {e}"))?;
    Ok(dest)
}

fn tile_height_for_aspect(tile_w: u32, aspect_ratio: &str) -> u32 {
    match aspect_ratio.trim() {
        "9:16" => ((f64::from(tile_w) * 16.0 / 9.0).round() as u32).clamp(160, 720),
        "1:1" => tile_w.clamp(140, 560),
        _ => ((f64::from(tile_w) * 9.0 / 16.0).round() as u32).max(90),
    }
}

/// Génère des planches-contacts PNG paginées (par défaut 12 plans par page en grille 4×3)
/// adaptées au ratio réel (`16:9`, `9:16`, `1:1`) avec bandeau enrichi 64 px et nom `hash8`.
pub fn render_storyboard_sheets(
    cache_dir: &Path,
    project_id: &str,
    composition_id: &str,
    aspect_ratio: &str,
    plans: &[StoryboardPlanView],
    per_page: usize,
    sheet_width: u32,
) -> Result<StoryboardSheetReport, String> {
    let _ = fs::create_dir_all(cache_dir);
    let normalized_ratio = match aspect_ratio.trim() {
        "9:16" => "9:16",
        "1:1" => "1:1",
        _ => "16:9",
    };
    let per_page = per_page.clamp(4, 16);
    let total_w = sheet_width.clamp(640, 2560);
    let cols: u32 = if per_page <= 6 { 3 } else { 4 };
    let gutter: u32 = 12;
    let label_h: u32 = SHEET_LABEL_HEIGHT_PX;
    let tile_w = ((total_w.saturating_sub(gutter * (cols + 1))) / cols).max(160);
    let tile_h = tile_height_for_aspect(tile_w, normalized_ratio);

    let plan_fingerprints_hash = compute_plans_aggregate_hash(plans, None);
    let hash8 = &plan_fingerprints_hash[..8.min(plan_fingerprints_hash.len())];
    let safe_comp = sanitize_filename_segment(composition_id);

    let mut pages = Vec::new();
    for (page_idx, chunk) in plans.chunks(per_page).enumerate() {
        let rows = (chunk.len() as u32).div_ceil(cols).max(1);
        let full_w = cols * tile_w + (cols + 1) * gutter;
        let full_h = rows * (tile_h + label_h) + (rows + 1) * gutter;
        let mut canvas = RgbaImage::from_pixel(full_w, full_h, Rgba([16, 19, 25, 255]));
        let mut plan_ids = Vec::with_capacity(chunk.len());

        for (slot_idx, plan) in chunk.iter().enumerate() {
            plan_ids.push(plan.plan_id.clone());
            let col = (slot_idx as u32) % cols;
            let row = (slot_idx as u32) / cols;
            let x = gutter + col * (tile_w + gutter);
            let y = gutter + row * (tile_h + label_h + gutter);

            let tile = render_plan_tile_image(plan, tile_w, tile_h);
            image::imageops::overlay(&mut canvas, &tile, i64::from(x), i64::from(y));

            // Bandeau de métadonnées enrichi (64 px, 3 lignes lisibles) sous la tuile
            fill_rect(
                &mut canvas,
                x,
                y + tile_h,
                tile_w,
                label_h,
                Rgba([25, 30, 39, 255]),
            );
            let status_tag = match plan.approval_status.as_str() {
                "human_approved" => "OK",
                "hesitant" => "HESITE",
                "needs_revision" => "A REVOIR",
                "agent_audited" => "AUDIT",
                _ => "NON RELU",
            };
            let dur_sec = (plan.duration_us.max(0) as f64) / 1_000_000.0;
            let mut badges = String::new();
            if plan.start_us < HOOK_WINDOW_US {
                badges.push_str(" [HOOK]");
            }
            if !plan.hesitation_note.trim().is_empty() || plan.approval_status == "hesitant" {
                badges.push_str(" [?]");
            }
            if plan.open_comment_count > 0 {
                badges.push_str(&format!(" [✎{}]", plan.open_comment_count));
            }
            let fmt = if !plan.format_id.is_empty() {
                plan.format_id.as_str()
            } else {
                plan.target_medium.as_str()
            };
            let header = format!(
                "#{:02} · {} ({dur_sec:.1}s) · {} · [{fmt}]{badges} · {status_tag}",
                plan.sequence,
                format_mmss(plan.start_us),
                truncate_chars(&plan.act_id, 10),
            );
            draw_text_line(
                &mut canvas,
                x + 6,
                y + tile_h + 4,
                tile_w.saturating_sub(12),
                &truncate_chars(&header, 62),
                12,
                true,
                Rgba([230, 236, 244, 255]),
            );

            let intent_source = if !plan.intent.trim().is_empty() {
                plan.intent.as_str()
            } else if !plan.focus.trim().is_empty() {
                plan.focus.as_str()
            } else {
                "Intention à préciser"
            };
            let intent_line = format!("Intention: {}", truncate_chars(intent_source, 46));
            draw_text_line(
                &mut canvas,
                x + 6,
                y + tile_h + 24,
                tile_w.saturating_sub(12),
                &intent_line,
                11,
                false,
                Rgba([144, 198, 232, 255]),
            );

            let sub = truncate_chars(&plan.narration_excerpt, 52);
            draw_text_line(
                &mut canvas,
                x + 6,
                y + tile_h + 42,
                tile_w.saturating_sub(12),
                &sub,
                11,
                false,
                Rgba([162, 174, 192, 255]),
            );
        }

        let out_path = cache_dir.join(format!(
            "storyboard_sheet_{safe_comp}_{hash8}_p{:02}.png",
            page_idx + 1
        ));
        canvas
            .save(&out_path)
            .map_err(|e| format!("Écriture planche storyboard impossible : {e}"))?;
        let bytes = fs::read(&out_path).map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let sha256 = format!("{:x}", hasher.finalize());
        pages.push(StoryboardSheetPage {
            page_index: page_idx + 1,
            plan_ids,
            output_path: out_path.to_string_lossy().into_owned(),
            sha256,
            width: full_w,
            height: full_h,
        });
    }

    Ok(StoryboardSheetReport {
        project_id: project_id.to_owned(),
        composition_id: composition_id.to_owned(),
        aspect_ratio: normalized_ratio.to_owned(),
        plan_fingerprints_hash,
        total_plans: plans.len(),
        pages,
    })
}

/// Construit le plan d'animatique non destructif (voix réelle + images composites fixes).
pub fn build_animatic_plan(
    cache_dir: &Path,
    project_id: &str,
    composition_id: &str,
    document: &ScriptVisualDocument,
    composition: Option<&Composition>,
    plans: &[StoryboardPlanView],
) -> Result<StoryboardAnimaticPlan, String> {
    let mut voice_audio_path: Option<String> = None;
    let mut voice_start_us: i64 = 0;

    if let Some(comp) = composition {
        if let Some(vref) = &document.voice_reference
            && let Some(asset) = comp.assets.iter().find(|a| a.asset_id == vref.asset_id)
        {
            voice_audio_path = Some(asset.path.clone());
            voice_start_us = vref.start_us;
        }
        if voice_audio_path.is_none()
            && let Some(clip) = comp
                .audio_clips
                .iter()
                .find(|c| c.kind == AudioClipKind::Voiceover)
                .or_else(|| comp.audio_clips.first())
            && let Some(asset) = comp.assets.iter().find(|a| a.asset_id == clip.asset_id)
        {
            voice_audio_path = Some(asset.path.clone());
            voice_start_us = clip.start_us;
        }
    }

    let mut slides = Vec::with_capacity(plans.len());
    for plan in plans {
        let preview = ensure_plan_composite_preview(cache_dir, plan, 640, 360)?;
        let badges = plan
            .video_overlay
            .as_ref()
            .map(StoryboardVideoOverlaySpec::modification_badges)
            .unwrap_or_default();
        slides.push(StoryboardAnimaticSlide {
            plan_id: plan.plan_id.clone(),
            sequence: plan.sequence,
            act_label: plan.act_label.clone(),
            start_us: plan.start_us,
            end_us: plan.end_us,
            title: plan.title.clone(),
            narration_excerpt: plan.narration_excerpt.clone(),
            image_path: preview.to_string_lossy().into_owned(),
            approval_status: plan.approval_status.clone(),
            modification_badges: badges,
        });
    }
    let total_duration_us = slides.iter().map(|s| s.end_us).max().unwrap_or(0);

    Ok(StoryboardAnimaticPlan {
        project_id: project_id.to_owned(),
        composition_id: composition_id.to_owned(),
        total_duration_us,
        voice_audio_path,
        voice_start_us,
        slides,
    })
}

fn render_plan_tile_image(plan: &StoryboardPlanView, w: u32, h: u32) -> RgbaImage {
    let mut canvas = RgbaImage::from_pixel(w, h, Rgba([22, 27, 36, 255]));
    let mut has_base_image = false;

    // 1. Si image fixe ou vidéo disponible sur disque -> charger en object-fit: contain.
    let mut candidates = Vec::new();
    if let Some(p) = plan.preview_image_path.as_deref()
        && !p.trim().is_empty()
    {
        candidates.push(p);
    }
    if let Some(p) = plan.media_path.as_deref()
        && !p.trim().is_empty()
        && !candidates.contains(&p)
    {
        candidates.push(p);
    }
    if let Some(vo) = plan.video_overlay.as_ref()
        && !vo.video_path.trim().is_empty()
        && !candidates.contains(&vo.video_path.as_str())
    {
        candidates.push(vo.video_path.as_str());
    }
    for path in candidates {
        let p = Path::new(path);
        if !p.is_file() {
            continue;
        }
        let is_video_ext = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "mp4" | "mov" | "webm" | "mkv"));
        if is_video_ext {
            let raw_sample = plan
                .video_overlay
                .as_ref()
                .map(|v| v.sample_time_sec)
                .unwrap_or(0.0);
            let dur_sec = (plan.duration_us.max(0) as f64) / 1_000_000.0;
            // Évite l'échantillonnage noir à t = 0.0 s (fade-in / intro d'animation).
            let sample = if raw_sample.is_finite() && raw_sample > 0.05 {
                raw_sample
            } else if dur_sec.is_finite() && dur_sec > 0.4 {
                (dur_sec * 0.35).clamp(0.4, 2.5)
            } else {
                0.5
            };
            if let Some(frame) = decode_video_still(p, sample, dur_sec, w, h) {
                compose_contain(&mut canvas, &frame);
                has_base_image = true;
                break;
            }
        } else if let Ok(decoded) = image::open(p) {
            compose_contain(&mut canvas, &decoded.to_rgba8());
            has_base_image = true;
            break;
        }
    }

    // 2. Si aucun média disponible -> carte d'intention dessinée nativement par le logiciel.
    if !has_base_image {
        draw_intention_card(&mut canvas, plan);
    }

    // 3. Superposition visuelle des modifications prévues (A-roll / B-roll / texte à l'écran).
    if let Some(vo) = &plan.video_overlay {
        draw_video_overlay_preview(&mut canvas, vo);
    } else if !plan.on_screen_text.trim().is_empty() && has_base_image {
        let bar_h = (h / 5).clamp(22, 46);
        fill_rect(
            &mut canvas,
            8,
            h.saturating_sub(bar_h + 8),
            w.saturating_sub(16),
            bar_h,
            Rgba([14, 18, 24, 210]),
        );
        draw_text_line(
            &mut canvas,
            14,
            h.saturating_sub(bar_h + 2),
            w.saturating_sub(28),
            &truncate_chars(&plan.on_screen_text, 42),
            13,
            true,
            Rgba([248, 250, 252, 255]),
        );
    }

    // 4. Ruban d'alerte si carte de travail provisoire.
    if plan.is_working_card {
        fill_rect(&mut canvas, 0, 0, w, 22, Rgba([180, 92, 24, 230]));
        draw_text_line(
            &mut canvas,
            8,
            3,
            w.saturating_sub(16),
            "CARTE DE TRAVAIL (BLOQUEE AU MONTAGE)",
            11,
            true,
            Rgba([255, 250, 240, 255]),
        );
    }

    canvas
}

fn draw_intention_card(canvas: &mut RgbaImage, plan: &StoryboardPlanView) {
    let (w, h) = (canvas.width(), canvas.height());
    let accent = match plan.target_medium.as_str() {
        "video_clip" | "ai_video_clip" => Rgba([36, 132, 168, 255]),
        "motion_graphic" | "text_graphic" => Rgba([116, 86, 178, 255]),
        "local_image" | "flow_image" => Rgba([44, 148, 118, 255]),
        _ => Rgba([92, 108, 130, 255]),
    };
    fill_rect(canvas, 0, 0, w, 6, accent);
    let badge = format!(
        "{} · {} vignette(s)",
        plan.target_medium.to_uppercase(),
        plan.keyframes.len().max(1)
    );
    draw_text_line(
        canvas,
        12,
        14,
        w.saturating_sub(24),
        &badge,
        11,
        true,
        accent,
    );
    let main_line = if !plan.intent.trim().is_empty() {
        plan.intent.as_str()
    } else if !plan.focus.trim().is_empty() {
        plan.focus.as_str()
    } else {
        plan.title.as_str()
    };
    draw_text_line(
        canvas,
        12,
        34,
        w.saturating_sub(24),
        &truncate_chars(main_line, 64),
        14,
        true,
        Rgba([238, 242, 248, 255]),
    );
    if !plan.on_screen_text.trim().is_empty() {
        let box_y = h.saturating_sub(42);
        fill_rect(
            canvas,
            12,
            box_y,
            w.saturating_sub(24),
            30,
            Rgba([34, 42, 56, 255]),
        );
        draw_text_line(
            canvas,
            18,
            box_y + 7,
            w.saturating_sub(36),
            &truncate_chars(&plan.on_screen_text, 44),
            12,
            true,
            Rgba([244, 210, 112, 255]),
        );
    }
}

fn draw_video_overlay_preview(canvas: &mut RgbaImage, vo: &StoryboardVideoOverlaySpec) {
    let (w, h) = (canvas.width(), canvas.height());
    if !vo.crop_or_zoom.trim().is_empty() {
        let inset_x = (w / 10).max(8);
        let inset_y = (h / 10).max(6);
        stroke_rect(
            canvas,
            inset_x,
            inset_y,
            w.saturating_sub(inset_x * 2),
            h.saturating_sub(inset_y * 2),
            Rgba([56, 189, 248, 230]),
        );
    }
    let summary = vo.modification_badges().join(" · ");
    fill_rect(canvas, 8, 8, w.saturating_sub(16), 24, Rgba([12, 18, 28, 215]));
    draw_text_line(
        canvas,
        14,
        12,
        w.saturating_sub(28),
        &truncate_chars(&summary, 52),
        11,
        true,
        Rgba([122, 200, 197, 255]),
    );
    if !vo.overlay_text.trim().is_empty() {
        let bar_h = 28.min(h / 3);
        fill_rect(
            canvas,
            12,
            h.saturating_sub(bar_h + 10),
            w.saturating_sub(24),
            bar_h,
            Rgba([15, 20, 30, 220]),
        );
        draw_text_line(
            canvas,
            18,
            h.saturating_sub(bar_h + 4),
            w.saturating_sub(36),
            &truncate_chars(&vo.overlay_text, 44),
            13,
            true,
            Rgba([255, 232, 130, 255]),
        );
    }
}

fn is_frame_nearly_black(img: &RgbaImage) -> bool {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return true;
    }
    let step_x = (w / 12).max(1);
    let step_y = (h / 8).max(1);
    let mut sum_luma = 0.0_f64;
    let mut count = 0u64;
    let mut y = step_y / 2;
    while y < h {
        let mut x = step_x / 2;
        while x < w {
            let px = img.get_pixel(x, y);
            let luma = 0.299 * f64::from(px[0]) + 0.587 * f64::from(px[1]) + 0.114 * f64::from(px[2]);
            sum_luma += luma;
            count += 1;
            x += step_x;
        }
        y += step_y;
    }
    count == 0 || (sum_luma / (count as f64)) < 12.0
}

fn push_unique_seek(attempts: &mut Vec<f64>, candidate: f64) {
    if !candidate.is_finite() {
        return;
    }
    let clamped = candidate.max(0.0);
    if attempts.iter().all(|existing| (*existing - clamped).abs() > 0.08) {
        attempts.push(clamped);
    }
}

fn decode_video_still(
    path: &Path,
    time_sec: f64,
    duration_sec: f64,
    w: u32,
    h: u32,
) -> Option<RgbaImage> {
    let ffmpeg = crate::editing_studio::motion_craft::local_ffmpeg_exe();
    let mut attempts = Vec::new();
    push_unique_seek(&mut attempts, time_sec);
    if duration_sec.is_finite() && duration_sec > 0.4 {
        push_unique_seek(&mut attempts, (duration_sec * 0.35).clamp(0.4, 2.5));
        push_unique_seek(&mut attempts, (duration_sec * 0.65).clamp(0.8, 4.5));
    }
    push_unique_seek(&mut attempts, 1.2);
    push_unique_seek(&mut attempts, 0.0);

    let mut fallback: Option<RgbaImage> = None;
    for seek_sec in attempts {
        let Ok(output) = crate::system_command::background_command(&ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss"])
            .arg(format!("{seek_sec:.3}"))
            .arg("-i")
            .arg(path)
            .args(["-frames:v", "1", "-vf"])
            .arg(format!(
                "scale='min({w},iw)':'min({h},ih)':force_original_aspect_ratio=decrease"
            ))
            .args(["-f", "image2pipe", "-vcodec", "png", "-"])
            .output()
        else {
            continue;
        };
        if output.status.success()
            && !output.stdout.is_empty()
            && let Ok(img) = image::load_from_memory(&output.stdout)
        {
            let rgba = img.to_rgba8();
            if !is_frame_nearly_black(&rgba) {
                return Some(rgba);
            }
            if fallback.is_none() {
                fallback = Some(rgba);
            }
        }
    }
    fallback
}

fn compose_contain(canvas: &mut RgbaImage, src: &RgbaImage) {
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

fn fill_rect(canvas: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    let max_x = x.saturating_add(w).min(canvas.width());
    let max_y = y.saturating_add(h).min(canvas.height());
    let a = f32::from(color[3]) / 255.0;
    for py in y.min(canvas.height())..max_y {
        for px in x.min(canvas.width())..max_x {
            let dst = canvas.get_pixel_mut(px, py);
            for c in 0..3 {
                let blended = f32::from(color[c]) * a + f32::from(dst[c]) * (1.0 - a);
                dst[c] = blended.round().clamp(0.0, 255.0) as u8;
            }
            dst[3] = 255;
        }
    }
}

fn stroke_rect(canvas: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    fill_rect(canvas, x, y, w, 2, color);
    fill_rect(canvas, x, y.saturating_add(h).saturating_sub(2), w, 2, color);
    fill_rect(canvas, x, y, 2, h, color);
    fill_rect(canvas, x.saturating_add(w).saturating_sub(2), y, 2, h, color);
}

#[cfg(windows)]
fn draw_text_line(
    canvas: &mut RgbaImage,
    x: u32,
    y: u32,
    max_width: u32,
    text: &str,
    font_px: u32,
    bold: bool,
    color: Rgba<u8>,
) {
    use crate::editing_studio::preview_text::{HorizontalAlign, rasterize_text};
    let Some(mask) = rasterize_text(text, font_px, bold, HorizontalAlign::Left, max_width.max(16))
    else {
        return;
    };
    for (idx, cov) in mask.coverage.iter().enumerate() {
        if *cov == 0 {
            continue;
        }
        let px = x + (idx as u32 % mask.width);
        let py = y + (idx as u32 / mask.width);
        if px >= canvas.width() || py >= canvas.height() {
            continue;
        }
        let alpha = (f32::from(*cov) / 255.0) * (f32::from(color[3]) / 255.0);
        let dst = canvas.get_pixel_mut(px, py);
        for c in 0..3 {
            let blended = f32::from(color[c]) * alpha + f32::from(dst[c]) * (1.0 - alpha);
            dst[c] = blended.round().clamp(0.0, 255.0) as u8;
        }
        dst[3] = 255;
    }
}

/// Limite connue hors Windows : `preview_text::rasterize_text` s'appuie sur DirectWrite/GDI.
/// Sous Linux/macOS (CI), les bandeaux sont rendus par des barres proportionnelles non bloquantes.
#[cfg(not(windows))]
fn draw_text_line(
    canvas: &mut RgbaImage,
    x: u32,
    y: u32,
    max_width: u32,
    text: &str,
    _font_px: u32,
    _bold: bool,
    color: Rgba<u8>,
) {
    let bar_w = ((text.chars().count() as u32) * 5).min(max_width);
    fill_rect(canvas, x, y + 4, bar_w, 4, color);
}

fn format_mmss(us: i64) -> String {
    let total_sec = (us.max(0) / 1_000_000) as u64;
    format!("{:02}:{:02}", total_sec / 60, total_sec % 60)
}

#[cfg(test)]
mod nonblack_tests {
    use super::is_frame_nearly_black;
    use image::{Rgba, RgbaImage};

    #[test]
    fn is_frame_nearly_black_detects_dark_vs_visible_frames() {
        let dark = RgbaImage::from_pixel(64, 36, Rgba([4, 5, 6, 255]));
        assert!(is_frame_nearly_black(&dark));
        let bright = RgbaImage::from_pixel(64, 36, Rgba([96, 110, 128, 255]));
        assert!(!is_frame_nearly_black(&bright));
    }
}
