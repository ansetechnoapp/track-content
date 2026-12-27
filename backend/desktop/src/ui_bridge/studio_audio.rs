//! Vue 5 — Atelier « Audio » (`audio_workshop`) : pont RPC dédié à l'UI v2.
//!
//! Le modèle métier reste dans `editing_studio` : ce module sérialise l'état
//! (bus, traitements, passages, rendus audio du projet) et délègue toutes les
//! mutations à `TextAudioEdit` / `build_track_ducking_edits`, partagés avec
//! l'atelier `egui` (`app/editing_studio_audio_ui`).

use super::handlers::BridgeContext;
use super::studio_data::{mutate_composition, required_str};
use crate::services::audacity::{audacity_stdout_json, validate_audacity_project_path};
use crate::script_bridge::ScriptBridge;
use std::sync::{Arc, Mutex};
use std::thread;
use crate::editing_studio::{
    AudioAnchor, AudioClipKind, AudioTreatment, Composition, GainPoint, ProjectAudioResult,
    StudioStore, TextAudioEdit, VoiceoverCandidateStatus, build_track_ducking_edits,
    effective_passages, load_project_audio_results, peak_profile, record_project_audio_decision,
};
use serde_json::{Value, json};

type RpcResult = Result<Value, (&'static str, String)>;

const DUCK_TARGET_GAIN: f32 = 0.28;
const DUCK_ATTACK_US: i64 = 120_000;
const DUCK_RELEASE_US: i64 = 350_000;

fn load_composition(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Composition, (&'static str, String)> {
    let compositions = StudioStore::open()
        .map_err(|error| ("store_open_failed", error))?
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    match composition_id {
        Some(id) => compositions
            .into_iter()
            .find(|composition| composition.composition_id == id)
            .ok_or((
                "composition_not_found",
                "Composition introuvable.".to_owned(),
            )),
        None => compositions.into_iter().next().ok_or((
            "composition_not_found",
            "Aucun montage n’existe pour ce projet.".to_owned(),
        )),
    }
}

fn parse_kind(value: &str) -> Result<AudioClipKind, String> {
    match value {
        "voice" | "voiceover" => Ok(AudioClipKind::Voiceover),
        "music" => Ok(AudioClipKind::Music),
        "effect" | "effects" | "sfx" => Ok(AudioClipKind::Effect),
        other => Err(format!(
            "Type audio inconnu : {other}. Attendu : voice, music ou effect."
        )),
    }
}


fn default_treatment(clip_id: &str) -> AudioTreatment {
    AudioTreatment {
        clip_id: clip_id.to_owned(),
        envelope: Vec::new(),
        anchor: None,
        ducking: None,
        muted: false,
        solo: false,
        locked: false,
    }
}

fn treatment_for(composition: &Composition, clip_id: &str) -> AudioTreatment {
    composition
        .text_audio
        .audio
        .iter()
        .find(|treatment| treatment.clip_id == clip_id)
        .cloned()
        .unwrap_or_else(|| default_treatment(clip_id))
}

fn ducking_active(composition: &Composition, kind: AudioClipKind) -> bool {
    let clips: Vec<&str> = composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == kind)
        .map(|clip| clip.clip_id.as_str())
        .collect();
    if clips.is_empty() {
        return false;
    }
    clips.iter().all(|clip_id| {
        treatment_for(composition, clip_id)
            .ducking
            .as_ref()
            .is_some_and(|ducking| !ducking.voice_clip_ids.is_empty())
    })
}

pub fn monitor_snapshot(context: &BridgeContext, _project_id: &str) -> Value {
    context
        .native_audio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .monitor_snapshot()
}

fn project_result_json(result: &ProjectAudioResult) -> Value {
    let mut value = serde_json::to_value(result).unwrap_or(Value::Null);
    if let Some(object) = value.as_object_mut() {
        object.insert("reviewStatus".to_owned(), json!(result.review_status));
        object.insert(
            "reviewCompositionId".to_owned(),
            json!(result.review_composition_id),
        );
        object.insert(
            "localPath".to_owned(),
            json!(result.audio_absolute_path.to_string_lossy()),
        );
    }
    value
}

fn project_results(project_id: &str) -> Result<Vec<Value>, String> {
    load_project_audio_results(project_id)?
        .iter()
        .map(|result| Ok(project_result_json(result)))
        .collect()
}

fn audio_state_json(context: &BridgeContext, composition: &Composition) -> Value {
    let project_id = composition.project_id.as_str();
    let (results, results_error) = match project_results(project_id) {
        Ok(results) => (results, Value::Null),
        Err(error) => (Vec::new(), json!(error)),
    };
    json!({
        "projectId": composition.project_id,
        "compositionId": composition.composition_id,
        "revision": composition.revision,
        "buses": composition.text_audio.buses,
        "treatments": composition.text_audio.audio,
        "passages": effective_passages(composition).iter().map(|passage| json!({
            "passageId": passage.passage_id,
            "text": passage.text,
            "startUs": passage.start_us,
            "endUs": passage.end_us,
            "reviewState": passage.review_state,
            "linkedClipIds": passage.linked_clip_ids,
            "tokens": passage.tokens.iter().map(|token| json!({
                "tokenId": token.token_id,
                "text": token.text,
                "startUs": token.start_us,
                "endUs": token.end_us,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "monitor": monitor_snapshot(context, project_id),
        "ducking": {
            "targetGain": DUCK_TARGET_GAIN,
            "attackUs": DUCK_ATTACK_US,
            "releaseUs": DUCK_RELEASE_US,
            "music": ducking_active(composition, AudioClipKind::Music),
            "effects": ducking_active(composition, AudioClipKind::Effect),
            "voiceClipCount": composition
                .audio_clips
                .iter()
                .filter(|clip| clip.kind == AudioClipKind::Voiceover)
                .count(),
        },
        "rowFlags": {
            "voice": row_flags(composition, AudioClipKind::Voiceover),
            "music": row_flags(composition, AudioClipKind::Music),
            "effects": row_flags(composition, AudioClipKind::Effect),
        },
        "projectResults": results,
        "projectResultsError": results_error,
        "voice": crate::editing_studio::voice_studio::status_summary_json(),
        "audacity": {
            "available": true,
            "notice": "Liaison Audacity (.aup3) exposée via studio.audio.audacity.*.",
        },
        "meter": context
            .native_audio
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .meter_snapshot(),
    })
}

fn row_flags(composition: &Composition, kind: AudioClipKind) -> Value {
    let clips: Vec<&str> = composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == kind)
        .map(|clip| clip.clip_id.as_str())
        .collect();
    if clips.is_empty() {
        return json!({ "muted": false, "solo": false, "locked": false, "clipCount": 0 });
    }
    let treatments: Vec<AudioTreatment> = clips
        .iter()
        .map(|clip_id| treatment_for(composition, clip_id))
        .collect();
    json!({
        "muted": treatments.iter().all(|treatment| treatment.muted),
        "solo": treatments.iter().all(|treatment| treatment.solo),
        "locked": treatments.iter().all(|treatment| treatment.locked),
        "clipCount": clips.len(),
    })
}

fn attach_state(context: &BridgeContext, response: &mut Value) {
    let Some(composition) = response.get("composition").cloned() else {
        return;
    };
    let Ok(composition) = serde_json::from_value::<Composition>(composition) else {
        return;
    };
    response["audioState"] = audio_state_json(context, &composition);
}

pub fn handle_audio_state(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let composition = load_composition(project_id, composition_id)?;
    Ok(json!({
        "composition": composition,
        "audioState": audio_state_json(context, &composition),
    }))
}

fn downsample_peaks(peaks: &[f32], buckets: usize) -> Vec<f32> {
    if peaks.is_empty() || buckets == 0 {
        return Vec::new();
    }
    let out_len = buckets.min(peaks.len());
    let mut reduced = Vec::with_capacity(out_len);
    let mut max_peak = 0.001_f32;
    for i in 0..out_len {
        let start = (i * peaks.len()) / out_len;
        let end = (((i + 1) * peaks.len()) / out_len).max(start + 1).min(peaks.len());
        let mut peak = 0.0_f32;
        for sample in &peaks[start..end] {
            if sample.is_finite() {
                peak = peak.max(sample.abs());
            }
        }
        reduced.push(peak);
        max_peak = max_peak.max(peak);
    }
    reduced
        .into_iter()
        .map(|v| (v / max_peak).clamp(0.04, 1.0))
        .collect()
}

fn slice_and_downsample_profile(
    profile: &peak_profile::PeakProfile,
    source_in_us: i64,
    clip_duration_us: Option<i64>,
    buckets: usize,
) -> (Vec<f32>, i64, bool, i64, i64) {
    let total_duration_us = (profile.peaks.len() as i64).saturating_mul(profile.bucket_us);
    let wants_slice = source_in_us > 0 || clip_duration_us.is_some();
    if !wants_slice || total_duration_us <= 0 {
        return (
            downsample_peaks(&profile.peaks, buckets),
            total_duration_us,
            false,
            0,
            total_duration_us,
        );
    }
    let slice_start_us = source_in_us.clamp(0, total_duration_us);
    let max_span = total_duration_us.saturating_sub(slice_start_us);
    let slice_dur_us = clip_duration_us
        .unwrap_or(max_span)
        .max(0)
        .min(max_span);
    let slice_end_us = slice_start_us.saturating_add(slice_dur_us);
    let peaks = match profile.bucket_range(slice_start_us, slice_end_us) {
        Some((start, end)) => downsample_peaks(&profile.peaks[start..end], buckets),
        None => Vec::new(),
    };
    (peaks, total_duration_us, true, slice_start_us, slice_dur_us)
}

fn read_wav_peaks_streaming(
    path: &std::path::Path,
    buckets: usize,
    source_in_us: i64,
    clip_duration_us: Option<i64>,
) -> Option<(Vec<f32>, i64, bool, i64, i64)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();
    if file_len < 44 {
        return None;
    }
    let mut header = [0u8; 12];
    file.read_exact(&mut header).ok()?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12_u64;
    let mut format = 0_u16;
    let mut channels = 0_u16;
    let mut sample_rate = 0_u32;
    let mut block_align = 0_u16;
    let mut bits_per_sample = 0_u16;
    let mut data_offset = None;
    let mut data_size = 0_u64;
    while offset + 8 <= file_len {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut chunk_hdr = [0u8; 8];
        file.read_exact(&mut chunk_hdr).ok()?;
        let tag = &chunk_hdr[0..4];
        let size = u32::from_le_bytes(chunk_hdr[4..8].try_into().ok()?) as u64;
        let start = offset + 8;
        if tag == b"fmt " && size >= 16 {
            let mut fmt = [0u8; 16];
            file.read_exact(&mut fmt).ok()?;
            format = u16::from_le_bytes([fmt[0], fmt[1]]);
            channels = u16::from_le_bytes([fmt[2], fmt[3]]);
            sample_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
            block_align = u16::from_le_bytes([fmt[12], fmt[13]]);
            bits_per_sample = u16::from_le_bytes([fmt[14], fmt[15]]);
        } else if tag == b"data" {
            data_offset = Some(start);
            data_size = size.min(file_len.saturating_sub(start));
            break;
        }
        offset = start.saturating_add(size).saturating_add(size & 1);
    }
    let is_pcm16 = format == 1 && bits_per_sample == 16;
    let is_float32 = format == 3 && bits_per_sample == 32;
    let data_offset = data_offset?;
    if (!is_pcm16 && !is_float32) || channels == 0 || sample_rate == 0 || block_align == 0 {
        return None;
    }
    let frame_size = block_align as u64;
    let total_frames = data_size / frame_size;
    if total_frames == 0 {
        return None;
    }
    let duration_us = ((total_frames as f64 / sample_rate as f64) * 1_000_000.0).round() as i64;
    let wants_slice = source_in_us > 0 || clip_duration_us.is_some();
    let (range_start_frame, range_end_frame, slice_start_us, slice_dur_us) = if wants_slice {
        let s_us = source_in_us.clamp(0, duration_us);
        let max_span = duration_us.saturating_sub(s_us);
        let d_us = clip_duration_us.unwrap_or(max_span).max(0).min(max_span);
        let start_f = ((s_us as f64 / 1_000_000.0) * sample_rate as f64)
            .floor()
            .clamp(0.0, total_frames as f64) as u64;
        let end_f = (((s_us + d_us) as f64 / 1_000_000.0) * sample_rate as f64)
            .ceil()
            .clamp(start_f as f64, total_frames as f64) as u64;
        (start_f, end_f, s_us, d_us)
    } else {
        (0, total_frames, 0, duration_us)
    };
    let range_frames = range_end_frame.saturating_sub(range_start_frame);
    if range_frames == 0 {
        return Some((Vec::new(), duration_us, wants_slice, slice_start_us, slice_dur_us));
    }
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    let per_bin_budget = (65_536_u64 / buckets.max(1) as u64).clamp(4, 96);
    let mut raw_peaks = Vec::with_capacity(buckets);
    let mut max_peak = 0.001_f32;
    let mut frame_buf = vec![0u8; block_align as usize];
    for bin in 0..buckets {
        let first = range_start_frame + (bin as u64 * range_frames) / buckets as u64;
        let last = (range_start_frame + ((bin + 1) as u64 * range_frames) / buckets as u64)
            .max(first + 1)
            .min(range_end_frame);
        let span = last - first;
        let samples_to_read = span.min(per_bin_budget);
        let step = (span / samples_to_read).max(1);
        let mut peak = 0.0_f32;
        let mut frame = first;
        while frame < last {
            file.seek(SeekFrom::Start(data_offset + frame * frame_size)).ok()?;
            if file.read_exact(&mut frame_buf).is_err() {
                break;
            }
            for ch in 0..channels as usize {
                let s_off = ch * bytes_per_sample;
                if s_off + bytes_per_sample > frame_buf.len() {
                    break;
                }
                let sample = if is_pcm16 {
                    i16::from_le_bytes([frame_buf[s_off], frame_buf[s_off + 1]]) as f32 / 32768.0
                } else {
                    f32::from_le_bytes([
                        frame_buf[s_off],
                        frame_buf[s_off + 1],
                        frame_buf[s_off + 2],
                        frame_buf[s_off + 3],
                    ])
                };
                if sample.is_finite() {
                    peak = peak.max(sample.abs());
                }
            }
            frame = frame.saturating_add(step);
        }
        raw_peaks.push(peak);
        max_peak = max_peak.max(peak);
    }
    let normalized = raw_peaks
        .into_iter()
        .map(|p| (p / max_peak).clamp(0.04, 1.0))
        .collect();
    Some((normalized, duration_us, wants_slice, slice_start_us, slice_dur_us))
}

fn peaks_response_json(
    peaks: Vec<f32>,
    duration_us: i64,
    sliced: bool,
    slice_start_us: i64,
    slice_duration_us: i64,
) -> Value {
    if sliced {
        json!({
            "peaks": peaks,
            "durationUs": duration_us,
            "sliced": true,
            "sliceStartUs": slice_start_us,
            "sliceDurationUs": slice_duration_us,
        })
    } else {
        json!({
            "peaks": peaks,
            "durationUs": duration_us,
        })
    }
}

/// Retourne une enveloppe de crêtes audio normalisée (`0.0..=1.0`) calculée
/// côté Rust via `peak_profile` (ou lecture streaming WAV pour les fichiers longs).
pub fn handle_audio_peaks(params: &Value) -> RpcResult {
    let raw_path = required_str(params, "path")?;
    let buckets = params
        .get("buckets")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(512)
        .clamp(32, 8192);
    let duration_hint_us = params
        .get("durationUs")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let source_in_us = params
        .get("sourceInUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let clip_duration_us = params
        .get("clipDurationUs")
        .and_then(Value::as_i64)
        .map(|v| v.max(0));
    let media_path = std::path::PathBuf::from(raw_path);
    if !media_path.is_file() {
        return Err(("media_not_found", "Fichier audio introuvable.".to_owned()));
    }

    let cache = peak_profile::cache_path(&media_path);
    if let Ok(profile) = peak_profile::PeakProfile::read(&cache) {
        let (peaks, duration_us, sliced, slice_start_us, slice_duration_us) =
            slice_and_downsample_profile(&profile, source_in_us, clip_duration_us, buckets);
        return Ok(peaks_response_json(
            peaks,
            duration_us,
            sliced,
            slice_start_us,
            slice_duration_us,
        ));
    }

    if duration_hint_us > 0
        && let Ok(profile) = peak_profile::load_or_build(&media_path, duration_hint_us)
    {
        let (peaks, duration_us, sliced, slice_start_us, slice_duration_us) =
            slice_and_downsample_profile(&profile, source_in_us, clip_duration_us, buckets);
        return Ok(peaks_response_json(
            peaks,
            duration_us,
            sliced,
            slice_start_us,
            slice_duration_us,
        ));
    }

    if let Some((peaks, duration_us, sliced, slice_start_us, slice_duration_us)) =
        read_wav_peaks_streaming(&media_path, buckets, source_in_us, clip_duration_us)
    {
        return Ok(peaks_response_json(
            peaks,
            duration_us,
            sliced,
            slice_start_us,
            slice_duration_us,
        ));
    }

    Err((
        "peaks_unavailable",
        "Profil de crêtes indisponible pour ce média.".to_owned(),
    ))
}

pub fn handle_audio_monitor(
    context: &BridgeContext,
    _project_id: &str,
    params: &Value,
) -> RpcResult {
    let listen_level = match params.get("listenLevel").and_then(Value::as_f64) {
        Some(value) if !value.is_finite() => {
            return Err((
                "invalid_params",
                "Le niveau d’écoute doit être un nombre fini.".to_owned(),
            ));
        }
        Some(value) => Some(value.clamp(0.0, 1.0) as f32),
        None => None,
    };
    let mono = params.get("mono").and_then(Value::as_bool);
    let dim = params.get("dim").and_then(Value::as_bool);
    let listen_muted = params.get("listenMuted").and_then(Value::as_bool);
    Ok(context
        .native_audio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .set_monitor(mono, dim, listen_level, listen_muted))
}

pub fn handle_audio_duck_track(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let kind = parse_kind(required_str(params, "kind")?)
        .map_err(|error| ("invalid_params", error))?;
    if matches!(kind, AudioClipKind::Voiceover) {
        return Err((
            "invalid_params",
            "Seules les pistes Musique et Effets sonores peuvent s’effacer sous la voix.".to_owned(),
        ));
    }
    let enabled = params
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or((
            "invalid_params",
            "Le paramètre « enabled » est obligatoire.".to_owned(),
        ))?;
    let target_gain = params
        .get("targetGain")
        .and_then(Value::as_f64)
        .map(|value| value as f32)
        .unwrap_or(DUCK_TARGET_GAIN);
    if !target_gain.is_finite() || !(0.0..=1.0).contains(&target_gain) {
        return Err((
            "invalid_params",
            "Le gain d’atténuation doit rester entre 0 et 1.".to_owned(),
        ));
    }
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let edits = build_track_ducking_edits(composition, kind, enabled, target_gain);
        composition.apply_text_audio_edits(&edits)?;
        Ok(())
    })?;
    attach_state(context, &mut response);
    Ok(response)
}

pub fn handle_audio_track_flags(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let kind = parse_kind(required_str(params, "kind")?)
        .map_err(|error| ("invalid_params", error))?;
    let muted = params.get("muted").and_then(Value::as_bool);
    let solo = params.get("solo").and_then(Value::as_bool);
    let locked = params.get("locked").and_then(Value::as_bool);
    if muted.is_none() && solo.is_none() && locked.is_none() {
        return Err((
            "invalid_params",
            "Au moins un drapeau muted, solo ou locked est requis.".to_owned(),
        ));
    }
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let clip_ids: Vec<String> = composition
            .audio_clips
            .iter()
            .filter(|clip| clip.kind == kind)
            .map(|clip| clip.clip_id.clone())
            .collect();
        if clip_ids.is_empty() {
            return Err("Cette piste audio ne contient aucun clip.".to_owned());
        }
        let mut edits = Vec::with_capacity(clip_ids.len());
        for clip_id in clip_ids {
            let mut treatment = treatment_for(composition, &clip_id);
            if let Some(value) = muted {
                treatment.muted = value;
            }
            if let Some(value) = solo {
                treatment.solo = value;
            }
            if let Some(value) = locked {
                treatment.locked = value;
            }
            edits.push(TextAudioEdit::SetAudioTreatment { treatment });
        }
        composition.apply_text_audio_edits(&edits)?;
        Ok(())
    })?;
    attach_state(context, &mut response);
    Ok(response)
}

pub fn handle_audio_clip_update(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?.to_owned();
    let envelope: Option<Vec<GainPoint>> = match params.get("envelope") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            serde_json::from_value(value.clone()).map_err(|error| {
                (
                    "invalid_params",
                    format!("Enveloppe de gain invalide : {error}"),
                )
            })?,
        ),
    };
    let add_envelope_at = params.get("addEnvelopeAtUs").and_then(Value::as_i64);
    let has_anchor = params.get("anchor").is_some();
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        let position = composition
            .audio_clips
            .iter()
            .position(|clip| clip.clip_id == clip_id)
            .ok_or_else(|| "Le clip audio ciblé n’existe pas dans ce montage.".to_owned())?;
        let clip = &mut composition.audio_clips[position];
        if let Some(kind) = params.get("kind").and_then(Value::as_str) {
            clip.kind = parse_kind(kind)?;
        }
        if let Some(value) = params.get("gain").and_then(Value::as_f64) {
            let gain = value as f32;
            if !gain.is_finite() || !(0.0..=crate::editing_studio::MAX_AUDIO_BUS_GAIN).contains(&gain)
            {
                return Err("Le gain du clip doit rester entre 0 et 2.".to_owned());
            }
            clip.gain = gain;
        }
        if let Some(value) = params.get("startUs").and_then(Value::as_i64) {
            if value < 0 {
                return Err("Le début du clip ne peut pas être négatif.".to_owned());
            }
            clip.start_us = value;
        }
        if let Some(value) = params.get("sourceInUs").and_then(Value::as_i64) {
            if value < 0 {
                return Err("Le point d’entrée source ne peut pas être négatif.".to_owned());
            }
            clip.source_in_us = value;
        }
        if let Some(value) = params.get("durationUs").and_then(Value::as_i64) {
            if value <= 0 {
                return Err("La durée du clip doit être strictement positive.".to_owned());
            }
            clip.duration_us = value;
        }
        if let Some(value) = params.get("fadeInUs").and_then(Value::as_i64) {
            if value < 0 {
                return Err("Le fondu d’entrée ne peut pas être négatif.".to_owned());
            }
            clip.fade_in_us = value;
        }
        if let Some(value) = params.get("fadeOutUs").and_then(Value::as_i64) {
            if value < 0 {
                return Err("Le fondu de sortie ne peut pas être négatif.".to_owned());
            }
            clip.fade_out_us = value;
        }
        if clip.fade_in_us + clip.fade_out_us > clip.duration_us {
            return Err("La somme des fondus dépasse la durée du clip.".to_owned());
        }

        let mut treatment = treatment_for(composition, &clip_id);
        let mut treatment_changed = false;
        if let Some(envelope) = envelope {
            let mut envelope = envelope;
            envelope.sort_by_key(|point| point.time_us);
            if envelope.iter().any(|point| point.time_us < 0 || !point.gain.is_finite()) {
                return Err("Chaque point d’enveloppe doit être daté et fini.".to_owned());
            }
            treatment.envelope = envelope;
            treatment_changed = true;
        }
        if let Some(time_us) = add_envelope_at {
            if time_us < 0 {
                return Err("Le point d’enveloppe ne peut pas être négatif.".to_owned());
            }
            treatment.envelope.push(GainPoint {
                time_us,
                gain: 1.0,
            });
            treatment.envelope.sort_by_key(|point| point.time_us);
            treatment_changed = true;
        }
        if has_anchor {
            let value = params.get("anchor").cloned().unwrap_or(Value::Null);
            if value.is_null() {
                treatment.anchor = None;
            } else {
                let anchor: AudioAnchor = serde_json::from_value(value).map_err(|error| {
                    format!("Ancrage temporel invalide : {error}")
                })?;
                treatment.anchor = Some(anchor);
            }
            treatment_changed = true;
        }
        if treatment_changed {
            composition.apply_text_audio_edits(&[TextAudioEdit::SetAudioTreatment {
                treatment,
            }])?;
        }
        Ok(())
    })?;
    attach_state(context, &mut response);
    Ok(response)
}

