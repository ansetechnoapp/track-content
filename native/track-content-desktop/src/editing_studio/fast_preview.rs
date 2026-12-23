//! Mini-export test rapide (plage [startSec, endSec]) + mesure audio réelle par bus
//! (`voiceover`, `effect`, `music`, `mix`) avec estimation LUFS K-weighted, fondus et alertes
//! cohérentes (Lots MC2 + MC2.1).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::composition::{AudioClipKind, Composition};
use super::store::StudioStore;

const ANALYSIS_SAMPLE_RATE: u32 = 16_000;
const MAX_FAST_PREVIEW_SPAN_SEC: f64 = 120.0;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FastPreviewRequest {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub composition_id: Option<String>,
    #[serde(default)]
    pub start_sec: f64,
    #[serde(default = "default_end_sec")]
    pub end_sec: f64,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub output_path: Option<String>,
    #[serde(default)]
    pub measure_audio_only: bool,
}

fn default_end_sec() -> f64 {
    30.0
}
fn default_width() -> u32 {
    1280
}
fn default_height() -> u32 {
    720
}
fn default_fps() -> u32 {
    30
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioBusMeter {
    pub clip_count: usize,
    pub active_duration_sec: f64,
    pub peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub estimated_lufs: Option<f64>,
    pub clipping_samples: usize,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioBusMixReport {
    pub window_start_sec: f64,
    pub window_end_sec: f64,
    pub voiceover: AudioBusMeter,
    pub effect: AudioBusMeter,
    pub music: AudioBusMeter,
    pub mix: AudioBusMeter,
    pub sfx_to_voice_peak_delta_db: Option<f64>,
    pub missing_audio_files: Vec<String>,
    pub warnings: Vec<String>,
}

fn linear_to_dbfs(val: f64) -> Option<f64> {
    if val <= 1e-7 {
        None
    } else {
        Some((20.0 * val.log10() * 100.0).round() / 100.0)
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn resolve_ffmpeg_exe() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe()
        && let Ok(dist_root) = crate::script_bridge::distribution_root(&exe)
    {
        for cand in [
            dist_root.join("runtime/ffmpeg.exe"),
            dist_root.join("native/track-content-desktop/runtime/ffmpeg.exe"),
        ] {
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    Ok(PathBuf::from("ffmpeg"))
}

fn detect_h264_codec(ffmpeg_exe: &Path) -> &'static str {
    let out = crate::system_command::background_command(ffmpeg_exe)
        .args(["-hide_banner", "-encoders"])
        .output();
    if let Ok(o) = out {
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        for codec in ["libopenh264", "h264_mf", "libx264"] {
            if combined.contains(codec) {
                return codec;
            }
        }
    }
    "libopenh264"
}

/// Lecteur PCM 16-bit WAV pur Rust (rapide & sans sous-processus pour les SFX et voix WAV).
fn decode_wav_slice_mono_16k(
    path: &Path,
    slice_in_sec: f64,
    slice_dur_sec: f64,
) -> Option<Vec<f32>> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut audio_format = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(chunk_size).min(bytes.len());
        if chunk_id == b"fmt " && payload_end - payload_start >= 16 {
            let f = &bytes[payload_start..payload_end];
            audio_format = u16::from_le_bytes([f[0], f[1]]);
            channels = u16::from_le_bytes([f[2], f[3]]);
            sample_rate = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
            bits_per_sample = u16::from_le_bytes([f[14], f[15]]);
        } else if chunk_id == b"data" {
            data_slice = Some(&bytes[payload_start..payload_end]);
        }
        pos = payload_start
            .saturating_add(chunk_size)
            .saturating_add(chunk_size & 1);
    }

    if audio_format != 1 || bits_per_sample != 16 || channels == 0 || sample_rate == 0 {
        return None;
    }
    let data = data_slice?;
    let frame_bytes = usize::from(channels) * 2;
    let total_src_frames = data.len() / frame_bytes;
    if total_src_frames == 0 {
        return Some(Vec::new());
    }

    let out_len = ((slice_dur_sec * f64::from(ANALYSIS_SAMPLE_RATE)).round() as usize).max(1);
    let mut out = Vec::with_capacity(out_len);
    let ch_count = usize::from(channels);
    let ratio = f64::from(sample_rate) / f64::from(ANALYSIS_SAMPLE_RATE);
    let src_offset = slice_in_sec * f64::from(sample_rate);

    for i in 0..out_len {
        let src_idx = (src_offset + i as f64 * ratio).floor() as isize;
        if src_idx < 0 || (src_idx as usize) >= total_src_frames {
            out.push(0.0);
            continue;
        }
        let base = (src_idx as usize) * frame_bytes;
        let mut acc = 0.0f32;
        for ch in 0..ch_count {
            let o = base + ch * 2;
            let s = i16::from_le_bytes([data[o], data[o + 1]]);
            acc += f32::from(s) / 32_768.0;
        }
        out.push(acc / ch_count as f32);
    }
    Some(out)
}

fn decode_audio_slice_mono_16k(
    path: &Path,
    slice_in_sec: f64,
    slice_dur_sec: f64,
    ffmpeg_exe: Option<&Path>,
) -> Vec<f32> {
    if let Some(wav_samples) = decode_wav_slice_mono_16k(path, slice_in_sec, slice_dur_sec) {
        return wav_samples;
    }
    let Some(ff) = ffmpeg_exe else {
        return Vec::new();
    };
    let out = crate::system_command::background_command(ff)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{slice_in_sec:.4}"),
            "-t",
            &format!("{slice_dur_sec:.4}"),
            "-i",
            &path.to_string_lossy(),
            "-ac",
            "1",
            "-ar",
            &ANALYSIS_SAMPLE_RATE.to_string(),
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output();
    let Ok(output) = out else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let mut samples = Vec::with_capacity(output.stdout.len() / 4);
    for chunk in output.stdout.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    samples
}

/// Approximation K-weighting ITU-R BS.1770 (passe-haut 38 Hz + étagère haute +4 dB à 1,5 kHz)
/// sur blocs de 400 ms avec gate à -70 LUFS.
fn estimate_k_weighted_lufs(samples: &[f32]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let sr = f64::from(ANALYSIS_SAMPLE_RATE);
    let rc_hp = 1.0 / (std::f64::consts::TAU * 38.0);
    let alpha_hp = rc_hp / (rc_hp + 1.0 / sr);
    let rc_sh = 1.0 / (std::f64::consts::TAU * 1500.0);
    let alpha_lp = (1.0 / sr) / (rc_sh + 1.0 / sr);

    let mut hp_prev_x = 0.0f64;
    let mut hp_prev_y = 0.0f64;
    let mut lp_state = 0.0f64;

    let block_len = ((0.4 * sr) as usize).max(1);
    let mut block_powers: Vec<f64> = Vec::new();
    let mut acc = 0.0f64;
    let mut count = 0usize;

    for &s in samples {
        let x = f64::from(s);
        let y_hp = alpha_hp * (hp_prev_y + x - hp_prev_x);
        hp_prev_x = x;
        hp_prev_y = y_hp;

        lp_state += alpha_lp * (y_hp - lp_state);
        let high = y_hp - lp_state;
        let kw = y_hp + 0.58 * high;

        acc += kw * kw;
        count += 1;
        if count == block_len {
            let mean_sq = acc / count as f64;
            if mean_sq > 1e-7 && (-0.691 + 10.0 * mean_sq.log10()) > -70.0 {
                block_powers.push(mean_sq);
            }
            acc = 0.0;
            count = 0;
        }
    }
    if count > 0 {
        let mean_sq = acc / count as f64;
        if mean_sq > 1e-7 && (-0.691 + 10.0 * mean_sq.log10()) > -70.0 {
            block_powers.push(mean_sq);
        }
    }
    if block_powers.is_empty() {
        return None;
    }
    let avg_power = block_powers.iter().sum::<f64>() / block_powers.len() as f64;
    Some(round2(-0.691 + 10.0 * avg_power.log10()))
}

fn summarize_bus_buffer(samples: &[f32], clip_count: usize, active_duration_sec: f64) -> AudioBusMeter {
    let mut peak = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut active_n = 0usize;
    let mut clipping_samples = 0usize;
    for &s in samples {
        let a = f64::from(s).abs();
        if a > peak {
            peak = a;
        }
        if a >= 0.99 {
            clipping_samples += 1;
        }
        if a > 1e-5 {
            sum_sq += a * a;
            active_n += 1;
        }
    }
    let rms = if active_n > 0 {
        (sum_sq / active_n as f64).sqrt()
    } else {
        0.0
    };
    AudioBusMeter {
        clip_count,
        active_duration_sec: round2(active_duration_sec),
        peak_dbfs: linear_to_dbfs(peak),
        rms_dbfs: linear_to_dbfs(rms),
        estimated_lufs: estimate_k_weighted_lufs(samples),
        clipping_samples,
    }
}

pub fn measure_composition_audio_buses(
    comp: &Composition,
    start_sec: f64,
    end_sec: f64,
    ffmpeg_exe: Option<&Path>,
) -> AudioBusMixReport {
    let start_us = (start_sec.max(0.0) * 1_000_000.0).round() as i64;
    let end_us = (end_sec.max(start_sec + 0.1) * 1_000_000.0).round() as i64;
    let win_sec = (end_us - start_us) as f64 / 1_000_000.0;
    let total_samples = ((win_sec * f64::from(ANALYSIS_SAMPLE_RATE)).round() as usize).max(1);

    let audible_tracks: HashSet<&str> = comp
        .tracks
        .iter()
        .filter(|t| t.visible && !t.muted)
        .map(|t| t.track_id.as_str())
        .collect();
    let assets_by_id: HashMap<&str, &Path> = comp
        .assets
        .iter()
        .map(|a| (a.asset_id.as_str(), Path::new(a.path.as_str())))
        .collect();

    let mut voice_buf = vec![0.0f32; total_samples];
    let mut sfx_buf = vec![0.0f32; total_samples];
    let mut music_buf = vec![0.0f32; total_samples];
    let mut voice_count = 0usize;
    let mut sfx_count = 0usize;
    let mut music_count = 0usize;
    let mut voice_dur = 0.0f64;
    let mut sfx_dur = 0.0f64;
    let mut music_dur = 0.0f64;
    let mut missing_audio_files: Vec<String> = Vec::new();

    for clip in &comp.audio_clips {
        if comp.disabled_clip_ids.contains(&clip.clip_id)
            || !audible_tracks.contains(clip.track_id.as_str())
        {
            continue;
        }
        let clip_end = clip.start_us + clip.duration_us;
        let ov_start = clip.start_us.max(start_us);
        let ov_end = clip_end.min(end_us);
        if ov_end <= ov_start {
            continue;
        }
        let Some(&asset_path) = assets_by_id.get(clip.asset_id.as_str()) else {
            missing_audio_files.push(format!("asset:{}", clip.asset_id));
            continue;
        };
        if !asset_path.is_file() {
            missing_audio_files.push(asset_path.to_string_lossy().to_string());
            continue;
        }
        let slice_in_sec = (clip.source_in_us + (ov_start - clip.start_us)).max(0) as f64 / 1_000_000.0;
        let slice_dur_sec = (ov_end - ov_start) as f64 / 1_000_000.0;
        let dest_offset = (((ov_start - start_us) as f64 / 1_000_000.0)
            * f64::from(ANALYSIS_SAMPLE_RATE))
        .round() as usize;

        let decoded = decode_audio_slice_mono_16k(asset_path, slice_in_sec, slice_dur_sec, ffmpeg_exe);
        let gain = clip.gain.clamp(0.0, 4.0);
        let fade_in_sec = clip.fade_in_us.max(0) as f64 / 1_000_000.0;
        let fade_out_sec = clip.fade_out_us.max(0) as f64 / 1_000_000.0;
        let clip_dur_sec = clip.duration_us.max(1) as f64 / 1_000_000.0;
        let clip_offset_sec = (ov_start - clip.start_us).max(0) as f64 / 1_000_000.0;
        let (target_buf, count_ref, dur_ref) = match clip.kind {
            AudioClipKind::Voiceover => (&mut voice_buf, &mut voice_count, &mut voice_dur),
            AudioClipKind::Effect => (&mut sfx_buf, &mut sfx_count, &mut sfx_dur),
            AudioClipKind::Music => (&mut music_buf, &mut music_count, &mut music_dur),
        };
        *count_ref += 1;
        *dur_ref += slice_dur_sec;
        for (i, sample) in decoded.into_iter().enumerate() {
            let idx = dest_offset + i;
            if idx < target_buf.len() {
                let t_clip = clip_offset_sec + (i as f64 / f64::from(ANALYSIS_SAMPLE_RATE));
                let mut env = 1.0f64;
                if fade_in_sec > 0.0 && t_clip < fade_in_sec {
                    env = env.min((t_clip / fade_in_sec).clamp(0.0, 1.0));
                }
                if fade_out_sec > 0.0 {
                    let rem = clip_dur_sec - t_clip;
                    if rem < fade_out_sec {
                        env = env.min((rem / fade_out_sec).clamp(0.0, 1.0));
                    }
                }
                target_buf[idx] += sample * gain * (env as f32);
            }
        }
    }

    let mut mix_buf = vec![0.0f32; total_samples];
    for i in 0..total_samples {
        mix_buf[i] = voice_buf[i] + sfx_buf[i] + music_buf[i];
    }

    let voiceover = summarize_bus_buffer(&voice_buf, voice_count, voice_dur);
    let effect = summarize_bus_buffer(&sfx_buf, sfx_count, sfx_dur);
    let music = summarize_bus_buffer(&music_buf, music_count, music_dur);
    let mix = summarize_bus_buffer(
        &mix_buf,
        voice_count + sfx_count + music_count,
        win_sec,
    );

    let sfx_to_voice_peak_delta_db = match (effect.peak_dbfs, voiceover.peak_dbfs) {
        (Some(sp), Some(vp)) => Some(round2(sp - vp)),
        _ => None,
    };

    let mut warnings = Vec::new();
    if !missing_audio_files.is_empty() {
        warnings.push(format!(
            "MISSING_AUDIO_FILE: {} fichier(s) audio introuvable(s) dans la plage.",
            missing_audio_files.len()
        ));
    }
    if voiceover.clip_count == 0 {
        warnings.push("NO_VOICEOVER_IN_WINDOW".to_owned());
    }
    if effect.clip_count == 0 {
        warnings.push("NO_SFX_IN_WINDOW".to_owned());
    } else if let Some(delta) = sfx_to_voice_peak_delta_db {
        if delta < -18.0 {
            warnings.push(format!(
                "SFX_TOO_QUIET: pic SFX à {delta:.1} dB sous la voix (cible recommandée : -12 à -3 dB)."
            ));
        } else if delta > 2.0 {
            warnings.push(format!(
                "SFX_TOO_LOUD: pic SFX à +{delta:.1} dB au-dessus de la voix."
            ));
        }
    } else if effect.peak_dbfs.is_none_or(|p| p < -24.0) {
        warnings.push("SFX_TOO_QUIET: les SFX actifs sont quasi inaudibles (< -24 dBFS).".to_owned());
    }
    if mix.clipping_samples > 0 {
        warnings.push(format!(
            "MIX_CLIPPING: saturation détectée ({} échantillons >= -0.09 dBFS).",
            mix.clipping_samples
        ));
    } else if let Some(peak_db) = mix.peak_dbfs
        && peak_db > -0.3
    {
        warnings.push(format!(
            "MIX_HOT_PEAK: crête pré-limiteur proche de 0 dBFS ({peak_db:.2} dBFS, 0 échantillon écrêté ; alimiter actif à l'export)."
        ));
    }

    AudioBusMixReport {
        window_start_sec: round2(start_sec),
        window_end_sec: round2(end_sec),
        voiceover,
        effect,
        music,
        mix,
        sfx_to_voice_peak_delta_db,
        missing_audio_files,
        warnings,
    }
}

fn validate_fast_preview_request(req: &FastPreviewRequest) -> Result<(), String> {
    if !req.start_sec.is_finite() || !req.end_sec.is_finite() || req.start_sec < 0.0 {
        return Err("startSec et endSec doivent être finis et >= 0.".to_owned());
    }
    let span = req.end_sec - req.start_sec;
    if !(0.5..=MAX_FAST_PREVIEW_SPAN_SEC).contains(&span) {
        return Err(format!(
            "La plage fast-preview doit durer entre 0.5 s et {MAX_FAST_PREVIEW_SPAN_SEC:.0} s (reçu {span:.2} s)."
        ));
    }
    if !(320..=1920).contains(&req.width)
        || !(320..=1080).contains(&req.height)
        || !req.width.is_multiple_of(2)
        || !req.height.is_multiple_of(2)
    {
        return Err("width (320..=1920) et height (320..=1080) doivent être pairs.".to_owned());
    }
    if !matches!(req.fps, 24 | 30 | 60) {
        return Err("fps doit valoir 24, 30 ou 60.".to_owned());
    }
    if let Some(p) = req.output_path.as_deref()
        && p.contains("..")
    {
        return Err("outputPath ne peut pas contenir '..'.".to_owned());
    }
    Ok(())
}

fn resolve_default_preview_path(
    project_id: &str,
    comp: &Composition,
    start_sec: f64,
    end_sec: f64,
) -> Result<PathBuf, String> {
    let filename = format!(
        "{}_preview_{}s_{}s.mp4",
        comp.composition_id,
        start_sec.round() as u64,
        end_sec.round() as u64
    );
    if let Ok(roots) = super::ProjectArtifactRoots::for_project_id(project_id)
        && let Some(media_dir) = roots.media_directory
    {
        return Ok(media_dir.join("04_rendus").join(filename));
    }
    let root = crate::desktop_data::root()?;
    Ok(root
        .join("editing-studio")
        .join("fast-previews")
        .join(project_id)
        .join(filename))
}

pub fn run_fast_preview(req: &FastPreviewRequest) -> Result<Value, String> {
    validate_fast_preview_request(req)?;
    let project_id = req
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            crate::storage::Database::open()
                .ok()
                .and_then(|db| db.setting_value("active_project_id").ok().flatten())
                .and_then(|v| v.as_str().map(str::to_owned))
                .filter(|s| !s.trim().is_empty())
        })
        .ok_or_else(|| "Aucun projet actif trouvé (préciser projectId / --project).".to_owned())?;

    let store = StudioStore::open()?;
    let comps = store.list_compositions(&project_id)?;
    let comp = if let Some(cid) = req
        .composition_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable : {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };

    let ffmpeg_exe = resolve_ffmpeg_exe()?;
    let audio_metrics =
        measure_composition_audio_buses(&comp, req.start_sec, req.end_sec, Some(&ffmpeg_exe));

    if req.measure_audio_only {
        return Ok(json!({
            "ok": true,
            "measureAudioOnly": true,
            "projectId": project_id,
            "compositionId": comp.composition_id,
            "startSec": req.start_sec,
            "endSec": req.end_sec,
            "audioBusMetrics": audio_metrics,
        }));
    }

    let output_path = match req.output_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => PathBuf::from(raw),
        None => resolve_default_preview_path(&project_id, &comp, req.start_sec, req.end_sec)?,
    };
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Création dossier fast-preview impossible : {e}"))?;
    }

    let start_us = (req.start_sec * 1_000_000.0).round() as i64;
    let end_us = (req.end_sec * 1_000_000.0).round() as i64;
    let win_dur = (end_us - start_us) as f64 / 1_000_000.0;

    let track_rank: HashMap<&str, (usize, bool, bool)> = comp
        .tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| (t.track_id.as_str(), (idx, t.visible, t.muted)))
        .collect();
    let assets_by_id: HashMap<&str, &str> = comp
        .assets
        .iter()
        .map(|a| (a.asset_id.as_str(), a.path.as_str()))
        .collect();

    struct VisualSlice<'a> {
        track_idx: usize,
        start_us: i64,
        rel_start: f64,
        rel_end: f64,
        src_in: f64,
        is_image: bool,
        path: &'a str,
    }
    let mut visuals: Vec<VisualSlice<'_>> = Vec::new();
    for v in &comp.video_clips {
        if comp.disabled_clip_ids.contains(&v.clip_id) {
            continue;
        }
        let Some(&(t_idx, vis, _)) = track_rank.get(v.track_id.as_str()) else {
            continue;
        };
        if !vis {
            continue;
        }
        let ov_s = v.start_us.max(start_us);
        let ov_e = (v.start_us + v.duration_us).min(end_us);
        if ov_e <= ov_s {
            continue;
        }
        let Some(&path) = assets_by_id.get(v.asset_id.as_str()) else {
            continue;
        };
        if !Path::new(path).is_file() {
            continue;
        }
        visuals.push(VisualSlice {
            track_idx: t_idx,
            start_us: v.start_us,
            rel_start: (ov_s - start_us) as f64 / 1_000_000.0,
            rel_end: (ov_e - start_us) as f64 / 1_000_000.0,
            src_in: (v.source_in_us + (ov_s - v.start_us)).max(0) as f64 / 1_000_000.0,
            is_image: false,
            path,
        });
    }
    for im in &comp.image_clips {
        if comp.disabled_clip_ids.contains(&im.clip_id) {
            continue;
        }
        let Some(&(t_idx, vis, _)) = track_rank.get(im.track_id.as_str()) else {
            continue;
        };
        if !vis {
            continue;
        }
        let ov_s = im.start_us.max(start_us);
        let ov_e = (im.start_us + im.duration_us).min(end_us);
        if ov_e <= ov_s {
            continue;
        }
        let Some(&path) = assets_by_id.get(im.asset_id.as_str()) else {
            continue;
        };
        if !Path::new(path).is_file() {
            continue;
        }
        visuals.push(VisualSlice {
            track_idx: t_idx,
            start_us: im.start_us,
            rel_start: (ov_s - start_us) as f64 / 1_000_000.0,
            rel_end: (ov_e - start_us) as f64 / 1_000_000.0,
            src_in: 0.0,
            is_image: true,
            path,
        });
    }
    visuals.sort_by(|a, b| b.track_idx.cmp(&a.track_idx).then_with(|| a.start_us.cmp(&b.start_us)));

    struct AudioSlice<'a> {
        rel_start_ms: u64,
        src_in: f64,
        dur: f64,
        gain: f32,
        path: &'a str,
    }
    let mut audios: Vec<AudioSlice<'_>> = Vec::new();
    for a in &comp.audio_clips {
        if comp.disabled_clip_ids.contains(&a.clip_id) {
            continue;
        }
        let Some(&(_, vis, muted)) = track_rank.get(a.track_id.as_str()) else {
            continue;
        };
        if !vis || muted {
            continue;
        }
        let ov_s = a.start_us.max(start_us);
        let ov_e = (a.start_us + a.duration_us).min(end_us);
        if ov_e <= ov_s {
            continue;
        }
        let Some(&path) = assets_by_id.get(a.asset_id.as_str()) else {
            continue;
        };
        if !Path::new(path).is_file() {
            continue;
        }
        audios.push(AudioSlice {
            rel_start_ms: ((ov_s - start_us) as f64 / 1_000.0).round().max(0.0) as u64,
            src_in: (a.source_in_us + (ov_s - a.start_us)).max(0) as f64 / 1_000_000.0,
            dur: (ov_e - ov_s) as f64 / 1_000_000.0,
            gain: a.gain.clamp(0.0, 4.0),
            path,
        });
    }

    let codec = detect_h264_codec(&ffmpeg_exe);
    let mut ff_args: Vec<String> = vec![
        "-y".to_owned(),
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-i".to_owned(),
        format!(
            "color=c=#111318:s={}x{}:d={win_dur:.4}:r={}",
            req.width, req.height, req.fps
        ),
    ];

    let mut input_idx = 1usize;
    let mut filter_parts: Vec<String> = Vec::new();
    let mut cur_v = "[0:v]".to_owned();

    for (i, v) in visuals.iter().enumerate() {
        let clip_dur = (v.rel_end - v.rel_start).max(0.04);
        if v.is_image {
            ff_args.extend([
                "-loop".to_owned(),
                "1".to_owned(),
                "-t".to_owned(),
                format!("{clip_dur:.4}"),
                "-i".to_owned(),
                v.path.to_owned(),
            ]);
        } else {
            ff_args.extend([
                "-ss".to_owned(),
                format!("{:.4}", v.src_in),
                "-t".to_owned(),
                format!("{clip_dur:.4}"),
                "-i".to_owned(),
                v.path.to_owned(),
            ]);
        }
        let scaled = format!("[vs{i}]");
        let next_v = format!("[vm{i}]");
        filter_parts.push(format!(
            "[{input_idx}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=#111318,fps={fps},setpts=PTS-STARTPTS+{rs:.4}/TB{scaled}",
            w = req.width,
            h = req.height,
            fps = req.fps,
            rs = v.rel_start
        ));
        filter_parts.push(format!(
            "{cur_v}{scaled}overlay=0:0:eof_action=pass:enable='between(t,{rs:.4},{re:.4})'{next_v}",
            rs = v.rel_start,
            re = v.rel_end
        ));
        cur_v = next_v;
        input_idx += 1;
    }

    let has_audio = !audios.is_empty();
    let mut audio_labels: Vec<String> = Vec::new();
    for (i, a) in audios.iter().enumerate() {
        ff_args.extend([
            "-ss".to_owned(),
            format!("{:.4}", a.src_in),
            "-t".to_owned(),
            format!("{:.4}", a.dur),
            "-i".to_owned(),
            a.path.to_owned(),
        ]);
        let lbl = format!("[as{i}]");
        filter_parts.push(format!(
            "[{input_idx}:a]aformat=sample_rates=48000:channel_layouts=stereo,volume={:.4},adelay={}|{}{lbl}",
            a.gain, a.rel_start_ms, a.rel_start_ms
        ));
        audio_labels.push(lbl);
        input_idx += 1;
    }
    if has_audio {
        filter_parts.push(format!(
            "{}amix=inputs={}:normalize=0:dropout_transition=0,atrim=0:{win_dur:.4},alimiter=limit=0.95[aout]",
            audio_labels.join(""),
            audio_labels.len()
        ));
    }

    if !filter_parts.is_empty() {
        ff_args.extend(["-filter_complex".to_owned(), filter_parts.join(";")]);
    }
    ff_args.extend(["-map".to_owned(), cur_v]);
    if has_audio {
        ff_args.extend([
            "-map".to_owned(),
            "[aout]".to_owned(),
            "-c:a".to_owned(),
            "aac".to_owned(),
            "-b:a".to_owned(),
            "192k".to_owned(),
        ]);
    } else {
        ff_args.push("-an".to_owned());
    }
    ff_args.extend([
        "-t".to_owned(),
        format!("{win_dur:.4}"),
        "-c:v".to_owned(),
        codec.to_owned(),
        "-b:v".to_owned(),
        "4M".to_owned(),
        "-pix_fmt".to_owned(),
        "yuv420p".to_owned(),
        "-movflags".to_owned(),
        "+faststart".to_owned(),
        output_path.to_string_lossy().to_string(),
    ]);

    let out = crate::system_command::background_command(&ffmpeg_exe)
        .args(&ff_args)
        .output()
        .map_err(|e| format!("Lancement FFmpeg fast-preview impossible : {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "FFmpeg fast-preview a échoué (code {:?}) : {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }

    let bytes = fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "ok": true,
        "measureAudioOnly": false,
        "projectId": project_id,
        "compositionId": comp.composition_id,
        "outputMp4Path": output_path.to_string_lossy().to_string(),
        "bytes": bytes,
        "startSec": req.start_sec,
        "endSec": req.end_sec,
        "durationSec": round2(win_dur),
        "width": req.width,
        "height": req.height,
        "fps": req.fps,
        "codec": codec,
        "videoClipCount": visuals.len(),
        "audioClipCount": audios.len(),
        "audioBusMetrics": audio_metrics,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{
        AudioClip, CompositionAsset, CompositionAssetKind, CompositionTrack,
    };
    use crate::editing_studio::sfx_pack::synthesize_sfx_wav_bytes;

    fn write_test_voice_wav(path: &Path, duration_sec: f64, amplitude: f64) {
        let sr = 48_000u32;
        let n = (duration_sec * f64::from(sr)) as usize;
        let data_bytes = (n * 2) as u32;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
        buf.extend_from_slice(&(sr * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..n {
            let t = i as f64 / f64::from(sr);
            let s = ((std::f64::consts::TAU * 220.0 * t).sin() * amplitude)
                .clamp(-0.99, 0.99);
            let pcm = (s * i16::MAX as f64).round() as i16;
            buf.extend_from_slice(&pcm.to_le_bytes());
        }
        fs::write(path, buf).unwrap();
    }

    #[test]
    fn fast_preview_audio_bus_metrics_flags_quiet_sfx_and_passes_balanced_mix() {
        let dir = std::env::temp_dir().join(format!("tc_fp_test_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let voice_path = dir.join("voice.wav");
        let sfx_path = dir.join("pop.wav");
        write_test_voice_wav(&voice_path, 3.0, 0.55);
        fs::write(&sfx_path, synthesize_sfx_wav_bytes("pop_badge").unwrap()).unwrap();

        let mut comp = Composition::blank("proj_fp", "FP");
        comp.tracks.push(CompositionTrack {
            track_id: "vo".to_owned(),
            name: "Voix".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
        comp.tracks.push(CompositionTrack {
            track_id: "sfx".to_owned(),
            name: "SFX".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
        comp.assets.push(CompositionAsset {
            asset_id: "a_vo".to_owned(),
            kind: CompositionAssetKind::Audio,
            name: "voice.wav".to_owned(),
            path: voice_path.to_string_lossy().to_string(),
            sha256: String::new(),
            duration_us: 3_000_000,
            width: 0,
            height: 0,
            fps_num: 48_000,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.assets.push(CompositionAsset {
            asset_id: "a_sfx".to_owned(),
            kind: CompositionAssetKind::Audio,
            name: "pop.wav".to_owned(),
            path: sfx_path.to_string_lossy().to_string(),
            sha256: String::new(),
            duration_us: 180_000,
            width: 0,
            height: 0,
            fps_num: 48_000,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.audio_clips.push(AudioClip {
            clip_id: "c_vo".to_owned(),
            asset_id: "a_vo".to_owned(),
            track_id: "vo".to_owned(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 3_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        comp.audio_clips.push(AudioClip {
            clip_id: "c_sfx".to_owned(),
            asset_id: "a_sfx".to_owned(),
            track_id: "sfx".to_owned(),
            kind: AudioClipKind::Effect,
            start_us: 500_000,
            source_in_us: 0,
            duration_us: 180_000,
            gain: 0.04,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });

        let quiet = measure_composition_audio_buses(&comp, 0.0, 3.0, None);
        assert_eq!(quiet.voiceover.clip_count, 1);
        assert_eq!(quiet.effect.clip_count, 1);
        assert!(quiet.warnings.iter().any(|w| w.starts_with("SFX_TOO_QUIET")));

        comp.audio_clips[1].gain = 0.40;
        let balanced = measure_composition_audio_buses(&comp, 0.0, 3.0, None);
        assert!(balanced.warnings.is_empty(), "warnings inattendus: {:?}", balanced.warnings);
        assert!(balanced.sfx_to_voice_peak_delta_db.unwrap() > -12.0);
        assert!(balanced.voiceover.estimated_lufs.is_some());
        assert!(balanced.mix.estimated_lufs.is_some());

        // Crête ~-0.17 dBFS (0.98) -> MIX_HOT_PEAK sans faux MIX_CLIPPING
        let hot_path = dir.join("hot.wav");
        write_test_voice_wav(&hot_path, 1.0, 0.98);
        let mut hot_comp = comp.clone();
        hot_comp.assets[0].path = hot_path.to_string_lossy().to_string();
        hot_comp.audio_clips.truncate(1);
        let hot_rep = measure_composition_audio_buses(&hot_comp, 0.0, 1.0, None);
        assert_eq!(hot_rep.mix.clipping_samples, 0);
        assert!(!hot_rep.warnings.iter().any(|w| w.starts_with("MIX_CLIPPING")));
        assert!(hot_rep.warnings.iter().any(|w| w.starts_with("MIX_HOT_PEAK")));

        // Fichier audio manquant -> MISSING_AUDIO_FILE explicite
        hot_comp.assets[0].path = dir.join("does_not_exist.wav").to_string_lossy().to_string();
        let miss_rep = measure_composition_audio_buses(&hot_comp, 0.0, 1.0, None);
        assert_eq!(miss_rep.missing_audio_files.len(), 1);
        assert!(miss_rep.warnings.iter().any(|w| w.starts_with("MISSING_AUDIO_FILE")));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fast_preview_validates_time_range_and_dimensions() {
        let mut req = FastPreviewRequest {
            project_id: Some("p1".to_owned()),
            composition_id: None,
            start_sec: 0.0,
            end_sec: 30.0,
            width: 1280,
            height: 720,
            fps: 30,
            output_path: None,
            measure_audio_only: false,
        };
        assert!(validate_fast_preview_request(&req).is_ok());

        req.end_sec = 0.2;
        assert!(validate_fast_preview_request(&req).is_err());

        req.end_sec = 30.0;
        req.width = 1281;
        assert!(validate_fast_preview_request(&req).is_err());
    }
}
