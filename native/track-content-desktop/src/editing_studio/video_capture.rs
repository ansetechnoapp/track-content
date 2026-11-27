//! Échantillonnage éphémère de captures vidéo et purge du cache pour la revue par commentaires.

use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::worker::run_scheduled_media_command;

const MAX_CAPTURE_EXTRACT_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoCaptureMode {
    /// Utilise thumbnail=30 ou sélection par seconde pour capter l'image la plus nette (anti-flou).
    Intelligent,
    /// Extrait strictement une image par seconde (fps=1).
    EverySecond,
}

#[allow(dead_code)]
impl VideoCaptureMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Intelligent => "Intelligent (anti-flou)",
            Self::EverySecond => "1 s fixe",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoCaptureFrame {
    pub frame_number: u32,
    pub timestamp_us: i64,
    pub timecode_str: String,
    pub file_path: PathBuf,
    pub sha256: String,
    pub file_size_bytes: u64,
    pub has_comment: bool,
}

#[derive(Clone, Debug)]
pub struct VideoCaptureState {
    pub active: bool,
    pub selected_video_path: Option<PathBuf>,
    pub selected_video_name: Option<String>,
    pub mode: VideoCaptureMode,
    pub frames: Vec<VideoCaptureFrame>,
    pub selected_frame_index: Option<usize>,
    pub total_cache_bytes: u64,
    pub is_extracting: bool,
    pub status: Option<String>,
    pub error: Option<String>,
}

impl Default for VideoCaptureState {
    fn default() -> Self {
        Self {
            active: false,
            selected_video_path: None,
            selected_video_name: None,
            mode: VideoCaptureMode::Intelligent,
            frames: Vec::new(),
            selected_frame_index: None,
            total_cache_bytes: 0,
            is_extracting: false,
            status: None,
            error: None,
        }
    }
}

pub fn capture_cache_dir(project_id: &str, video_path: &Path) -> Result<PathBuf, String> {
    let desktop_root = crate::desktop_data::root()?;
    let video_stem = video_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("video");
    let safe_stem: String = video_stem
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let dir = desktop_root
        .join("cache")
        .join("video-captures")
        .join(project_id)
        .join(safe_stem);
    Ok(dir)
}

pub fn format_timecode(seconds: f64) -> String {
    let total_secs = seconds.max(0.0);
    let mins = (total_secs / 60.0).floor() as u64;
    let rem_secs = total_secs - (mins as f64 * 60.0);
    format!("{:02}:{:06.3}", mins, rem_secs)
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Erreur de lecture de {} : {error}", path.display()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Extrait les frames d'une vidéo dans le cache éphémère.
pub fn extract_video_frames(
    project_id: &str,
    video_path: &Path,
    mode: VideoCaptureMode,
) -> Result<Vec<VideoCaptureFrame>, String> {
    if !video_path.is_file() {
        return Err("Le fichier vidéo sélectionné est introuvable.".into());
    }
    let output_dir = capture_cache_dir(project_id, video_path)?;
    fs::create_dir_all(&output_dir)
        .map_err(|error| format!("Impossible de créer le dossier de cache : {error}"))?;

    // Construction du filtre FFmpeg
    let vf = match mode {
        VideoCaptureMode::Intelligent => {
            // thumbnail=30 évalue une fenêtre de 30 images pour retenir la plus nette,
            // puis fps=1 produit un photogramme par seconde.
            "thumbnail=30,fps=1,scale=w=640:h=360:force_original_aspect_ratio=decrease"
        }
        VideoCaptureMode::EverySecond => {
            "fps=1,scale=w=640:h=360:force_original_aspect_ratio=decrease"
        }
    };

    let output_pattern = output_dir.join("frame_%04d.jpg");
    let input_str = video_path.to_string_lossy().into_owned();
    let pattern_str = output_pattern.to_string_lossy().into_owned();

    let args = [
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-i",
        input_str.as_str(),
        "-vf",
        vf,
        "-q:v",
        "3",
        pattern_str.as_str(),
    ]
    .map(str::to_owned);

    let output = run_scheduled_media_command("ffmpeg", &args, MAX_CAPTURE_EXTRACT_BYTES)?;
    if output.status != 0 {
        return Err(format!(
            "FFmpeg n'a pas pu extraire les captures : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    load_cached_frames(&output_dir)
}

/// Charge la liste des captures déjà présentes dans le dossier de cache.
pub fn load_cached_frames(dir: &Path) -> Result<Vec<VideoCaptureFrame>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("Impossible de lire le dossier de cache : {error}"))?;

    let mut frames = Vec::new();
    let mut files = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("png"))
        {
            files.push(path);
        }
    }
    files.sort();

    for (index, file_path) in files.into_iter().enumerate() {
        let size = fs::metadata(&file_path).map(|meta| meta.len()).unwrap_or(0);
        let sha256 = hash_file(&file_path).unwrap_or_default();
        let seconds = index as f64;
        let timestamp_us = (seconds * 1_000_000.0) as i64;
        let timecode_str = format_timecode(seconds);

        frames.push(VideoCaptureFrame {
            frame_number: (index + 1) as u32,
            timestamp_us,
            timecode_str,
            file_path,
            sha256,
            file_size_bytes: size,
            has_comment: false,
        });
    }

    Ok(frames)
}