pub fn handle_audio_candidate_action(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?.to_owned();
    let action = required_str(params, "action")?.to_owned();
    let mut generation_id: Option<String> = None;
    let mut response = mutate_composition(project_id, composition_id, |composition| {
        generation_id = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .and_then(|clip| clip.voiceover_generation.as_ref())
            .map(|metadata| metadata.generation_id.clone());
        match action.as_str() {
            "validate" => {
                let clip = composition
                    .audio_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == clip_id)
                    .ok_or_else(|| "La prise candidate n’existe plus.".to_owned())?;
                let metadata = clip
                    .voiceover_generation
                    .as_mut()
                    .filter(|metadata| metadata.status == VoiceoverCandidateStatus::Candidate)
                    .ok_or_else(|| {
                        "Ce clip n’est pas une prise candidate à valider.".to_owned()
                    })?;
                metadata.status = VoiceoverCandidateStatus::Validated;
            }
            "reject" => {
                let before = composition.audio_clips.len();
                composition.audio_clips.retain(|clip| clip.clip_id != clip_id);
                if composition.audio_clips.len() == before {
                    return Err("La prise candidate n’existe plus.".to_owned());
                }
                composition
                    .text_audio
                    .audio
                    .retain(|treatment| treatment.clip_id != clip_id);
            }
            "solo_toggle" => {
                let mut treatment = treatment_for(composition, &clip_id);
                treatment.solo = !treatment.solo;
                composition
                    .apply_text_audio_edits(&[TextAudioEdit::SetAudioTreatment { treatment }])?;
            }
            other => {
                return Err(format!(
                    "Action de prise inconnue : {other}. Attendu : validate, reject ou solo_toggle."
                ));
            }
        }
        Ok(())
    })?;
    sync_voice_review(&action, generation_id.as_deref());
    attach_state(context, &mut response);
    Ok(response)
}

