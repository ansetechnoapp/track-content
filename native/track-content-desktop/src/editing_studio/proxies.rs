use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::editing_studio::StudioStore;
use crate::editing_studio::composition::{CompositionAsset, CompositionAssetKind};
use crate::project_root::discover_canonical_project_root;
use crate::ui_bridge::ws::EventHub;
use crate::ui_bridge::protocol::PushEvent;

const SMALL_PROXY_THRESHOLD_BYTES: u64 = 8 * 1024 * 1024;
const SMALL_PROXY_MAX_HEIGHT: u32 = 540;
const PROXY_STATE_FILE: &str = "proxy-state.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProxyAssetStatus {
    Ready,
    Generating,
    Pending,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyAssetEntry {
    pub asset_id: String,
    pub source_path: String,
    pub proxy_path: Option<String>,
    pub status: ProxyAssetStatus,
    pub width: u32,
    pub height: u32,
    pub source_bytes: u64,
    pub proxy_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectProxyStatus {
    pub project_id: String,
    pub composition_id: Option<String>,
    pub enabled: bool,
    pub generating: bool,
    pub total_video_count: usize,
    pub ready_count: usize,
    pub pending_count: usize,
    pub failed_count: usize,
    pub skipped_count: usize,
    pub total_proxy_bytes: u64,
    pub cache_dir: String,
    pub items: Vec<ProxyAssetEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProxyStateFile {
    enabled: bool,
}

#[derive(Debug, Default)]
pub struct ProxyJobManager {
    active_jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    last_errors: Mutex<HashMap<String, HashMap<String, String>>>,
}

impl ProxyJobManager {
    pub fn status(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
    ) -> Result<ProjectProxyStatus, String> {
        let project_dir = resolve_canonical_project_dir(project_id)?;
        let generating = self
            .active_jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(project_id);
        let errors = self
            .last_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(project_id)
            .cloned()
            .unwrap_or_default();
        build_status_for_dir(project_id, &project_dir, composition_id, generating, None, &errors)
    }

    pub fn set_enabled(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
        enabled: bool,
        hub: Option<&Arc<EventHub>>,
    ) -> Result<ProjectProxyStatus, String> {
        let project_dir = resolve_canonical_project_dir(project_id)?;
        let cache_dir = ensure_proxy_cache_dir(&project_dir)?;
        write_proxy_enabled(&cache_dir, enabled)?;
        let status = self.status(project_id, composition_id)?;
        emit_proxy_status(hub, &status);
        Ok(status)
    }

    pub fn start_build(
        self: &Arc<Self>,
        project_id: &str,
        composition_id: Option<&str>,
        asset_ids: Option<Vec<String>>,
        hub: Option<Arc<EventHub>>,
    ) -> Result<ProjectProxyStatus, String> {
        let project_dir = resolve_canonical_project_dir(project_id)?;
        let _ = ensure_proxy_cache_dir(&project_dir)?;
        let cancel_flag = {
            let mut jobs = self.active_jobs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if jobs.contains_key(project_id) {
                return self.status(project_id, composition_id);
            }
            let flag = Arc::new(AtomicBool::new(false));
            jobs.insert(project_id.to_owned(), Arc::clone(&flag));
            flag
        };

        let initial = build_status_for_dir(
            project_id,
            &project_dir,
            composition_id,
            true,
            None,
            &HashMap::new(),
        )?;
        emit_proxy_status(hub.as_ref(), &initial);

        let manager = Arc::clone(self);
        let project_id_owned = project_id.to_owned();
        let comp_id_owned = composition_id.map(str::to_owned);
        let filter_ids: Option<HashSet<String>> = asset_ids.map(|ids| ids.into_iter().collect());

        std::thread::Builder::new()
            .name(format!("proxy-build-{project_id_owned}"))
            .spawn(move || {
                manager.run_build_loop(
                    &project_id_owned,
                    &project_dir,
                    comp_id_owned.as_deref(),
                    filter_ids.as_ref(),
                    &cancel_flag,
                    hub.as_ref(),
                );
            })
            .map_err(|err| format!("Impossible de lancer le worker proxy : {err}"))?;

        Ok(initial)
    }

    pub fn build_sync(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
        asset_ids: Option<Vec<String>>,
    ) -> Result<ProjectProxyStatus, String> {
        let project_dir = resolve_canonical_project_dir(project_id)?;
        let _ = ensure_proxy_cache_dir(&project_dir)?;
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let filter_ids: Option<HashSet<String>> = asset_ids.map(|ids| ids.into_iter().collect());
        self.run_build_loop(
            project_id,
            &project_dir,
            composition_id,
            filter_ids.as_ref(),
            &cancel_flag,
            None,
        );
        self.status(project_id, composition_id)
    }

    pub fn cancel(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
        hub: Option<&Arc<EventHub>>,
    ) -> Result<ProjectProxyStatus, String> {
        if let Some(flag) = self
            .active_jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(project_id)
        {
            flag.store(true, Ordering::SeqCst);
        }
        let status = self.status(project_id, composition_id)?;
        emit_proxy_status(hub, &status);
        Ok(status)
    }

    pub fn clear(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
        hub: Option<&Arc<EventHub>>,
    ) -> Result<ProjectProxyStatus, String> {
        let project_dir = resolve_canonical_project_dir(project_id)?;
        if let Some(flag) = self
            .active_jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(project_id)
        {
            flag.store(true, Ordering::SeqCst);
        }
        clear_proxy_cache_dir(&project_dir)?;
        self.last_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(project_id);
        let status = self.status(project_id, composition_id)?;
        emit_proxy_status(hub, &status);
        Ok(status)
    }

    fn run_build_loop(
        &self,
        project_id: &str,
        project_dir: &Path,
        composition_id: Option<&str>,
        filter_ids: Option<&HashSet<String>>,
        cancel_flag: &AtomicBool,
        hub: Option<&Arc<EventHub>>,
    ) {
        let Ok(cache_dir) = ensure_proxy_cache_dir(project_dir) else {
            self.active_jobs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(project_id);
            return;
        };
        let (_resolved_comp, assets) =
            load_project_video_assets(project_id, project_dir, composition_id);
        let mut errors = HashMap::new();

        for asset in assets {
            if cancel_flag.load(Ordering::SeqCst) {
                break;
            }
            if let Some(filter) = filter_ids
                && !filter.contains(&asset.asset_id)
            {
                continue;
            }
            let source = PathBuf::from(&asset.path);
            if !source.is_file() {
                continue;
            }
            let source_bytes = fs::metadata(&source).map(|m| m.len()).unwrap_or(0);
            if is_small_540p_asset(&asset, source_bytes) {
                continue;
            }
            let Ok(proxy_path) = proxy_file_path_for_source(&cache_dir, &source) else {
                continue;
            };
            if proxy_path.is_file() {
                continue;
            }

            if let Ok(mid_status) = build_status_for_dir(
                project_id,
                project_dir,
                composition_id,
                true,
                Some(asset.asset_id.as_str()),
                &errors,
            ) {
                emit_proxy_status(hub, &mid_status);
            }

            if let Err(err) = encode_540p_proxy(&source, &proxy_path) {
                errors.insert(asset.asset_id.clone(), err);
            } else {
                errors.remove(&asset.asset_id);
            }

            if let Ok(progress) = build_status_for_dir(
                project_id,
                project_dir,
                composition_id,
                true,
                None,
                &errors,
            ) {
                emit_proxy_status(hub, &progress);
            }
        }

        self.last_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(project_id.to_owned(), errors.clone());
        self.active_jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(project_id);

        if let Ok(done_status) = build_status_for_dir(
            project_id,
            project_dir,
            composition_id,
            false,
            None,
            &errors,
        ) {
            emit_proxy_status(hub, &done_status);
        }
    }
}

fn emit_proxy_status(hub: Option<&Arc<EventHub>>, status: &ProjectProxyStatus) {
    let Some(hub) = hub else {
        return;
    };
    if let Ok(payload) = serde_json::to_value(status) {
        hub.broadcast(&PushEvent::new("studio.proxies.updated", payload));
    }
}

pub fn resolve_canonical_project_dir(project_id: &str) -> Result<PathBuf, String> {
    let trimmed = project_id.trim();
    if trimmed.is_empty() {
        return Err("projectId requis pour les proxies vidéo.".to_owned());
    }
    let canonical_root = discover_canonical_project_root()
        .and_then(|r| r.canonicalize().map_err(|e| e.to_string()))
        .map_err(|err| format!("Racine projet introuvable : {err}"))?;
    let projects = crate::project_registry_sync::read_canonical_projects(&[]).unwrap_or_default();
    let raw_dir = if let Some(found) = projects
        .into_iter()
        .find(|p| p.project_id == trimmed || p.folder_id == trimmed)
    {
        canonical_root.join(found.folder_id)
    } else if !trimmed.contains('/') && !trimmed.contains('\\') && !trimmed.contains("..") {
        canonical_root.join(trimmed)
    } else {
        return Err(format!("Identifiant projet invalide : {trimmed}"));
    };
    let canonical = raw_dir
        .canonicalize()
        .map_err(|_| format!("Projet introuvable : {trimmed}"))?;
    if !canonical.starts_with(&canonical_root) || !canonical.is_dir() {
        return Err(format!("Projet hors racine canonique : {trimmed}"));
    }
    Ok(canonical)
}

pub fn ensure_proxy_cache_dir(project_dir: &Path) -> Result<PathBuf, String> {
    let cache_dir = project_dir.join("cache").join("proxies");
    if !cache_dir.starts_with(project_dir) {
        return Err("Chemin cache proxy hors du dossier projet.".to_owned());
    }
    fs::create_dir_all(&cache_dir)
        .map_err(|err| format!("Impossible de créer le cache proxy : {err}"))?;
    Ok(cache_dir)
}

pub fn read_proxy_enabled(cache_dir: &Path) -> bool {
    let state_path = cache_dir.join(PROXY_STATE_FILE);
    let Ok(raw) = fs::read_to_string(state_path) else {
        return false;
    };
    serde_json::from_str::<ProxyStateFile>(&raw)
        .map(|s| s.enabled)
        .unwrap_or(false)
}

pub fn write_proxy_enabled(cache_dir: &Path, enabled: bool) -> Result<(), String> {
    fs::create_dir_all(cache_dir)
        .map_err(|err| format!("Impossible de créer le dossier proxy : {err}"))?;
    let target = cache_dir.join(PROXY_STATE_FILE);
    let tmp = cache_dir.join(format!("{PROXY_STATE_FILE}.tmp"));
    let payload = serde_json::to_string_pretty(&ProxyStateFile { enabled })
        .map_err(|err| format!("Sérialisation proxy-state impossible : {err}"))?;
    fs::write(&tmp, payload).map_err(|err| format!("Écriture proxy-state.tmp impossible : {err}"))?;
    fs::rename(&tmp, &target)
        .map_err(|err| format!("Validation atomique proxy-state.json impossible : {err}"))?;
    Ok(())
}

pub fn clear_proxy_cache_dir(project_dir: &Path) -> Result<(), String> {
    let cache_dir = project_dir.join("cache").join("proxies");
    if !cache_dir.starts_with(project_dir) || !cache_dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(&cache_dir)
        .map_err(|err| format!("Lecture cache proxy impossible : {err}"))?
    {
        let entry = entry.map_err(|err| format!("Lecture entrée cache proxy impossible : {err}"))?;
        let path = entry.path();
        if path.file_name().and_then(|n| n.to_str()) == Some(PROXY_STATE_FILE) {
            continue;
        }
        if path.is_file() {
            fs::remove_file(&path)
                .map_err(|err| format!("Suppression proxy impossible : {err}"))?;
        }
    }
    Ok(())
}

pub fn compute_proxy_key(source_path: &Path, file_len: u64, mtime_secs: u64) -> String {
    let canonical = source_path
        .canonicalize()
        .unwrap_or_else(|_| source_path.to_path_buf());
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string_lossy().as_bytes());
    hasher.update(b":");
    hasher.update(file_len.to_string().as_bytes());
    hasher.update(b":");
    hasher.update(mtime_secs.to_string().as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{hex}_540p.mp4")
}

fn proxy_file_path_for_source(cache_dir: &Path, source_path: &Path) -> Result<PathBuf, String> {
    let meta = fs::metadata(source_path)
        .map_err(|err| format!("Source vidéo inaccessible ({}) : {err}", source_path.display()))?;
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = compute_proxy_key(source_path, meta.len(), mtime_secs);
    Ok(cache_dir.join(key))
}

fn is_video_asset(asset: &CompositionAsset) -> bool {
    matches!(asset.kind, CompositionAssetKind::Video)
}

fn is_small_540p_asset(asset: &CompositionAsset, source_bytes: u64) -> bool {
    asset.height > 0
        && asset.height <= SMALL_PROXY_MAX_HEIGHT
        && source_bytes <= SMALL_PROXY_THRESHOLD_BYTES
}

fn encode_540p_proxy(source: &Path, final_mp4: &Path) -> Result<(), String> {
    let tmp_mp4 = final_mp4.with_extension("mp4.tmp");
    let source_str = source.to_string_lossy();
    let tmp_str = tmp_mp4.to_string_lossy();
    let args: Vec<String> = [
        "-hide_banner", "-loglevel", "error", "-y", "-i", source_str.as_ref(),
        "-vf", "scale=-2:min(540,ih)", "-c:v", "libx264", "-preset", "ultrafast",
        "-crf", "26", "-g", "15", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "96k",
        "-movflags", "+faststart", tmp_str.as_ref(),
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let output = crate::worker::run_scheduled_media_command("ffmpeg", &args, 128 * 1024)?;
    if output.status != 0 {
        let _ = fs::remove_file(&tmp_mp4);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            "Encodage FFmpeg proxy échoué.".to_owned()
        } else {
            stderr
        });
    }
    fs::rename(&tmp_mp4, final_mp4)
        .map_err(|err| format!("Renommage proxy impossible : {err}"))?;
    Ok(())
}

fn load_project_video_assets(
    project_id: &str,
    _project_dir: &Path,
    composition_id: Option<&str>,
) -> (Option<String>, Vec<CompositionAsset>) {
    let requested = composition_id.map(str::trim).filter(|s| !s.is_empty());
    let Ok(store) = StudioStore::open() else {
        return (requested.map(str::to_owned), Vec::new());
    };
    let Ok(mut comps) = store.list_compositions(project_id) else {
        return (requested.map(str::to_owned), Vec::new());
    };
    let picked = if let Some(id) = requested {
        comps.into_iter().find(|c| c.composition_id == id)
    } else {
        comps.sort_by_key(|c| c.updated_at_ms);
        comps.pop()
    };
    match picked {
        Some(comp) => (
            Some(comp.composition_id),
            comp.assets.into_iter().filter(is_video_asset).collect(),
        ),
        None => (requested.map(str::to_owned), Vec::new()),
    }
}

pub fn build_status_for_dir(
    project_id: &str,
    project_dir: &Path,
    composition_id: Option<&str>,
    generating: bool,
    generating_asset_id: Option<&str>,
    errors: &HashMap<String, String>,
) -> Result<ProjectProxyStatus, String> {
    let cache_dir = project_dir.join("cache").join("proxies");
    let enabled = read_proxy_enabled(&cache_dir);
    let (resolved_comp, assets) =
        load_project_video_assets(project_id, project_dir, composition_id);

    build_status_from_assets(
        project_id,
        project_dir,
        resolved_comp.as_deref(),
        enabled,
        generating,
        generating_asset_id,
        errors,
        &assets,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_status_from_assets(
    project_id: &str,
    project_dir: &Path,
    composition_id: Option<&str>,
    enabled: bool,
    generating: bool,
    generating_asset_id: Option<&str>,
    errors: &HashMap<String, String>,
    assets: &[CompositionAsset],
) -> Result<ProjectProxyStatus, String> {
    let cache_dir = project_dir.join("cache").join("proxies");
    let mut items = Vec::new();
    let mut ready_count = 0usize;
    let mut pending_count = 0usize;
    let mut failed_count = 0usize;
    let mut skipped_count = 0usize;
    let mut total_proxy_bytes = 0u64;

    let make_entry = |asset: &CompositionAsset,
                      status: ProxyAssetStatus,
                      proxy_path: Option<String>,
                      source_bytes: u64,
                      proxy_bytes: u64,
                      error: Option<String>| ProxyAssetEntry {
        asset_id: asset.asset_id.clone(),
        source_path: asset.path.clone(),
        proxy_path,
        status,
        width: asset.width,
        height: asset.height,
        source_bytes,
        proxy_bytes,
        error,
    };

    for asset in assets {
        if !is_video_asset(asset) {
            continue;
        }
        let source = PathBuf::from(&asset.path);
        let source_bytes = fs::metadata(&source).map(|m| m.len()).unwrap_or(0);
        if !source.is_file() {
            failed_count += 1;
            items.push(make_entry(asset, ProxyAssetStatus::Failed, None, source_bytes, 0, Some("Fichier source introuvable.".to_owned())));
            continue;
        }

        if is_small_540p_asset(asset, source_bytes) {
            skipped_count += 1;
            items.push(make_entry(asset, ProxyAssetStatus::Skipped, None, source_bytes, 0, None));
            continue;
        }

        let proxy_path = proxy_file_path_for_source(&cache_dir, &source).ok();
        let proxy_bytes = proxy_path
            .as_ref()
            .and_then(|p| fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);

        if let Some(err) = errors.get(&asset.asset_id) {
            failed_count += 1;
            items.push(make_entry(asset, ProxyAssetStatus::Failed, None, source_bytes, 0, Some(err.clone())));
        } else if proxy_bytes > 0 {
            ready_count += 1;
            total_proxy_bytes += proxy_bytes;
            items.push(make_entry(asset, ProxyAssetStatus::Ready, proxy_path.map(|p| p.to_string_lossy().to_string()), source_bytes, proxy_bytes, None));
        } else if generating && generating_asset_id == Some(asset.asset_id.as_str()) {
            items.push(make_entry(asset, ProxyAssetStatus::Generating, None, source_bytes, 0, None));
        } else {
            pending_count += 1;
            items.push(make_entry(asset, ProxyAssetStatus::Pending, None, source_bytes, 0, None));
        }
    }

    Ok(ProjectProxyStatus {
        project_id: project_id.to_owned(),
        composition_id: composition_id.map(str::to_owned),
        enabled,
        generating,
        total_video_count: items.len(),
        ready_count,
        pending_count,
        failed_count,
        skipped_count,
        total_proxy_bytes,
        cache_dir: cache_dir.to_string_lossy().to_string(),
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "track_content_proxies_test_{name}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn proxy_state_persists_toggle_atomically_inside_project_cache() {
        let project_dir = temp_dir("persist_toggle");
        let cache_dir = ensure_proxy_cache_dir(&project_dir).unwrap();
        assert!(!read_proxy_enabled(&cache_dir));

        write_proxy_enabled(&cache_dir, true).unwrap();
        assert!(read_proxy_enabled(&cache_dir));
        assert!(cache_dir.join(PROXY_STATE_FILE).is_file());

        write_proxy_enabled(&cache_dir, false).unwrap();
        assert!(!read_proxy_enabled(&cache_dir));
        let _ = fs::remove_dir_all(&project_dir);
    }

    #[test]
    fn proxy_key_changes_when_source_size_or_mtime_changes() {
        let path = PathBuf::from("C:/videos/sample.mp4");
        let k1 = compute_proxy_key(&path, 1024, 100);
        let k2 = compute_proxy_key(&path, 2048, 100);
        let k3 = compute_proxy_key(&path, 1024, 200);

        assert_ne!(k1, k2);
        assert_ne!(k1, k3);
        assert!(k1.ends_with("_540p.mp4"));
    }

    fn make_asset(
        asset_id: &str,
        kind: CompositionAssetKind,
        path: &Path,
        width: u32,
        height: u32,
    ) -> CompositionAsset {
        CompositionAsset {
            asset_id: asset_id.into(),
            kind,
            path: path.to_string_lossy().to_string(),
            name: path.file_name().and_then(|n| n.to_str()).unwrap_or("a").to_owned(),
            duration_us: 1_000_000,
            width,
            height,
            sha256: String::new(),
            waveform_path: None,
            fps_num: 30,
            fps_den: 1,
            source_path: None,
        }
    }

    #[test]
    fn proxy_rejects_path_traversal_project_id() {
        assert!(resolve_canonical_project_dir("../etc").is_err());
        assert!(resolve_canonical_project_dir("..\\Windows").is_err());
    }

    #[test]
    fn proxy_status_skips_non_video_and_small_540p_assets_and_reports_pending() {
        let project_dir = temp_dir("status_skips");
        let small_video = project_dir.join("small.mp4");
        let large_video = project_dir.join("large.mp4");
        let audio_file = project_dir.join("voice.wav");
        fs::write(&small_video, vec![0u8; 1024]).unwrap();
        fs::write(&large_video, vec![0u8; 1024]).unwrap();
        fs::write(&audio_file, vec![0u8; 1024]).unwrap();

        let assets = vec![
            make_asset("a_audio", CompositionAssetKind::Audio, &audio_file, 0, 0),
            make_asset("v_small", CompositionAssetKind::Video, &small_video, 960, 540),
            make_asset("v_hd", CompositionAssetKind::Video, &large_video, 1920, 1080),
        ];

        let status = build_status_from_assets(
            "proj-1",
            &project_dir,
            None,
            false,
            false,
            None,
            &HashMap::new(),
            &assets,
        )
        .unwrap();

        assert_eq!(status.total_video_count, 2);
        assert_eq!(status.skipped_count, 1);
        assert_eq!(status.pending_count, 1);
        assert_eq!(status.ready_count, 0);
        let _ = fs::remove_dir_all(&project_dir);
    }

    #[test]
    fn proxy_clear_removes_cached_files_and_keeps_original_sources_intact() {
        let project_dir = temp_dir("clear_cache");
        let source = project_dir.join("original.mp4");
        fs::write(&source, b"original-video-bytes").unwrap();

        let cache_dir = ensure_proxy_cache_dir(&project_dir).unwrap();
        write_proxy_enabled(&cache_dir, true).unwrap();
        let cached_proxy = cache_dir.join("abcd1234abcd1234_540p.mp4");
        fs::write(&cached_proxy, b"proxy-bytes").unwrap();

        clear_proxy_cache_dir(&project_dir).unwrap();

        assert!(!cached_proxy.exists());
        assert!(cache_dir.join(PROXY_STATE_FILE).is_file());
        assert!(source.is_file());
        assert_eq!(fs::read(&source).unwrap(), b"original-video-bytes");
        let _ = fs::remove_dir_all(&project_dir);
    }
}
