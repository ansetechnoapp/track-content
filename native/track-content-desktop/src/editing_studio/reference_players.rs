//! Reference media catalog and import helpers for the Editing Studio.

use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use super::{
    CompositionAsset, CompositionAssetKind, hash_file, inspect_composition_asset_media,
};
use crate::project_media_paths::{ProjectMediaCategory, ProjectMediaPaths};

const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v"];
const MAX_FFPROBE_JSON_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceMediaOrigin {
    ProjectReferencesFolder,
    CompositionAssets,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceMediaCandidate {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub sha256: String,
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub origin: ReferenceMediaOrigin,
}


#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct HashCacheKey {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
}

static HASH_CACHE: OnceLock<Mutex<HashMap<HashCacheKey, String>>> = OnceLock::new();
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn cached_file_hash(path: &Path) -> Result<String, String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    let key = HashCacheKey {
        path: path.canonicalize().unwrap_or_else(|_| path.to_path_buf()),
        modified: metadata.modified().ok(),
        len: metadata.len(),
    };
    let cache = HASH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hash) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
        .cloned()
    {
        return Ok(hash);
    }
    let hash = hash_file(path)?;
    let mut entries = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if entries.len() >= 4096 {
        entries.clear();
    }
    entries.insert(key, hash.clone());
    Ok(hash)
}

