//! Socle Live/Audio SQLite, preuves visuelles/audio et brûlage d'annotations vectorielles (Lot VR1).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use image::imageops;
use resvg::tiny_skia;
use resvg::usvg;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::composition::Composition;
use super::media::hash_file;
use super::preview_capture::{PreviewCaptureOptions, capture_composition_preview_from_store};
use super::store::{StudioStore, Version};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReviewAnnotationShape {
    Pin {
        #[serde(rename = "xPct")]
        x_pct: f64,
        #[serde(rename = "yPct")]
        y_pct: f64,
        color: String,
    },
    Arrow {
        #[serde(rename = "x1Pct")]
        x1_pct: f64,
        #[serde(rename = "y1Pct")]
        y1_pct: f64,
        #[serde(rename = "x2Pct")]
        x2_pct: f64,
        #[serde(rename = "y2Pct")]
        y2_pct: f64,
        color: String,
    },
    Box {
        #[serde(rename = "xPct")]
        x_pct: f64,
        #[serde(rename = "yPct")]
        y_pct: f64,
        #[serde(rename = "wPct")]
        w_pct: f64,
        #[serde(rename = "hPct")]
        h_pct: f64,
        color: String,
    },
    Circle {
        #[serde(rename = "xPct")]
        x_pct: f64,
        #[serde(rename = "yPct")]
        y_pct: f64,
        #[serde(rename = "rxPct")]
        rx_pct: f64,
        #[serde(rename = "ryPct")]
        ry_pct: f64,
        color: String,
    },
    Freehand {
        points: Vec<[f64; 2]>,
        color: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReviewAnnotationPayload {
    #[serde(default)]
    pub shapes: Vec<ReviewAnnotationShape>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommentReviewMeta {
    #[serde(default = "default_source_kind")]
    pub source_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_timestamp_us: Option<i64>,
    #[serde(default)]
    pub is_global: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_clip_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_track_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_in_clip_us: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript_excerpt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation: Option<ReviewAnnotationPayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotated_proof_path: Option<String>,
}

fn default_source_kind() -> String {
    "render".to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedLiveProof {
    pub version_id: String,
    pub frame_index: u64,
    pub pts: i64,
    pub time_base_num: u32,
    pub time_base_den: u32,
    pub timestamp_us: i64,
    pub proof_path: String,
    pub proof_sha256: String,
    pub source_kind: String,
}

pub fn ensure_meta_table(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS studio_comment_meta (
            comment_id TEXT PRIMARY KEY REFERENCES studio_comments(comment_id) ON DELETE CASCADE,
            source_kind TEXT NOT NULL DEFAULT 'render',
            composition_id TEXT,
            composition_revision INTEGER,
            end_timestamp_us INTEGER,
            is_global INTEGER NOT NULL DEFAULT 0,
            category_tag TEXT,
            target_clip_id TEXT,
            target_track_id TEXT,
            offset_in_clip_us INTEGER,
            transcript_excerpt TEXT,
            annotation_json TEXT,
            annotated_proof_path TEXT,
            updated_at_ms INTEGER NOT NULL
        );",
    )
    .map_err(|e| format!("Impossible de créer studio_comment_meta : {e}"))
}

pub fn upsert_comment_meta(
    conn: &Connection,
    comment_id: &str,
    meta: &CommentReviewMeta,
) -> Result<(), String> {
    ensure_meta_table(conn)?;
    let annotation_json = meta
        .annotation
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| format!("Sérialisation annotation_json impossible : {e}"))?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO studio_comment_meta (
            comment_id, source_kind, composition_id, composition_revision,
            end_timestamp_us, is_global, category_tag, target_clip_id,
            target_track_id, offset_in_clip_us, transcript_excerpt,
            annotation_json, annotated_proof_path, updated_at_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        ON CONFLICT(comment_id) DO UPDATE SET
            source_kind = excluded.source_kind,
            composition_id = excluded.composition_id,
            composition_revision = excluded.composition_revision,
            end_timestamp_us = excluded.end_timestamp_us,
            is_global = excluded.is_global,
            category_tag = excluded.category_tag,
            target_clip_id = excluded.target_clip_id,
            target_track_id = excluded.target_track_id,
            offset_in_clip_us = excluded.offset_in_clip_us,
            transcript_excerpt = excluded.transcript_excerpt,
            annotation_json = excluded.annotation_json,
            annotated_proof_path = excluded.annotated_proof_path,
            updated_at_ms = excluded.updated_at_ms;",
        params![
            comment_id,
            meta.source_kind,
            meta.composition_id,
            meta.composition_revision.map(|v| v as i64),
            meta.end_timestamp_us,
            if meta.is_global { 1_i64 } else { 0_i64 },
            meta.category_tag,
            meta.target_clip_id,
            meta.target_track_id,
            meta.offset_in_clip_us,
            meta.transcript_excerpt,
            annotation_json,
            meta.annotated_proof_path,
            now_ms,
        ],
    )
    .map_err(|e| format!("Échec upsert_comment_meta({comment_id}) : {e}"))?;
    Ok(())
}

pub fn load_comment_meta(
    conn: &Connection,
    comment_id: &str,
) -> Result<Option<CommentReviewMeta>, String> {
    let table_exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='studio_comment_meta')",
            [],
            |row| row.get(0),
        )
        .unwrap_or(false);
    if !table_exists {
        return Ok(None);
    }

    let row = conn
        .query_row(
            "SELECT source_kind, composition_id, composition_revision, end_timestamp_us,
                    is_global, category_tag, target_clip_id, target_track_id,
                    offset_in_clip_us, transcript_excerpt, annotation_json, annotated_proof_path
             FROM studio_comment_meta WHERE comment_id = ?1",
            params![comment_id],
            |r| {
                let comp_rev: Option<i64> = r.get(2)?;
                let is_global_i: i64 = r.get(4)?;
                let ann_json: Option<String> = r.get(10)?;
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    comp_rev.map(|v| v.max(0) as u64),
                    r.get::<_, Option<i64>>(3)?,
                    is_global_i != 0,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    ann_json,
                    r.get::<_, Option<String>>(11)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Échec load_comment_meta({comment_id}) : {e}"))?;

    let Some((
        source_kind,
        composition_id,
        composition_revision,
        end_timestamp_us,
        is_global,
        category_tag,
        target_clip_id,
        target_track_id,
        offset_in_clip_us,
        transcript_excerpt,
        ann_json,
        annotated_proof_path,
    )) = row
    else {
        return Ok(None);
    };

    let annotation = ann_json
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(serde_json::from_str::<ReviewAnnotationPayload>)
        .transpose()
        .map_err(|e| format!("Désérialisation annotation_json invalide : {e}"))?;

    Ok(Some(CommentReviewMeta {
        source_kind,
        composition_id,
        composition_revision,
        end_timestamp_us,
        is_global,
        category_tag,
        target_clip_id,
        target_track_id,
        offset_in_clip_us,
        transcript_excerpt,
        annotation,
        annotated_proof_path,
    }))
}

pub fn ensure_live_composition_version(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
) -> Result<Version, String> {
    let comp = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| format!("Composition introuvable : {composition_id}"))?;

    let render_id = format!("live_render_{}", comp.composition_id);
    let version_id = format!("live_comp_{}", comp.composition_id);
    let storage_path = format!("live://composition/{}", comp.composition_id);
    let duration_us = comp.duration_us().max(1_000_000);
    let fps_num = comp.fps_num.max(1);
    let fps_den = comp.fps_den.max(1);
    let fps = (fps_num as f64 / fps_den as f64).max(1.0);
    let frame_count = ((duration_us as f64 / 1_000_000.0) * fps).ceil().max(1.0) as u64;
    let sha256 = format!("{:x}", Sha256::digest(version_id.as_bytes()));
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let render_name = format!("Montage en direct · {}", comp.name);
    let request_id = format!("req_{version_id}");

    store
        .database
        .connection
        .execute(
            "INSERT OR IGNORE INTO studio_renders (render_id, project_id, name, created_at_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![render_id, project_id, render_name, now_ms],
        )
        .map_err(|e| format!("Impossible d'insérer studio_renders live : {e}"))?;

    store
        .database
        .connection
        .execute(
            "INSERT INTO studio_versions (
                version_id, render_id, version_number, storage_path, sha256,
                duration_us, width, height, frame_count, fps_num, fps_den,
                time_base_num, time_base_den,
                codec, origin, request_id, created_at_ms
             ) VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, ?9, 'composition', 'live_composition', ?11, ?12)
             ON CONFLICT(version_id) DO UPDATE SET
                duration_us = excluded.duration_us,
                width = excluded.width,
                height = excluded.height,
                frame_count = excluded.frame_count,
                fps_num = excluded.fps_num,
                fps_den = excluded.fps_den",
            params![
                version_id,
                render_id,
                storage_path,
                sha256,
                duration_us,
                comp.width as i64,
                comp.height as i64,
                frame_count as i64,
                fps_num as i64,
                fps_den as i64,
                request_id,
                now_ms,
            ],
        )
        .map_err(|e| format!("Impossible d'upsert studio_versions live : {e}"))?;

    store.version(&version_id)
}

