//! Ce qui accompagne un rendu : taille d'aperçu, images ciblées, transcodage léger et reçu.
use super::base_filters::{EXACT_SCALE, TAG_SRGB};
use super::process::{CANCELLED, ExportProcesses, collect_stderr};
use super::span_compiler::FrameGrid;
use super::super::composition::Composition;
use super::{ExportRuntime, NATIVE_ENGINE_VERSION, NativeRenderOutcome};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Mise à l'échelle uniforme, sans agrandissement : petit côté plafonné par le profil, grand côté
/// à 3840 px, sortie paire. Refuse les formats extrêmes qui ne tiendraient pas dans 2 px.
pub fn preview_size(width: u32, height: u32, max_short_side_px: u32) -> Result<(u32, u32), String> {
    if width < 2 || height < 2 || width > 8192 || height > 8192 {
        return Err("La source de l’aperçu doit mesurer entre 2 et 8192 px par côté.".into());
    }
    let scale = (f64::from(max_short_side_px) / f64::from(width.min(height)))
        .min(3840.0 / f64::from(width.max(height)))
        .min(1.0);
    let scaled = (f64::from(width) * scale, f64::from(height) * scale);
    if scaled.0 < 2.0 || scaled.1 < 2.0 {
        return Err(
            "L’aperçu ne peut pas respecter le ratio source tout en gardant au moins 2 px par côté."
                .into(),
        );
    }
    let even = |scaled: f64, source: u32| {
        (((scaled / 2.0).round() * 2.0) as u32).min((source / 2) * 2)
    };
    Ok((even(scaled.0, width), even(scaled.1, height)))
}

/// Transcode un MP4 existant en version légère partageable (240p/360p) sous Job Object
/// (`ExportProcesses`) : zéro processus `ffmpeg.exe` orphelin et zéro fichier `.log` sur disque.
pub fn transcode_lightweight_mp4(
    source_path: &Path,
    temp_output: &Path,
    out_w: u32,
    out_h: u32,
    resolution: u32,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(f32, &str),
) -> Result<(), String> {
    let runtime = ExportRuntime::locate()?;
    let processes = ExportProcesses::new()?;

    // Vérifie qu'un flux vidéo réel existe avant d'invoquer le filtre `scale`.
    let mut probe_cmd = crate::system_command::background_command(&runtime.ffprobe);
    probe_cmd
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(crate::runtime_paths::external_process_path(source_path));
    let probed = processes.run(&mut probe_cmd, "Vérification du flux vidéo")?;
    if !String::from_utf8_lossy(&probed.stdout)
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case("video"))
    {
        return Err("Cette version ne contient aucun flux vidéo exploitable pour le partage rapide.".into());
    }

    let crf = if resolution <= 240 { "30" } else { "28" };
    let msg = format!("Compression rapide en {resolution}p ({out_w}×{out_h})…");
    on_progress(0.12, &msg);

    let mut command = crate::system_command::background_command(runtime.ffmpeg());
    command
        .args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-i"])
        .arg(crate::runtime_paths::external_process_path(source_path))
        .args(["-vf", &format!("scale={out_w}:{out_h}:flags=lanczos")])
        .args([
            "-c:v", "libx264", "-preset", "veryfast", "-crf", crf, "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "64k", "-ac", "2", "-movflags", "+faststart",
        ])
        .arg(crate::runtime_paths::external_process_path(temp_output))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = processes.spawn(&mut command, "Compression rapide")?;
    let diagnostics = collect_stderr(&mut child);

    let started = Instant::now();
    let mut last_tick = Instant::now();
    let status = loop {
        if cancel.load(Ordering::Acquire) {
            processes.stop();
            let _ = child.wait();
            let _ = diagnostics.join();
            return Err(CANCELLED.to_owned());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if last_tick.elapsed() >= Duration::from_millis(450) {
                    last_tick = Instant::now();
                    let elapsed = started.elapsed().as_secs_f32();
                    let synthetic = (0.15 + 0.75 * (1.0 - (-elapsed / 12.0).exp())).min(0.92);
                    on_progress(synthetic, &msg);
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(error) => {
                processes.stop();
                let _ = diagnostics.join();
                return Err(format!("Erreur de suivi FFmpeg : {error}"));
            }
        }
    };

    let stderr = diagnostics.join().unwrap_or_default();
    if cancel.load(Ordering::Acquire) || processes.is_stopped() {
        return Err(CANCELLED.to_owned());
    }
    if !status.success() {
        let lines: Vec<&str> = stderr.lines().filter(|line| !line.trim().is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(4)..].join(" | ");
        return Err(if tail.is_empty() {
            format!("Échec de la compression {resolution}p (code {:?}).", status.code())
        } else {
            format!("Échec de la compression {resolution}p : {tail}")
        });
    }
    Ok(())
}