/// Reporte la décision prise sur la timeline dans le chutier Voix (best-effort : un clip
/// peut venir d'ailleurs que Voice Studio, ou sa prise avoir été supprimée).
fn sync_voice_review(action: &str, generation_id: Option<&str>) {
    let status = match action {
        "validate" => "approved",
        "reject" => "rejected",
        _ => return,
    };
    if let Some(id) = generation_id
        && let Ok(store) = crate::editing_studio::voice_studio::store::VoiceStudioStore::open()
    {
        let _ = store.set_session_review(id, status, None);
    }
}

pub fn handle_audio_project_results_refresh(project_id: &str) -> RpcResult {
    let results = project_results(project_id)
        .map_err(|error| ("audio_results_load_failed", error))?;
    Ok(json!({ "projectResults": results }))
}

pub fn handle_audio_project_result_review(
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let request_id = required_str(params, "requestId")?;
    let composition_id = required_str(params, "compositionId")?;
    let decision = required_str(params, "decision")?;
    let result = load_project_audio_results(project_id)
        .map_err(|error| ("audio_results_load_failed", error))?
        .into_iter()
        .find(|result| result.request_id == request_id)
        .ok_or_else(|| {
            (
                "audio_result_not_found",
                "Ce rendu audio n’existe plus dans le projet.".to_owned(),
            )
        })?;
    record_project_audio_decision(&result, project_id, composition_id, decision)
        .map_err(|error| ("audio_result_review_failed", error))?;
    let results = project_results(project_id)
        .map_err(|error| ("audio_results_load_failed", error))?;
    Ok(json!({ "projectResults": results, "reviewStatus": decision }))
}

