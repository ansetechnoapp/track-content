//! Découverte des médias locaux de `01_sources/` pour l'espace **Visuels**.
//!
//! Ce module possède tout ce qui touche aux fichiers locaux du projet :
//! pré-filtrage d'extensions, normalisation des chemins, construction des
//! [`ScriptVisualCandidate`], cache SQLite des empreintes et sondes, et scan
//! d'arrière-plan non bloquant. Le document n'est jamais marqué `dirty` par
//! cette découverte : les sources trouvées enrichissent la galerie sans
//! déclencher d'auto-sauvegarde non sollicitée.

use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, TryRecvError},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use super::super::app_state::{
    ScriptVisualLocalScanEvent, ScriptVisualLocalScanMessage, ScriptVisualsUiState,
};
use crate::{
    app::egui,
    editing_studio::{
        ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
        ScriptVisualRecommendationRole, VisualCandidateKind,
    },
    project_media_paths::{ProjectMediaCategory, ProjectMediaPaths},
};

pub(super) const MAX_LOCAL_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
pub(super) const MAX_LOCAL_IMAGE_PIXELS: u64 = 24_000_000;
pub(super) const MAX_LOCAL_VIDEO_BYTES: u64 = 8 * 1024 * 1024 * 1024;
pub(super) const MAX_LOCAL_REFERENCE_BYTES: u64 = 32 * 1024 * 1024;

const SUPPORTED_LOCAL_EXTENSIONS: [&str; 6] = ["mp4", "jpg", "jpeg", "png", "webp", "svg"];
const UNSUPPORTED_EXTENSION_ERROR: &str =
    "Formats acceptés ici : MP4 H.264, JPG, PNG, WEBP et SVG de référence.";
const SVG_REFERENCE_DESCRIPTION: &str =
    "SVG conservé comme référence; transfert vers un clip désactivé dans cette version.";
const CANCELLED_ERROR: &str = "La vérification du média a été annulée.";

/// The accepted local media extensions are decided before any file is opened
/// or canonicalized, so `.gitkeep`, `.tmp` and other artifacts never reach the
/// probe.
pub(super) fn is_supported_local_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            SUPPORTED_LOCAL_EXTENSIONS
                .iter()
                .any(|supported| supported.eq_ignore_ascii_case(extension))
        })
}

/// Single normalization used for both the SQLite cache key and the in-memory
/// duplicate detection, so one file always compares equal to itself.
pub(super) fn normalize_media_path_for_match(path_str: &str) -> String {
    let trimmed = path_str.trim();
    let without_verbatim = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    if cfg!(windows) {
        without_verbatim.replace('/', "\\").to_ascii_lowercase()
    } else {
        without_verbatim.to_owned()
    }
}

pub(super) fn normalize_local_media_key(path: &Path) -> String {
    normalize_media_path_for_match(&path.to_string_lossy())
}

pub(super) fn document_contains_local_path(document: &ScriptVisualDocument, path: &Path) -> bool {
    let key = normalize_local_media_key(path);
    document
        .candidates
        .iter()
        .any(|candidate| media_path_matches(&candidate.media_path, &key))
}

fn media_path_matches(media_path: &str, normalized_key: &str) -> bool {
    !media_path.is_empty() && normalize_media_path_for_match(media_path) == normalized_key
}

fn cancelled(cancelled: &AtomicBool) -> bool {
    cancelled.load(Ordering::Acquire)
}

fn unsupported_extension() -> String {
    UNSUPPORTED_EXTENSION_ERROR.to_owned()
}

/// `modified_key` invalidates the probe cache without a full re-read: any write
/// that keeps the file size identical still changes the mtime.
fn modified_key(metadata: &std::fs::Metadata) -> Option<String> {
    let modified = metadata.modified().ok()?;
    let elapsed = modified.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{}:{}", elapsed.as_secs(), elapsed.subsec_nanos()))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn cache_kind(kind: VisualCandidateKind) -> &'static str {
    match kind {
        VisualCandidateKind::Image => "image",
        VisualCandidateKind::Video => "video",
        VisualCandidateKind::Idea | VisualCandidateKind::Reference => "reference",
    }
}