/// Image extraite du MP4 rendu, à l'instant demandé du montage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetFrame {
    pub time_us: i64,
    /// Rang dans le MP4 rendu.
    pub frame_index: u32,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
}

/// Rangs, dans le MP4 rendu, des images visibles aux instants demandés.
fn frame_ranks(
    composition: &Composition,
    outcome: &NativeRenderOutcome,
    times_us: &[i64],
) -> Result<Vec<u32>, String> {
    let grid = FrameGrid::of(composition);
    let first = grid.first_frame_at(outcome.start_us);
    let rank = |time_us: &i64| {
        // L'image affichée est la dernière commencée à cet instant.
        let shown = grid.first_frame_at(time_us + 1).checked_sub(1 + first);
        shown
            .filter(|rank| *rank < outcome.frames)
            .ok_or_else(|| "Une image ciblée tombe hors de la plage rendue.".to_owned())
    };
    times_us.iter().map(rank).collect()
}

/// Extrait en un seul décodage les images demandées du MP4 `video` dans `directory`.
pub fn extract_target_frames(
    composition: &Composition,
    outcome: &NativeRenderOutcome,
    video: &Path,
    times_us: &[i64],
    directory: &Path,
) -> Result<Vec<TargetFrame>, String> {
    if times_us.is_empty() {
        return Ok(Vec::new());
    }
    let ranks = frame_ranks(composition, outcome, times_us)?;
    let mut files: BTreeMap<u32, PathBuf> = ranks.iter().map(|rank| (*rank, PathBuf::new())).collect();
    for (index, path) in files.values_mut().enumerate() {
        *path = directory.join(format!("frame-{:03}.png", index + 1));
    }
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("Dossier des images ciblées inaccessible : {error}"))?;
    let selection: Vec<String> = files.keys().map(|rank| format!("eq(n,{rank})")).collect();
    let mut command =
        crate::system_command::background_command(ExportRuntime::locate()?.ffmpeg());
    command
        .args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-i"])
        .arg(crate::runtime_paths::external_process_path(video))
        .args([
            "-vf",
            &format!(
                "select='{}',scale=in_color_matrix=bt709:out_range=pc:{EXACT_SCALE},format=rgb24,{TAG_SRGB}",
                selection.join("+")
            ),
        ])
        .args(["-fps_mode", "passthrough", "-frames:v", &files.len().to_string()])
        .args(["-f", "image2", "frame-%03d.png"])
        .current_dir(crate::runtime_paths::external_process_path(directory));
    ExportProcesses::new()?.run(&mut command, "Extraction des images ciblées")?;
    let frame = |(time_us, rank): (&i64, &u32)| {
        let path = files[rank].clone();
        let size_bytes = std::fs::metadata(&path)
            .map_err(|error| format!("Une image ciblée est absente : {error}"))?
            .len();
        let sha256 = super::super::media::hash_file(&path)?;
        Ok(TargetFrame { time_us: *time_us, frame_index: *rank, path, size_bytes, sha256 })
    };
    times_us.iter().zip(&ranks).map(frame).collect()
}

/// Rendu terminé, tel que le décrit son reçu.
pub struct CompletedRender<'a> {
    pub run_id: &'a str,
    pub composition: &'a Composition,
    pub requested_range_us: (i64, i64),
    pub video: &'a Path,
    pub outcome: &'a NativeRenderOutcome,
    pub target_frames: &'a [TargetFrame],
}

