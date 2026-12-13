//! Exécuteur Edge TTS local gratuit illimité (`edge-tts` CLI / `python -m edge_tts`).
//!
//! Respecte strictement `tts_catalog.rs` et `is_forbidden_voice`
//! (Henri, Éloïse, Fabrice, Gérard interdits).

use super::{VoiceError, VoiceErrorKind, VoiceMode, VoiceResult};
use crate::editing_studio::tts_catalog::{is_forbidden_voice, tts_voices};
use serde::Serialize;
use super::system_command;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static EDGE_RUNNER_CMD: OnceLock<Option<EdgeCommand>> = OnceLock::new();

#[derive(Clone, Debug)]
enum EdgeCommand {
    Direct,
    PythonModule,
}

fn detect_edge_command() -> Option<EdgeCommand> {
    if system_command("edge-tts")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return Some(EdgeCommand::Direct);
    }
    if system_command("python")
        .args(["-m", "edge_tts", "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return Some(EdgeCommand::PythonModule);
    }
    None
}

pub fn is_edge_tts_available() -> bool {
    EDGE_RUNNER_CMD
        .get_or_init(detect_edge_command)
        .is_some()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeVoicePreset {
    pub id: String,
    pub label: String,
    pub language: String,
    pub gender: String,
}

pub fn list_allowed_edge_voices() -> Vec<EdgeVoicePreset> {
    tts_voices()
        .iter()
        .filter(|v| !is_forbidden_voice(&v.key, &v.id))
        .map(|v| EdgeVoicePreset {
            id: v.id.clone(),
            label: v.label.clone(),
            language: v.language.clone(),
            gender: v.gender.clone(),
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct EdgeProsody {
    pub rate_percent: i32,
    pub pitch_hz: i32,
}

pub fn resolve_edge_profile(profile: Option<&str>, rate_override: Option<i32>) -> EdgeProsody {
    let base = match profile.unwrap_or("standard").trim().to_ascii_lowercase().as_str() {
        "narratif" | "narrative" => EdgeProsody {
            rate_percent: -4,
            pitch_hz: -1,
        },
        "dynamique" | "dynamic" => EdgeProsody {
            rate_percent: 6,
            pitch_hz: 1,
        },
        _ => EdgeProsody {
            rate_percent: 0,
            pitch_hz: 0,
        },
    };
    EdgeProsody {
        rate_percent: rate_override.unwrap_or(base.rate_percent).clamp(-30, 30),
        pitch_hz: base.pitch_hz,
    }
}

pub fn validate_edge_voice_id(voice_id: &str) -> VoiceResult<String> {
    let trimmed = voice_id.trim();
    if trimmed.is_empty() {
        return Err(VoiceError::invalid("Identifiant de voix Edge TTS requis."));
    }
    if is_forbidden_voice(trimmed, trimmed) {
        return Err(VoiceError::new(
            "forbidden_edge_voice",
            format!(
                "La voix Edge '{trimmed}' est interdite par la charte Track Content (Henri, Éloïse, Fabrice, Gérard bannis)."
            ),
            VoiceErrorKind::ForbiddenVoice,
        ));
    }
    Ok(trimmed.to_owned())
}

fn format_rate(rate_percent: i32) -> String {
    if rate_percent >= 0 {
        format!("+{rate_percent}%")
    } else {
        format!("{rate_percent}%")
    }
}

fn format_pitch(pitch_hz: i32) -> String {
    if pitch_hz >= 0 {
        format!("+{pitch_hz}Hz")
    } else {
        format!("{pitch_hz}Hz")
    }
}

fn run_edge_tts_to_mp3(
    voice_id: &str,
    text: &str,
    prosody: EdgeProsody,
    mp3_path: &Path,
) -> VoiceResult<()> {
    let cmd_kind = EDGE_RUNNER_CMD
        .get_or_init(detect_edge_command)
        .as_ref()
        .ok_or_else(|| {
            VoiceError::new(
                "edge_tts_unavailable",
                "edge-tts n'est pas installé sur cette machine (pip install edge-tts).",
                VoiceErrorKind::EdgeUnavailable,
            )
        })?;

    let mut cmd = match cmd_kind {
        EdgeCommand::Direct => system_command("edge-tts"),
        EdgeCommand::PythonModule => {
            let mut c = system_command("python");
            c.args(["-m", "edge_tts"]);
            c
        }
    };

    let output = cmd
        .args([
            "--voice",
            voice_id,
            "--text",
            text,
            "--rate",
            &format_rate(prosody.rate_percent),
            "--pitch",
            &format_pitch(prosody.pitch_hz),
            "--write-media",
            &mp3_path.to_string_lossy(),
        ])
        .output()
        .map_err(|e| {
            VoiceError::new(
                "edge_tts_exec_failed",
                format!("Échec exécution edge-tts : {e}"),
                VoiceErrorKind::EdgeUnavailable,
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(VoiceError::new(
            "edge_tts_failed",
            format!("edge-tts a échoué : {stderr}"),
            VoiceErrorKind::EdgeUnavailable,
        ));
    }
    Ok(())
}

fn mp3_to_wav_48k_mono(mp3_path: &Path, wav_path: &Path) -> VoiceResult<()> {
    let output = system_command("ffmpeg")
        .args([
            "-y",
            "-i",
            &mp3_path.to_string_lossy(),
            "-ac",
            "1",
            "-ar",
            "48000",
            "-c:a",
            "pcm_s16le",
            &wav_path.to_string_lossy(),
        ])
        .output()
        .map_err(|e| {
            VoiceError::new(
                "ffmpeg_failed",
                format!("Conversion ffmpeg MP3→WAV impossible : {e}"),
                VoiceErrorKind::FfmpegError,
            )
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(VoiceError::new(
            "ffmpeg_failed",
            format!("Erreur ffmpeg MP3→WAV : {stderr}"),
            VoiceErrorKind::FfmpegError,
        ));
    }
    Ok(())
}

pub fn synthesize_edge_to_wav(
    voice_id: &str,
    secondary_voice_id: Option<&str>,
    mode: VoiceMode,
    text: &str,
    prosody: EdgeProsody,
    work_dir: &Path,
    out_wav_path: &Path,
) -> VoiceResult<()> {
    let primary = validate_edge_voice_id(voice_id)?;
    std::fs::create_dir_all(work_dir).map_err(|e| {
        VoiceError::new(
            "io_error",
            format!("Création dossier Edge impossible : {e}"),
            VoiceErrorKind::StoreError,
        )
    })?;

    if mode == VoiceMode::Solo {
        let mp3 = work_dir.join("edge_solo.mp3");
        run_edge_tts_to_mp3(&primary, text, prosody, &mp3)?;
        mp3_to_wav_48k_mono(&mp3, out_wav_path)?;
        return Ok(());
    }

    let secondary = validate_edge_voice_id(secondary_voice_id.unwrap_or(&primary))?;
    let mut turn_wavs: Vec<PathBuf> = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (speaker_voice, spoken) = if let Some(rest) = trimmed.strip_prefix("Locuteur 2:") {
            (&secondary, rest.trim())
        } else if let Some(rest) = trimmed.strip_prefix("Locuteur 1:") {
            (&primary, rest.trim())
        } else {
            (&primary, trimmed)
        };
        if spoken.is_empty() {
            continue;
        }
        let mp3 = work_dir.join(format!("turn_{idx:03}.mp3"));
        let wav = work_dir.join(format!("turn_{idx:03}.wav"));
        run_edge_tts_to_mp3(speaker_voice, spoken, prosody, &mp3)?;
        mp3_to_wav_48k_mono(&mp3, &wav)?;
        turn_wavs.push(wav);
    }

    if turn_wavs.is_empty() {
        return Err(VoiceError::invalid("Aucune réplique valide pour le mode Duo Edge."));
    }
    super::pipeline::concat_wavs_with_gap(&turn_wavs, 250, work_dir, out_wav_path)
}
