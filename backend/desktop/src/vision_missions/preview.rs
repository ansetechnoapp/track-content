//! Service commun d'aperçu Vision 360p léger via `NativeUnified` (jamais `fast_preview.rs`)
//! + passe légère 15 ips / QSV 24 / mono 64 kbit/s + bande de preuve 24 px toutes les 10 s
//! + découpage `< 5 min` pour pièces jointes Gemini Web gratuit.

use super::facts::{ControlCodeWindow, generate_control_codes};
use super::sha256_hex;
use crate::editing_studio::native_export::{
    AudioMode, NativeRenderRequest, encoder_probe::probe_best_h264_encoder,
    execute_native_unified_render, preview_size,
};
use crate::editing_studio::{Composition, StudioStore};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const VISION_PREVIEW_ULTRA_LIGHT_SHORT_SIDE_PX: u32 = 240;
pub const VISION_PREVIEW_SHORT_SIDE_PX: u32 = 360;
pub const VISION_CONTROL_BAR_HEIGHT_PX: u32 = 24;
pub const VISION_LIGHT_FPS: u32 = 15;
pub const GEMINI_FREE_WEB_CHUNK_SEC: u64 = 270; // 4 min 30 s < 5 min limite gratuite

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionPreviewArtifact {
    pub mp4_path: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub duration_ms: i64,
    pub width: u32,
    pub height: u32,
    pub control_codes: Vec<ControlCodeWindow>,
    pub split_chunks: Vec<String>,
}

/// Résout FFmpeg : réglage explicite, puis moteur livré avec le logiciel, puis `PATH`.
pub fn resolve_ffmpeg_executable() -> PathBuf {
    let configured = ["TRACK_CONTENT_FFMPEG", "FFMPEG_PATH"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .map(|value| PathBuf::from(value.trim()));
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|exe| crate::runtime_paths::distribution_root(&exe).ok())
        .and_then(|root| crate::runtime_paths::resolve_runtime_dir(&root))
        .map(|runtime| runtime.join("ffmpeg.exe"));
    configured
        .chain(bundled)
        .find(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// Police Windows nommée dans `drawtext` : sans elle, FFmpeg dépend de Fontconfig, absent de
/// beaucoup de postes, et la bande de preuve ferait échouer l'aperçu.
fn control_bar_font() -> Option<String> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_owned());
    ["consola.ttf", "arial.ttf", "segoeui.ttf"]
        .iter()
        .map(|name| Path::new(&windows).join("Fonts").join(name))
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().replace('\\', "/").replace(':', "\\:"))
}

/// Construit le filtre FFmpeg `pad` + `drawtext` gravant une bande de contrôle de 24 px
/// sous la vidéo avec le timecode et le code aléatoire de 4 caractères toutes les 10 s.
/// Le petit côté fait 360 px, en paysage comme en vertical.
pub fn build_control_bar_filter(codes: &[ControlCodeWindow]) -> String {
    let side = VISION_PREVIEW_SHORT_SIDE_PX;
    let font = control_bar_font()
        .map(|path| format!("fontfile='{path}':"))
        .unwrap_or_default();
    let mut parts = vec![format!(
        "scale='if(lt(iw,ih),{side},-2)':'if(lt(iw,ih),-2,{side})':flags=lanczos,pad=iw:ih+{VISION_CONTROL_BAR_HEIGHT_PX}:0:0:color=black"
    )];
    for window in codes {
        let start_s = window.start_ms as f64 / 1_000.0;
        let end_s = window.end_ms as f64 / 1_000.0;
        let label = format!(
            "TC {:02}\\:{:02} CODE {}",
            (window.start_ms / 1_000) / 60,
            (window.start_ms / 1_000) % 60,
            window.code
        );
        // Bornes [début, fin[ : deux codes ne se superposent jamais sur l'image de jonction.
        parts.push(format!(
            "drawtext={font}text='{label}':fontcolor=white:fontsize=16:x=(w-text_w)/2:y=h-20:enable='gte(t,{start_s:.2})*lt(t,{end_s:.2})'"
        ));
    }
    parts.join(",")
}