fn cached_kind(raw: &str) -> Option<VisualCandidateKind> {
    match raw {
        "image" => Some(VisualCandidateKind::Image),
        "video" => Some(VisualCandidateKind::Video),
        "reference" => Some(VisualCandidateKind::Reference),
        _ => None,
    }
}

struct LocalMediaInspection {
    kind: VisualCandidateKind,
    media_sha256: String,
    duration_us: i64,
    width: u32,
    height: u32,
    fps_num: u32,
    fps_den: u32,
}

/// Canonicalizes and validates the path once, so both the plain and the cached
/// builder report the same messages for the same file.
fn canonical_local_media(path: &Path) -> Result<(PathBuf, String, std::fs::Metadata), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Le fichier sélectionné est inaccessible : {error}"))?;
    if !path.is_file() {
        return Err("Le fichier sélectionné n’est pas un média local.".into());
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Impossible de lire le média sélectionné : {error}"))?;
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let maximum_bytes = match extension.as_str() {
        "jpg" | "jpeg" | "png" | "webp" => MAX_LOCAL_IMAGE_BYTES,
        "mp4" => MAX_LOCAL_VIDEO_BYTES,
        "svg" => MAX_LOCAL_REFERENCE_BYTES,
        _ => return Err(unsupported_extension()),
    };
    if metadata.len() == 0 || metadata.len() > maximum_bytes {
        return Err(format!(
            "Le média doit peser entre 1 octet et {} Mio.",
            maximum_bytes / (1024 * 1024)
        ));
    }
    Ok((path, extension, metadata))
}

fn inspect_local_media_cancellable(
    path: &Path,
    extension: &str,
    cancelled_flag: &AtomicBool,
) -> Result<LocalMediaInspection, String> {
    Ok(match extension {
        "jpg" | "jpeg" | "png" | "webp" => {
            let (media_sha256, width, height) = inspect_local_image_cancellable(path, cancelled_flag)?;
            LocalMediaInspection {
                kind: VisualCandidateKind::Image,
                media_sha256,
                duration_us: 0,
                width,
                height,
                fps_num: 0,
                fps_den: 1,
            }
        }
        "mp4" => {
            let header = crate::editing_studio::inspect_media_header_cancellable(path, cancelled_flag)?;
            let media_sha256 = crate::editing_studio::hash_file_cancellable(path, cancelled_flag)?;
            LocalMediaInspection {
                kind: VisualCandidateKind::Video,
                media_sha256,
                duration_us: header.duration_us,
                width: header.width,
                height: header.height,
                fps_num: header.fps_num,
                fps_den: header.fps_den,
            }
        }
        "svg" => LocalMediaInspection {
            kind: VisualCandidateKind::Reference,
            media_sha256: crate::editing_studio::hash_file_cancellable(path, cancelled_flag)?,
            duration_us: 0,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
        },
        _ => return Err(unsupported_extension()),
    })
}

fn assemble_local_candidate(
    path: &Path,
    extension: &str,
    passage_ids: Vec<String>,
    inspection: LocalMediaInspection,
) -> ScriptVisualCandidate {
    let title = path
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("Média local")
        .to_owned();
    ScriptVisualCandidate {
        candidate_id: uuid::Uuid::new_v4().to_string(),
        kind: inspection.kind,
        title,
        description: if extension == "svg" {
            SVG_REFERENCE_DESCRIPTION.to_owned()
        } else {
            String::new()
        },
        rationale: None,
        origin: ScriptVisualOrigin::UserSubmitted,
        recommendation_role: ScriptVisualRecommendationRole::default(),
        display_duration_us: None,
        query: String::new(),
        source_url: String::new(),
        provider: if extension == "svg" {
            "Fichier local · SVG"
        } else {
            "Fichier local"
        }
        .to_owned(),
        creator: String::new(),
        license: String::new(),
        credit: String::new(),
        declared_use: String::new(),
        media_path: path.to_string_lossy().into_owned(),
        media_sha256: inspection.media_sha256,
        media_duration_us: inspection.duration_us,
        media_width: inspection.width,
        media_height: inspection.height,
        media_fps_num: inspection.fps_num,
        media_fps_den: inspection.fps_den,
        passage_ids,
        source_skill: String::new(),
        perceptual_hash: String::new(),
        ai_generated: false,
        linked_clip_id: None,
    }
}

