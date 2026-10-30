use std::{path::Path, time::Instant};

use crate::worker::run_scheduled_media_command;

const SCENE_CHANGE_THRESHOLD: f64 = 0.35;
const MIN_SCENE_GAP_US: i64 = 500_000;
const MAX_FFMPEG_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SceneChangeAnalysis {
    pub(crate) source_times_us: Vec<i64>,
    pub(crate) duration_ms: u128,
}

pub(crate) fn detect_scene_change_times_in_range(
    path: &Path,
    source_start_us: i64,
    source_duration_us: i64,
) -> Result<SceneChangeAnalysis, String> {
    if source_start_us < 0 || source_duration_us <= 0 {
        return Err(
            "La plage source de l’analyse doit avoir un début positif et une durée non nulle."
                .into(),
        );
    }
    if !path.is_file() {
        return Err("Le média vidéo de la composition est inaccessible.".into());
    }

    let started = Instant::now();
    let input_path = path.to_string_lossy().into_owned();
    let seek_seconds = format!("{:.6}", source_start_us as f64 / 1_000_000.0);
    let duration_seconds = format!("{:.6}", source_duration_us as f64 / 1_000_000.0);
    let minimum_gap_seconds = format!("{:.3}", MIN_SCENE_GAP_US as f64 / 1_000_000.0);
    let filter = format!(
        "select='gt(scene,{SCENE_CHANGE_THRESHOLD})*gt(isnan(prev_selected_t)+gte(t-prev_selected_t,{minimum_gap_seconds}),0)',showinfo"
    );
    let args = [
        "-hide_banner",
        "-loglevel",
        "info",
        "-nostats",
        "-copyts",
        "-start_at_zero",
        "-ss",
        seek_seconds.as_str(),
        "-t",
        duration_seconds.as_str(),
        "-i",
        input_path.as_str(),
        "-vf",
        filter.as_str(),
        "-an",
        "-f",
        "null",
        "-",
    ]
    .map(str::to_owned);
    let output = run_scheduled_media_command("ffmpeg", &args, MAX_FFMPEG_OUTPUT_BYTES)?;
    if output.status != 0 {
        return Err(format!(
            "La détection locale des changements de plan a échoué : {}",
            String::from_utf8_lossy(&output.stderr)
                .trim()
                .chars()
                .rev()
                .take(1_200)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        ));
    }

    let mut source_times_us = Vec::new();
    for marker in String::from_utf8_lossy(&output.stderr)
        .split("pts_time:")
        .skip(1)
    {
        let Some(value) = marker.split_whitespace().next() else {
            continue;
        };
        let Ok(seconds) = value.parse::<f64>() else {
            continue;
        };
        if !seconds.is_finite() || seconds < 0.0 {
            continue;
        }
        let source_us = (seconds * 1_000_000.0).round() as i64;
        if source_times_us.last().map_or(true, |previous| {
            source_us.saturating_sub(*previous) >= MIN_SCENE_GAP_US
        }) {
            source_times_us.push(source_us);
        }
    }

    Ok(SceneChangeAnalysis {
        source_times_us,
        duration_ms: started.elapsed().as_millis(),
    })
}