pub fn is_composition_audio_only(comp: &Composition) -> bool {
    comp.video_clips.is_empty()
        && comp.image_clips.is_empty()
        && comp.text_clips.is_empty()
        && comp.graphic_clips.is_empty()
        && comp.quiz_clips.is_empty()
        && comp.image_sequencers.is_empty()
}

pub fn prepare_live_composition_proof(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
    timestamp_us: i64,
    end_timestamp_us: Option<i64>,
    transcript_excerpt: Option<&str>,
    proofs_dir: &Path,
) -> Result<PreparedLiveProof, String> {
    fs::create_dir_all(proofs_dir)
        .map_err(|e| format!("Impossible de créer le dossier preuves : {e}"))?;
    let version = ensure_live_composition_version(store, project_id, composition_id)?;
    let comp = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| format!("Composition introuvable : {composition_id}"))?;

    let clamped_ts = timestamp_us.max(0);
    let fps = (comp.fps_num.max(1) as f64 / comp.fps_den.max(1) as f64).max(1.0);
    let raw_frame_index = ((clamped_ts as f64 / 1_000_000.0) * fps).round().max(0.0) as u64;
    let frame_index = raw_frame_index.min(version.frame_count.saturating_sub(1));

    if is_composition_audio_only(&comp) {
        let out_path = proofs_dir.join(format!("live-audio-{clamped_ts}.png"));
        render_audio_proof_png(
            &comp,
            clamped_ts,
            end_timestamp_us,
            transcript_excerpt,
            &out_path,
        )?;
        let proof_sha256 = hash_file(&out_path)?;
        return Ok(PreparedLiveProof {
            version_id: version.version_id,
            frame_index,
            pts: frame_index as i64,
            time_base_num: version.time_base_num,
            time_base_den: version.time_base_den,
            timestamp_us: clamped_ts,
            proof_path: out_path.to_string_lossy().into_owned(),
            proof_sha256,
            source_kind: "composition_audio".to_owned(),
        });
    }

    let out_path = proofs_dir.join(format!("live-frame-{frame_index:010}.png"));
    let options = PreviewCaptureOptions {
        project_id: project_id.to_owned(),
        composition_id: composition_id.to_owned(),
        timecode_sec: Some(clamped_ts as f64 / 1_000_000.0),
        contact_sheet_count: None,
        width: Some(960),
        output_path: Some(out_path.clone()),
        start_sec: None,
        end_sec: None,
    };
    capture_composition_preview_from_store(store, &options)?;
    let proof_sha256 = hash_file(&out_path)?;
    Ok(PreparedLiveProof {
        version_id: version.version_id,
        frame_index,
        pts: frame_index as i64,
        time_base_num: version.time_base_num,
        time_base_den: version.time_base_den,
        timestamp_us: clamped_ts,
        proof_path: out_path.to_string_lossy().into_owned(),
        proof_sha256,
        source_kind: "composition_video".to_owned(),
    })
}