/// Le processus `--ui=v2` (`src/ui_v2/mod.rs`) n'héberge aucun moteur de
/// lecture natif : `Engine::meter_readout()` n'existe pas dans ce processus, et
/// aucune mesure n'est inventée. La console mesure alors le média d'aperçu réel
/// côté Web Audio (`resources/ui-v2/src/lib/audioMeter.ts`) ; hors lecture, tout
/// reste « — ».
pub fn handle_audio_meter(context: &BridgeContext, _project_id: &str) -> RpcResult {
    Ok(context
        .native_audio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .meter_snapshot())
}

pub fn handle_audio_native_transport(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let action = required_str(params, "action")?;
    let composition_id = params.get("compositionId").and_then(Value::as_str);
    let playhead_us = params.get("playheadUs").and_then(Value::as_i64);
    let result = context
        .native_audio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .apply_transport(project_id, action, composition_id, playhead_us)
        .map_err(|error| ("invalid_params", error));
    if result.is_ok() {
        context.notify_host_wakeup();
    }
    result
}

// ── Liaison Audacity (`.aup3`) — pont sans egui ──────────────────────────────
//
// Le runtime de scripts agents expose déjà `plan` / `approve` / `run` / `status`
// / `runs` en JSON-lines (`script-bridge.mjs`). L'atelier egui et ce pont
// partagent donc exactement le même moteur et les mêmes préconditions ; seule
// l'interface diffère. Les actions d'écriture (`risk: "write"`,
// `desktopApprovalOnly`) exigent une confirmation explicite : le pont demande
// l'approbation au runtime (`approve`) uniquement quand `confirm: true` a été
// transmis par l'UI — aucune autorisation n'est forgée localement.

