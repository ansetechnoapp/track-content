use std::{
    collections::BTreeSet,
    fs::File,
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use sha2::{Digest, Sha256};

use crate::editing_studio::{AudioClipKind, Composition, CompositionAssetKind};

const MAX_SOURCE_BYTES: u64 = 20 * 1024 * 1024 * 1024;
const MAX_FFMPEG_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_REVIEW_RANGES: usize = 2_000;

#[derive(Clone, Debug)]
struct SilenceBinding {
    source_path: String,
    source_sha256: String,
    clip_start_us: i64,
    source_in_us: i64,
    clip_duration_us: i64,
    source_duration_us: i64,
    playback_rate: f64,
    fps_num: u32,
    fps_den: u32,
    threshold_db: f64,
    minimum_silence_us: i64,
    edge_padding_us: i64,
}

#[derive(Clone, Debug)]
pub struct SilenceAnalysisReview {
    /// Candidate cut intervals in composition timeline coordinates.
    pub ranges: Vec<(i64, i64)>,
    pub total_removed_us: i64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SilenceAnalysisParams {
    pub threshold_db: f64,
    pub minimum_silence_seconds: f64,
    pub edge_padding_seconds: f64,
}

impl SilenceAnalysisParams {
    pub(crate) fn validate(self) -> Result<(), String> {
        self.normalized().map(|_| ())
    }

    fn normalized(self) -> Result<(f64, i64, i64), String> {
        if !self.threshold_db.is_finite() || !(-60.0..=-6.0).contains(&self.threshold_db) {
            return Err("Le seuil doit être compris entre −60 et −6 dB.".into());
        }
        if !self.minimum_silence_seconds.is_finite()
            || !(0.20..=5.0).contains(&self.minimum_silence_seconds)
        {
            return Err("La durée minimale doit être comprise entre 0,20 et 5 s.".into());
        }
        if !self.edge_padding_seconds.is_finite()
            || !(0.0..=0.50).contains(&self.edge_padding_seconds)
        {
            return Err("La marge aux bords doit être comprise entre 0 et 0,50 s.".into());
        }
        Ok((
            self.threshold_db,
            (self.minimum_silence_seconds * 1_000_000.0).round() as i64,
            (self.edge_padding_seconds * 1_000_000.0).round() as i64,
        ))
    }
}


fn silence_binding(
    composition: &Composition,
    project_id: &str,
    clip_id: &str,
    params: SilenceAnalysisParams,
    _edit_revision: u64,
) -> Result<SilenceBinding, String> {
    if composition.project_id != project_id {
        return Err("Le montage actif appartient à un autre projet.".into());
    }
    let (asset_id, clip_start_us, source_in_us, clip_duration_us, playback_rate) =
        if let Some(clip) = composition
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
        {
            (
                clip.asset_id.clone(),
                composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                clip.source_in_us,
                clip.duration_us,
                1.0,
            )
        } else if let Some(clip) = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
        {
            (
                clip.asset_id.clone(),
                clip.start_us,
                clip.source_in_us,
                clip.duration_us,
                composition.video_playback_rate(clip_id),
            )
        } else {
            return Err("Seuls les clips audio et vidéo peuvent être analysés.".into());
        };
    let asset = composition
        .asset(&asset_id)
        .ok_or("Le fichier source du clip sélectionné est introuvable.")?;
    if !matches!(
        asset.kind,
        CompositionAssetKind::Audio | CompositionAssetKind::Video
    ) {
        return Err("Le média sélectionné ne contient pas de piste audio exploitable.".into());
    }
    if clip_duration_us <= 0
        || source_in_us < 0
        || asset.duration_us <= 0
        || !playback_rate.is_finite()
        || !(0.25..=4.0).contains(&playback_rate)
        || composition.fps_num == 0
        || composition.fps_den == 0
    {
        return Err("Les bornes ou la vitesse du clip sont invalides.".into());
    }
    let source_duration_us = if asset.kind == CompositionAssetKind::Video {
        crate::editing_studio::scale_video_time_us(clip_duration_us, playback_rate)
    } else {
        clip_duration_us
    };
    if source_duration_us <= 0
        || source_in_us.saturating_add(source_duration_us) > asset.duration_us
    {
        return Err("La portion source du clip dépasse la durée du média.".into());
    }
    if asset.sha256.len() != 64 || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("L’empreinte du média sélectionné est invalide.".into());
    }
    let (threshold_db, minimum_silence_us, edge_padding_us) = params.normalized()?;
    Ok(SilenceBinding {
        source_path: asset.path.clone(),
        source_sha256: asset.sha256.to_ascii_lowercase(),
        clip_start_us,
        source_in_us,
        clip_duration_us,
        source_duration_us,
        playback_rate,
        fps_num: composition.fps_num,
        fps_den: composition.fps_den,
        threshold_db,
        minimum_silence_us,
        edge_padding_us,
    })
}

pub(crate) fn run_clip_silence_analysis(
    composition: &Composition,
    project_id: &str,
    clip_id: &str,
    params: SilenceAnalysisParams,
    cancelled: &AtomicBool,
) -> Result<SilenceAnalysisReview, String> {
    let binding = silence_binding(
        composition,
        project_id,
        clip_id,
        params,
        composition.revision,
    )?;
    let ffmpeg_source_path =
        crate::script_bridge::external_process_path(Path::new(&binding.source_path))
            .to_string_lossy()
            .into_owned();
    analyze_silence(&binding, &ffmpeg_source_path, cancelled)
}

pub(crate) fn validate_clip_silence_analysis(
    composition: &Composition,
    project_id: &str,
    clip_id: &str,
    params: SilenceAnalysisParams,
) -> Result<(), String> {
    silence_binding(
        composition,
        project_id,
        clip_id,
        params,
        composition.revision,
    )
    .map(|_| ())
}

pub(crate) fn verify_clip_silence_source(
    composition: &Composition,
    project_id: &str,
    clip_id: &str,
    params: SilenceAnalysisParams,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let binding = silence_binding(
        composition,
        project_id,
        clip_id,
        params,
        composition.revision,
    )?;
    verify_source_hash(
        Path::new(&binding.source_path),
        &binding.source_sha256,
        cancelled,
    )
}

/// Returns the timeline positions immediately after detected voiceover pauses.
/// This uses the same FFmpeg `silencedetect` thresholds and parser as the
/// interactive silence review, so B-roll pacing shares its source of truth.
pub(crate) fn detect_voice_pause_ends(
    composition: &Composition,
    start_us: i64,
    end_us: i64,
) -> Result<Vec<i64>, String> {
    if start_us < 0 || end_us <= start_us {
        return Err("La plage d’analyse de la voix est invalide.".into());
    }
    let mut pause_ends = Vec::new();
    let has_strict_voiceover = composition
        .audio_clips
        .iter()
        .any(|clip| clip.kind == AudioClipKind::Voiceover);
    let mut voice_clips = composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == AudioClipKind::Voiceover)
        .filter_map(|clip| {
            let timeline_start =
                composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            let timeline_end = timeline_start.saturating_add(clip.duration_us);
            (timeline_end > start_us && timeline_start < end_us).then_some((
                timeline_start,
                timeline_end,
                clip,
            ))
        })
        .collect::<Vec<_>>();
    voice_clips.sort_by_key(|(start, _, _)| *start);
    if voice_clips.is_empty() && !has_strict_voiceover {
        let narration_track_ids = composition
            .tracks
            .iter()
            .filter(|track| {
                let name = track.name.to_ascii_lowercase();
                ["narrat", "voice", "voix"]
                    .iter()
                    .any(|needle| name.contains(needle))
            })
            .map(|track| track.track_id.as_str())
            .collect::<BTreeSet<_>>();
        let mut narration_clips = composition
            .audio_clips
            .iter()
            .filter(|clip| narration_track_ids.contains(clip.track_id.as_str()))
            .filter_map(|clip| {
                let timeline_start =
                    composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                let timeline_end = timeline_start.saturating_add(clip.duration_us);
                (timeline_end > start_us && timeline_start < end_us).then_some((
                    timeline_start,
                    timeline_end,
                    clip,
                ))
            })
            .collect::<Vec<_>>();
        narration_clips.sort_by_key(|(start, _, _)| *start);
        if let Some(first_narration_clip) = narration_clips.into_iter().next() {
            voice_clips.push(first_narration_clip);
        }
    }
    for (timeline_start, timeline_end, clip) in voice_clips {
        let Some(asset) = composition.asset(&clip.asset_id) else {
            continue;
        };
        if asset.kind != CompositionAssetKind::Audio {
            continue;
        }
        let Some((analysis_timeline_start_us, analysis_source_in_us, source_duration_us)) =
            voice_analysis_source_slice(
                timeline_start,
                timeline_end,
                clip.source_in_us,
                asset.duration_us,
                start_us,
                end_us,
            )
        else {
            continue;
        };
        if !Path::new(&asset.path).is_file() {
            continue;
        }
        let source_path = Path::new(&asset.path);
        let cancelled = AtomicBool::new(false);
        verify_source_hash(source_path, &asset.sha256, &cancelled)?;
        let source_path = crate::script_bridge::external_process_path(source_path)
            .to_string_lossy()
            .into_owned();
        let seconds = |time_us: i64| format!("{:.6}", time_us.max(0) as f64 / 1_000_000.0);
        let arguments = vec![
            "-hide_banner".to_owned(),
            "-nostats".to_owned(),
            "-loglevel".to_owned(),
            "info".to_owned(),
            "-ss".to_owned(),
            seconds(analysis_source_in_us),
            "-t".to_owned(),
            seconds(source_duration_us),
            "-i".to_owned(),
            source_path,
            "-map".to_owned(),
            "0:a:0".to_owned(),
            "-vn".to_owned(),
            "-sn".to_owned(),
            "-dn".to_owned(),
            "-af".to_owned(),
            "silencedetect=noise=-36.0dB:d=0.600".to_owned(),
            "-f".to_owned(),
            "null".to_owned(),
            "-".to_owned(),
        ];
        let output = crate::worker::run_scheduled_media_command(
            "ffmpeg",
            &arguments,
            MAX_FFMPEG_OUTPUT_BYTES,
        )?;
        if output.status != 0 {
            return Err(format!(
                "L’analyse des pauses de la voix a échoué : {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let detected_silence_ends = parse_completed_silence_ends(
            &String::from_utf8_lossy(&output.stderr),
            source_duration_us,
        );
        for silence_end_us in detected_silence_ends {
            let anchor_us = analysis_timeline_start_us
                .saturating_add(silence_end_us)
                .saturating_sub(120_000);
            if anchor_us >= start_us && anchor_us < end_us && anchor_us <= timeline_end {
                pause_ends.push(anchor_us);
            }
        }
        verify_source_hash(Path::new(&asset.path), &asset.sha256, &cancelled)?;
    }
    pause_ends.sort_unstable();
    pause_ends.dedup();
    Ok(pause_ends)
}

fn voice_analysis_source_slice(
    clip_timeline_start_us: i64,
    clip_timeline_end_us: i64,
    clip_source_in_us: i64,
    asset_duration_us: i64,
    requested_start_us: i64,
    requested_end_us: i64,
) -> Option<(i64, i64, i64)> {
    let timeline_start_us = clip_timeline_start_us.max(requested_start_us);
    let timeline_end_us = clip_timeline_end_us.min(requested_end_us);
    if timeline_start_us < 0 || timeline_end_us <= timeline_start_us || clip_source_in_us < 0 {
        return None;
    }
    let source_in_us = clip_source_in_us.saturating_add(timeline_start_us - clip_timeline_start_us);
    let timeline_duration_us = timeline_end_us - timeline_start_us;
    let source_duration_us =
        timeline_duration_us.min(asset_duration_us.saturating_sub(source_in_us));
    (source_duration_us > 0).then_some((timeline_start_us, source_in_us, source_duration_us))
}

fn parse_completed_silence_ends(log: &str, source_duration_us: i64) -> Vec<i64> {
    let mut silence_open = false;
    let mut ends = Vec::new();
    for line in log.lines() {
        if parse_filter_timestamp(line, "silence_start:").is_some() {
            silence_open = true;
        }
        if let Some(value) = parse_filter_timestamp(line, "silence_end:")
            && silence_open
        {
            silence_open = false;
            let end_us = (value * 1_000_000.0).round() as i64;
            ends.push(end_us.clamp(0, source_duration_us));
        }
    }
    ends
}

fn analyze_silence(
    binding: &SilenceBinding,
    ffmpeg_source_path: &str,
    cancelled: &AtomicBool,
) -> Result<SilenceAnalysisReview, String> {
    let source_path = Path::new(&binding.source_path);
    if let Err(error) = verify_source_hash(source_path, &binding.source_sha256, cancelled) {
        return Err(if cancelled.load(Ordering::Acquire) {
            "Analyse annulée.".into()
        } else {
            error
        });
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Analyse annulée.".into());
    }
    let seconds = |time_us: i64| format!("{:.6}", time_us.max(0) as f64 / 1_000_000.0);
    let filter = format!(
        "silencedetect=noise={:.1}dB:d={:.3}",
        binding.threshold_db,
        binding.minimum_silence_us as f64 * binding.playback_rate / 1_000_000.0
    );
    let arguments = vec![
        "-hide_banner".into(),
        "-nostats".into(),
        "-loglevel".into(),
        "info".into(),
        "-ss".into(),
        seconds(binding.source_in_us),
        "-t".into(),
        seconds(binding.source_duration_us),
        "-i".into(),
        ffmpeg_source_path.to_owned(),
        "-map".into(),
        "0:a:0".into(),
        "-vn".into(),
        "-sn".into(),
        "-dn".into(),
        "-af".into(),
        filter,
        "-f".into(),
        "null".into(),
        "-".into(),
    ];
    let output = crate::worker::run_scheduled_media_command_cancellable(
        "ffmpeg",
        &arguments,
        MAX_FFMPEG_OUTPUT_BYTES,
        cancelled,
    )?;
    if cancelled.load(Ordering::Acquire) {
        return Err("Analyse annulée.".into());
    }
    if output.status != 0 {
        let detail = String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .rev()
            .take(900)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>();
        let normalized = detail.to_ascii_lowercase();
        return Err(
            if normalized.contains("matches no streams")
                || normalized.contains("does not contain any stream")
                || normalized.contains("does not contain an audio stream")
            {
                "Aucune piste audio n’a été trouvée dans la source vidéo sélectionnée.".into()
            } else if detail.is_empty() {
                "FFmpeg n’a pas pu analyser le son de cette source.".into()
            } else {
                detail
            },
        );
    }
    if let Err(error) = verify_source_hash(source_path, &binding.source_sha256, cancelled) {
        return Err(if cancelled.load(Ordering::Acquire) {
            "Analyse annulée.".into()
        } else {
            error
        });
    }
    let log = String::from_utf8_lossy(&output.stderr);
    let silences = parse_silence_log(&log, binding.source_duration_us);
    if silences.len() > MAX_REVIEW_RANGES {
        return Err(format!(
            "L’analyse a détecté plus de {MAX_REVIEW_RANGES} plages. Raccourcis le clip ou augmente la durée minimale, puis relance l’analyse."
        ));
    }
    let ranges = to_timeline_ranges(binding, &silences);
    let total_removed_us = ranges
        .iter()
        .map(|(start, end)| end.saturating_sub(*start))
        .sum();
    Ok(SilenceAnalysisReview {
        ranges,
        total_removed_us,
    })
}

fn parse_silence_log(log: &str, source_duration_us: i64) -> Vec<(i64, i64)> {
    let mut ranges = Vec::new();
    let mut open_start: Option<i64> = None;
    for line in log.lines() {
        if let Some(value) = parse_filter_timestamp(line, "silence_start:") {
            open_start = Some((value * 1_000_000.0).round() as i64);
        }
        if let Some(value) = parse_filter_timestamp(line, "silence_end:")
            && let Some(start) = open_start.take()
        {
            let end = (value * 1_000_000.0).round() as i64;
            let start = start.clamp(0, source_duration_us);
            let end = end.clamp(0, source_duration_us);
            if end > start {
                ranges.push((start, end));
            }
        }
    }
    if let Some(start) = open_start {
        let start = start.clamp(0, source_duration_us);
        if source_duration_us > start {
            ranges.push((start, source_duration_us));
        }
    }
    ranges
}

fn parse_filter_timestamp(line: &str, marker: &str) -> Option<f64> {
    let after_marker = line.split_once(marker)?.1.trim_start();
    let value = after_marker
        .split(|character: char| character.is_whitespace() || character == '|')
        .next()?;
    value.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn to_timeline_ranges(binding: &SilenceBinding, silences: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut ranges: Vec<(i64, i64)> = Vec::new();
    for (silence_start_us, silence_end_us) in silences {
        let source_padding_us =
            (binding.edge_padding_us as f64 * binding.playback_rate).round() as i64;
        let source_start_us = silence_start_us.saturating_add(source_padding_us);
        let source_end_us = silence_end_us.saturating_sub(source_padding_us);
        if source_end_us <= source_start_us {
            continue;
        }
        let relative_start_us = (source_start_us as f64 / binding.playback_rate).round() as i64;
        let relative_end_us = (source_end_us as f64 / binding.playback_rate).round() as i64;
        let start_us = align_to_frame(
            binding.clip_start_us.saturating_add(relative_start_us),
            binding.fps_num,
            binding.fps_den,
        );
        let end_us = align_to_frame(
            binding.clip_start_us.saturating_add(relative_end_us),
            binding.fps_num,
            binding.fps_den,
        );
        let frame_duration_us = ((1_000_000.0 * binding.fps_den as f64) / binding.fps_num as f64)
            .round()
            .max(1.0) as i64;
        let clip_end_us = binding
            .clip_start_us
            .saturating_add(binding.clip_duration_us);
        let start_us = start_us.clamp(binding.clip_start_us, clip_end_us);
        let end_us = end_us.clamp(binding.clip_start_us, clip_end_us);
        if end_us.saturating_sub(start_us) < frame_duration_us {
            continue;
        }
        if let Some(previous) = ranges.last_mut()
            && start_us <= previous.1
        {
            previous.1 = previous.1.max(end_us);
        } else {
            ranges.push((start_us, end_us));
        }
    }
    ranges
}

fn align_to_frame(time_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    let frame = time_us as f64 * fps_num as f64 / (1_000_000.0 * fps_den as f64);
    (frame.round() * 1_000_000.0 * fps_den as f64 / fps_num as f64).round() as i64
}

fn verify_source_hash(
    path: &Path,
    expected_sha256: &str,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Le fichier source n’est plus accessible : {error}"))?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err("La source doit rester un fichier local ordinaire.".into());
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err("La taille de la source n’est plus dans la limite de 20 Gio.".into());
    }
    let mut file = File::open(path)
        .map_err(|error| format!("Impossible de relire la source locale : {error}"))?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    let mut bytes_read = 0_u64;
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("Vérification annulée.".into());
        }
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de vérifier la source locale : {error}"))?;
        if count == 0 {
            break;
        }
        bytes_read = bytes_read.saturating_add(count as u64);
        if bytes_read > metadata.len() || bytes_read > MAX_SOURCE_BYTES {
            return Err(
                "La source a grandi pendant la vérification; aucune coupe n’a été appliquée."
                    .into(),
            );
        }
        digest.update(&buffer[..count]);
    }
    let metadata_after = std::fs::symlink_metadata(path)
        .map_err(|error| format!("La source a disparu pendant la vérification : {error}"))?;
    if !metadata_after.file_type().is_file()
        || metadata_after.file_type().is_symlink()
        || metadata_after.len() != metadata.len()
        || metadata_after.modified().ok() != metadata.modified().ok()
    {
        return Err(
            "La source a changé pendant la vérification; aucune coupe n’a été appliquée.".into(),
        );
    }
    let actual = format!("{:x}", digest.finalize());
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(
            "Le média a changé depuis son ajout au montage; aucune coupe n’a été appliquée.".into(),
        );
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::{SilenceAnalysisParams, parse_completed_silence_ends, voice_analysis_source_slice};

    #[test]
    fn silence_analysis_params_enforce_supported_bounds() {
        let valid = SilenceAnalysisParams {
            threshold_db: -36.0,
            minimum_silence_seconds: 0.60,
            edge_padding_seconds: 0.12,
        };
        assert!(valid.validate().is_ok());
        assert!(
            SilenceAnalysisParams {
                threshold_db: -60.0,
                minimum_silence_seconds: 0.20,
                edge_padding_seconds: 0.0,
            }
            .validate()
            .is_ok()
        );
        assert!(
            SilenceAnalysisParams {
                threshold_db: -6.0,
                minimum_silence_seconds: 5.0,
                edge_padding_seconds: 0.50,
            }
            .validate()
            .is_ok()
        );
        for invalid in [
            SilenceAnalysisParams {
                threshold_db: -60.1,
                ..valid
            },
            SilenceAnalysisParams {
                threshold_db: -5.9,
                ..valid
            },
            SilenceAnalysisParams {
                minimum_silence_seconds: 0.19,
                ..valid
            },
            SilenceAnalysisParams {
                minimum_silence_seconds: 5.01,
                ..valid
            },
            SilenceAnalysisParams {
                edge_padding_seconds: -0.01,
                ..valid
            },
            SilenceAnalysisParams {
                edge_padding_seconds: 0.51,
                ..valid
            },
            SilenceAnalysisParams {
                threshold_db: f64::NAN,
                ..valid
            },
        ] {
            assert!(invalid.validate().is_err());
        }
    }

    #[test]
    fn voice_analysis_reads_only_the_requested_timeline_overlap() {
        assert_eq!(
            voice_analysis_source_slice(
                10_000_000, 50_000_000, 2_000_000, 60_000_000, 14_000_000, 20_000_000
            ),
            Some((14_000_000, 6_000_000, 6_000_000)),
        );
        assert_eq!(
            voice_analysis_source_slice(
                10_000_000, 15_000_000, 2_000_000, 60_000_000, 20_000_000, 30_000_000
            ),
            None,
        );
    }

    #[test]
    fn voice_pause_anchors_require_speech_to_resume_after_the_silence() {
        let log = [
            "silence_start: 0.400",
            "silence_end: 1.100 | silence_duration: 0.700",
            "silence_start: 1.800",
        ]
        .join("\n");
        assert_eq!(
            parse_completed_silence_ends(&log, 2_000_000),
            vec![1_100_000]
        );
    }
}