/// Rendu complet `NativeUnified` sur une plage donnée (30 s Hook ou montage entier),
/// suivi de la passe légère 360p 15 ips QSV24 + bande de preuve 24 px.
pub fn render_vision_preview_for_composition(
    mission_id: &str,
    project_id: &str,
    composition_id: Option<&str>,
    range_us: Option<(i64, i64)>,
    output_dir: &Path,
    stem: &str,
) -> Result<VisionPreviewArtifact, String> {
    render_vision_preview_with_resolution(
        mission_id,
        project_id,
        composition_id,
        range_us,
        output_dir,
        stem,
        VISION_PREVIEW_SHORT_SIDE_PX,
    )
}

/// Variante paramétrable (240p ultra-léger ou 360p équilibré) utilisée par `_vision_outbox/`.
pub fn render_vision_preview_with_resolution(
    mission_id: &str,
    project_id: &str,
    composition_id: Option<&str>,
    range_us: Option<(i64, i64)>,
    output_dir: &Path,
    stem: &str,
    short_side_px: u32,
) -> Result<VisionPreviewArtifact, String> {
    let never_cancel = AtomicBool::new(false);
    render_vision_preview_with_resolution_observed(
        mission_id,
        project_id,
        composition_id,
        range_us,
        output_dir,
        stem,
        short_side_px,
        &never_cancel,
        &mut |_, _, _| {},
    )
}