pub(super) fn build_local_candidate_cancellable(
    path: &Path,
    passage_ids: Vec<String>,
    cancelled_flag: &AtomicBool,
) -> Result<ScriptVisualCandidate, String> {
    if cancelled(cancelled_flag) {
        return Err(CANCELLED_ERROR.to_owned());
    }
    let (path, extension, _metadata) = canonical_local_media(path)?;
    let inspection = inspect_local_media_cancellable(&path, &extension, cancelled_flag)?;
    Ok(assemble_local_candidate(
        &path,
        &extension,
        passage_ids,
        inspection,
    ))
}

/// Same contract as [`build_local_candidate_cancellable`] but reuses the SQLite
/// probe cache: an unchanged source costs zero bytes read and zero FFprobe call.
pub(super) fn build_local_candidate_with_cache(
    path: &Path,
    passage_ids: Vec<String>,
    cancelled_flag: &AtomicBool,
    database: Option<&crate::storage::Database>,
) -> Result<ScriptVisualCandidate, String> {
    if cancelled(cancelled_flag) {
        return Err(CANCELLED_ERROR.to_owned());
    }
    let (path, extension, metadata) = canonical_local_media(path)?;
    let cache_key = normalize_local_media_key(&path);
    let modified_key = modified_key(&metadata);

    if let (Some(database), Some(modified_key)) = (database, modified_key.as_deref()) {
        if let Ok(Some(cached)) =
            database.get_local_media_probe_cache(&cache_key, metadata.len(), modified_key)
        {
            if cached.extension.eq_ignore_ascii_case(&extension) {
                if let Some(kind) = cached_kind(&cached.kind) {
                    let inspection = LocalMediaInspection {
                        kind,
                        media_sha256: cached.media_sha256,
                        duration_us: cached.duration_us,
                        width: cached.width,
                        height: cached.height,
                        fps_num: cached.fps_num,
                        fps_den: cached.fps_den,
                    };
                    return Ok(assemble_local_candidate(
                        &path,
                        &extension,
                        passage_ids,
                        inspection,
                    ));
                }
            }
        }
    }

    let inspection = inspect_local_media_cancellable(&path, &extension, cancelled_flag)?;
    if let (Some(database), Some(modified_key)) = (database, modified_key) {
        let entry = crate::storage::CachedLocalMediaProbe {
            canonical_path: cache_key,
            byte_len: metadata.len(),
            modified_key,
            extension: extension.clone(),
            kind: cache_kind(inspection.kind).to_owned(),
            media_sha256: inspection.media_sha256.clone(),
            duration_us: inspection.duration_us,
            width: inspection.width,
            height: inspection.height,
            fps_num: inspection.fps_num,
            fps_den: inspection.fps_den.max(1),
        };
        // A cache write failure must never block the gallery: the candidate is
        // already fully inspected at this point.
        let _ = database.upsert_local_media_probe_cache(&entry, now_ms());
    }
    Ok(assemble_local_candidate(
        &path,
        &extension,
        passage_ids,
        inspection,
    ))
}

/// Cancels the running discovery and forgets its channel. Bumping the
/// generation also invalidates any message still in flight.
pub(super) fn cancel_scan(state: &mut ScriptVisualsUiState) {
    if let Some(cancelled_flag) = state.local_scan_cancel.take() {
        cancelled_flag.store(true, Ordering::Release);
    }
    state.local_scan_rx = None;
    state.local_scan_running = false;
    state.local_scan_generation = state.local_scan_generation.wrapping_add(1);
}

fn finish_scan(state: &mut ScriptVisualsUiState) {
    state.local_scan_rx = None;
    state.local_scan_cancel = None;
    state.local_scan_running = false;
}

