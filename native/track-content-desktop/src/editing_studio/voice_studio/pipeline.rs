//! Orchestrateur unifié Voice Studio 0 € :
//! - Audition / Narration complète / Régénération segment
//! - Découpage macro-blocs Quota-Safe + pacing Free Tier + reprise bloc par bloc
//! - Assemblage WAV 48 kHz mono, nettoyage silences > 400 ms, normalisation -14.0 LUFS
//! - Import officiel en prise candidate (`VoiceoverCandidateStatus::Candidate`)

use super::queue;
use super::system_command;
use super::{
    DEFAULT_PACING_MS, GEMINI_MODEL_FLASH_LITE, GenerationPurpose,
    VoiceError, VoiceErrorKind, VoiceMode, VoiceProvider, VoiceResult, active_account_id,
    clean_script_for_tts, edge_runner,
    gemini_client::{self, GeminiSynthesisPart, GeminiSynthesisRequest},
    VoiceMasteringProfile,
    keyring_store,
    store::{
        VoiceSessionChunk, VoiceSessionRecord, VoiceStudioStore, now_ms, voice_studio_media_root,
    },
    validate_gemini_model,
};
use crate::editing_studio::composition::{
    Composition, CompositionAsset, CompositionAssetKind, CompositionTrack,
    import_composition_asset_with_id_from_store,
};
use crate::editing_studio::{
    AudioClip, AudioClipKind, StudioStore, VoiceoverCandidateStatus, VoiceoverGenerationMetadata,
    VoiceoverProvider,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGenerateRequest {
    pub project_id: Option<String>,
    pub composition_id: Option<String>,
    pub provider: VoiceProvider,
    pub model: Option<String>,
    pub mode: Option<VoiceMode>,
    pub purpose: Option<GenerationPurpose>,
    pub voice_id: String,
    pub secondary_voice_id: Option<String>,
    pub text: String,
    pub style: Option<String>,
    pub edge_profile: Option<String>,
    pub edge_rate_percent: Option<i32>,
    pub clean_markdown: Option<bool>,
    pub chunk_target_chars: Option<usize>,
    pub pacing_ms: Option<u64>,
    pub trim_silences_ms: Option<u64>,
    pub normalize_lufs: Option<bool>,
    #[serde(default)]
    pub mastering_profile: Option<VoiceMasteringProfile>,
    pub broadcast_master: Option<bool>,
    pub user_authorization: Option<String>,
    pub target_start_us: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGenerateResult {
    pub session_id: String,
    pub status: String,
    pub provider: String,
    pub model: String,
    pub voice_id: String,
    pub total_chunks: usize,
    pub completed_chunks: usize,
    pub output_wav_path: Option<String>,
    pub duration_sec: Option<f64>,
    pub measured_lufs: Option<f64>,
    pub true_peak_db: Option<f64>,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSessionOptions {
    pub mode: VoiceMode,
    pub secondary_voice_id: Option<String>,
    pub edge_profile: Option<String>,
    pub edge_rate_percent: Option<i32>,
    pub pacing_ms: u64,
    pub trim_silences_ms: u64,
    pub normalize_lufs: bool,
    #[serde(default)]
    pub mastering_profile: VoiceMasteringProfile,
}

/// Requête d'insertion groupée de plusieurs prises sur la timeline.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceBatchInsertRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub session_ids: Vec<String>,
    #[serde(default)]
    pub start_us: Option<i64>,
    #[serde(default)]
    pub layout: Option<String>,
    #[serde(default)]
    pub gap_us: Option<i64>,
}

/// Résultat d'un aperçu 3 s mis en cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSamplePreviewResult {
    pub cached: bool,
    pub wav_path: String,
    pub duration_sec: Option<f64>,
    pub provider: String,
    pub voice_id: String,
}

const PREVIEW_SENTENCE: &str =
    "Bonjour, voici un court aperçu de cette voix pour votre narration.";

impl Default for VoiceSessionOptions {
    fn default() -> Self {
        Self {
            mode: VoiceMode::Solo,
            secondary_voice_id: None,
            edge_profile: None,
            edge_rate_percent: None,
            pacing_ms: DEFAULT_PACING_MS,
            trim_silences_ms: 400,
            normalize_lufs: true,
            mastering_profile: VoiceMasteringProfile::default(),
        }
    }
}

pub fn session_work_dir(session_id: &str) -> PathBuf {
    voice_studio_media_root()
        .join("voice-studio-work")
        .join(session_id)
}

/// Si une ancienne session pointe hors `Desktop/editing-studio/` (ex. `Desktop/voice-studio-work/`),
/// copie une fois son WAV final sous `editing-studio/voice-studio-work/` afin que `/api/media`
/// puisse le lire dans le lecteur audio UI v2 sans 404.
pub fn ensure_session_preview_in_media_root(session: &mut VoiceSessionRecord) -> bool {
    let Some(raw_path) = session.output_wav_path.as_deref() else {
        return false;
    };
    let source = PathBuf::from(raw_path);
    if !source.is_file() {
        return false;
    }
    let media_root = voice_studio_media_root();
    if let (Ok(canon_src), Ok(canon_root)) = (source.canonicalize(), media_root.canonicalize())
        && canon_src.starts_with(&canon_root)
    {
        return false;
    }
    let target_dir = session_work_dir(&session.session_id);
    if std::fs::create_dir_all(&target_dir).is_err() {
        return false;
    }
    let target = target_dir.join("final_voice.wav");
    if (!target.is_file()) && std::fs::copy(&source, &target).is_err() {
        return false;
    }
    session.output_wav_path = Some(target.to_string_lossy().to_string());
    if session.duration_sec.is_none() {
        session.duration_sec = probe_wav_duration_sec(&target);
    }
    true
}

pub fn concat_wavs_with_gap(
    wavs: &[PathBuf],
    gap_ms: u64,
    work_dir: &Path,
    out_wav: &Path,
) -> VoiceResult<()> {
    if wavs.is_empty() {
        return Err(VoiceError::invalid("Aucun fichier WAV à concaténer."));
    }
    std::fs::create_dir_all(work_dir).map_err(|e| {
        VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
    })?;
    let mut processed_wavs = Vec::with_capacity(wavs.len());
    for (idx, wav) in wavs.iter().enumerate() {
        let processed = work_dir.join(format!("fade_{idx:04}.wav"));
        let output = system_command("ffmpeg")
            .args([
                "-y",
                "-i",
                &wav.to_string_lossy(),
                "-af",
                "afade=t=in:st=0:d=0.015,areverse,afade=t=in:st=0:d=0.015,areverse",
                "-ac",
                "1",
                "-ar",
                "48000",
                "-c:a",
                "pcm_s16le",
                &processed.to_string_lossy(),
            ])
            .output()
            .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?;
        if !output.status.success() {
            return Err(VoiceError::new(
                "ffmpeg_failed",
                String::from_utf8_lossy(&output.stderr).to_string(),
                VoiceErrorKind::FfmpegError,
            ));
        }
        processed_wavs.push(processed);
    }
    if processed_wavs.len() == 1 {
        std::fs::copy(&processed_wavs[0], out_wav).map_err(|e| {
            VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
        })?;
        return Ok(());
    }

    let silence_wav = work_dir.join("silence_gap.wav");
    let gap_sec = format!("{:.3}", (gap_ms as f64) / 1_000.0);
    if gap_ms > 0 {
        let sil_out = system_command("ffmpeg")
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=48000:cl=mono",
                "-t",
                &gap_sec,
                "-c:a",
                "pcm_s16le",
                &silence_wav.to_string_lossy(),
            ])
            .output()
            .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?;
        if !sil_out.status.success() {
            return Err(VoiceError::new(
                "ffmpeg_failed",
                String::from_utf8_lossy(&sil_out.stderr).to_string(),
                VoiceErrorKind::FfmpegError,
            ));
        }
    }

    let concat_list = work_dir.join("concat_list.txt");
    let mut list_content = String::new();
    for (idx, wav) in processed_wavs.iter().enumerate() {
        let escaped = wav.to_string_lossy().replace('\'', "'\\''");
        list_content.push_str(&format!("file '{escaped}'\n"));
        if idx + 1 < processed_wavs.len() && gap_ms > 0 {
            let sil_escaped = silence_wav.to_string_lossy().replace('\'', "'\\''");
            list_content.push_str(&format!("file '{sil_escaped}'\n"));
        }
    }
    std::fs::write(&concat_list, list_content).map_err(|e| {
        VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
    })?;

    let output = system_command("ffmpeg")
        .args([
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            &concat_list.to_string_lossy(),
            "-ac",
            "1",
            "-ar",
            "48000",
            "-c:a",
            "pcm_s16le",
            &out_wav.to_string_lossy(),
        ])
        .output()
        .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?;
    if !output.status.success() {
        return Err(VoiceError::new(
            "ffmpeg_failed",
            String::from_utf8_lossy(&output.stderr).to_string(),
            VoiceErrorKind::FfmpegError,
        ));
    }
    Ok(())
}

