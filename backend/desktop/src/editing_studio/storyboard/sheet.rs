//! Rendu statique déterministe du Storyboard :
//! - Cartes d'intention dessinées nativement par le logiciel quand aucun média n'existe.
//! - Extraction 1..N frames fixes sur A-roll / B-roll vidéo (via `background_command`, zéro Edge)
//!   avec incrustation visuelle des modifications prévues (zoom/cadre, texte, GFX, ambiance).
//! - Planches-contacts PNG paginées 4×3 multi-ratios (`16:9`, `9:16`, `1:1`) avec bandeau 64 px
//!   et empreinte versionnée `hash8` pour l'auto-audit multimodal des agents.
//! - Export ZIP autonome des images du storyboard (+ manifeste JSON) en streaming SHA-256,
//!   noms ASCII sans `…`, nettoyage RAII et suivi de progression/annulation.
//! - Construction du manifeste d'animatique sans modifier la `Composition`.

use image::{Rgba, RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::{
    HOOK_WINDOW_US, StoryboardAnimaticPlan, StoryboardAnimaticSlide, StoryboardPlanView,
    StoryboardVideoOverlaySpec, compute_plans_aggregate_hash, now_ms, truncate_chars,
};
use crate::editing_studio::{AudioClipKind, Composition, ScriptVisualDocument};

pub const SHEET_LABEL_HEIGHT_PX: u32 = 64;
pub const STORYBOARD_ZIP_CANCELLED: &str = "Export ZIP annulé.";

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardZipExportEntry {
    pub sequence: u32,
    pub plan_id: String,
    pub act_id: String,
    pub act_label: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub duration_sec: f64,
    pub title: String,
    pub format_id: String,
    pub target_medium: String,
    pub intent: String,
    pub narration_excerpt: String,
    pub on_screen_text: String,
    pub approval_status: String,
    pub image_entry: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardZipExportReport {
    pub project_id: String,
    pub composition_id: String,
    pub aspect_ratio: String,
    pub plan_fingerprints_hash: String,
    pub total_plans: usize,
    pub image_count: usize,
    pub output_path: String,
    pub archive_size_bytes: u64,
    pub sha256: String,
}

fn sanitize_filename_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let collapsed = cleaned.trim_matches('_');
    if collapsed.is_empty() {
        "default".to_owned()
    } else {
        collapsed.to_owned()
    }
}

/// Tronque un segment de nom de fichier en ASCII pur, sans jamais insérer `…` (`U+2026`).
fn truncate_ascii_slug(raw: &str, max_len: usize) -> String {
    let sanitized = sanitize_filename_segment(raw);
    let truncated: String = sanitized.chars().take(max_len.max(1)).collect();
    let trimmed = truncated.trim_matches(|ch| ch == '_' || ch == '-');
    if trimmed.is_empty() {
        "default".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn default_storyboard_zip_filename(
    project_id: &str,
    composition_id: &str,
    act_filter: Option<&str>,
) -> String {
    let safe_project = truncate_ascii_slug(project_id, 28);
    let safe_comp = truncate_ascii_slug(composition_id, 24);
    match act_filter
        .map(str::trim)
        .filter(|act| !act.is_empty() && *act != "all")
    {
        Some(act) => {
            let safe_act = truncate_ascii_slug(act, 20);
            format!("storyboard_{safe_project}_{safe_comp}_{safe_act}.zip")
        }
        None => format!("storyboard_{safe_project}_{safe_comp}.zip"),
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

/// Dimensions exactes d'une vignette ou image exportée en respectant le ratio (`16:9`, `9:16`, `1:1`).
pub fn preview_dimensions_for_aspect(image_width: u32, aspect_ratio: &str) -> (u32, u32) {
    let w = image_width.clamp(160, 1920);
    match aspect_ratio.trim() {
        "9:16" => {
            let capped_w = w.min(1080);
            let h = ((f64::from(capped_w) * 16.0 / 9.0).round() as u32).clamp(240, 1920);
            (capped_w, h)
        }
        "1:1" => {
            let side = w.min(1440);
            (side, side)
        }
        _ => {
            let h = ((f64::from(w) * 9.0 / 16.0).round() as u32).clamp(90, 1080);
            (w, h)
        }
    }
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
    hasher.update(format!("{width}x{height}:nonblack-v3").as_bytes());
    let key = format!("{:x}", hasher.finalize());
    let dest = cache_dir.join(format!("plan_{}_{}.png", plan.sequence, &key[..12]));
    if dest.is_file() {
        return Ok(dest);
    }

    let img = render_plan_tile_image(plan, width.max(160), height.max(90), Some(cache_dir));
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

/// Exporte toutes les images du storyboard dans une archive `.zip` partageable
/// (`images/001_<titre>.png`, ..., + `storyboard-manifest.json` à la racine).
pub fn export_storyboard_images_zip(
    cache_dir: &Path,
    output_zip_path: &Path,
    project_id: &str,
    composition_id: &str,
    aspect_ratio: &str,
    plans: &[StoryboardPlanView],
    image_width: u32,
) -> Result<StoryboardZipExportReport, String> {
    let mut noop = |_: usize, _: usize, _: u32| {};
    export_storyboard_images_zip_with_progress(
        cache_dir,
        output_zip_path,
        project_id,
        composition_id,
        aspect_ratio,
        plans,
        image_width,
        None,
        &mut noop,
    )
}

/// Variante avec suivi de progression plan par plan et annulation coopérative.
#[allow(clippy::too_many_arguments)]
pub fn export_storyboard_images_zip_with_progress(
    cache_dir: &Path,
    output_zip_path: &Path,
    project_id: &str,
    composition_id: &str,
    aspect_ratio: &str,
    plans: &[StoryboardPlanView],
    image_width: u32,
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(usize, usize, u32),
) -> Result<StoryboardZipExportReport, String> {
    if plans.is_empty() {
        return Err("Aucun plan disponible dans le storyboard à exporter.".to_owned());
    }
    let normalized_ratio = match aspect_ratio.trim() {
        "9:16" => "9:16",
        "1:1" => "1:1",
        _ => "16:9",
    };
    let (tile_w, tile_h) = preview_dimensions_for_aspect(image_width.clamp(320, 1920), normalized_ratio);
    let _ = fs::create_dir_all(cache_dir);
    if let Some(parent) = output_zip_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Création du dossier d'export ZIP impossible : {e}"))?;
    }

    write_storyboard_zip_archive(
        cache_dir,
        output_zip_path,
        project_id,
        composition_id,
        normalized_ratio,
        plans,
        tile_w,
        tile_h,
        cancel,
        on_progress,
    )
}

#[cfg(windows)]
struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

#[cfg(windows)]
impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

#[cfg(windows)]
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(windows)]
fn unique_temp_sibling(dest: &Path) -> PathBuf {
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("storyboard.zip");
    parent.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()))
}

#[cfg(windows)]
fn sha256_and_len_streaming(path: &Path) -> Result<(String, u64), String> {
    use std::io::{BufReader, Read};
    let file = fs::File::open(path)
        .map_err(|e| format!("Vérification de l'archive ZIP exportée impossible : {e}"))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let read = reader
            .read(&mut buf)
            .map_err(|e| format!("Lecture en flux de l'archive ZIP impossible : {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        total = total.saturating_add(read as u64);
    }
    Ok((format!("{:x}", hasher.finalize()), total))
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn write_storyboard_zip_archive(
    cache_dir: &Path,
    output_zip_path: &Path,
    project_id: &str,
    composition_id: &str,
    aspect_ratio: &str,
    plans: &[StoryboardPlanView],
    tile_w: u32,
    tile_h: u32,
    cancel: Option<&AtomicBool>,
    on_progress: &mut dyn FnMut(usize, usize, u32),
) -> Result<StoryboardZipExportReport, String> {
    use std::collections::HashSet;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    let mut temp_guard = TempFileGuard::new(unique_temp_sibling(output_zip_path));
    let file = fs::File::create(temp_guard.path())
        .map_err(|e| format!("Création de l'archive ZIP temporaire impossible : {e}"))?;
    let mut archive = ZipWriter::new(file);

    let stored_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated_opts =
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut used_names = HashSet::with_capacity(plans.len());
    let mut manifest_entries = Vec::with_capacity(plans.len());
    let total = plans.len();

    for (idx, plan) in plans.iter().enumerate() {
        if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            return Err(STORYBOARD_ZIP_CANCELLED.to_owned());
        }
        let preview_path = ensure_plan_composite_preview(cache_dir, plan, tile_w, tile_h)?;
        let png_bytes = fs::read(&preview_path).map_err(|e| {
            format!(
                "Lecture de la vignette du plan #{} impossible : {e}",
                plan.sequence
            )
        })?;

        let raw_slug = if !plan.title.trim().is_empty() {
            plan.title.as_str()
        } else {
            plan.plan_id.as_str()
        };
        let slug = truncate_ascii_slug(raw_slug, 36);
        let mut entry_name = format!("images/{:03}_{slug}.png", plan.sequence);
        let mut collision_suffix = 2usize;
        while !used_names.insert(entry_name.clone()) {
            entry_name = format!("images/{:03}_{slug}_{collision_suffix}.png", plan.sequence);
            collision_suffix += 1;
        }

        archive
            .start_file(&entry_name, stored_opts)
            .map_err(|e| format!("Ajout ZIP `{entry_name}` impossible : {e}"))?;
        archive
            .write_all(&png_bytes)
            .map_err(|e| format!("Écriture ZIP `{entry_name}` impossible : {e}"))?;

        manifest_entries.push(StoryboardZipExportEntry {
            sequence: plan.sequence,
            plan_id: plan.plan_id.clone(),
            act_id: plan.act_id.clone(),
            act_label: plan.act_label.clone(),
            start_sec: (plan.start_us.max(0) as f64) / 1_000_000.0,
            end_sec: (plan.end_us.max(0) as f64) / 1_000_000.0,
            duration_sec: (plan.duration_us.max(0) as f64) / 1_000_000.0,
            title: plan.title.clone(),
            format_id: plan.format_id.clone(),
            target_medium: plan.target_medium.clone(),
            intent: plan.intent.clone(),
            narration_excerpt: plan.narration_excerpt.clone(),
            on_screen_text: plan.on_screen_text.clone(),
            approval_status: plan.approval_status.clone(),
            image_entry: entry_name,
        });

        on_progress(idx + 1, total, plan.sequence);
    }

    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(STORYBOARD_ZIP_CANCELLED.to_owned());
    }

    let plan_fingerprints_hash = compute_plans_aggregate_hash(plans, None);
    let manifest_payload = serde_json::json!({
        "schemaVersion": 1,
        "exportedAtMs": now_ms(),
        "projectId": project_id,
        "compositionId": composition_id,
        "aspectRatio": aspect_ratio,
        "planFingerprintsHash": plan_fingerprints_hash,
        "totalPlans": plans.len(),
        "imageCount": manifest_entries.len(),
        "plans": manifest_entries,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_payload)
        .map_err(|e| format!("Sérialisation manifeste storyboard impossible : {e}"))?;

    archive
        .start_file("storyboard-manifest.json", deflated_opts)
        .map_err(|e| format!("Ajout ZIP `storyboard-manifest.json` impossible : {e}"))?;
    archive
        .write_all(&manifest_bytes)
        .map_err(|e| format!("Écriture ZIP `storyboard-manifest.json` impossible : {e}"))?;

    let mut finished = archive
        .finish()
        .map_err(|e| format!("Finalisation de l'archive ZIP impossible : {e}"))?;
    finished
        .flush()
        .map_err(|e| format!("Synchronisation disque de l'archive ZIP impossible : {e}"))?;
    drop(finished);

    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err(STORYBOARD_ZIP_CANCELLED.to_owned());
    }

    if output_zip_path.exists() {
        let _ = fs::remove_file(output_zip_path);
    }
    fs::rename(temp_guard.path(), output_zip_path)
        .map_err(|e| format!("Enregistrement final de l'archive ZIP impossible : {e}"))?;
    temp_guard.disarm();

    let (sha256, archive_size_bytes) = sha256_and_len_streaming(output_zip_path)?;

    Ok(StoryboardZipExportReport {
        project_id: project_id.to_owned(),
        composition_id: composition_id.to_owned(),
        aspect_ratio: aspect_ratio.to_owned(),
        plan_fingerprints_hash,
        total_plans: plans.len(),
        image_count: manifest_entries.len(),
        output_path: output_zip_path.to_string_lossy().into_owned(),
        archive_size_bytes,
        sha256,
    })
}

#[cfg(not(windows))]
#[allow(clippy::too_many_arguments)]
fn write_storyboard_zip_archive(
    _cache_dir: &Path,
    _output_zip_path: &Path,
    _project_id: &str,
    _composition_id: &str,
    _aspect_ratio: &str,
    _plans: &[StoryboardPlanView],
    _tile_w: u32,
    _tile_h: u32,
    _cancel: Option<&AtomicBool>,
    _on_progress: &mut dyn FnMut(usize, usize, u32),
) -> Result<StoryboardZipExportReport, String> {
    let _ = now_ms();
    let _ = Ordering::Acquire;
    Err("L'export ZIP du storyboard est disponible uniquement sous Windows.".to_owned())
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

            let tile = render_plan_tile_image(plan, tile_w, tile_h, Some(cache_dir));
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

    let aspect_ratio = composition.map_or("16:9", |c| {
        if c.height > c.width {
            "9:16"
        } else if c.width == c.height {
            "1:1"
        } else {
            "16:9"
        }
    });
    let (slide_w, slide_h) = preview_dimensions_for_aspect(640, aspect_ratio);

    let mut slides = Vec::with_capacity(plans.len());
    for plan in plans {
        let preview = ensure_plan_composite_preview(cache_dir, plan, slide_w, slide_h)?;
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

/// Détecte un PNG pré-composité du cache Storyboard afin de ne jamais le réutiliser comme source
/// brute (évite double incrustation, upscaling 480→960 et double letterboxing 9:16/1:1).
fn is_cached_storyboard_preview(path: &Path, cache_dir: Option<&Path>) -> bool {
    if let Some(dir) = cache_dir
        && path.starts_with(dir)
    {
        return true;
    }
    let name_looks_baked = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.starts_with("plan_") && name.ends_with(".png"));
    if !name_looks_baked {
        return false;
    }
    path.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|part| part.eq_ignore_ascii_case("storyboard") || part.eq_ignore_ascii_case("track-content-storyboard"))
    })
}