fn format_tc_ms(us: i64) -> String {
    let total_ms = (us.max(0) / 1000) as u64;
    let mins = total_ms / 60_000;
    let secs = (total_ms % 60_000) / 1000;
    let ms = total_ms % 1000;
    format!("{mins:02}:{secs:02}.{ms:03}")
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_audio_proof_png(
    comp: &Composition,
    timestamp_us: i64,
    end_timestamp_us: Option<i64>,
    transcript_excerpt: Option<&str>,
    out_path: &Path,
) -> Result<(), String> {
    let w = 960_u32;
    let h = 320_u32;
    let tc_label = match end_timestamp_us {
        Some(end) if end > timestamp_us => {
            format!("{} -&gt; {}", format_tc_ms(timestamp_us), format_tc_ms(end))
        }
        _ => format_tc_ms(timestamp_us),
    };
    let title = escape_xml(&format!("Revue Audio · {}", comp.name));
    let active_tracks: Vec<String> = comp
        .audio_clips
        .iter()
        .filter(|c| timestamp_us >= c.start_us && timestamp_us <= c.start_us + c.duration_us)
        .map(|c| format!("{:?}", c.kind))
        .take(4)
        .collect();
    let tracks_text = if active_tracks.is_empty() {
        format!("{} pistes audio", comp.audio_clips.len())
    } else {
        escape_xml(&active_tracks.join(" · "))
    };
    let excerpt = transcript_excerpt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let truncated: String = s.chars().take(90).collect();
            escape_xml(&truncated)
        })
        .unwrap_or_else(|| "Aucun extrait de transcription".to_owned());

    let mut bars = String::new();
    for i in 0..48_u32 {
        let x = 32 + i * 18;
        let bar_h = 24 + ((i * 37 + (timestamp_us.unsigned_abs() as u32 % 53)) % 88);
        let y = 185_u32.saturating_sub(bar_h / 2);
        let fill = if i == 24 { "#f59e0b" } else { "#7ac8c5" };
        bars.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"10\" height=\"{bar_h}\" rx=\"3\" fill=\"{fill}\" opacity=\"0.85\"/>"
        ));
    }

    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">
            <rect width=\"{w}\" height=\"{h}\" fill=\"#0d1017\"/>
            <rect x=\"20\" y=\"20\" width=\"920\" height=\"280\" rx=\"12\" fill=\"#151b26\" stroke=\"#2a3447\" stroke-width=\"1.5\"/>
            <text x=\"36\" y=\"56\" fill=\"#f3f6fc\" font-family=\"sans-serif\" font-size=\"20\" font-weight=\"bold\">{title}</text>
            <rect x=\"700\" y=\"34\" width=\"220\" height=\"32\" rx=\"8\" fill=\"#1f293a\" stroke=\"#7ac8c5\" stroke-width=\"1\"/>
            <text x=\"810\" y=\"55\" fill=\"#7ac8c5\" font-family=\"monospace\" font-size=\"15\" text-anchor=\"middle\">{tc_label}</text>
            <text x=\"36\" y=\"84\" fill=\"#9aa7bd\" font-family=\"sans-serif\" font-size=\"14\">{tracks_text}</text>
            {bars}
            <text x=\"36\" y=\"272\" fill=\"#d7e0ef\" font-family=\"sans-serif\" font-size=\"14\">{excerpt}</text>
        </svg>"
    );

    rasterize_svg_to_png(&svg, w, h, out_path)
}