pub fn completed_report(render: &CompletedRender) -> Value {
    let CompletedRender { composition, outcome, .. } = render;
    let frames = render.target_frames.iter().map(|frame| {
        json!({
            "timeUs": frame.time_us,
            "frameIndex": frame.frame_index,
            "path": frame.path,
            "sizeBytes": frame.size_bytes,
            "sha256": frame.sha256,
        })
    });
    json!({
        "format": "track-content-studio-native-render",
        "schemaVersion": 1,
        "status": "completed",
        "runId": render.run_id,
        "projectId": composition.project_id,
        "compositionId": composition.composition_id,
        "compositionRevision": composition.revision,
        "compositionName": composition.name,
        "engine": { "id": composition.render_engine.as_str(), "version": NATIVE_ENGINE_VERSION },
        "requestedRange": {
            "startUs": render.requested_range_us.0,
            "endUs": render.requested_range_us.1,
            "renderedStartUs": outcome.start_us,
            "renderedEndUs": outcome.end_us,
        },
        "frameRate": { "numerator": composition.fps_num, "denominator": composition.fps_den },
        "color": { "primaries": "bt709", "transfer": "bt709", "matrix": "bt709", "range": "limited" },
        "targetFrames": frames.collect::<Vec<_>>(),
        "native": outcome.receipt(),
        "renderedVideo": {
            "path": render.video,
            "sizeBytes": outcome.size_bytes,
            "sha256": outcome.sha256,
            "codec": "h264",
        },
    })
}

#[cfg(test)]
mod tests {
    use super::super::ExportTimingsMs;
    use super::*;

    fn outcome(composition: &Composition, start_us: i64, frames: u32) -> NativeRenderOutcome {
        NativeRenderOutcome {
            encoder: "test".into(),
            hardware: false,
            width: composition.width,
            height: composition.height,
            frames,
            start_us,
            end_us: start_us + 1_000_000,
            spans: Default::default(),
            timings: ExportTimingsMs {
                total_ms: 420,
                probe_ms: 40,
                spans_ms: 280,
                audio_ms: 95,
                assemble_ms: 60,
            },
            size_bytes: 1,
            sha256: "a".repeat(64),
            loudness: None,
        }
    }

    #[test]
    fn target_frames_are_the_ones_on_screen_at_that_instant() {
        let mut composition = Composition::blank("projet", "Images");
        (composition.fps_num, composition.fps_den) = (30, 1);
        let outcome = outcome(&composition, 1_000_000, 30);
        let ranks = |times: &[i64]| frame_ranks(&composition, &outcome, times);
        assert_eq!(ranks(&[1_000_000, 1_033_333, 1_033_334, 1_999_999]).unwrap(), [0, 0, 1, 29]);
        assert!(ranks(&[999_999]).is_err());
        assert!(ranks(&[2_000_000]).is_err());
    }

    #[test]
    fn the_report_identifies_the_run_the_revision_and_the_engine() {
        let mut composition = Composition::blank("projet", "Reçu");
        composition.revision = 9;
        let outcome = outcome(&composition, 0, 30);
        let report = completed_report(&CompletedRender {
            run_id: "run-a",
            composition: &composition,
            requested_range_us: (0, 990_000),
            video: Path::new("C:/sortie.mp4"),
            outcome: &outcome,
            target_frames: &[],
        });
        assert_eq!(report["runId"], "run-a");
        assert_eq!(report["compositionRevision"], 9);
        assert_eq!(report["engine"]["id"], "native_unified");
        assert_eq!(report["requestedRange"]["endUs"], 990_000);
        assert_eq!(report["renderedVideo"]["path"], "C:/sortie.mp4");
        assert_eq!(report["native"]["integratedLoudnessLufs"], Value::Null);
        assert_eq!(report["native"]["timingsMs"]["total"], 420);
        assert_eq!(report["native"]["timingsMs"]["probe"], 40);
        assert_eq!(report["native"]["timingsMs"]["spans"], 280);
        assert_eq!(report["native"]["timingsMs"]["audio"], 95);
        assert_eq!(report["native"]["timingsMs"]["assemble"], 60);
    }
}