fn render_plan_tile_image(
    plan: &StoryboardPlanView,
    w: u32,
    h: u32,
    cache_dir: Option<&Path>,
) -> RgbaImage {
    let mut canvas = RgbaImage::from_pixel(w, h, Rgba([22, 27, 36, 255]));
    let mut has_base_image = false;

    // 1. Priorité aux médias sources bruts (image/vidéo) ; ignore tout aperçu déjà incrusté du cache.
    let mut candidates = Vec::new();
    if let Some(p) = plan.media_path.as_deref()
        && !p.trim().is_empty()
    {
        candidates.push(p);
    }
    if let Some(vo) = plan.video_overlay.as_ref()
        && !vo.video_path.trim().is_empty()
        && !candidates.contains(&vo.video_path.as_str())
    {
        candidates.push(vo.video_path.as_str());
    }
    if let Some(p) = plan.preview_image_path.as_deref()
        && !p.trim().is_empty()
        && !is_cached_storyboard_preview(Path::new(p), cache_dir)
        && !candidates.contains(&p)
    {
        candidates.push(p);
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

#[cfg(all(test, windows))]
mod zip_export_tests {
    use super::{
        STORYBOARD_ZIP_CANCELLED, default_storyboard_zip_filename, ensure_plan_composite_preview,
        export_storyboard_images_zip, export_storyboard_images_zip_with_progress,
    };
    use crate::editing_studio::storyboard::StoryboardPlanView;
    use image::{Rgba, RgbaImage};
    use std::io::Read;
    use std::sync::atomic::AtomicBool;
    use uuid::Uuid;

    fn sample_plan(seq: u32, title: &str) -> StoryboardPlanView {
        StoryboardPlanView {
            plan_id: format!("plan-{seq:03}"),
            sequence: seq,
            act_id: "act-1".to_owned(),
            act_label: "Acte 1".to_owned(),
            passage_ids: vec![format!("p-{seq}")],
            start_us: i64::from(seq.saturating_sub(1)) * 3_000_000,
            end_us: i64::from(seq) * 3_000_000,
            duration_us: 3_000_000,
            title: title.to_owned(),
            narration_excerpt: format!("Narration du plan {seq}"),
            format_id: "broll".to_owned(),
            target_medium: "motion_graphic".to_owned(),
            intent: format!("Intention visuelle {seq}"),
            focus: "Sujet principal".to_owned(),
            on_screen_text: format!("Chiffre {seq}"),
            motion_note: String::new(),
            transition_out: String::new(),
            sound_cue: String::new(),
            hesitation_note: String::new(),
            is_working_card: false,
            candidate_id: None,
            media_path: None,
            media_sha256: None,
            rights_declared: true,
            preview_image_path: None,
            timing_cues: Vec::new(),
            keyframes: Vec::new(),
            video_overlay: None,
            fingerprint: format!("fp-{seq}"),
            approval_status: "unreviewed".to_owned(),
            human_approved: false,
            human_opened: false,
            open_comment_count: 0,
            warning_codes: Vec::new(),
        }
    }

    #[test]
    fn export_storyboard_images_zip_writes_manifest_and_all_plan_pngs_ascii_only() {
        let root = std::env::temp_dir().join(format!("tc-sb-zip-{}", Uuid::new_v4()));
        let cache = root.join("cache");
        let zip_name = default_storyboard_zip_filename(
            "project_with_a_very_very_long_identifier_for_test",
            "main_composition_with_very_long_name",
            None,
        );
        assert!(zip_name.is_ascii() && !zip_name.contains('\u{2026}'));

        let zip_path = root.join(zip_name);
        let plans = vec![
            sample_plan(1, "Hook 8675 avec un titre extrêmement long qui dépasse trente six caractères"),
            sample_plan(1, "Hook 8675 avec un titre extrêmement long qui dépasse trente six caractères"),
            sample_plan(1, "Hook 8675 avec un titre extrêmement long qui dépasse trente six caractères"),
        ];

        let report = export_storyboard_images_zip(
            &cache, &zip_path, "proj-1", "main", "16:9", &plans, 480,
        )
        .unwrap();

        assert_eq!(report.total_plans, 3);
        assert_eq!(report.image_count, 3);
        assert!(report.archive_size_bytes > 0);
        assert_eq!(report.sha256.len(), 64);

        let file = std::fs::File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert_eq!(archive.len(), 4);

        let mut manifest_raw = String::new();
        archive
            .by_name("storyboard-manifest.json")
            .unwrap()
            .read_to_string(&mut manifest_raw)
            .unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&manifest_raw).unwrap();
        assert_eq!(manifest["imageCount"], 3);
        let entries: Vec<&str> = manifest["plans"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["imageEntry"].as_str().unwrap())
            .collect();
        assert!(entries.iter().all(|name| name.is_ascii() && !name.contains('\u{2026}')));
        assert_ne!(entries[0], entries[1]);
        assert_ne!(entries[1], entries[2]);

        let mut img_bytes = Vec::new();
        archive
            .by_name(entries[0])
            .unwrap()
            .read_to_end(&mut img_bytes)
            .unwrap();
        let decoded = image::load_from_memory(&img_bytes).unwrap();
        assert_eq!(decoded.width(), 480);
        assert_eq!(decoded.height(), 270);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn export_storyboard_zip_ignores_baked_cache_preview_and_cleans_temp_on_cancel() {
        let root = std::env::temp_dir().join(format!("tc-sb-zip-b1-{}", Uuid::new_v4()));
        let cache = root.join("cache");
        std::fs::create_dir_all(&cache).unwrap();

        // Source brute verte 360x640 (9:16)
        let raw_src = root.join("raw_vertical.png");
        RgbaImage::from_pixel(360, 640, Rgba([18, 190, 90, 255]))
            .save(&raw_src)
            .unwrap();

        let mut plan = sample_plan(1, "Vertical");
        plan.media_path = Some(raw_src.to_string_lossy().into_owned());
        // Pré-rendu 480x270 en cache (simule build_board_state)
        let baked_480 = ensure_plan_composite_preview(&cache, &plan, 480, 270).unwrap();
        plan.preview_image_path = Some(baked_480.to_string_lossy().into_owned());
        plan.on_screen_text.clear();

        let zip_path = root.join("vertical.zip");
        export_storyboard_images_zip(&cache, &zip_path, "proj-1", "main", "9:16", &[plan.clone()], 360)
            .unwrap();

        let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
        let mut png_bytes = Vec::new();
        archive
            .by_name("images/001_Vertical.png")
            .unwrap()
            .read_to_end(&mut png_bytes)
            .unwrap();
        let img = image::load_from_memory(&png_bytes).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (360, 640));
        // Le pixel central doit refléter le vert source (pas le letterbox sombre 480x270)
        let center = img.get_pixel(180, 320);
        assert!(center[1] > 150, "expected green source pixel, got {:?}", center);

        // Vérifie nettoyage RAII du fichier .tmp en cas d'annulation
        let cancelled_zip = root.join("cancelled.zip");
        let cancel = AtomicBool::new(true);
        let mut progress = |_: usize, _: usize, _: u32| {};
        let err = export_storyboard_images_zip_with_progress(
            &cache,
            &cancelled_zip,
            "proj-1",
            "main",
            "9:16",
            &[plan],
            360,
            Some(&cancel),
            &mut progress,
        )
        .unwrap_err();
        assert_eq!(err, STORYBOARD_ZIP_CANCELLED);
        assert!(!cancelled_zip.exists());
        let residual_tmps: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(residual_tmps.is_empty(), "residual .tmp found: {:?}", residual_tmps);

        let _ = std::fs::remove_dir_all(root);
    }
}