/// Starts the non-blocking discovery. It deliberately stays out of
/// `busy_state`: the workspace remains fully interactive while candidates
/// arrive one by one.
pub(super) fn start_scan(
    project_id: &str,
    existing_paths: std::collections::HashSet<String>,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    cancel_scan(state);
    let generation = state.local_scan_generation;
    let project_id = project_id.to_owned();
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancelled = Arc::clone(&cancel);
    let repaint = ctx.clone();
    state.local_scan_rx = Some(rx);
    state.local_scan_cancel = Some(cancel);
    state.local_scan_running = true;

    let spawn = thread::Builder::new()
        .name("studio-script-visuals-local-scan".into())
        .spawn(move || {
            let send = |event: ScriptVisualLocalScanEvent| {
                let _ = tx.send(ScriptVisualLocalScanMessage {
                    project_id: project_id.clone(),
                    generation,
                    event,
                });
                repaint.request_repaint();
            };
            let paths = match ProjectMediaPaths::for_project_id(&project_id) {
                Ok(paths) => paths,
                Err(_) => {
                    send(ScriptVisualLocalScanEvent::Finished);
                    return;
                }
            };
            let database = crate::storage::Database::open().ok();
            'categories: for category in [
                ProjectMediaCategory::Broll,
                ProjectMediaCategory::Images,
            ] {
                let directory = match paths.existing_category_directory(category) {
                    Ok(Some(directory)) => directory,
                    _ => continue,
                };
                let mut entries = match std::fs::read_dir(&directory) {
                    Ok(entries) => entries
                        .flatten()
                        .map(|entry| entry.path())
                        .collect::<Vec<_>>(),
                    Err(_) => continue,
                };
                // Deterministic gallery order regardless of the file system.
                entries.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
                for path in entries {
                    if cancelled(&worker_cancelled) {
                        break 'categories;
                    }
                    if !is_supported_local_extension(&path) || !path.is_file() {
                        continue;
                    }
                    let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
                    if existing_paths.contains(&normalize_local_media_key(&path))
                        || existing_paths.contains(&normalize_local_media_key(&canonical))
                    {
                        continue;
                    }
                    if let Ok(mut candidate) = build_local_candidate_with_cache(
                        &path,
                        Vec::new(),
                        &worker_cancelled,
                        database.as_ref(),
                    ) {
                        candidate.origin = ScriptVisualOrigin::UserSubmitted;
                        candidate.provider = "Sources du projet".to_owned();
                        send(ScriptVisualLocalScanEvent::Candidate(candidate));
                    }
                }
            }
            send(ScriptVisualLocalScanEvent::Finished);
        });

    if let Err(error) = spawn {
        cancel_scan(state);
        state.notice = Some(format!(
            "L’analyse des sources locales n’a pas pu démarrer : {error}"
        ));
    }
}

/// Drains every message received between two frames. Discovered candidates are
/// added to the gallery without `mark_dirty`, so nothing is auto-saved.
pub(super) fn poll_scan(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    loop {
        let received = match state.local_scan_rx.as_ref() {
            Some(receiver) => receiver.try_recv(),
            None => return,
        };
        let message = match received {
            Ok(message) => message,
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                finish_scan(state);
                ctx.request_repaint();
                return;
            }
        };
        if message.project_id != project_id || message.generation != state.local_scan_generation {
            continue;
        }
        match message.event {
            ScriptVisualLocalScanEvent::Candidate(candidate) => {
                let document = state
                    .document
                    .get_or_insert_with(|| ScriptVisualDocument::new(project_id));
                if push_scanned_candidate(document, candidate) {
                    ctx.request_repaint();
                }
            }
            ScriptVisualLocalScanEvent::Finished => {
                finish_scan(state);
                ctx.request_repaint();
                return;
            }
        }
    }
    if state.local_scan_running {
        ctx.request_repaint_after(Duration::from_millis(120));
    }
}

fn push_scanned_candidate(
    document: &mut ScriptVisualDocument,
    candidate: ScriptVisualCandidate,
) -> bool {
    if candidate.media_path.trim().is_empty()
        || document_contains_local_path(document, &PathBuf::from(&candidate.media_path))
    {
        return false;
    }
    document.candidates.push(candidate);
    true
}