pub fn render_annotated_proof_png(
    clean_proof_path: &Path,
    annotation: &ReviewAnnotationPayload,
) -> Result<PathBuf, String> {
    let base_img = image::open(clean_proof_path)
        .map_err(|e| format!("Impossible d'ouvrir la preuve propre : {e}"))?
        .to_rgba8();
    let (w, h) = base_img.dimensions();
    let wf = w as f64;
    let hf = h as f64;

    let mut svg_items = String::new();
    for (idx, shape) in annotation.shapes.iter().enumerate() {
        let num = idx + 1;
        match shape {
            ReviewAnnotationShape::Pin { x_pct, y_pct, color } => {
                let cx = (x_pct / 100.0) * wf;
                let cy = (y_pct / 100.0) * hf;
                let c = escape_xml(color);
                svg_items.push_str(&format!(
                    "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"14\" fill=\"{c}\" stroke=\"#ffffff\" stroke-width=\"2.5\"/>
                     <text x=\"{cx:.1}\" y=\"{:.1}\" fill=\"#ffffff\" font-family=\"sans-serif\" font-size=\"12\" font-weight=\"bold\" text-anchor=\"middle\">{num}</text>",
                    cy + 4.5
                ));
            }
            ReviewAnnotationShape::Arrow { x1_pct, y1_pct, x2_pct, y2_pct, color } => {
                let x1 = (x1_pct / 100.0) * wf;
                let y1 = (y1_pct / 100.0) * hf;
                let x2 = (x2_pct / 100.0) * wf;
                let y2 = (y2_pct / 100.0) * hf;
                let angle = (y2 - y1).atan2(x2 - x1);
                let head_len = 14.0;
                let a1 = angle + std::f64::consts::PI * 0.82;
                let a2 = angle - std::f64::consts::PI * 0.82;
                let hx1 = x2 + head_len * a1.cos();
                let hy1 = y2 + head_len * a1.sin();
                let hx2 = x2 + head_len * a2.cos();
                let hy2 = y2 + head_len * a2.sin();
                let c = escape_xml(color);
                svg_items.push_str(&format!(
                    "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" stroke=\"{c}\" stroke-width=\"3.5\" stroke-linecap=\"round\"/>
                     <polygon points=\"{x2:.1},{y2:.1} {hx1:.1},{hy1:.1} {hx2:.1},{hy2:.1}\" fill=\"{c}\"/>"
                ));
            }
            ReviewAnnotationShape::Box { x_pct, y_pct, w_pct, h_pct, color } => {
                let x = (x_pct / 100.0) * wf;
                let y = (y_pct / 100.0) * hf;
                let rw = (w_pct / 100.0) * wf;
                let rh = (h_pct / 100.0) * hf;
                let c = escape_xml(color);
                svg_items.push_str(&format!(
                    "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{rw:.1}\" height=\"{rh:.1}\" fill=\"{c}\" fill-opacity=\"0.14\" stroke=\"{c}\" stroke-width=\"3\"/>"
                ));
            }
            ReviewAnnotationShape::Circle { x_pct, y_pct, rx_pct, ry_pct, color } => {
                let cx = (x_pct / 100.0) * wf;
                let cy = (y_pct / 100.0) * hf;
                let rx = (rx_pct / 100.0) * wf;
                let ry = (ry_pct / 100.0) * hf;
                let c = escape_xml(color);
                svg_items.push_str(&format!(
                    "<ellipse cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{rx:.1}\" ry=\"{ry:.1}\" fill=\"{c}\" fill-opacity=\"0.14\" stroke=\"{c}\" stroke-width=\"3\"/>"
                ));
            }
            ReviewAnnotationShape::Freehand { points, color } => {
                if points.len() >= 2 {
                    let pts: Vec<String> = points
                        .iter()
                        .map(|[px, py]| format!("{:.1},{:.1}", (px / 100.0) * wf, (py / 100.0) * hf))
                        .collect();
                    let c = escape_xml(color);
                    svg_items.push_str(&format!(
                        "<polyline points=\"{}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"3.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                        pts.join(" ")
                    ));
                }
            }
        }
    }

    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">{svg_items}</svg>"
    );

    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_str(&svg, &opt)
        .map_err(|e| format!("SVG annotation invalide : {e}"))?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| "Impossible d'allouer le pixmap d'annotation.".to_owned())?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());

    let overlay_img = image::RgbaImage::from_raw(w, h, pixmap.take())
        .ok_or_else(|| "Conversion pixmap -> RgbaImage échouée.".to_owned())?;
    let mut combined = base_img;
    imageops::overlay(&mut combined, &overlay_img, 0, 0);

    let stem = clean_proof_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("proof");
    let out_path = clean_proof_path.with_file_name(format!("{stem}-annotated.png"));
    combined
        .save(&out_path)
        .map_err(|e| format!("Impossible d'écrire la preuve annotée : {e}"))?;
    Ok(out_path)
}