fn parse_loudnorm_metrics(stderr: &str) -> Option<(f64, f64, f64, f64, f64)> {
    let start = stderr.rfind('{')?;
    let end = stderr[start..].find('}')?;
    let json_str = &stderr[start..=start + end];
    let v: Value = serde_json::from_str(json_str).ok()?;
    let input_i = v.get("input_i").and_then(Value::as_str)?.parse::<f64>().ok()?;
    let input_tp = v.get("input_tp").and_then(Value::as_str)?.parse::<f64>().ok()?;
    let input_lra = v.get("input_lra").and_then(Value::as_str)?.parse::<f64>().ok()?;
    let input_thresh = v.get("input_thresh").and_then(Value::as_str)?.parse::<f64>().ok()?;
    let target_offset = v.get("target_offset").and_then(Value::as_str)?.parse::<f64>().ok()?;
    Some((input_i, input_tp, input_lra, input_thresh, target_offset))
}

fn parse_loudnorm_output_metrics(stderr: &str) -> Option<(f64, f64)> {
    let start = stderr.rfind('{')?;
    let end = stderr[start..].find('}')?;
    let json_str = &stderr[start..=start + end];
    let v: Value = serde_json::from_str(json_str).ok()?;
    let output_i = v.get("output_i").and_then(Value::as_str)?.parse::<f64>().ok()?;
    let output_tp = v.get("output_tp").and_then(Value::as_str)?.parse::<f64>().ok()?;
    Some((output_i, output_tp))
}

fn without_stop_silence(filters: &[String]) -> Vec<String> {
    filters
        .iter()
        .map(|filter| {
            filter
                .split_once(":stop_silence=")
                .map_or_else(|| filter.clone(), |(prefix, _)| prefix.to_owned())
        })
        .collect()
}