fn inspect_local_image_cancellable(
    path: &Path,
    cancelled_flag: &AtomicBool,
) -> Result<(String, u32, u32), String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir l’image sélectionnée : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Impossible de vérifier l’image sélectionnée : {error}"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_LOCAL_IMAGE_BYTES {
        return Err("L’image doit être un fichier régulier de 1 octet à 32 Mio.".into());
    }

    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        if cancelled(cancelled_flag) {
            return Err(CANCELLED_ERROR.to_owned());
        }
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de lire l’image sélectionnée : {error}"))?;
        if count == 0 {
            break;
        }
        if bytes.len().saturating_add(count) as u64 > MAX_LOCAL_IMAGE_BYTES {
            return Err("L’image dépasse la limite de 32 Mio.".into());
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
    if bytes.is_empty() {
        return Err("L’image sélectionnée est vide.".into());
    }

    let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| format!("Le format de l’image est illisible : {error}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("Les dimensions de l’image sont illisibles : {error}"))?;
    if width == 0
        || height == 0
        || u64::from(width).saturating_mul(u64::from(height)) > MAX_LOCAL_IMAGE_PIXELS
    {
        return Err("L’image dépasse la limite d’aperçu de 24 millions de pixels.".into());
    }
    if cancelled(cancelled_flag) {
        return Err(CANCELLED_ERROR.to_owned());
    }
    let media_sha256 = format!("{:x}", Sha256::digest(&bytes));
    Ok((media_sha256, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scanned_candidate(media_path: &str) -> ScriptVisualCandidate {
        ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Image,
            title: "clip".into(),
            description: String::new(),
            rationale: None,
            origin: ScriptVisualOrigin::UserSubmitted,
            recommendation_role: ScriptVisualRecommendationRole::default(),
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: "Sources du projet".into(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: media_path.to_owned(),
            media_sha256: "a".repeat(64),
            media_duration_us: 0,
            media_width: 7,
            media_height: 5,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: Vec::new(),
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            linked_clip_id: None,
        }
    }

    fn temporary_png(width: u32, height: u32) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "track-content-local-sources-{}.png",
            uuid::Uuid::new_v4()
        ));
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([12, 34, 56, 255]));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        std::fs::write(&path, encoded.into_inner()).unwrap();
        path
    }

    #[test]
    fn supported_extensions_gate_the_scan_before_any_file_access() {
        for accepted in ["clip.mp4", "photo.JPG", "photo.jpeg", "plan.PNG", "calque.webp", "logo.svg"]
        {
            assert!(
                is_supported_local_extension(Path::new(accepted)),
                "{accepted} must be accepted"
            );
        }
        for rejected in [".gitkeep", "notes.txt", "archive.mp4.part", "clip"] {
            assert!(
                !is_supported_local_extension(Path::new(rejected)),
                "{rejected} must be rejected"
            );
        }
    }

    #[test]
    fn path_normalization_unifies_extended_prefixes_and_separators() {
        let verbatim = normalize_media_path_for_match(r"\\?\C:\Medias\Clip.MP4");
        let plain = normalize_media_path_for_match("C:/medias/clip.mp4");
        assert_eq!(verbatim, plain);
        assert_eq!(normalize_media_path_for_match("  C:/medias/clip.mp4  "), plain);
        if cfg!(windows) {
            assert_eq!(plain, r"c:\medias\clip.mp4");
        }
    }

    #[test]
    fn probe_cache_avoids_reinspection_and_invalidates_on_size_change() {
        let path = temporary_png(7, 5);
        let root = std::env::temp_dir().join(format!(
            "track-content-local-sources-cache-{}",
            uuid::Uuid::new_v4()
        ));
        let database = crate::storage::Database::open_at(&root).unwrap();
        let cancelled_flag = AtomicBool::new(false);

        let first = build_local_candidate_with_cache(
            &path,
            Vec::new(),
            &cancelled_flag,
            Some(&database),
        )
        .unwrap();
        assert_eq!((first.media_width, first.media_height), (7, 5));

        // Replace the cached probe by distinctive values: getting them back
        // proves the second call never re-inspects the file.
        let canonical = path.canonicalize().unwrap();
        let metadata = std::fs::metadata(&canonical).unwrap();
        database
            .upsert_local_media_probe_cache(
                &crate::storage::CachedLocalMediaProbe {
                    canonical_path: normalize_local_media_key(&canonical),
                    byte_len: metadata.len(),
                    modified_key: modified_key(&metadata).unwrap(),
                    extension: "png".into(),
                    kind: "image".into(),
                    media_sha256: "b".repeat(64),
                    duration_us: 0,
                    width: 11,
                    height: 13,
                    fps_num: 0,
                    fps_den: 1,
                },
                3,
            )
            .unwrap();
        let cached = build_local_candidate_with_cache(
            &path,
            Vec::new(),
            &cancelled_flag,
            Some(&database),
        )
        .unwrap();
        assert_eq!((cached.media_width, cached.media_height), (11, 13));
        assert_eq!(cached.media_sha256, "b".repeat(64));

        // A size change is a cache miss: the real file is read again.
        let mut appended = std::fs::read(&path).unwrap();
        appended.push(0);
        std::fs::write(&path, &appended).unwrap();
        let refreshed = build_local_candidate_with_cache(
            &path,
            Vec::new(),
            &cancelled_flag,
            Some(&database),
        )
        .unwrap();
        assert_eq!((refreshed.media_width, refreshed.media_height), (7, 5));
        assert_eq!(
            refreshed.media_sha256,
            crate::editing_studio::hash_file(&path).unwrap()
        );

        drop(database);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn poll_scan_ignores_stale_messages_and_never_dirties_the_document() {
        let ctx = egui::Context::default();
        let mut state = ScriptVisualsUiState::default();
        state.project_id = "project-a".into();
        state.local_scan_generation = 4;
        state.local_scan_running = true;
        let (tx, rx) = mpsc::channel();
        state.local_scan_rx = Some(rx);

        tx.send(ScriptVisualLocalScanMessage {
            project_id: "project-b".into(),
            generation: 4,
            event: ScriptVisualLocalScanEvent::Candidate(scanned_candidate(
                r"C:\Medias\other.png",
            )),
        })
        .unwrap();
        tx.send(ScriptVisualLocalScanMessage {
            project_id: "project-a".into(),
            generation: 3,
            event: ScriptVisualLocalScanEvent::Candidate(scanned_candidate(
                r"C:\Medias\stale.png",
            )),
        })
        .unwrap();

        poll_scan("project-a", &mut state, &ctx);

        assert!(state.document.is_none());
        assert!(!state.dirty);
        assert!(state.local_scan_running);

        tx.send(ScriptVisualLocalScanMessage {
            project_id: "project-a".into(),
            generation: 4,
            event: ScriptVisualLocalScanEvent::Finished,
        })
        .unwrap();

        poll_scan("project-a", &mut state, &ctx);

        assert!(state.document.is_none());
        assert!(!state.dirty);
        assert!(!state.local_scan_running);
        assert_eq!(state.local_scan_generation, 4);
    }

    #[test]
    fn poll_scan_adds_new_sources_once_without_autosave() {
        let ctx = egui::Context::default();
        let mut state = ScriptVisualsUiState::default();
        state.project_id = "project-a".into();
        state.local_scan_generation = 2;
        state.local_scan_running = true;
        let (tx, rx) = mpsc::channel();
        state.local_scan_rx = Some(rx);
        let mut document = ScriptVisualDocument::new("project-a");
        document
            .candidates
            .push(scanned_candidate(r"C:\Medias\already-there.png"));
        state.document = Some(document);

        for media_path in [
            r"C:\Medias\already-there.png",
            r"C:\Medias\new-source.png",
            r"C:\Medias\new-source.png",
        ] {
            tx.send(ScriptVisualLocalScanMessage {
                project_id: "project-a".into(),
                generation: 2,
                event: ScriptVisualLocalScanEvent::Candidate(scanned_candidate(media_path)),
            })
            .unwrap();
        }
        tx.send(ScriptVisualLocalScanMessage {
            project_id: "project-a".into(),
            generation: 2,
            event: ScriptVisualLocalScanEvent::Finished,
        })
        .unwrap();

        poll_scan("project-a", &mut state, &ctx);

        let document = state.document.as_ref().unwrap();
        assert_eq!(document.candidates.len(), 2);
        assert_eq!(document.candidates[1].media_path, r"C:\Medias\new-source.png");
        assert!(!state.dirty);
        assert_eq!(state.save_due, None);
        assert!(!state.local_scan_running);
    }
}