pub(crate) fn scan_reference_catalog(
    project_id: &str,
    composition_assets: &[CompositionAsset],
) -> Result<Vec<ReferenceMediaCandidate>, String> {
    let media_paths = ProjectMediaPaths::for_project_id(project_id)?;
    let mut candidates = Vec::new();
    if let Some(directory) = existing_references_directory(&media_paths)? {
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("Impossible de lire le dossier des références : {error}"))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("Entrée de référence illisible : {error}"))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| format!("Type de fichier de référence illisible : {error}"))?;
            if !file_type.is_file() || !is_supported_video(&path) {
                continue;
            }
            let Ok(metadata) = inspect_reference_video(&path) else {
                continue;
            };
            let Ok(sha256) = cached_file_hash(&path) else {
                continue;
            };
            candidates.push(ReferenceMediaCandidate {
                id: format!("reference:{sha256}"),
                label: path
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("Vidéo de référence")
                    .to_owned(),
                path,
                sha256,
                duration_us: metadata.duration_us,
                width: metadata.width,
                height: metadata.height,
                fps_num: metadata.fps_num,
                fps_den: metadata.fps_den,
                origin: ReferenceMediaOrigin::ProjectReferencesFolder,
            });
        }
    }

    for asset in composition_assets
        .iter()
        .filter(|asset| asset.kind == CompositionAssetKind::Video)
    {
        let path = crate::project_media_paths::resolve_existing_media_path(&asset.path);
        if !path.is_file() {
            continue;
        }
        let sha256 = if asset.sha256.trim().is_empty() {
            let Ok(hash) = cached_file_hash(&path) else {
                continue;
            };
            hash
        } else {
            asset.sha256.to_ascii_lowercase()
        };
        let metadata = if asset.duration_us > 0 && asset.width > 0 && asset.height > 0 {
            VideoMetadata {
                duration_us: asset.duration_us,
                width: asset.width,
                height: asset.height,
                fps_num: asset.fps_num.max(1),
                fps_den: asset.fps_den.max(1),
            }
        } else {
            let Ok(metadata) = inspect_reference_video(&path) else {
                continue;
            };
            metadata
        };
        candidates.push(ReferenceMediaCandidate {
            id: asset.asset_id.clone(),
            label: asset.name.clone(),
            path,
            sha256,
            duration_us: metadata.duration_us,
            width: metadata.width,
            height: metadata.height,
            fps_num: metadata.fps_num,
            fps_den: metadata.fps_den,
            origin: ReferenceMediaOrigin::CompositionAssets,
        });
    }

    deduplicate_candidates(&mut candidates);
    candidates.sort_by(|left, right| {
        left.label
            .to_ascii_lowercase()
            .cmp(&right.label.to_ascii_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(candidates)
}

#[derive(Clone, Copy)]
struct VideoMetadata {
    duration_us: i64,
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
}

fn inspect_reference_video(path: &Path) -> Result<VideoMetadata, String> {
    // Reuse the composition inspector for formats it accepts. Its narrower
    // import rules are not imposed on reference media; FFprobe fallback below
    // supports the broader catalog extensions from the plan.
    if let Ok(metadata) = inspect_composition_asset_media(path, CompositionAssetKind::Video) {
        return Ok(VideoMetadata {
            duration_us: metadata.duration_us,
            width: metadata.width,
            height: metadata.height,
            fps_num: metadata.fps_num.max(1),
            fps_den: metadata.fps_den.max(1),
        });
    }

    let args = vec![
        "-v".to_owned(),
        "error".to_owned(),
        "-show_streams".to_owned(),
        "-show_format".to_owned(),
        "-of".to_owned(),
        "json".to_owned(),
        path.to_string_lossy().into_owned(),
    ];
    let output =
        crate::worker::run_scheduled_media_command("ffprobe", &args, MAX_FFPROBE_JSON_BYTES)?;
    if output.status != 0 {
        return Err(format!(
            "FFprobe ne peut pas lire {} : {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Sortie FFprobe invalide : {error}"))?;
    let streams = value
        .get("streams")
        .and_then(serde_json::Value::as_array)
        .ok_or("FFprobe n’a trouvé aucune piste vidéo.")?;
    let video = streams
        .iter()
        .find(|stream| {
            stream.get("codec_type").and_then(serde_json::Value::as_str) == Some("video")
        })
        .ok_or("Le fichier ne contient aucune piste vidéo.")?;
    let width = video
        .get("width")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
        .ok_or("FFprobe n’a pas trouvé la largeur vidéo.")?;
    let height = video
        .get("height")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
        .ok_or("FFprobe n’a pas trouvé la hauteur vidéo.")?;
    let duration_seconds = value
        .get("format")
        .and_then(|format| format.get("duration"))
        .and_then(|duration| {
            duration
                .as_str()
                .and_then(|text| text.parse::<f64>().ok())
                .or_else(|| duration.as_f64())
        })
        .filter(|duration| duration.is_finite() && *duration > 0.0)
        .ok_or("FFprobe n’a pas trouvé la durée de la vidéo.")?;
    let fps = video
        .get("avg_frame_rate")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_rational)
        .or_else(|| {
            video
                .get("r_frame_rate")
                .and_then(serde_json::Value::as_str)
                .and_then(parse_rational)
        })
        .filter(|(num, den)| *num > 0 && *den > 0)
        .unwrap_or((30, 1));
    Ok(VideoMetadata {
        duration_us: (duration_seconds * 1_000_000.0).round() as i64,
        width,
        height,
        fps_num: fps.0,
        fps_den: fps.1,
    })
}

fn parse_rational(value: &str) -> Option<(u32, u32)> {
    let (numerator, denominator) = value.split_once('/')?;
    Some((numerator.parse().ok()?, denominator.parse().ok()?))
}

fn existing_references_directory(paths: &ProjectMediaPaths) -> Result<Option<PathBuf>, String> {
    paths.existing_category_directory(ProjectMediaCategory::References)
}

fn ensure_references_directory(paths: &ProjectMediaPaths) -> Result<PathBuf, String> {
    paths.ensure_category_directory(ProjectMediaCategory::References)
}

pub(crate) fn import_reference_file(
    project_id: &str,
    slot_index: usize,
    source_path: &Path,
) -> Result<(usize, ReferenceMediaCandidate), String> {
    if !is_supported_video(source_path) {
        return Err("Formats vidéo acceptés : MP4, MOV, MKV, WEBM, AVI et M4V.".into());
    }
    if !source_path.is_file() {
        return Err("Le fichier vidéo sélectionné n’existe pas.".into());
    }
    let sha256 = cached_file_hash(source_path)?;
    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    let directory = ensure_references_directory(&paths)?;
    for entry in fs::read_dir(&directory)
        .map_err(|error| format!("Impossible de lire les vidéos de référence : {error}"))?
    {
        let entry = entry.map_err(|error| format!("Entrée de référence illisible : {error}"))?;
        if !entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let path = entry.path();
        if !is_supported_video(&path) {
            continue;
        }
        if cached_file_hash(&path).is_ok_and(|existing| existing == sha256) {
            let candidate = reference_candidate_from_path(&path, &sha256)?;
            return Ok((slot_index, candidate));
        }
    }

    let source_name = source_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("video-reference.mp4");
    let safe_name = sanitize_file_name(source_name);
    let mut temp_path = directory.join(format!(
        ".reference-import-{}-{}-{}.tmp",
        std::process::id(),
        TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut input = File::open(source_path)
        .map_err(|error| format!("Impossible d’ouvrir la vidéo sélectionnée : {error}"))?;
    let mut copied = false;
    for attempt in 0..4 {
        if attempt > 0 {
            temp_path = directory.join(format!(
                ".reference-import-{}-{}-{}.tmp",
                std::process::id(),
                TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed),
                attempt
            ));
        }
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(mut output) => {
                if let Err(error) = std::io::copy(&mut input, &mut output) {
                    drop(output);
                    let _ = fs::remove_file(&temp_path);
                    return Err(format!("Impossible de copier la vidéo : {error}"));
                }
                if let Err(error) = output.sync_all() {
                    drop(output);
                    let _ = fs::remove_file(&temp_path);
                    return Err(format!("Impossible de finaliser la copie : {error}"));
                }
                copied = true;
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Impossible de préparer l’import vidéo : {error}")),
        }
    }
    if !copied {
        return Err("Impossible de réserver un fichier temporaire pour l’import.".into());
    }

    let destination = publish_without_overwrite(&temp_path, &directory, &safe_name)?;
    let candidate = match reference_candidate_from_path(&destination, &sha256) {
        Ok(candidate) => candidate,
        Err(error) => {
            let _ = fs::remove_file(&destination);
            return Err(error);
        }
    };
    Ok((slot_index, candidate))
}

fn publish_without_overwrite(
    temp_path: &Path,
    directory: &Path,
    safe_name: &str,
) -> Result<PathBuf, String> {
    let stem = Path::new(safe_name)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("reference-video");
    let extension = Path::new(safe_name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("mp4");
    for suffix in 0..10_000_u32 {
        let name = if suffix == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({suffix}).{extension}")
        };
        let destination = directory.join(name);
        match fs::hard_link(temp_path, &destination) {
            Ok(()) => {
                if let Err(error) = fs::remove_file(temp_path) {
                    let _ = fs::remove_file(&destination);
                    return Err(format!("Impossible de finaliser l’import : {error}"));
                }
                return Ok(destination);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                let _ = fs::remove_file(temp_path);
                return Err(format!("Impossible de publier la vidéo importée : {error}"));
            }
        }
    }
    let _ = fs::remove_file(temp_path);
    Err("Aucun nom de fichier libre n’a pu être réservé.".into())
}

fn reference_candidate_from_path(
    path: &Path,
    sha256: &str,
) -> Result<ReferenceMediaCandidate, String> {
    let metadata = inspect_reference_video(path)?;
    Ok(ReferenceMediaCandidate {
        id: format!("reference:{}", sha256.to_ascii_lowercase()),
        label: path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("Vidéo de référence")
            .to_owned(),
        path: path.to_path_buf(),
        sha256: sha256.to_ascii_lowercase(),
        duration_us: metadata.duration_us,
        width: metadata.width,
        height: metadata.height,
        fps_num: metadata.fps_num,
        fps_den: metadata.fps_den,
        origin: ReferenceMediaOrigin::ProjectReferencesFolder,
    })
}

fn sanitize_file_name(name: &str) -> String {
    let mut sanitized = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_' | ' ') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    sanitized = sanitized
        .trim_matches(|character| character == ' ' || character == '.')
        .chars()
        .take(180)
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        return "reference-video.mp4".into();
    }
    if !is_supported_video(Path::new(&sanitized)) {
        return format!("{sanitized}.mp4");
    }
    sanitized
}

fn is_supported_video(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| {
            VIDEO_EXTENSIONS
                .iter()
                .any(|supported| supported.eq_ignore_ascii_case(extension))
        })
}

fn deduplicate_candidates(candidates: &mut Vec<ReferenceMediaCandidate>) {
    let mut seen = HashMap::<String, usize>::new();
    let mut deduplicated: Vec<ReferenceMediaCandidate> = Vec::with_capacity(candidates.len());
    for candidate in candidates.drain(..) {
        let sha = candidate.sha256.to_ascii_lowercase();
        if let Some(index) = seen.get(&sha).copied() {
            if deduplicated[index].origin == ReferenceMediaOrigin::CompositionAssets
                && candidate.origin == ReferenceMediaOrigin::ProjectReferencesFolder
            {
                deduplicated[index] = candidate;
            }
            continue;
        }
        seen.insert(sha, deduplicated.len());
        deduplicated.push(candidate);
    }
    *candidates = deduplicated;
}

pub(crate) fn last_frame_timestamp_us(duration_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    let duration_us = duration_us.max(0);
    if duration_us == 0 {
        return 0;
    }
    let numerator = 1_000_000_i128 * i128::from(fps_den.max(1));
    let denominator = i128::from(fps_num.max(1));
    let frame_duration_us = numerator
        .saturating_add(denominator - 1)
        .checked_div(denominator)
        .unwrap_or(1)
        .clamp(1, i128::from(i64::MAX)) as i64;
    duration_us.saturating_sub(frame_duration_us).max(0)
}