const AUDACITY_SCRIPT_IDS: [&str; 6] = [
    "audacity.projects",
    "audacity.link-status",
    "audacity.project-info",
    "audacity.link-preflight",
    "audacity.link-save",
    "audacity.run-files",
];

fn script_request(
    context: &BridgeContext,
    command: &str,
    payload: Value,
) -> RpcResult {
    let bridge = context.script_bridge()?;
    let guard = bridge
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard
        .request(
            &format!("ui-v2.audacity.{}.{}", command, uuid::Uuid::new_v4()),
            command,
            payload,
        )
        .map_err(|error| ("script_bridge_failed", error))
}

fn file_stem(path: &std::path::Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Entrées Audacity : `projectId` / `projectTitle` viennent du registre
/// Desktop (source d'autorité), jamais du client ; le chemin `.aup3` est
/// validé localement et son nom doit égaler exactement le titre du projet.
fn audacity_inputs(project_id: &str, params: &Value) -> RpcResult {
    let title = super::handlers::project_title_for(project_id)
        .map_err(|error| ("project_lookup_failed", error))?;
    let mut inputs = params
        .get("inputs")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let object = inputs.as_object_mut().ok_or((
        "invalid_params",
        "Les paramètres « inputs » doivent être un objet JSON.".to_owned(),
    ))?;
    object.insert("projectId".to_owned(), json!(project_id));
    object.insert("projectTitle".to_owned(), json!(title));
    if let Some(raw) = params.get("projectPath").and_then(Value::as_str) {
        let path = validate_audacity_project_path(raw)
            .map_err(|error| ("invalid_audacity_path", error))?;
        if file_stem(&path) != title {
            return Err((
                "audacity_title_mismatch",
                "Le nom du fichier .aup3 doit correspondre exactement au titre du projet Desktop."
                    .to_owned(),
            ));
        }
        object.insert(
            "projectPath".to_owned(),
            json!(path.to_string_lossy().into_owned()),
        );
    }
    Ok(inputs)
}

fn run_summary(run: &Value) -> Value {
    json!({
        "runId": run.get("runId"),
        "scriptId": run.get("scriptId"),
        "status": run.get("status"),
        "startedAt": run.get("startedAt"),
        "completedAt": run.get("completedAt"),
        "error": run.get("error"),
    })
}

/// État réel de la liaison : historique des runs Audacity du projet + dernière
/// liaison persistée, lue dans la sortie du dernier `audacity.link-status`.
pub fn handle_audacity_status(context: &BridgeContext, project_id: &str) -> RpcResult {
    let title = super::handlers::project_title_for(project_id).unwrap_or_default();
    let runs = script_request(context, "runs", json!({ "project_id": project_id }))?;
    let runs = runs.as_array().cloned().unwrap_or_default();
    let audacity_runs: Vec<Value> = runs
        .into_iter()
        .filter(|run| {
            run.get("scriptId")
                .and_then(Value::as_str)
                .is_some_and(|id| id.starts_with("audacity."))
        })
        .collect();
    let link: Option<Value> = audacity_runs
        .iter()
        .filter(|run| run.get("scriptId").and_then(Value::as_str) == Some("audacity.link-status"))
        .find_map(|run| audacity_stdout_json(run).ok().flatten())
        .and_then(|value| value.get("link").cloned())
        .filter(|value| !value.is_null());
    let link_field = |key: &str| {
        link.as_ref()
            .and_then(|value| value.get(key))
            .cloned()
            .unwrap_or(Value::Null)
    };
    Ok(json!({
        "available": true,
        "projectId": project_id,
        "projectTitle": title,
        "linkedPath": link_field("projectPath"),
        "linkedTitle": link_field("projectTitle"),
        "linkedVersion": link_field("appVersion"),
        "linkedTrackId": link_field("selectedTrackId"),
        "linkedTrackName": link_field("selectedTrackName"),
        "linkedFingerprint": link_field("fingerprint"),
        "runs": audacity_runs.iter().take(12).map(run_summary).collect::<Vec<_>>(),
    }))
}

/// Validation purement locale du fichier `.aup3` (aucun script lancé).
pub fn handle_audacity_validate(project_id: &str, params: &Value) -> RpcResult {
    let raw = required_str(params, "projectPath")?;
    let title = super::handlers::project_title_for(project_id)
        .map_err(|error| ("project_lookup_failed", error))?;
    let path = validate_audacity_project_path(raw)
        .map_err(|error| ("invalid_audacity_path", error))?;
    let file_title = file_stem(&path);
    let title_matches = !title.trim().is_empty() && file_title == title;
    Ok(json!({
        "valid": title_matches,
        "projectPath": path.to_string_lossy(),
        "fileTitle": file_title,
        "projectTitle": title,
        "error": if title_matches {
            Value::Null
        } else {
            json!("Le nom du fichier .aup3 doit correspondre exactement au titre du projet Desktop.")
        },
    }))
}

/// Précontrôle : projette la commande sans rien exécuter.
pub fn handle_audacity_plan(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let script_id = required_str(params, "scriptId")?.to_owned();
    if !AUDACITY_SCRIPT_IDS.contains(&script_id.as_str()) {
        return Err((
            "invalid_params",
            format!("Script Audacity inconnu : {script_id}."),
        ));
    }
    let inputs = audacity_inputs(project_id, params)?;
    let plan = script_request(
        context,
        "plan",
        json!({ "script_id": script_id, "inputs": inputs }),
    )?;
    Ok(json!({ "scriptId": script_id, "inputs": inputs, "plan": plan }))
}

/// Exécution réelle : approbation explicite si le script écrit, puis suivi du
/// run en tâche de fond avec diffusion de `studio.audio.audacity.changed`.
pub fn handle_audacity_run(
    context: &BridgeContext,
    project_id: &str,
    params: &Value,
) -> RpcResult {
    let script_id = required_str(params, "scriptId")?.to_owned();
    if !AUDACITY_SCRIPT_IDS.contains(&script_id.as_str()) {
        return Err((
            "invalid_params",
            format!("Script Audacity inconnu : {script_id}."),
        ));
    }
    let inputs = audacity_inputs(project_id, params)?;
    let plan = script_request(
        context,
        "plan",
        json!({ "script_id": script_id, "inputs": inputs }),
    )?;
    let requires_approval = plan
        .get("requires_human_approval")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let confirmed = params
        .get("confirm")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if requires_approval && !confirmed {
        return Err((
            "audacity_approval_required",
            "Cette action écrit dans Audacity : confirme-la explicitement avant de la lancer."
                .to_owned(),
        ));
    }
    let mut payload = json!({
        "script_id": script_id,
        "project_id": project_id,
        "inputs": inputs,
    });
    if requires_approval {
        let approval = script_request(context, "approve", payload.clone())?;
        let approval_id = approval
            .get("approval_id")
            .and_then(Value::as_str)
            .ok_or((
                "audacity_approval_failed",
                "Le moteur n’a pas renvoyé d’identifiant de confirmation.".to_owned(),
            ))?
            .to_owned();
        payload["approval_id"] = json!(approval_id);
    }
    let run = script_request(context, "run", payload)?;
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if run_id.is_empty() {
        return Err((
            "audacity_run_failed",
            "Le moteur n’a pas renvoyé de runId.".to_owned(),
        ));
    }
    let bridge = context.script_bridge()?;
    spawn_audacity_watcher(
        bridge,
        context.hub.clone(),
        project_id.to_owned(),
        run_id.clone(),
        run.clone(),
    );
    Ok(json!({
        "accepted": true,
        "runId": run_id,
        "run": run,
        "requiresApproval": requires_approval,
    }))
}

fn spawn_audacity_watcher(
    bridge: Arc<Mutex<ScriptBridge>>,
    hub: Option<Arc<super::ws::EventHub>>,
    project_id: String,
    run_id: String,
    initial: Value,
) {
    let spawned = thread::Builder::new()
        .name("ui-v2-audacity-run".to_owned())
        .spawn(move || {
            let mut run = initial;
            let mut last_status = String::new();
            for _ in 0..1200 {
                let status = run
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let terminal = !matches!(status.as_str(), "queued" | "running");
                if status != last_status {
                    last_status = status.clone();
                    if let Some(hub) = hub.as_ref() {
                        hub.broadcast(&super::protocol::PushEvent::new(
                            "studio.audio.audacity.changed",
                            json!({
                                "projectId": project_id,
                                "runId": run_id,
                                "terminal": terminal,
                                "run": run,
                            }),
                        ));
                    }
                }
                if terminal {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(500));
                let next = {
                    let guard = bridge
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    guard.request(
                        &format!("ui-v2.audacity.status.{run_id}"),
                        "status",
                        json!({ "project_id": project_id, "run_id": run_id }),
                    )
                };
                match next {
                    Ok(value) => run = value,
                    Err(error) => {
                        if let Some(hub) = hub.as_ref() {
                            hub.broadcast(&super::protocol::PushEvent::new(
                                "studio.audio.audacity.error",
                                json!({
                                    "projectId": project_id,
                                    "runId": run_id,
                                    "error": error,
                                }),
                            ));
                        }
                        break;
                    }
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("Surveillance du run Audacity impossible : {error}");
    }
}


pub fn handle_voiceover_toggle_mic(
    project_id: &str,
    params: &serde_json::Value,
    events: &mut Vec<super::protocol::PushEvent>,
) -> Result<serde_json::Value, (&'static str, String)> {
    let pid = project_id.trim();
    if pid.is_empty() {
        return Err(("invalid_params", "Aucun projet actif".to_owned()));
    }
    let active = params.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
    events.push(super::protocol::PushEvent::new(
        "studio.audio.mic_toggled",
        serde_json::json!({ "project_id": pid, "active": active }),
    ));
    Ok(serde_json::json!({ "ok": true, "project_id": pid, "active": active }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Composition {
        serde_json::from_value(json!({
            "schema_version": 4,
            "composition_id": "comp-1",
            "project_id": "proj-1",
            "revision": 1,
            "name": "Test",
            "width": 1920,
            "height": 1080,
            "fps_num": 30,
            "fps_den": 1,
            "assets": [],
            "video_clips": [],
            "image_clips": [],
            "text_clips": [],
            "graphic_clips": [],
            "quiz_clips": [],
            "audio_clips": [
                { "clip_id": "voice-1", "asset_id": "a1", "track_id": "t1", "kind": "voiceover",
                  "start_us": 0, "source_in_us": 0, "duration_us": 1000000, "gain": 1.0,
                  "fade_in_us": 0, "fade_out_us": 0, "narration_text": "" },
                { "clip_id": "music-1", "asset_id": "a2", "track_id": "t2", "kind": "music",
                  "start_us": 0, "source_in_us": 0, "duration_us": 2000000, "gain": 1.0,
                  "fade_in_us": 0, "fade_out_us": 0, "narration_text": "" }
            ],
            "created_at_ms": 0,
            "updated_at_ms": 0
        }))
        .expect("composition de test")
    }

    #[test]
    fn ducking_edits_target_music_and_list_voice_clips() {
        let composition = fixture();
        let edits = build_track_ducking_edits(
            &composition,
            AudioClipKind::Music,
            true,
            DUCK_TARGET_GAIN,
        );
        assert_eq!(edits.len(), 1);
        let TextAudioEdit::SetAudioTreatment { treatment } = &edits[0] else {
            panic!("traitement audio attendu");
        };
        assert_eq!(treatment.clip_id, "music-1");
        let ducking = treatment.ducking.as_ref().expect("ducking actif");
        assert_eq!(ducking.voice_clip_ids, vec!["voice-1".to_owned()]);
        assert_eq!(ducking.attack_us, DUCK_ATTACK_US);
        assert_eq!(ducking.release_us, DUCK_RELEASE_US);
    }

    #[test]
    fn ducking_is_inactive_without_voice_clip() {
        let mut composition = fixture();
        composition.audio_clips.retain(|clip| clip.clip_id != "voice-1");
        let edits = build_track_ducking_edits(
            &composition,
            AudioClipKind::Music,
            true,
            DUCK_TARGET_GAIN,
        );
        let TextAudioEdit::SetAudioTreatment { treatment } = &edits[0] else {
            panic!("traitement audio attendu");
        };
        assert!(treatment.ducking.is_none());
        assert!(!ducking_active(&composition, AudioClipKind::Music));
    }

    #[test]
    fn kind_parser_accepts_ui_aliases() {
        assert_eq!(parse_kind("voice").unwrap(), AudioClipKind::Voiceover);
        assert_eq!(parse_kind("effects").unwrap(), AudioClipKind::Effect);
        assert!(parse_kind("midi").is_err());
    }

    #[test]
    fn downsample_peaks_normalizes_and_bounds_length() {
        let raw = vec![0.0, 0.25, 0.5, 0.1, 1.0, 0.0];
        let reduced = super::downsample_peaks(&raw, 3);
        assert_eq!(reduced.len(), 3);
        assert!(reduced.iter().all(|v| (0.04..=1.0).contains(v)));
        assert!((reduced[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn slice_and_downsample_profile_extracts_exact_window_and_allows_high_density() {
        let profile = peak_profile::PeakProfile {
            bucket_us: 10_000,
            peaks: (0..1000).map(|i| if (200..300).contains(&i) { 0.8 } else { 0.1 }).collect(),
        };
        let (full, total_dur, sliced_full, _, _) =
            super::slice_and_downsample_profile(&profile, 0, None, 800);
        assert_eq!(total_dur, 10_000_000);
        assert!(!sliced_full);
        assert_eq!(full.len(), 800);

        let (slice, total_dur2, sliced, start_us, dur_us) =
            super::slice_and_downsample_profile(&profile, 2_000_000, Some(1_000_000), 100);
        assert_eq!(total_dur2, 10_000_000);
        assert!(sliced);
        assert_eq!(start_us, 2_000_000);
        assert_eq!(dur_us, 1_000_000);
        assert_eq!(slice.len(), 100);
        assert!(slice.iter().all(|v| (*v - 1.0).abs() < 1e-4));
    }
}