/// Variante observable et annulable (progression par étape 0.0..=0.78) utilisée par le pont asynchrone `_vision_outbox/`.
#[allow(clippy::too_many_arguments)]
pub fn render_vision_preview_with_resolution_observed(
    mission_id: &str,
    project_id: &str,
    composition_id: Option<&str>,
    range_us: Option<(i64, i64)>,
    output_dir: &Path,
    stem: &str,
    short_side_px: u32,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(&str, f32, &str),
) -> Result<VisionPreviewArtifact, String> {
    if cancel.load(Ordering::SeqCst) {
        return Err("Export Cloud annulé par l'utilisateur.".to_owned());
    }
    let target_short_side = match short_side_px {
        240 => VISION_PREVIEW_ULTRA_LIGHT_SHORT_SIDE_PX,
        _ => VISION_PREVIEW_SHORT_SIDE_PX,
    };
    let store = StudioStore::open()?;
    let compositions = store.list_compositions(project_id)?;
    let composition: Composition = match composition_id {
        Some(id) if !id.trim().is_empty() => compositions
            .into_iter()
            .find(|c| c.composition_id == id)
            .ok_or_else(|| format!("Composition `{id}` introuvable pour le projet `{project_id}`."))?,
        _ => compositions
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition Studio pour le projet `{project_id}`."))?,
    };

    let total_us = composition.duration_us();
    if total_us <= 0 {
        return Err("La composition a une durée nulle.".to_owned());
    }
    let (start_us, end_us) = match range_us {
        Some((s, e)) if e > s => (s.max(0), e.min(total_us)),
        _ => (0, total_us),
    };
    let duration_ms = ((end_us - start_us) / 1_000).max(1);
    let control_codes = generate_control_codes(
        mission_id,
        &format!("rev{}", composition.revision),
        duration_ms,
    );

    // Un fichier par version du montage : une mission en attente garde l'aperçu dont elle
    // connaît les codes, même si le montage est modifié puis rendu de nouveau.
    let output_dir = &output_dir.join(&composition.composition_id);
    let stem = &format!("{stem}_rev{}", composition.revision);
    fs::create_dir_all(output_dir).map_err(|e| format!("Création dossier aperçu impossible : {e}"))?;
    let raw_mp4 = output_dir.join(format!(".{stem}_native_raw.mp4"));
    let final_mp4 = output_dir.join(format!("{stem}_{target_short_side}p.mp4"));
    let composition_root = crate::desktop_data::root()?
        .join("editing-studio")
        .join(project_id)
        .join("compositions")
        .join(&composition.composition_id);

    let out_size = preview_size(
        composition.width,
        composition.height,
        target_short_side,
    )?;

    on_progress(
        "rendering",
        0.05,
        &format!("Rendu vidéo {target_short_side}p de « {} »…", composition.name),
    );
    let render_started = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut render_ticks: u32 = 0;

    let outcome = execute_native_unified_render(
        &NativeRenderRequest {
            composition: &composition,
            range_us: Some((start_us, end_us)),
            output: &raw_mp4,
            composition_root: &composition_root,
            output_size: Some(out_size),
            audio: AudioMode::Direct,
        },
        cancel,
        &mut |_step| {
            if cancel.load(Ordering::Relaxed) {
                return Err("Export Cloud annulé par l'utilisateur.".to_owned());
            }
            render_ticks = render_ticks.saturating_add(1);
            if render_ticks == 1 || last_emit.elapsed() >= Duration::from_millis(450) {
                last_emit = Instant::now();
                let elapsed_s = render_started.elapsed().as_secs();
                let pct = 0.06 + 0.56 * (1.0 - (-(render_ticks as f32) / 30.0).exp());
                on_progress(
                    "rendering",
                    pct.clamp(0.06, 0.62),
                    &format!("Rendu vidéo {target_short_side}p en cours ({elapsed_s} s)…"),
                );
            }
            Ok(())
        },
    )?;

    if cancel.load(Ordering::SeqCst) {
        let _ = fs::remove_file(&raw_mp4);
        return Err("Export Cloud annulé par l'utilisateur.".to_owned());
    }

    on_progress(
        "transcoding",
        0.66,
        &format!("Encodage léger {target_short_side}p + bande de contrôle…"),
    );
    let encode_result = transcode_light_with_control_bar(&raw_mp4, &final_mp4, &control_codes);
    let _ = fs::remove_file(&raw_mp4);
    encode_result?;

    if cancel.load(Ordering::SeqCst) {
        let _ = fs::remove_file(&final_mp4);
        return Err("Export Cloud annulé par l'utilisateur.".to_owned());
    }

    on_progress(
        "packaging",
        0.76,
        "Finalisation de l'aperçu et empreinte SHA-256…",
    );
    let bytes = fs::read(&final_mp4).map_err(|e| format!("Lecture aperçu 360p impossible : {e}"))?;
    let sha = sha256_hex(&bytes);
    let size_bytes = bytes.len() as u64;

    remove_free_web_chunks(&final_mp4);
    let split_chunks = if duration_ms > (GEMINI_FREE_WEB_CHUNK_SEC as i64 * 1_000) {
        split_into_free_web_chunks(&final_mp4, output_dir, stem)?
    } else {
        Vec::new()
    };

    Ok(VisionPreviewArtifact {
        mp4_path: final_mp4.to_string_lossy().into_owned(),
        sha256: sha,
        size_bytes,
        duration_ms,
        width: outcome.width,
        height: outcome.height + VISION_CONTROL_BAR_HEIGHT_PX,
        control_codes,
        split_chunks,
    })
}