fn post_process_broadcast(
    raw_wav: &Path,
    final_wav: &Path,
    trim_silences_ms: u64,
    normalize_lufs: bool,
    mastering_profile: VoiceMasteringProfile,
) -> VoiceResult<(Option<f64>, Option<f64>, Option<f64>)> {
    let normalize = normalize_lufs && mastering_profile != VoiceMasteringProfile::Raw;
    let base_filters =
        build_mastering_filter_chain(mastering_profile, trim_silences_ms, normalize_lufs);
    if !normalize && base_filters.is_empty() {
        std::fs::copy(raw_wav, final_wav).map_err(|e| {
            VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
        })?;
        return Ok((probe_wav_duration_sec(final_wav), None, None));
    }

    if !normalize {
        let run_filters = |filters: &[String]| {
            system_command("ffmpeg")
                .args([
                    "-y",
                    "-i",
                    &raw_wav.to_string_lossy(),
                    "-af",
                    &filters.join(","),
                    "-ac",
                    "1",
                    "-ar",
                    "48000",
                    "-c:a",
                    "pcm_s16le",
                    &final_wav.to_string_lossy(),
                ])
                .output()
        };
        let output = run_filters(&base_filters)
            .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?;
        let output = if !output.status.success()
            && String::from_utf8_lossy(&output.stderr).contains("stop_silence")
        {
            let fallback_filters = without_stop_silence(&base_filters);
            run_filters(&fallback_filters).map_err(|e| {
                VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError)
            })?
        } else {
            output
        };
        if !output.status.success() {
            return Err(VoiceError::new(
                "ffmpeg_failed",
                String::from_utf8_lossy(&output.stderr).to_string(),
                VoiceErrorKind::FfmpegError,
            ));
        }
        return Ok((probe_wav_duration_sec(final_wav), None, None));
    }

    let mut active_filters = base_filters.clone();
    let pass1_filter = |filters: &[String]| {
        format!(
            "{},loudnorm=I=-14.0:TP=-1.5:LRA=11:print_format=json",
            filters.join(",")
        )
    };
    let run_pass1 = |filter: &str| {
        system_command("ffmpeg")
            .args([
                "-y",
                "-i",
                &raw_wav.to_string_lossy(),
                "-af",
                filter,
                "-f",
                "null",
                "-",
            ])
            .output()
    };
    let first_filter = pass1_filter(&active_filters);
    let pass1 = run_pass1(&first_filter)
        .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?;
    let pass1 = if !pass1.status.success()
        && String::from_utf8_lossy(&pass1.stderr).contains("stop_silence")
    {
        active_filters = without_stop_silence(&base_filters);
        let fallback_filter = pass1_filter(&active_filters);
        run_pass1(&fallback_filter)
            .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?
    } else {
        pass1
    };
    if !pass1.status.success() {
        return Err(VoiceError::new(
            "ffmpeg_failed",
            String::from_utf8_lossy(&pass1.stderr).to_string(),
            VoiceErrorKind::FfmpegError,
        ));
    }
    let pass1_stderr = String::from_utf8_lossy(&pass1.stderr);
    let measured = parse_loudnorm_metrics(&pass1_stderr);

    let loudnorm_pass2 = if let Some((mi, mtp, mlra, mth, offset)) = measured {
        format!(
            "loudnorm=I=-14.0:TP=-1.5:LRA=11:measured_I={mi:.2}:measured_TP={mtp:.2}:measured_LRA={mlra:.2}:measured_thresh={mth:.2}:offset={offset:.2}:linear=true:print_format=json"
        )
    } else {
        "loudnorm=I=-14.0:TP=-1.5:LRA=11:print_format=json".to_owned()
    };
    let room_tone = "anoisesrc=c=pink:r=48000:a=0.0012,bandpass=f=600:width_type=h:w=900";
    let pass2_filter = |filters: &[String]| {
        format!(
            "[0:a]{}[voice];[1:a]anull[tone];[voice][tone]amix=inputs=2:duration=first:dropout_transition=0:normalize=0,{}[out]",
            filters.join(","),
            loudnorm_pass2
        )
    };
    let run_pass2 = |filter: &str| -> std::io::Result<std::process::Output> {
        system_command("ffmpeg")
            .args([
                "-y",
                "-i",
                &raw_wav.to_string_lossy(),
                "-f",
                "lavfi",
                "-i",
                room_tone,
                "-filter_complex",
                filter,
                "-map",
                "[out]",
                "-ac",
                "1",
                "-ar",
                "48000",
                "-c:a",
                "pcm_s16le",
                &final_wav.to_string_lossy(),
            ])
            .output()
    };
    let second_filter = pass2_filter(&active_filters);
    let pass2 = run_pass2(&second_filter)
        .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?;
    let pass2 = if !pass2.status.success()
        && String::from_utf8_lossy(&pass2.stderr).contains("stop_silence")
    {
        active_filters = without_stop_silence(&active_filters);
        let fallback_filter = pass2_filter(&active_filters);
        run_pass2(&fallback_filter)
            .map_err(|e| VoiceError::new("ffmpeg_failed", e.to_string(), VoiceErrorKind::FfmpegError))?
    } else {
        pass2
    };
    if !pass2.status.success() {
        return Err(VoiceError::new(
            "ffmpeg_failed",
            String::from_utf8_lossy(&pass2.stderr).to_string(),
            VoiceErrorKind::FfmpegError,
        ));
    }

    let pass2_stderr = String::from_utf8_lossy(&pass2.stderr);
    let final_metrics = parse_loudnorm_output_metrics(&pass2_stderr);
    let duration_sec = probe_wav_duration_sec(final_wav);
    let (measured_lufs, true_peak_db) = match final_metrics {
        Some((i, tp)) => (Some(i), Some(tp)),
        None => (None, None),
    };
    Ok((duration_sec, measured_lufs, true_peak_db))
}

pub fn build_mastering_filter_chain(
    profile: VoiceMasteringProfile,
    trim_silences_ms: u64,
    normalize_lufs: bool,
) -> Vec<String> {
    let mut filters = Vec::new();
    if trim_silences_ms > 0 {
        let min_sil = format!("{:.3}", (trim_silences_ms as f64) / 1_000.0);
        let keep_sec = (trim_silences_ms.min(260) as f64) / 1_000.0;
        filters.push(format!(
            "silenceremove=start_periods=1:start_duration=0.08:start_threshold=-45dB:stop_periods=-1:stop_duration={min_sil}:stop_threshold=-42dB:stop_silence={keep_sec:.3}"
        ));
    }
    if profile == VoiceMasteringProfile::Raw || !normalize_lufs {
        return filters;
    }
    let profile_filters: &[&str] = match profile {
        VoiceMasteringProfile::DocumentaryWarm => &[
            "highpass=f=75",
            "equalizer=f=3000:t=q:w=1.6:g=-1.6",
            "equalizer=f=6800:t=q:w=2.0:g=-2.2",
            "equalizer=f=155:t=q:w=1.2:g=1.8",
            "acompressor=threshold=-18dB:ratio=2.2:attack=15:release=180:makeup=1",
        ],
        VoiceMasteringProfile::PodcastClose => &[
            "highpass=f=80",
            "equalizer=f=320:t=q:w=1.4:g=-1.2",
            "equalizer=f=2200:t=q:w=1.5:g=1.0",
            "equalizer=f=6800:t=q:w=2.0:g=-2.0",
            "equalizer=f=145:t=q:w=1.2:g=2.2",
            "acompressor=threshold=-17dB:ratio=2.8:attack=12:release=150:makeup=1.5",
        ],
        VoiceMasteringProfile::CleanBroadcast => &[
            "highpass=f=75",
            "acompressor=threshold=-18dB:ratio=2.0:attack=15:release=180",
        ],
        VoiceMasteringProfile::Raw => &[],
    };
    filters.extend(profile_filters.iter().map(|filter| (*filter).to_owned()));
    filters
}