/// Calcule la taille totale occupée par les fichiers dans le dossier de cache.
pub fn calculate_cache_size(dir: &Path) -> u64 {
    if !dir.is_dir() {
        return 0;
    }
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total += meta.len();
                }
            }
        }
    }
    total
}

/// Purge les captures du cache éphémère.
/// Si `keep_annotated_hashes` est fourni, préserve ces fichiers et supprime les autres.
pub fn purge_cache(dir: &Path, keep_annotated_hashes: &[String]) -> Result<u64, String> {
    if !dir.is_dir() {
        return Ok(0);
    }
    let mut freed_bytes = 0u64;
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("Impossible de lire le cache pour la purge : {error}"))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let keep = if !keep_annotated_hashes.is_empty() {
                let file_hash = hash_file(&path).unwrap_or_default();
                keep_annotated_hashes
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(&file_hash))
            } else {
                false
            };

            if !keep {
                if let Ok(meta) = path.metadata() {
                    freed_bytes += meta.len();
                }
                let _ = fs::remove_file(&path);
            }
        }
    }
    Ok(freed_bytes)
}

#[derive(Clone, Debug, Serialize)]
pub struct VideoCaptureExtractSummary {
    pub cache_dir: PathBuf,
    pub total_cache_bytes: u64,
    pub frames: Vec<VideoCaptureFrame>,
}

#[derive(Clone, Debug, Serialize)]
pub struct VideoCapturePurgeSummary {
    pub cache_dir: PathBuf,
    pub purged_count: u64,
    pub kept_commented_count: u64,
    pub bytes_reclaimed: u64,
    pub remaining_cache_bytes: u64,
}

/// Extracts the ephemeral captures for one project video and reports the
/// resulting cache, reusing the single FFmpeg worker path of the UI.
pub fn extract_project_video_frames(
    project_id: &str,
    video_path: &Path,
    mode: VideoCaptureMode,
) -> Result<VideoCaptureExtractSummary, String> {
    let frames = extract_video_frames(project_id, video_path, mode)?;
    let cache_dir = capture_cache_dir(project_id, video_path)?;
    Ok(VideoCaptureExtractSummary {
        total_cache_bytes: calculate_cache_size(&cache_dir),
        frames,
        cache_dir,
    })
}

/// Reads the existing ephemeral captures without extracting anything.
pub fn list_project_video_captures(
    project_id: &str,
    video_path: &Path,
) -> Result<VideoCaptureExtractSummary, String> {
    let cache_dir = capture_cache_dir(project_id, video_path)?;
    let frames = load_cached_frames(&cache_dir)?;
    Ok(VideoCaptureExtractSummary {
        total_cache_bytes: calculate_cache_size(&cache_dir),
        frames,
        cache_dir,
    })
}

/// Purges ephemeral captures while preserving every frame whose SHA-256 is in
/// `keep_annotated_hashes` (the frames carrying a comment in the UI).
pub fn purge_project_video_captures(
    project_id: &str,
    video_path: &Path,
    keep_annotated_hashes: &[String],
) -> Result<VideoCapturePurgeSummary, String> {
    let cache_dir = capture_cache_dir(project_id, video_path)?;
    let before = list_project_video_captures(project_id, video_path)?;
    let kept_commented_count = before
        .frames
        .iter()
        .filter(|frame| {
            keep_annotated_hashes
                .iter()
                .any(|hash| hash.eq_ignore_ascii_case(&frame.sha256))
        })
        .count() as u64;
    let purged_count = (before.frames.len() as u64).saturating_sub(kept_commented_count);
    let bytes_reclaimed = purge_cache(&cache_dir, keep_annotated_hashes)?;
    Ok(VideoCapturePurgeSummary {
        cache_dir: cache_dir.clone(),
        purged_count,
        kept_commented_count,
        bytes_reclaimed,
        remaining_cache_bytes: calculate_cache_size(&cache_dir),
    })
}

/// Dry-run counterpart used by the CLI before an explicit --confirm.
pub fn preview_purge_project_video_captures(
    project_id: &str,
    video_path: &Path,
    keep_annotated_hashes: &[String],
) -> Result<(u64, u64, u64), String> {
    let summary = list_project_video_captures(project_id, video_path)?;
    let mut purgeable = 0_u64;
    let mut kept = 0_u64;
    let mut reclaimed = 0_u64;
    for frame in &summary.frames {
        if keep_annotated_hashes
            .iter()
            .any(|hash| hash.eq_ignore_ascii_case(&frame.sha256))
        {
            kept += 1;
        } else {
            purgeable += 1;
            reclaimed = reclaimed.saturating_add(frame.file_size_bytes);
        }
    }
    Ok((purgeable, kept, reclaimed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_timecode_works_correctly() {
        assert_eq!(format_timecode(0.0), "00:00.000");
        assert_eq!(format_timecode(14.0), "00:14.000");
        assert_eq!(format_timecode(75.5), "01:15.500");
    }
}