fn rasterize_svg_to_png(svg: &str, w: u32, h: u32, out_path: &Path) -> Result<(), String> {
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_str(svg, &opt)
        .map_err(|e| format!("SVG audio proof invalide : {e}"))?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| "Impossible d'allouer le pixmap audio proof.".to_owned())?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap
        .save_png(out_path)
        .map_err(|e| format!("Impossible de sauvegarder le PNG audio proof : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{AudioClip, AudioClipKind, Composition};

    fn make_temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "tc-review-live-{name}-{}",
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn seed_project_and_comp(store: &mut StudioStore, pid: &str, name: &str) -> Composition {
        store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO projects (project_id, title, created_at_ms, updated_at_ms) VALUES (?1, ?2, 0, 0)",
                params![pid, name],
            )
            .unwrap();
        store
            .database
            .connection
            .execute(
                "INSERT OR IGNORE INTO project_registry (folder_id, project_id, title, draft_id, archived, link_status, observed_capcut_title, link_issue, source_fingerprint, updated_at_ms)
                 VALUES (?1, ?2, ?3, NULL, 0, 'missing', NULL, NULL, '0000000000000000000000000000000000000000000000000000000000000000', 0)",
                params![format!("folder-{pid}"), pid, name],
            )
            .unwrap();
        let mut comp = Composition::blank(pid, name);
        comp.width = 1920;
        comp.height = 1080;
        comp.fps_num = 30;
        comp.fps_den = 1;
        store.save_composition(&comp).expect("save comp")
    }

    #[test]
    fn ensure_live_composition_version_is_idempotent_and_hidden_from_exported_renders() {
        let dir = make_temp_dir("idempotent");
        let mut store = StudioStore::from_root(&dir).expect("open store");
        let comp = seed_project_and_comp(&mut store, "proj_1", "Timeline 1");

        let v1 = ensure_live_composition_version(&store, "proj_1", &comp.composition_id)
            .expect("v1");
        let v2 = ensure_live_composition_version(&store, "proj_1", &comp.composition_id)
            .expect("v2");
        assert_eq!(v1.version_id, v2.version_id);
        assert_eq!(v1.version_id, format!("live_comp_{}", comp.composition_id));

        let renders = store.list_renders("proj_1", 0, 100).expect("renders");
        assert!(
            renders.iter().all(|r| !r.render_id.starts_with("live_render_")),
            "live_render_* ne doit pas apparaître dans list_renders"
        );
    }

    #[test]
    fn audio_only_proof_generates_valid_png_with_64_hex_sha256() {
        let dir = make_temp_dir("audio-only");
        let mut store = StudioStore::from_root(&dir).expect("open store");
        let mut comp = seed_project_and_comp(&mut store, "proj_audio", "Podcast");
        let track_id = comp.tracks[0].track_id.clone();
        comp.audio_clips.push(AudioClip {
            clip_id: "aud_1".into(),
            track_id,
            kind: AudioClipKind::Voiceover,
            asset_id: "asset_1".into(),
            start_us: 0,
            duration_us: 5_000_000,
            source_in_us: 0,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        let out_png = dir.join("live-audio-1500000.png");
        render_audio_proof_png(
            &comp,
            1_500_000,
            Some(3_000_000),
            Some("Bonjour à tous"),
            &out_png,
        )
        .expect("render audio proof");
        let sha = hash_file(&out_png).expect("hash");
        assert_eq!(sha.len(), 64);
        assert!(out_png.exists());
    }

    #[test]
    fn annotated_proof_burns_arrow_box_circle_and_freehand_onto_png() {
        let dir = make_temp_dir("annotated");
        let clean = dir.join("clean.png");
        let img = image::RgbaImage::from_pixel(320, 180, image::Rgba([20, 24, 32, 255]));
        img.save(&clean).expect("save clean");

        let payload = ReviewAnnotationPayload {
            shapes: vec![
                ReviewAnnotationShape::Pin { x_pct: 15.0, y_pct: 20.0, color: "#ef4444".into() },
                ReviewAnnotationShape::Arrow {
                    x1_pct: 20.0,
                    y1_pct: 20.0,
                    x2_pct: 60.0,
                    y2_pct: 50.0,
                    color: "#f59e0b".into(),
                },
                ReviewAnnotationShape::Box {
                    x_pct: 30.0,
                    y_pct: 30.0,
                    w_pct: 25.0,
                    h_pct: 20.0,
                    color: "#10b981".into(),
                },
                ReviewAnnotationShape::Circle {
                    x_pct: 70.0,
                    y_pct: 60.0,
                    rx_pct: 10.0,
                    ry_pct: 12.0,
                    color: "#3b82f6".into(),
                },
                ReviewAnnotationShape::Freehand {
                    points: vec![[10.0, 80.0], [25.0, 85.0], [40.0, 75.0]],
                    color: "#ef4444".into(),
                },
            ],
        };
        let annotated = render_annotated_proof_png(&clean, &payload).expect("annotated");
        assert!(annotated.exists());
        assert!(annotated.to_string_lossy().ends_with("-annotated.png"));
    }

    #[test]
    fn comment_meta_roundtrips_range_clip_target_tag_and_annotations() {
        let dir = make_temp_dir("meta-roundtrip");
        let mut store = StudioStore::from_root(&dir).expect("open store");
        let comp = seed_project_and_comp(&mut store, "proj_meta", "Main");
        let version =
            ensure_live_composition_version(&store, "proj_meta", &comp.composition_id)
                .expect("version");

        let proof_file = dir.join("live-audio.png");
        fs::write(&proof_file, b"png").unwrap();
        let proof_sha = hash_file(&proof_file).unwrap();
        let comment_id = "cmt_meta_test";
        store
            .database
            .connection
            .execute(
                "INSERT INTO studio_comments (comment_id, version_id, frame_index, pts, time_base_num, time_base_den, timestamp_us, proof_path, proof_sha256, body, status, revision, selected_for_batch, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, 0, 0, 1, 30, 0, ?3, ?4, 'Baisser la musique ici', 'needs_correction', 1, 1, 0, 0)",
                params![comment_id, version.version_id, proof_file.to_string_lossy().as_ref(), proof_sha],
            )
            .unwrap();
        let meta = CommentReviewMeta {
            source_kind: "composition_audio".into(),
            composition_id: Some(comp.composition_id.clone()),
            composition_revision: Some(2),
            end_timestamp_us: Some(4_500_000),
            is_global: false,
            category_tag: Some("audio".into()),
            target_clip_id: Some("aud_1".into()),
            target_track_id: Some("t_audio".into()),
            offset_in_clip_us: Some(500_000),
            transcript_excerpt: Some("Extrait test".into()),
            annotation: Some(ReviewAnnotationPayload {
                shapes: vec![ReviewAnnotationShape::Pin {
                    x_pct: 50.0,
                    y_pct: 50.0,
                    color: "#ef4444".into(),
                }],
            }),
            annotated_proof_path: Some("live-audio-annotated.png".into()),
        };
        upsert_comment_meta(&store.database.connection, comment_id, &meta)
            .expect("upsert");
        let loaded = load_comment_meta(&store.database.connection, comment_id)
            .expect("load")
            .expect("some meta");
        assert_eq!(loaded, meta);
    }

    #[test]
    fn prepare_live_composition_proof_clamps_end_of_timeline_frame_index() {
        let dir = make_temp_dir("clamp-end");
        let mut store = StudioStore::from_root(&dir).expect("open store");
        let comp = seed_project_and_comp(&mut store, "proj_clamp", "Clamp");
        let version = ensure_live_composition_version(&store, "proj_clamp", &comp.composition_id)
            .expect("version");
        let end_ts = comp.duration_us().max(1_000_000) as i64;
        let proof = prepare_live_composition_proof(
            &store,
            "proj_clamp",
            &comp.composition_id,
            end_ts,
            None,
            None,
            &dir,
        )
        .expect("proof");
        assert!(proof.frame_index < version.frame_count);
        assert_eq!(proof.pts, proof.frame_index as i64);
        assert_eq!(proof.time_base_num, version.time_base_num);
        assert_eq!(proof.time_base_den, version.time_base_den);
    }
}