pub fn probe_wav_duration_sec(wav_path: &Path) -> Option<f64> {
    let output = system_command("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            &wav_path.to_string_lossy(),
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
}

/// Prépare et persiste la session en statut `"running"` avant le lancement asynchrone,
/// afin que l'UI dispose immédiatement du `sessionId` pour le suivi WebSocket + polling.
pub fn prepare_generation_session(req: &VoiceGenerateRequest) -> VoiceResult<VoiceSessionRecord> {
    let purpose = req.purpose.unwrap_or_default();
    let mode = req.mode.unwrap_or_default();
    let clean_md = req.clean_markdown.unwrap_or(true);
    let prepared_text = if clean_md {
        clean_script_for_tts(&req.text, req.provider)
    } else {
        req.text.trim().to_owned()
    };
    if prepared_text.is_empty() {
        return Err(VoiceError::invalid("Le texte à synthétiser est vide."));
    }

    let model = match req.provider {
        VoiceProvider::Gemini => validate_gemini_model(req.model.as_deref())?,
        VoiceProvider::EdgeTts => "edge-tts-local".to_owned(),
    };

    let raw_chunks = super::split_for_generation(
        &prepared_text,
        req.provider,
        purpose,
        mode,
        req.chunk_target_chars,
    );

    let session_id = format!("vs_{}", uuid::Uuid::new_v4().simple());
    let work_dir = session_work_dir(&session_id);
    std::fs::create_dir_all(&work_dir).map_err(|e| {
        VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
    })?;

    let chunks: Vec<VoiceSessionChunk> = raw_chunks
        .into_iter()
        .enumerate()
        .map(|(index, text)| VoiceSessionChunk {
            index,
            text,
            style: req.style.clone(),
            wav_path: None,
            status: "pending".to_owned(),
            error: None,
        })
        .collect();

    let options = VoiceSessionOptions {
        mode,
        secondary_voice_id: req.secondary_voice_id.clone(),
        edge_profile: req.edge_profile.clone(),
        edge_rate_percent: req.edge_rate_percent,
        pacing_ms: req.pacing_ms.unwrap_or(DEFAULT_PACING_MS),
        trim_silences_ms: req
            .trim_silences_ms
            .unwrap_or(if purpose == GenerationPurpose::FullNarration { 400 } else { 0 }),
        normalize_lufs: req
            .normalize_lufs
            .unwrap_or(req.broadcast_master.unwrap_or(purpose == GenerationPurpose::FullNarration)),
        mastering_profile: req.mastering_profile.unwrap_or_default(),
    };

    let fingerprint = super::compute_generation_fingerprint(
        req.provider,
        &model,
        mode,
        &req.voice_id,
        req.secondary_voice_id.as_deref(),
        req.style.as_deref(),
        &prepared_text,
        req.edge_profile.as_deref(),
        req.edge_rate_percent,
        options.trim_silences_ms,
        options.normalize_lufs,
        options.mastering_profile,
    );

    let now = now_ms();
    let session = VoiceSessionRecord {
        session_id: session_id.clone(),
        project_id: req.project_id.clone().unwrap_or_default(),
        composition_id: req.composition_id.clone().unwrap_or_default(),
        provider: req.provider.as_str().to_owned(),
        model,
        voice_id: req.voice_id.clone(),
        style: req.style.clone(),
        status: "running".to_owned(),
        total_chunks: chunks.len(),
        completed_chunks: 0,
        chunks_json: serde_json::to_string(&chunks).unwrap_or_else(|_| "[]".to_owned()),
        options_json: serde_json::to_string(&options).unwrap_or_else(|_| "{}".to_owned()),
        output_wav_path: None,
        duration_sec: None,
        measured_lufs: None,
        true_peak_db: None,
        last_error: None,
        created_at_ms: now,
        updated_at_ms: now,
        batch_id: None,
        purpose: match purpose {
            GenerationPurpose::Audition => "audition",
            GenerationPurpose::FullNarration => "full_narration",
            GenerationPurpose::Segment => "segment",
        }
        .to_owned(),
        pinned: false,
        inserted_count: 0,
        fingerprint: Some(fingerprint),
        display_label: Some(super::format_voice_display_label(
            mode,
            &req.voice_id,
            req.secondary_voice_id.as_deref(),
        )),
        review_status: "inbox".to_owned(),
        review_note: String::new(),
    };

    let store = VoiceStudioStore::open()?;
    store.upsert_session(&session)?;
    super::queue::register_cancel_token(&session_id);
    Ok(session)
}

pub fn prepare_resume_session(session_id: &str) -> VoiceResult<VoiceSessionRecord> {
    let store = VoiceStudioStore::open()?;
    let mut session = store.get_session(session_id)?.ok_or_else(|| {
        VoiceError::new(
            "session_not_found",
            format!("Session vocale introuvable : {session_id}"),
            VoiceErrorKind::NotFound,
        )
    })?;
    session.status = "running".to_owned();
    session.last_error = None;
    session.updated_at_ms = now_ms();
    store.upsert_session(&session)?;
    Ok(session)
}

pub fn run_prepared_session<F>(session_id: &str, mut on_progress: F) -> VoiceResult<VoiceGenerateResult>
where
    F: FnMut(usize, usize, &str),
{
    let store = VoiceStudioStore::open()?;
    let mut session = store.get_session(session_id)?.ok_or_else(|| {
        VoiceError::new(
            "session_not_found",
            format!("Session vocale introuvable : {session_id}"),
            VoiceErrorKind::NotFound,
        )
    })?;
    let options: VoiceSessionOptions =
        serde_json::from_str(&session.options_json).unwrap_or_default();
    execute_session_chunks(&store, &mut session, &options, &mut on_progress)
}

pub fn run_generation<F>(
    req: &VoiceGenerateRequest,
    on_progress: F,
) -> VoiceResult<VoiceGenerateResult>
where
    F: FnMut(usize, usize, &str),
{
    let prepared = prepare_generation_session(req)?;
    run_prepared_session(&prepared.session_id, on_progress)
}

pub fn resume_session<F>(session_id: &str, on_progress: F) -> VoiceResult<VoiceGenerateResult>
where
    F: FnMut(usize, usize, &str),
{
    let prepared = prepare_resume_session(session_id)?;
    run_prepared_session(&prepared.session_id, on_progress)
}

fn execute_session_chunks<F>(
    store: &VoiceStudioStore,
    session: &mut VoiceSessionRecord,
    options: &VoiceSessionOptions,
    on_progress: &mut F,
) -> VoiceResult<VoiceGenerateResult>
where
    F: FnMut(usize, usize, &str),
{
    let result = execute_session_chunks_inner(store, session, options, on_progress);
    super::queue::unregister_cancel_token(&session.session_id);
    match result {
        Ok(res) => Ok(res),
        Err(err) => {
            if !matches!(err.kind, VoiceErrorKind::Cancelled) && session.status != "paused_quota" {
                session.status = "failed".to_owned();
            }
            if matches!(err.kind, VoiceErrorKind::Cancelled) {
                session.status = "cancelled".to_owned();
            }
            session.last_error = Some(err.message.clone());
            session.updated_at_ms = now_ms();
            let _ = store.upsert_session(session);
            Err(err)
        }
    }
}

fn execute_session_chunks_inner<F>(
    store: &VoiceStudioStore,
    session: &mut VoiceSessionRecord,
    options: &VoiceSessionOptions,
    on_progress: &mut F,
) -> VoiceResult<VoiceGenerateResult>
where
    F: FnMut(usize, usize, &str),
{
    let provider = VoiceProvider::parse(&session.provider)?;
    let work_dir = session_work_dir(&session.session_id);
    std::fs::create_dir_all(&work_dir).map_err(|e| {
        VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
    })?;

    let mut chunks: Vec<VoiceSessionChunk> =
        serde_json::from_str(&session.chunks_json).unwrap_or_default();
    let total = chunks.len();

    let gemini_key = if provider == VoiceProvider::Gemini {
        let account_id = active_account_id();
        let (key, _) = keyring_store::resolve_gemini_api_key(&account_id)
            .ok_or_else(VoiceError::missing_key)?;
        Some(key)
    } else {
        None
    };

    let batch_id = session.batch_id.clone();
    for idx in 0..total {
        if chunks[idx].status == "done"
            && chunks[idx]
                .wav_path
                .as_deref()
                .is_some_and(|p| Path::new(p).exists())
        {
            continue;
        }
        let session_cancelled = queue::is_cancelled(&session.session_id)
            || batch_id
                .as_deref()
                .is_some_and(queue::is_cancelled);
        if session_cancelled {
            session.status = "cancelled".to_owned();
            session.last_error = Some("Génération annulée par l'utilisateur.".to_owned());
            session.chunks_json = serde_json::to_string(&chunks).unwrap_or_default();
            session.updated_at_ms = now_ms();
            let _ = store.upsert_session(session);
            return Err(VoiceError::cancelled());
        }
        on_progress(idx + 1, total, "synthesizing");
        let chunk_wav = work_dir.join(format!("chunk_{idx:03}.wav"));

        match provider {
            VoiceProvider::EdgeTts => {
                let prosody = edge_runner::resolve_edge_profile(
                    options.edge_profile.as_deref(),
                    options.edge_rate_percent,
                );
                let edge_work = work_dir.join(format!("edge_{idx:03}"));
                edge_runner::synthesize_edge_to_wav(
                    &session.voice_id,
                    options.secondary_voice_id.as_deref(),
                    options.mode,
                    &chunks[idx].text,
                    prosody,
                    &edge_work,
                    &chunk_wav,
                )?;
            }
            VoiceProvider::Gemini => {
                let api_key = gemini_key.as_deref().ok_or_else(VoiceError::missing_key)?;
                let synth_req = GeminiSynthesisRequest {
                    model: session.model.clone(),
                    mode: options.mode,
                    voice_id: session.voice_id.clone(),
                    secondary_voice_id: options.secondary_voice_id.clone(),
                    parts: vec![GeminiSynthesisPart {
                        text: chunks[idx].text.clone(),
                        style: chunks[idx].style.clone(),
                        speaker: None,
                    }],
                };

                let mut attempt = 0u8;
                let wav_bytes = loop {
                    match gemini_client::synthesize_audio(api_key, &synth_req) {
                        Ok(bytes) => break bytes,
                        Err(err) => {
                            if let VoiceErrorKind::RateLimited { .. } = err.kind {
                                if attempt < 2 {
                                    let wait_ms = if attempt == 0 { 10_000 } else { 25_000 };
                                    attempt += 1;
                                    let mut watch: Vec<&str> = vec![&session.session_id];
                                    if let Some(id) = batch_id.as_deref() {
                                        watch.push(id);
                                    }
                                    if queue::interruptible_sleep_ms(wait_ms, &watch) {
                                        session.status = "cancelled".to_owned();
                                        session.last_error = Some(
                                            "Génération annulée par l'utilisateur.".to_owned(),
                                        );
                                        session.chunks_json =
                                            serde_json::to_string(&chunks).unwrap_or_default();
                                        let _ = store.upsert_session(session);
                                        return Err(VoiceError::cancelled());
                                    }
                                    continue;
                                }
                                session.status = "paused_quota".to_owned();
                                session.chunks_json =
                                    serde_json::to_string(&chunks).unwrap_or_default();
                                return Err(err);
                            }
                            session.chunks_json =
                                serde_json::to_string(&chunks).unwrap_or_default();
                            return Err(err);
                        }
                    }
                };

                std::fs::write(&chunk_wav, &wav_bytes).map_err(|e| {
                    VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
                })?;
                let _ = store.record_quota_usage(
                    "gemini",
                    &session.model,
                    1,
                    chunks[idx].text.chars().count() as i64,
                );

                if idx + 1 < total && options.pacing_ms > 0 {
                    let mut watch: Vec<&str> = vec![&session.session_id];
                    if let Some(id) = batch_id.as_deref() {
                        watch.push(id);
                    }
                    if queue::interruptible_sleep_ms(options.pacing_ms, &watch) {
                        session.status = "cancelled".to_owned();
                        session.last_error =
                            Some("Génération annulée par l'utilisateur.".to_owned());
                        session.chunks_json =
                            serde_json::to_string(&chunks).unwrap_or_default();
                        let _ = store.upsert_session(session);
                        return Err(VoiceError::cancelled());
                    }
                }
            }
        }

        chunks[idx].status = "done".to_owned();
        chunks[idx].wav_path = Some(chunk_wav.to_string_lossy().to_string());
        chunks[idx].error = None;
        session.completed_chunks = chunks.iter().filter(|c| c.status == "done").count();
        session.chunks_json = serde_json::to_string(&chunks).unwrap_or_default();
        session.updated_at_ms = now_ms();
        store.upsert_session(session)?;
    }

    on_progress(total, total, "mastering");
    let chunk_paths: Vec<PathBuf> = chunks
        .iter()
        .filter_map(|c| c.wav_path.as_ref().map(PathBuf::from))
        .collect();
    let raw_concat = work_dir.join("raw_concat.wav");
    concat_wavs_with_gap(&chunk_paths, 280, &work_dir, &raw_concat)?;

    let final_wav = work_dir.join("final_voice.wav");
    let (duration_sec, measured_lufs, true_peak_db) = post_process_broadcast(
        &raw_concat,
        &final_wav,
        options.trim_silences_ms,
        options.normalize_lufs,
        options.mastering_profile,
    )?;

    session.status = "completed".to_owned();
    session.output_wav_path = Some(final_wav.to_string_lossy().to_string());
    session.duration_sec = duration_sec;
    session.measured_lufs = measured_lufs;
    session.true_peak_db = true_peak_db;
    session.last_error = None;
    session.updated_at_ms = now_ms();
    store.upsert_session(session)?;
    on_progress(total, total, "completed");

    Ok(VoiceGenerateResult {
        session_id: session.session_id.clone(),
        status: session.status.clone(),
        provider: session.provider.clone(),
        model: session.model.clone(),
        voice_id: session.voice_id.clone(),
        total_chunks: session.total_chunks,
        completed_chunks: session.completed_chunks,
        output_wav_path: session.output_wav_path.clone(),
        duration_sec,
        measured_lufs,
        true_peak_db,
        last_error: session.last_error.clone(),
    })
}

/// Composition cible ; un projet sans montage en reçoit un 16:9 par défaut.
fn load_or_create_composition(
    studio: &mut StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> VoiceResult<Composition> {
    if project_id.trim().is_empty() {
        return Err(VoiceError::invalid("Aucun projet actif pour insérer la prise."));
    }
    let compositions = studio.list_compositions(project_id).map_err(|e| {
        VoiceError::new("compositions_load_failed", e, VoiceErrorKind::StoreError)
    })?;
    if compositions.is_empty() {
        return studio
            .save_composition(&Composition::blank(project_id, "Montage principal"))
            .map_err(|e| {
                VoiceError::new("composition_save_failed", e, VoiceErrorKind::StoreError)
            });
    }
    match composition_id.filter(|id| !id.trim().is_empty()) {
        Some(id) => compositions.into_iter().find(|c| c.composition_id == id),
        None => compositions.into_iter().next(),
    }
    .ok_or_else(|| {
        VoiceError::new(
            "composition_not_found",
            "Composition introuvable.",
            VoiceErrorKind::NotFound,
        )
    })
}

fn ensure_not_rejected(session: &VoiceSessionRecord) -> VoiceResult<()> {
    if session.review_status == "rejected" {
        return Err(VoiceError::invalid(format!(
            "La prise {} est écartée : retire ce statut avant de l'insérer.",
            session.session_id
        )));
    }
    Ok(())
}

fn candidate_status(session: &VoiceSessionRecord) -> VoiceoverCandidateStatus {
    if session.review_status == "approved" {
        VoiceoverCandidateStatus::Validated
    } else {
        VoiceoverCandidateStatus::Candidate
    }
}

fn import_voice_asset(
    studio: &StudioStore,
    project_id: &str,
    composition_id: &str,
    wav_path: &str,
) -> VoiceResult<CompositionAsset> {
    import_composition_asset_with_id_from_store(
        studio,
        project_id,
        composition_id,
        Path::new(wav_path),
        CompositionAssetKind::Audio,
        &uuid::Uuid::new_v4().to_string(),
    )
    .map_err(|e| VoiceError::new("asset_import_failed", e, VoiceErrorKind::StoreError))
}

/// Importe le WAV finalisé d'une session : prise candidate, ou validée si déjà approuvée.
pub fn insert_candidate_clip(
    project_id: &str,
    composition_id: Option<&str>,
    session_id: &str,
    start_us: i64,
) -> VoiceResult<Value> {
    let voice_store = VoiceStudioStore::open()?;
    let mut studio = StudioStore::open().map_err(|e| {
        VoiceError::new("store_open_failed", e, VoiceErrorKind::StoreError)
    })?;
    insert_candidate_clip_in(
        &voice_store,
        &mut studio,
        project_id,
        composition_id,
        session_id,
        start_us,
    )
}

pub(crate) fn insert_candidate_clip_in(
    voice_store: &VoiceStudioStore,
    studio: &mut StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
    session_id: &str,
    start_us: i64,
) -> VoiceResult<Value> {
    let session = voice_store.get_session(session_id)?.ok_or_else(|| {
        VoiceError::new(
            "session_not_found",
            format!("Session vocale introuvable : {session_id}"),
            VoiceErrorKind::NotFound,
        )
    })?;
    ensure_not_rejected(&session)?;
    let wav_path = session.output_wav_path.as_deref().ok_or_else(|| {
        VoiceError::invalid("Cette session n'a pas encore de fichier WAV finalisé.")
    })?;
    if !Path::new(wav_path).is_file() {
        return Err(VoiceError::invalid("Fichier WAV manquant pour cette prise."));
    }

    let mut composition = load_or_create_composition(studio, project_id, composition_id)?;
    let asset = import_voice_asset(studio, project_id, &composition.composition_id, wav_path)?;
    let asset_id = asset.asset_id.clone();
    let duration_us = asset.duration_us.max(500_000);
    let dest_str = asset.path.clone();
    composition.assets.push(asset);
    ensure_voiceover_track(&mut composition);

    let clip = build_candidate_clip(
        &session,
        &asset_id,
        &dest_str,
        "voiceover",
        start_us,
        duration_us,
    );
    let clip_id = clip.clip_id.clone();
    composition.audio_clips.push(clip);
    composition.validate().map_err(|e| {
        VoiceError::new("composition_invalid", e, VoiceErrorKind::StoreError)
    })?;
    studio.save_composition(&composition).map_err(|e| {
        VoiceError::new("composition_save_failed", e, VoiceErrorKind::StoreError)
    })?;
    let _ = voice_store.increment_session_inserted(session_id);

    Ok(json!({
        "ok": true,
        "clipId": clip_id,
        "assetId": asset_id,
        "compositionId": composition.composition_id,
        "status": if session.review_status == "approved" { "validated" } else { "candidate" },
    }))
}

fn session_source_text(session: &VoiceSessionRecord) -> String {
    let chunks: Vec<VoiceSessionChunk> =
        serde_json::from_str(&session.chunks_json).unwrap_or_default();
    chunks
        .iter()
        .map(|chunk| chunk.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn build_candidate_clip(
    session: &VoiceSessionRecord,
    asset_id: &str,
    wav_path: &str,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
) -> AudioClip {
    let source_text = session_source_text(session);
    let provider = match session.provider.as_str() {
        "gemini" => VoiceoverProvider::Gemini,
        _ => VoiceoverProvider::EdgeTts,
    };
    AudioClip {
        clip_id: format!("vo_{}", uuid::Uuid::new_v4().simple()),
        asset_id: asset_id.to_owned(),
        track_id: track_id.to_owned(),
        kind: AudioClipKind::Voiceover,
        start_us: start_us.max(0),
        source_in_us: 0,
        duration_us,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: source_text.clone(),
        voiceover_generation: Some(VoiceoverGenerationMetadata {
            status: candidate_status(session),
            provider,
            source_text,
            voice: session.voice_id.clone(),
            language: "fr-FR".to_owned(),
            take: 1,
            generation_id: session.session_id.clone(),
            settings: json!({
                "model": session.model,
                "style": session.style,
                "wavPath": wav_path,
            }),
        }),
    }
}

fn short_voice_label(voice_id: &str) -> String {
    let base = voice_id.rsplit('-').next().unwrap_or(voice_id);
    base.trim_end_matches("MultilingualNeural")
        .trim_end_matches("Neural")
        .to_owned()
}

fn ensure_voiceover_track(composition: &mut crate::editing_studio::composition::Composition) {
    if composition
        .tracks
        .iter()
        .any(|track| track.track_id == "voiceover")
    {
        return;
    }
    composition.tracks.push(CompositionTrack {
        track_id: "voiceover".to_owned(),
        name: "Voix off".to_owned(),
        visible: true,
        muted: false,
        locked: false,
    });
}

fn ensure_alt_track(
    composition: &mut Composition,
    track_id: &str,
    voice_id: &str,
) {
    if composition
        .tracks
        .iter()
        .any(|track| track.track_id == track_id)
    {
        return;
    }
    composition.tracks.push(CompositionTrack {
        track_id: track_id.to_owned(),
        name: format!("Voix · {}", short_voice_label(voice_id)),
        visible: true,
        muted: true,
        locked: false,
    });
}

/// Insère plusieurs prises : une seule validation atomique et une seule sauvegarde.
pub fn insert_candidates_batch(req: &VoiceBatchInsertRequest) -> VoiceResult<Value> {
    let ids = super::dedup_non_empty(&req.session_ids);
    if ids.is_empty() {
        return Err(VoiceError::invalid("Aucune prise à insérer."));
    }
    if ids.len() > 20 {
        return Err(VoiceError::invalid("Maximum 20 prises par insertion."));
    }
    let layout = match req.layout.as_deref().unwrap_or("sequential") {
        "sequential" => "sequential",
        "stacked_tracks" => "stacked_tracks",
        other => {
            return Err(VoiceError::invalid(format!(
                "Disposition inconnue : {other}. Attendu : sequential ou stacked_tracks."
            )));
        }
    };
    let gap_us = req.gap_us.unwrap_or(350_000).clamp(0, 5_000_000);
    let start_us = req.start_us.unwrap_or(0).max(0);

    let voice_store = VoiceStudioStore::open()?;
    let mut sessions: Vec<VoiceSessionRecord> = Vec::new();
    for id in &ids {
        let session = voice_store.get_session(id)?.ok_or_else(|| {
            VoiceError::new(
                "session_not_found",
                format!("Session vocale introuvable : {id}"),
                VoiceErrorKind::NotFound,
            )
        })?;
        if session.status != "completed" {
            return Err(VoiceError::invalid(format!(
                "La prise {id} n'est pas terminée (statut : {}).",
                session.status
            )));
        }
        let wav = session.output_wav_path.clone().ok_or_else(|| {
            VoiceError::invalid(format!("La prise {id} n'a pas de fichier WAV finalisé."))
        })?;
        if !Path::new(&wav).is_file() {
            return Err(VoiceError::invalid(format!(
                "Fichier WAV manquant pour la prise {id}."
            )));
        }
        ensure_not_rejected(&session)?;
        sessions.push(session);
    }

    let mut studio = StudioStore::open()
        .map_err(|e| VoiceError::new("store_open_failed", e, VoiceErrorKind::StoreError))?;
    let mut composition =
        load_or_create_composition(&mut studio, &req.project_id, req.composition_id.as_deref())?;

    let mut cursor_us = start_us;
    let mut inserted = Vec::new();
    for (index, session) in sessions.iter().enumerate() {
        let wav_path = session.output_wav_path.clone().unwrap_or_default();
        let track_id = if layout == "stacked_tracks" && index > 0 {
            let alt = format!("voiceover_alt_{index}");
            ensure_alt_track(&mut composition, &alt, &session.voice_id);
            alt
        } else {
            ensure_voiceover_track(&mut composition);
            "voiceover".to_owned()
        };
        let asset =
            import_voice_asset(&studio, &req.project_id, &composition.composition_id, &wav_path)?;
        let asset_id = asset.asset_id.clone();
        let duration_us = asset.duration_us.max(500_000);
        let dest = asset.path.clone();
        composition.assets.push(asset);
        let clip_start = if layout == "stacked_tracks" {
            start_us
        } else {
            cursor_us
        };
        let clip = build_candidate_clip(
            session,
            &asset_id,
            &dest,
            &track_id,
            clip_start,
            duration_us,
        );
        inserted.push(json!({
            "clipId": clip.clip_id,
            "sessionId": session.session_id,
            "trackId": track_id,
            "startUs": clip_start,
            "durationUs": duration_us,
        }));
        composition.audio_clips.push(clip);
        if layout == "sequential" {
            cursor_us = clip_start + duration_us + gap_us;
        }
    }

    composition.validate().map_err(|e| {
        VoiceError::new("composition_invalid", e, VoiceErrorKind::StoreError)
    })?;
    studio.save_composition(&composition).map_err(|e| {
        VoiceError::new("composition_save_failed", e, VoiceErrorKind::StoreError)
    })?;
    for session in &sessions {
        let _ = voice_store.increment_session_inserted(&session.session_id);
    }

    Ok(json!({
        "ok": true,
        "compositionId": composition.composition_id,
        "layout": layout,
        "insertedCount": sessions.len(),
        "clips": inserted,
    }))
}

fn sanitize_preview_name(raw: &str) -> String {
    let filtered: String = raw
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-')
        .collect();
    if filtered.is_empty() {
        "voice".to_owned()
    } else {
        filtered
    }
}

/// Aperçu 3 s mis en cache : 0 requête API dès que le WAV existe.
pub fn preview_voice_sample(
    provider: VoiceProvider,
    voice_id: &str,
    model: Option<&str>,
) -> VoiceResult<VoiceSamplePreviewResult> {
    let cache_dir = voice_studio_media_root().join("voice-previews");
    std::fs::create_dir_all(&cache_dir)
        .map_err(|e| VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError))?;
    let file_name = format!(
        "{}_{}.wav",
        provider.as_str(),
        sanitize_preview_name(voice_id)
    );
    let target = cache_dir.join(&file_name);
    if target.is_file()
        && std::fs::metadata(&target)
            .map(|metadata| metadata.len() > 1_024)
            .unwrap_or(false)
    {
        return Ok(VoiceSamplePreviewResult {
            cached: true,
            duration_sec: probe_wav_duration_sec(&target),
            wav_path: target.to_string_lossy().to_string(),
            provider: provider.as_str().to_owned(),
            voice_id: voice_id.to_owned(),
        });
    }

    let work_dir = cache_dir.join("work");
    let call_work = work_dir.join(format!("tmp_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&call_work)
        .map_err(|e| VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError))?;
    let raw_wav = call_work.join(format!("preview_{}.wav", provider.as_str()));

    let synth_result: VoiceResult<()> = match provider {
        VoiceProvider::EdgeTts => {
            let prosody = edge_runner::resolve_edge_profile(None, None);
            edge_runner::synthesize_edge_to_wav(
                voice_id,
                None,
                VoiceMode::Solo,
                PREVIEW_SENTENCE,
                prosody,
                &call_work.join("edge_preview"),
                &raw_wav,
            )
            .map(|_| ())
        }
        VoiceProvider::Gemini => {
            let preview_model = match model {
                Some(value) if !value.trim().is_empty() => validate_gemini_model(Some(value))?,
                _ => GEMINI_MODEL_FLASH_LITE.to_owned(),
            };
            let account_id = active_account_id();
            let (api_key, _) = keyring_store::resolve_gemini_api_key(&account_id)
                .ok_or_else(VoiceError::missing_key)?;
            let request = GeminiSynthesisRequest {
                model: preview_model.clone(),
                mode: VoiceMode::Solo,
                voice_id: voice_id.to_owned(),
                secondary_voice_id: None,
                parts: vec![GeminiSynthesisPart {
                    text: PREVIEW_SENTENCE.to_owned(),
                    style: None,
                    speaker: None,
                }],
            };
            let wav_bytes = gemini_client::synthesize_audio(&api_key, &request)?;
            std::fs::write(&raw_wav, &wav_bytes).map_err(|e| {
                VoiceError::new("io_error", e.to_string(), VoiceErrorKind::StoreError)
            })?;
            if let Ok(store) = VoiceStudioStore::open() {
                let _ = store.record_quota_usage(
                    "gemini",
                    &preview_model,
                    1,
                    PREVIEW_SENTENCE.chars().count() as i64,
                );
            }
            Ok(())
        }
    };

    if let Err(err) = synth_result {
        let _ = std::fs::remove_dir_all(&call_work);
        return Err(err);
    }

    let post_result = post_process_broadcast(
        &raw_wav,
        &target,
        200,
        true,
        VoiceMasteringProfile::default(),
    );
    let _ = std::fs::remove_dir_all(&call_work);
    let (duration_sec, _, _) = post_result?;
    Ok(VoiceSamplePreviewResult {
        cached: false,
        wav_path: target.to_string_lossy().to_string(),
        duration_sec,
        provider: provider.as_str().to_owned(),
        voice_id: voice_id.to_owned(),
    })
}