/// Passe légère mesurée : 15 ips, QSV 24 (ou repli encodeur détecté), audio mono 64 kbit/s + bande 24 px.
pub fn transcode_light_with_control_bar(
    input_mp4: &Path,
    output_mp4: &Path,
    control_codes: &[ControlCodeWindow],
) -> Result<(), String> {
    let ffmpeg = resolve_ffmpeg_executable();
    let encoder = probe_best_h264_encoder(&ffmpeg);
    let vf = build_control_bar_filter(control_codes);

    let mut cmd = crate::system_command::background_command(&ffmpeg);
    cmd.args(["-y", "-i"]).arg(input_mp4);
    // Windows limite une ligne de commande à 32 767 caractères : au-delà d'une vingtaine de
    // minutes de vidéo, le filtre passe par un fichier.
    let filter_file = (vf.len() > 24_000).then(|| output_mp4.with_extension("filter.txt"));
    if let Some(path) = &filter_file {
        fs::write(path, &vf).map_err(|e| format!("Écriture du filtre FFmpeg impossible : {e}"))?;
        cmd.arg("-/filter:v").arg(path);
    } else {
        cmd.args(["-vf", &vf]);
    }
    cmd.args(["-r", &VISION_LIGHT_FPS.to_string(), "-c:v", encoder.codec]);

    match encoder.codec {
        "h264_qsv" => {
            cmd.args(["-pix_fmt", "nv12", "-global_quality", "24", "-look_ahead", "0", "-bf", "0"]);
        }
        "h264_mf" => {
            cmd.args(["-pix_fmt", "nv12", "-rate_control", "quality", "-quality", "65", "-bf", "0"]);
        }
        "libx264" => {
            cmd.args(["-pix_fmt", "yuv420p", "-preset", "veryfast", "-crf", "28", "-bf", "0"]);
        }
        _ => {
            cmd.args(["-pix_fmt", "yuv420p", "-b:v", "650k"]);
        }
    }

    cmd.args(["-c:a", "aac", "-ac", "1", "-b:a", "64k", "-movflags", "+faststart"])
        .arg(output_mp4);

    let output = cmd.output();
    if let Some(path) = &filter_file {
        let _ = fs::remove_file(path);
    }
    let output = output.map_err(|e| format!("Exécution FFmpeg passe légère impossible : {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Échec passe légère 360p FFmpeg : {}",
            stderr.chars().take(500).collect::<String>()
        ));
    }
    Ok(())
}

/// Découpe une vidéo `> 4m30` en parties `< 5 min` numérotées pour le chat Gemini Web gratuit.
pub fn split_into_free_web_chunks(
    input_mp4: &Path,
    output_dir: &Path,
    stem: &str,
) -> Result<Vec<String>, String> {
    let ffmpeg = resolve_ffmpeg_executable();
    let pattern = output_dir.join(format!("{stem}_partie_%02d_360p.mp4"));
    let output = crate::system_command::background_command(&ffmpeg)
        .args(["-y", "-i"])
        .arg(input_mp4)
        .args([
            "-c",
            "copy",
            "-map",
            "0",
            "-f",
            "segment",
            "-segment_time",
            &GEMINI_FREE_WEB_CHUNK_SEC.to_string(),
            "-reset_timestamps",
            "1",
        ])
        .arg(&pattern)
        .output()
        .map_err(|e| format!("Découpage <5 min FFmpeg impossible : {e}"))?;
    if !output.status.success() {
        return Err("Échec découpage <5 min FFmpeg.".to_owned());
    }
    Ok(free_web_chunks_of(input_mp4)
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect())
}

/// Morceaux de moins de 5 min produits à côté d'un aperçu `<nom>_360p.mp4`, dans l'ordre.
pub fn free_web_chunks_of(preview_mp4: &Path) -> Vec<PathBuf> {
    let Some(stem) = preview_mp4
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix("_360p.mp4"))
    else {
        return Vec::new();
    };
    let prefix = format!("{stem}_partie_");
    let mut chunks: Vec<PathBuf> = preview_mp4
        .parent()
        .and_then(|dir| fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with(&prefix) && name.ends_with("_360p.mp4")
        })
        .map(|entry| entry.path())
        .collect();
    chunks.sort();
    chunks
}

/// Un rendu précédent plus long laisserait des morceaux qui ne correspondent plus à la vidéo.
fn remove_free_web_chunks(preview_mp4: &Path) {
    for path in free_web_chunks_of(preview_mp4) {
        let _ = fs::remove_file(path);
    }
}
