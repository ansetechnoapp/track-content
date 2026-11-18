use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::editing_studio::{Composition, CompositionRenderEngine};

const MOTION_ENGINE_VERSION: &str = "track-content-motion-cache-v5";
const MAX_REPORTED_STDERR_BYTES: u64 = 64 * 1024;
const STALE_JOB_LOCK_AFTER: Duration = Duration::from_secs(60 * 60);

#[derive(Clone)]
pub(crate) struct MotionCacheEntry {
    key: String,
    composition: Composition,
    render_start_us: i64,
    render_end_us: i64,
    manifest_bytes: Vec<u8>,
    manifest_sha256: String,
    desktop_root: PathBuf,
    distribution_root: PathBuf,
    manifest_path: PathBuf,
    raw_path: PathBuf,
    output_path: PathBuf,
    report_path: PathBuf,
    lock_path: PathBuf,
    render_engine: CompositionRenderEngine,
    node: PathBuf,
    runner: PathBuf,
}

pub(crate) enum MotionCacheEvent {
    Prepared(MotionCacheEntry),
    Progress(String),
    Finished(Result<(), String>),
}

struct CacheJobLock {
    path: PathBuf,
    owner_marker: String,
}

impl CacheJobLock {
    fn heartbeat(&self) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.path)
            .map_err(|error| format!("Impossible de renouveler le verrou motion : {error}"))?;
        let mut current_owner = String::new();
        file.read_to_string(&mut current_owner)
            .map_err(|error| format!("Impossible de vérifier le verrou motion : {error}"))?;
        if current_owner.trim() != self.owner_marker {
            return Err("Le verrou motion a changé de propriétaire pendant le rendu.".to_owned());
        }
        file.set_len(0)
            .and_then(|()| file.seek(SeekFrom::Start(0)).map(|_| ()))
            .and_then(|()| writeln!(file, "{}", self.owner_marker))
            .map_err(|error| format!("Impossible de renouveler le verrou motion : {error}"))
    }
}

impl Drop for CacheJobLock {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path).is_ok_and(|owner| owner.trim() == self.owner_marker) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl MotionCacheEntry {
    pub(crate) fn for_composition(
        composition: &Composition,
        _edit_revision: u64,
        solo_track_id: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        if cancel.load(Ordering::Acquire) {
            return Err("Rendu motion annulé.".to_owned());
        }
        let (normalized, manifest_bytes) = native_overlay_cache_manifest(composition, solo_track_id)?;
        if normalized.text_audio.motion_elements.is_empty() {
            return Ok(None);
        }
        let Some((motion_start_us, motion_end_us)) = useful_motion_range(&normalized)? else {
            return Ok(None);
        };
        let (render_start_us, render_end_us) = align_range_to_frames(
            motion_start_us,
            motion_end_us,
            normalized.fps_num,
            normalized.fps_den,
        )?;

        let project_id = super::super::composition::safe_path_component(&composition.project_id)?;
        let composition_id =
            super::super::composition::safe_path_component(&composition.composition_id)?;
        let desktop_root = crate::desktop_data::root()?;
        fs::create_dir_all(&desktop_root)
            .map_err(|error| format!("Impossible de préparer le profil Desktop : {error}"))?;
        let desktop_root = desktop_root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre le profil Desktop : {error}"))?;
        let composition_root = desktop_root
            .join("editing-studio")
            .join(project_id)
            .join("compositions")
            .join(composition_id);
        fs::create_dir_all(&composition_root)
            .map_err(|error| format!("Impossible de préparer le cache motion : {error}"))?;
        let composition_root = composition_root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre le dossier du montage : {error}"))?;
        if !composition_root.starts_with(&desktop_root) {
            return Err("Le dossier de composition sort du profil Desktop.".to_owned());
        }
        let cache_root = composition_root.join(".cache").join("motion");
        fs::create_dir_all(&cache_root)
            .map_err(|error| format!("Impossible de préparer .cache/motion : {error}"))?;
        let cache_root = cache_root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre .cache/motion : {error}"))?;
        if !cache_root.starts_with(&composition_root) {
            return Err("Le cache motion sort du dossier de composition.".to_owned());
        }

        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
        let distribution_root = crate::script_bridge::distribution_root(&executable)?;
        let (runner_relative, engine_sources): (&str, &[&str]) = match composition.render_engine {
            CompositionRenderEngine::Hyperframes => (
                "tools/studio-hyperframes-composition-render.mjs",
                &[
                    "tools/studio-hyperframes-composition-render.mjs",
                    "tools/hyperframes-native-runner.mjs",
                    "tools/canonical-paths.mjs",
                    "tools/studio-hyperframes-scene.mjs",
                    "tools/studio-hyperframes-audio.mjs",
                    "native/track-content-desktop/src/editing_studio/creative-motion-renderer.js",
                ],
            ),
            CompositionRenderEngine::PixiWebcodecs => (
                "tools/studio-composition-render.mjs",
                &[
                    "tools/studio-composition-render.mjs",
                    "tools/studio-composition-render-browser.mjs",
                    "tools/studio-composition-render-client.js",
                    "tools/canonical-paths.mjs",
                    "tools/studio-composition-render-page.html",
                    "tools/canvas-desktop-browser.mjs",
                    "tools/render-dimensions.mjs",
                    "tools/render-duration.mjs",
                    "native/track-content-desktop/src/editing_studio/pixi-studio.bundle.js",
                    "native/track-content-desktop/src/editing_studio/composition-renderer.js",
                    "native/track-content-desktop/src/editing_studio/creative-motion-renderer.js",
                ],
            ),
        };
        let runner = distribution_root.join(runner_relative);
        if !runner.is_file() {
            return Err(format!(
                "Le runner {} est absent : {}.",
                render_engine_label(composition.render_engine),
                runner.display()
            ));
        }
        let bundled_node = distribution_root.join("runtime/node.exe");
        let node = if bundled_node.is_file() {
            bundled_node
        } else if cfg!(debug_assertions) {
            PathBuf::from("node")
        } else {
            return Err("Le runtime Node.js embarqué du Studio est absent du paquet.".to_owned());
        };

        let mut hasher = Sha256::new();
        hasher.update(MOTION_ENGINE_VERSION.as_bytes());
        hasher.update(format!("{:?}", composition.render_engine).as_bytes());
        hasher.update(&manifest_bytes);
        hasher.update(render_start_us.to_le_bytes());
        hasher.update(render_end_us.to_le_bytes());
        for relative in engine_sources {
            if cancel.load(Ordering::Acquire) {
                return Err("Rendu motion annulé.".to_owned());
            }
            let path = distribution_root.join(relative);
            let bytes = fs::read(&path).map_err(|error| {
                format!("Impossible de vérifier la version du moteur motion ({relative}) : {error}")
            })?;
            hasher.update(relative.as_bytes());
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
        }
        for asset in &normalized.assets {
            if cancel.load(Ordering::Acquire) {
                return Err("Rendu motion annulé.".to_owned());
            }
            hasher.update(asset.asset_id.as_bytes());
            match fs::metadata(&asset.path) {
                Ok(metadata) => {
                    hasher.update(b"present");
                    hasher.update(metadata.len().to_le_bytes());
                    if let Ok(modified) = metadata.modified()
                        && let Ok(elapsed) = modified.duration_since(SystemTime::UNIX_EPOCH)
                    {
                        hasher.update(elapsed.as_secs().to_le_bytes());
                        hasher.update(elapsed.subsec_nanos().to_le_bytes());
                    }
                }
                Err(_) => {
                    hasher.update(b"missing");
                }
            }
        }
        let key = format!("{:x}", hasher.finalize());
        let manifest_sha256 = format!("{:x}", Sha256::digest(&manifest_bytes));
        let stem = cache_root.join(&key);
        Ok(Some(Self {
            key,
            composition: normalized,
            render_start_us,
            render_end_us,
            manifest_bytes,
            manifest_sha256,
            desktop_root,
            distribution_root,
            manifest_path: stem.with_extension("manifest.json"),
            raw_path: stem.with_extension("h264"),
            output_path: stem.with_extension("mp4"),
            report_path: stem.with_extension("report.json"),
            lock_path: stem.with_extension("lock"),
            render_engine: composition.render_engine,
            node,
            runner,
        }))
    }

    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    pub(crate) fn output_path(&self) -> &Path {
        &self.output_path
    }

    pub(crate) fn render_range(&self) -> (i64, i64) {
        (self.render_start_us, self.render_end_us)
    }

    pub(crate) fn start_for_composition(
        composition: Composition,
        edit_revision: u64,
        solo_track_id: Option<String>,
    ) -> Result<(mpsc::Receiver<MotionCacheEvent>, Arc<AtomicBool>), String> {
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        thread::Builder::new()
            .name("studio-motion-cache-prepare".into())
            .spawn(move || {
                let result = if worker_cancel.load(Ordering::Acquire) {
                    Err("Rendu motion annulé.".to_owned())
                } else {
                    match Self::for_composition(
                        &composition,
                        edit_revision,
                        solo_track_id.as_deref(),
                        &worker_cancel,
                    ) {
                        Ok(Some(entry)) => {
                            if worker_cancel.load(Ordering::Acquire) {
                                return;
                            }
                            let _ = sender.send(MotionCacheEvent::Prepared(entry.clone()));
                            entry.prepare_and_render(&sender, &worker_cancel)
                        }
                        Ok(None) => Ok(()),
                        Err(error) => Err(error),
                    }
                };
                let _ = sender.send(MotionCacheEvent::Finished(result));
            })
            .map_err(|error| format!("Impossible de démarrer le cache motion : {error}"))?;
        Ok((receiver, cancel))
    }

    fn prepare_and_render(
        &self,
        sender: &mpsc::Sender<MotionCacheEvent>,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        if cancel.load(Ordering::Acquire) {
            return Err("Rendu motion annulé.".to_owned());
        }
        let _ = sender.send(MotionCacheEvent::Progress(
            "Vérification des médias du cache motion…".to_owned(),
        ));
        self.verify_manifest_assets(cancel)?;
        if self.is_valid()? {
            return Ok(());
        }
        let Some(lock) = self.acquire_job_lock(sender, cancel)? else {
            return Ok(());
        };
        if cancel.load(Ordering::Acquire) {
            return Err("Rendu motion annulé.".to_owned());
        }
        self.verify_manifest_assets(cancel)?;
        if self.is_valid()? {
            drop(lock);
            return Ok(());
        }

        // All paths are derived from the validated content key and remain in the
        // composition's private .cache/motion directory.
        for path in [&self.raw_path, &self.output_path, &self.report_path] {
            if path.exists() {
                fs::remove_file(path).map_err(|error| {
                    format!("Impossible de nettoyer un cache motion incomplet : {error}")
                })?;
            }
        }
        let mut manifest = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&self.manifest_path)
            .map_err(|error| format!("Impossible d’écrire le manifeste motion : {error}"))?;
        manifest
            .write_all(&self.manifest_bytes)
            .map_err(|error| format!("Impossible d’écrire le manifeste motion : {error}"))?;
        drop(manifest);

        let _ = sender.send(MotionCacheEvent::Progress(
            "Génération du rendu motion en arrière-plan…".to_owned(),
        ));
        self.run_renderer(sender, cancel, &lock)?;
        self.verify_manifest_assets(cancel)?;
        if !self.is_valid()? {
            return Err(format!(
                "Le runner {} s’est terminé sans produire un cache vérifié.",
                render_engine_label(self.render_engine)
            ));
        }
        Ok(())
    }

    fn verify_manifest_assets(&self, cancel: &AtomicBool) -> Result<(), String> {
        for asset in &self.composition.assets {
            if asset.sha256.len() != 64
                || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(format!(
                    "L’empreinte SHA-256 de « {} » est absente ou invalide; le cache motion ne peut pas être réutilisé.",
                    asset.name
                ));
            }
            let actual =
                super::super::media::hash_file_cancellable(Path::new(&asset.path), cancel)?;
            if !actual.eq_ignore_ascii_case(&asset.sha256) {
                return Err(format!(
                    "Le média « {} » a changé depuis l’empreinte du manifeste; actualise sa source avant de lire le cache motion.",
                    asset.name
                ));
            }
        }
        Ok(())
    }

    fn acquire_job_lock(
        &self,
        sender: &mpsc::Sender<MotionCacheEvent>,
        cancel: &AtomicBool,
    ) -> Result<Option<CacheJobLock>, String> {
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err("Rendu motion annulé.".to_owned());
            }
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&self.lock_path)
            {
                Ok(mut file) => {
                    let owner_marker = format!("{}:{}", std::process::id(), uuid::Uuid::new_v4());
                    if let Err(error) = writeln!(file, "{owner_marker}") {
                        let _ = fs::remove_file(&self.lock_path);
                        return Err(format!("Impossible d’écrire le verrou motion : {error}"));
                    }
                    return Ok(Some(CacheJobLock {
                        path: self.lock_path.clone(),
                        owner_marker,
                    }));
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    if self.is_valid()? {
                        return Ok(None);
                    }
                    let stale = fs::metadata(&self.lock_path)
                        .and_then(|metadata| metadata.modified())
                        .ok()
                        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                        .is_some_and(|age| age > STALE_JOB_LOCK_AFTER);
                    if stale {
                        let _ = fs::remove_file(&self.lock_path);
                        continue;
                    }
                    let _ = sender.send(MotionCacheEvent::Progress(
                        "Un autre lecteur prépare ce rendu motion…".to_owned(),
                    ));
                    thread::sleep(Duration::from_secs(1));
                }
                Err(error) => {
                    return Err(format!("Impossible de réserver le cache motion : {error}"));
                }
            }
        }
    }

    fn run_renderer(
        &self,
        sender: &mpsc::Sender<MotionCacheEvent>,
        cancel: &AtomicBool,
        lock: &CacheJobLock,
    ) -> Result<(), String> {
        let run_id = uuid::Uuid::new_v4().to_string();
        let scheduler_dir = crate::worktree_runtime::resource_scheduler_dir()?;
        let mut command = crate::system_command::background_command(&self.node);
        command
            .current_dir(&self.distribution_root)
            .arg(&self.runner)
            .args(["--manifest"])
            .arg(&self.manifest_path)
            .args(["--raw"])
            .arg(&self.raw_path)
            .args(["--output"])
            .arg(&self.output_path)
            .args(["--report"])
            .arg(&self.report_path)
            .args(["--run-id", &run_id])
            .arg("--motion-cache-range-start-us")
            .arg(self.render_start_us.to_string())
            .arg("--motion-cache-range-end-us")
            .arg(self.render_end_us.to_string())
            .env("TRACK_CONTENT_DESKTOP_DATA_DIR", &self.desktop_root)
            .env("TRACK_RESOURCE_SCHEDULER_DIR", scheduler_dir)
            .env(
                "TRACK_WORKTREE_IS_PRIMARY",
                if crate::worktree_runtime::is_primary_worktree() {
                    "1"
                } else {
                    "0"
                },
            )
            .env_remove("TRACK_CONTENT_RESOURCE_LEASE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if self.render_engine == CompositionRenderEngine::PixiWebcodecs {
            command.arg("--motion-cache");
        }
        if let Some(worktree_id) = crate::worktree_runtime::worktree_id() {
            command.env("TRACK_WORKTREE_ID", worktree_id);
        }
        if let Some(runtime_dir) = self.node.parent().filter(|_| self.node.is_file()) {
            let existing_path = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = vec![runtime_dir.to_path_buf()];
            paths.extend(std::env::split_paths(&existing_path));
            if let Ok(path) = std::env::join_paths(paths) {
                command.env("PATH", path);
            }
        }
        let mut child = command.spawn().map_err(|error| {
            format!(
                "Impossible de lancer le runner {} : {error}",
                render_engine_label(self.render_engine)
            )
        })?;
        let mut stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or("Le runner motion n’a pas ouvert stdout.")?;
        let stderr = child
            .stderr
            .take()
            .ok_or("Le runner motion n’a pas ouvert stderr.")?;
        let progress_sender = sender.clone();
        let stdout_reader = thread::spawn(move || {
            let mut last_error = None;
            for line in BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
                .take(20_000)
            {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let event = value
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match event {
                    "progress" => {
                        if let Some(progress) = value.get("progress").and_then(Value::as_str) {
                            let _ = progress_sender
                                .send(MotionCacheEvent::Progress(progress.to_owned()));
                        }
                    }
                    "waiting" | "resource" => {
                        if let Some(message) = value.get("message").and_then(Value::as_str) {
                            let _ = progress_sender
                                .send(MotionCacheEvent::Progress(message.to_owned()));
                        }
                    }
                    "error" => {
                        last_error = value
                            .get("message")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                    }
                    _ => {}
                }
            }
            last_error
        });
        let stderr_reader = thread::spawn(move || {
            let mut output = Vec::new();
            let _ = stderr
                .take(MAX_REPORTED_STDERR_BYTES)
                .read_to_end(&mut output);
            String::from_utf8_lossy(&output).trim().to_owned()
        });
        let mut cancel_sent = false;
        let mut cancel_at = None;
        let mut last_heartbeat = Instant::now();
        let status = loop {
            if cancel.load(Ordering::Acquire) && !cancel_sent {
                if let Some(stdin) = stdin.as_mut() {
                    let _ = stdin.write_all(b"{\"type\":\"cancel\"}\n");
                    let _ = stdin.flush();
                }
                cancel_sent = true;
                cancel_at = Some(Instant::now());
            }
            if cancel_at.is_some_and(|started| started.elapsed() >= Duration::from_secs(10)) {
                let _ = child.kill();
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if last_heartbeat.elapsed() >= Duration::from_secs(15) {
                        if let Err(error) = lock.heartbeat() {
                            let _ = child.kill();
                            let _ = child.wait();
                            drop(stdin);
                            let _ = stdout_reader.join();
                            let _ = stderr_reader.join();
                            return Err(error);
                        }
                        last_heartbeat = Instant::now();
                    }
                    thread::sleep(Duration::from_millis(40));
                }
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    drop(stdin);
                    let _ = stdout_reader.join();
                    let _ = stderr_reader.join();
                    return Err(format!("Impossible d’attendre le runner motion : {error}"));
                }
            }
        };
        drop(stdin);
        let reported_error = stdout_reader.join().ok().flatten();
        let stderr = stderr_reader.join().unwrap_or_default();
        if cancel_sent {
            return Err("Rendu motion annulé.".to_owned());
        }
        if status.success() {
            return Ok(());
        }
        Err(reported_error
            .filter(|message| !message.trim().is_empty())
            .or_else(|| (!stderr.is_empty()).then_some(stderr))
            .unwrap_or_else(|| {
                format!(
                    "Le runner {} s’est terminé avec le code {}.",
                    render_engine_label(self.render_engine),
                    status
                )
            }))
    }

    fn is_valid(&self) -> Result<bool, String> {
        if !self.output_path.is_file() || !self.report_path.is_file() {
            return Ok(false);
        }
        let output_size = fs::metadata(&self.output_path)
            .map_err(|error| format!("Impossible de lire le cache motion : {error}"))?
            .len();
        if output_size == 0 {
            return Ok(false);
        }
        let report_bytes = fs::read(&self.report_path)
            .map_err(|error| format!("Impossible de lire le reçu du cache motion : {error}"))?;
        let Some(report) = parse_cache_receipt(&report_bytes) else {
            return Ok(false);
        };
        let expected_format = match self.render_engine {
            CompositionRenderEngine::Hyperframes => "track-content-studio-hyperframes-render",
            CompositionRenderEngine::PixiWebcodecs => "track-content-studio-pixi-render",
        };
        let valid_receipt = report.get("format").and_then(Value::as_str) == Some(expected_format)
            && report.get("status").and_then(Value::as_str) == Some("completed")
            && report.get("compositionId").and_then(Value::as_str)
                == Some(self.composition.composition_id.as_str())
            && report.get("manifestSha256").and_then(Value::as_str)
                == Some(self.manifest_sha256.as_str())
            && report
                .pointer("/requestedRange/startUs")
                .and_then(Value::as_i64)
                == Some(self.render_start_us)
            && report
                .pointer("/requestedRange/endUs")
                .and_then(Value::as_i64)
                == Some(self.render_end_us)
            && report
                .pointer("/renderedVideo/sizeBytes")
                .and_then(Value::as_u64)
                == Some(output_size)
            && report
                .pointer("/renderedVideo/sha256")
                .and_then(Value::as_str)
                .is_some_and(|hash| {
                    hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                });
        if !valid_receipt {
            return Ok(false);
        }
        let expected = report
            .pointer("/renderedVideo/sha256")
            .and_then(Value::as_str)
            .expect("receipt hash was validated");
        let actual = super::super::media::hash_file(&self.output_path)?;
        Ok(actual.eq_ignore_ascii_case(expected))
    }
}

fn native_overlay_cache_manifest(
    composition: &Composition,
    solo_track_id: Option<&str>,
) -> Result<(Composition, Vec<u8>), String> {
    let mut normalized = composition.clone();
    if let Some(solo_track_id) = solo_track_id {
        for track in &mut normalized.tracks {
            track.visible &= track.track_id == solo_track_id;
            track.muted |= track.track_id != solo_track_id;
        }
    }

    let native_clip_ids = normalized
        .text_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(normalized.quiz_clips.iter().map(|clip| clip.clip_id.clone()))
        .collect::<HashSet<_>>();
    let used_asset_ids = normalized
        .video_clips
        .iter()
        .map(|clip| clip.asset_id.as_str())
        .chain(normalized.image_clips.iter().map(|clip| clip.asset_id.as_str()))
        .chain(normalized.audio_clips.iter().map(|clip| clip.asset_id.as_str()))
        .collect::<HashSet<_>>();
    normalized
        .assets
        .retain(|asset| used_asset_ids.contains(asset.asset_id.as_str()));

    // The MP4 cache contains only media and creative motion. Native text and Quiz
    // timing/track identities remain so motion anchors can still resolve, while
    // their editable presentation cannot invalidate or leak into the cache.
    normalized.revision = 0;
    normalized.name = "Motion cache".to_owned();
    normalized.created_at_ms = 0;
    normalized.updated_at_ms = 0;
    normalized.timeline_markers.clear();
    normalized.sequences.clear();
    normalized.linked_clip_groups.clear();
    normalized.template_instances.clear();
    normalized
        .video_fit_modes
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .visual_fit_modes
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .canvas_background_modes
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .canvas_background_colors
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .clip_visual_variations
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .clip_effects
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .keyframes
        .retain(|keyframe| !native_clip_ids.contains(&keyframe.clip_id));
    for clip in &mut normalized.text_clips {
        clip.text.clear();
        clip.font_size_px = 1.0;
        clip.color_hex = "#ffffff".to_owned();
        clip.alignment = crate::editing_studio::TextAlignment::Center;
        clip.bold = false;
        clip.box_style = None;
    }
    for clip in &mut normalized.quiz_clips {
        let duration = (clip.duration_us / 1_000_000).clamp(5, 15) as u32;
        clip.draft = crate::quiz_video::Draft::for_country("ghana");
        clip.draft.duration_seconds = duration;
        clip.draft.updated_at.clear();
        clip.background_color = "#0b2030".to_owned();
        clip.accent_color = "#65e6cf".to_owned();
        clip.secondary_color = "#ffd166".to_owned();
        clip.clue_asset_id = None;
        clip.cta_text = "".to_owned();
        clip.customized = false;
    }

    let mut manifest: Value = serde_json::to_value(&normalized)
        .map_err(|error| format!("Impossible de préparer le manifeste motion : {error}"))?;
    sanitize_native_overlay_text_audio(&mut manifest, &native_clip_ids);
    manifest["native_overlays_rendered_natively"] = Value::Bool(true);
    let manifest_bytes = serde_json::to_vec(&manifest)
        .map_err(|error| format!("Impossible de préparer le manifeste motion : {error}"))?;
    Ok((normalized, manifest_bytes))
}

fn sanitize_native_overlay_text_audio(manifest: &mut Value, native_clip_ids: &HashSet<String>) {
    let Some(text_audio) = manifest.get_mut("text_audio").and_then(Value::as_object_mut) else {
        return;
    };
    for key in ["treatments", "decorations", "animations"] {
        if let Some(entries) = text_audio.get_mut(key).and_then(Value::as_array_mut) {
            entries.retain(|entry| {
                entry
                    .get("clip_id")
                    .and_then(Value::as_str)
                    .is_none_or(|clip_id| !native_clip_ids.contains(clip_id))
            });
        }
    }
    for key in ["script", "script_revision", "script_timeline_sync", "passage_source_track_id", "reviews"] {
        text_audio.remove(key);
    }
    if let Some(passages) = text_audio.get_mut("passages").and_then(Value::as_array_mut) {
        for passage in passages {
            let Some(passage) = passage.as_object_mut() else {
                continue;
            };
            for key in [
                "text",
                "script_start_char",
                "script_end_char",
                "timing_source",
                "intent",
                "accents",
                "placement_notes",
                "review_state",
                "source_outdated",
                "timeline_outdated",
                "timeline_changed_clip_ids",
            ] {
                passage.remove(key);
            }
            if let Some(tokens) = passage.get_mut("tokens").and_then(Value::as_array_mut) {
                for token in tokens {
                    if let Some(token) = token.as_object_mut() {
                        token.remove("text");
                        token.remove("timing_source");
                    }
                }
            }
        }
    }
}

fn useful_motion_range(composition: &Composition) -> Result<Option<(i64, i64)>, String> {
    use crate::editing_studio::MotionAnchorKind;

    let mut ranges = Vec::new();
    for element in &composition.text_audio.motion_elements {
        let anchor = &element.anchor;
        let (mut start_us, mut end_us) = match anchor.kind {
            MotionAnchorKind::Clip => {
                let clip_id = anchor.clip_id.as_deref().ok_or_else(|| {
                    format!("L’ancrage de « {} » ne référence aucun clip.", element.label)
                })?;
                let (start_us, duration_us, _) = composition.clip_timing_on_track(clip_id)
                    .ok_or_else(|| format!("Le clip lié à « {} » n’existe plus.", element.label))?;
                (start_us, start_us.saturating_add(duration_us))
            }
            MotionAnchorKind::Passage => {
                let passage_id = anchor.passage_id.as_deref().ok_or_else(|| {
                    format!("L’ancrage de « {} » ne référence aucun passage.", element.label)
                })?;
                let passage = composition.text_audio.passages.iter()
                    .find(|passage| passage.passage_id == passage_id)
                    .ok_or_else(|| format!("Le passage lié à « {} » n’existe plus.", element.label))?;
                (passage.start_us, passage.end_us)
            }
            MotionAnchorKind::Token => {
                let token_id = anchor.token_id.as_deref().ok_or_else(|| {
                    format!("L’ancrage de « {} » ne référence aucun mot.", element.label)
                })?;
                let token = composition.text_audio.passages.iter()
                    .flat_map(|passage| passage.tokens.iter())
                    .find(|token| token.token_id == token_id)
                    .ok_or_else(|| format!("Le mot lié à « {} » n’existe plus.", element.label))?;
                (token.start_us, token.end_us)
            }
            MotionAnchorKind::Time => (
                anchor.start_us.ok_or_else(|| format!("L’ancrage temporel de « {} » est incomplet.", element.label))?,
                anchor.end_us.ok_or_else(|| format!("L’ancrage temporel de « {} » est incomplet.", element.label))?,
            ),
        };
        start_us = start_us.saturating_add(anchor.offset_us);
        end_us = end_us.saturating_add(anchor.offset_us);
        if start_us < 0 || end_us <= start_us {
            return Err(format!("La plage motion de « {} » est invalide.", element.label));
        }
        ranges.push((start_us, end_us));
    }

    Ok(ranges.into_iter().reduce(|current, range| {
        (current.0.min(range.0), current.1.max(range.1))
    }))
}

fn align_range_to_frames(
    start_us: i64,
    end_us: i64,
    fps_num: u32,
    fps_den: u32,
) -> Result<(i64, i64), String> {
    if start_us < 0 || end_us <= start_us || fps_num == 0 || fps_den == 0 {
        return Err("La plage temporelle du cache motion est invalide.".to_owned());
    }
    let numerator = i128::from(fps_num);
    let denominator = 1_000_000_i128 * i128::from(fps_den);
    let start_frame = (i128::from(start_us) * numerator) / denominator;
    let end_numerator = i128::from(end_us) * numerator;
    let end_frame = (end_numerator + denominator - 1) / denominator;
    let frame_to_us = |frame: i128| -> Result<i64, String> {
        let value = frame * denominator;
        let rounded = (value + numerator / 2) / numerator;
        i64::try_from(rounded).map_err(|_| "La plage du cache motion dépasse la durée autorisée.".to_owned())
    };
    let aligned_start = frame_to_us(start_frame)?;
    let aligned_end = frame_to_us(end_frame)?;
    if aligned_end <= aligned_start {
        return Err("La plage du cache motion ne contient aucune image.".to_owned());
    }
    Ok((aligned_start, aligned_end))
}

fn render_engine_label(engine: CompositionRenderEngine) -> &'static str {
    match engine {
        CompositionRenderEngine::Hyperframes => "HyperFrames",
        CompositionRenderEngine::PixiWebcodecs => "PixiJS",
    }
}

fn parse_cache_receipt(bytes: &[u8]) -> Option<Value> {
    (bytes.len() <= 1024 * 1024)
        .then(|| serde_json::from_slice(bytes).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::AtomicBool,
    };

    use serde_json::Value;
    use super::{
        CacheJobLock, MotionCacheEntry, native_overlay_cache_manifest, parse_cache_receipt,
        useful_motion_range,
    };
    use crate::editing_studio::{
        Composition, MotionAnchor, MotionAnchorKind, MotionElement, MotionElementStyle,
        QuizClip, TextAlignment, TextClip,
    };

    fn test_lock_path() -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "track-content-motion-lock-{}",
                uuid::Uuid::new_v4()
            ))
            .join("cache.lock")
    }

    #[test]
    fn malformed_or_oversized_receipts_are_invalid_cache_entries() {
        assert!(parse_cache_receipt(b"{").is_none());
        assert!(parse_cache_receipt(&vec![b' '; 1024 * 1024 + 1]).is_none());
        assert_eq!(
            parse_cache_receipt(br#"{"status":"completed"}"#).unwrap()["status"],
            "completed"
        );
    }

    #[test]
    fn lock_heartbeat_preserves_owner_and_drop_removes_only_its_lock() {
        let path = test_lock_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let owner_marker = "42:owned-lock".to_owned();
        fs::write(&path, format!("{owner_marker}\n")).unwrap();
        let lock = CacheJobLock {
            path: path.clone(),
            owner_marker: owner_marker.clone(),
        };

        lock.heartbeat().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().trim(), owner_marker);
        fs::write(&path, "43:replacement-lock\n").unwrap();
        drop(lock);

        assert!(path.exists());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn quiz_only_composition_does_not_start_a_motion_cache() {
        let mut composition = Composition::blank("project", "Quiz sans cache");
        let track_id = composition.tracks[0].track_id.clone();
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        composition.quiz_clips.push(QuizClip::from_draft(
            "quiz-clip".into(),
            track_id,
            0,
            draft,
        ));

        let cancel = AtomicBool::new(false);
        let entry = MotionCacheEntry::for_composition(&composition, 0, None, &cancel).unwrap();
        assert!(entry.is_none());
    }

    #[test]
    fn native_overlay_content_does_not_change_the_motion_cache_manifest() {
        let mut base = Composition::blank("project", "Cache éditable");
        let track_id = base.tracks[0].track_id.clone();
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        base.quiz_clips.push(QuizClip::from_draft(
            "quiz-clip".into(),
            track_id.clone(),
            2_000_000,
            draft,
        ));
        base.text_clips.push(TextClip {
            clip_id: "text-clip".into(),
            track_id,
            start_us: 0,
            duration_us: 5_000_000,
            text: "Titre éditable".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        base.set_media_fit_mode("quiz-clip", crate::editing_studio::MediaFitMode::Cover)
            .unwrap();
        base.set_canvas_background_mode("quiz-clip", crate::editing_studio::CanvasBackgroundMode::Blur)
            .unwrap();
        base.text_audio.script = "Titre éditable".into();
        base.text_audio.script_revision = 1;

        let mut edited = base.clone();
        edited.revision += 1;
        edited.updated_at_ms += 1;
        edited.quiz_clips[0].draft.question = "Nouvelle question".into();
        edited.quiz_clips[0].draft.options = vec!["Alfa".into(), "Bravo".into(), "Charlie".into()];
        edited.quiz_clips[0].accent_color = "#aa33ee".into();
        edited.quiz_clips[0].cta_text = "Nouveau CTA".into();
        edited.text_clips[0].text = "Titre modifié".into();
        edited.text_clips[0].font_size_px = 90.0;
        edited.text_clips[0].color_hex = "#00FF00".into();
        edited.text_audio.script = "Titre modifié".into();
        edited.text_audio.script_revision += 1;
        edited
            .set_media_fit_mode("quiz-clip", crate::editing_studio::MediaFitMode::Contain)
            .unwrap();
        edited
            .set_canvas_background_mode(
                "quiz-clip",
                crate::editing_studio::CanvasBackgroundMode::SolidColor,
            )
            .unwrap();

        let (_, base_manifest) = native_overlay_cache_manifest(&base, None).unwrap();
        let (_, edited_manifest) = native_overlay_cache_manifest(&edited, None).unwrap();
        assert_eq!(base_manifest, edited_manifest);

        let manifest: Value = serde_json::from_slice(&base_manifest).unwrap();
        assert_eq!(manifest["native_overlays_rendered_natively"], true);
        assert_eq!(manifest["quiz_clips"][0]["clip_id"], "quiz-clip");
        assert_eq!(manifest["quiz_clips"][0]["start_us"], 2_000_000);
        assert_eq!(manifest["text_clips"][0]["clip_id"], "text-clip");
        assert_eq!(manifest["text_clips"][0]["start_us"], 0);
        assert_eq!(manifest["text_clips"][0]["text"], "");
        assert!(manifest["text_audio"].get("script").is_none());
    }

    #[test]
    fn motion_cache_range_covers_motion_and_ignores_unrelated_composition_tail() {
        let mut composition = Composition::blank("project", "Cache partiel");
        composition.text_clips.push(TextClip {
            clip_id: "long-background-title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 942_970_000,
            text: "Composition de 15 minutes".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.text_audio.motion_elements.push(MotionElement {
            element_id: "short-overlay".into(),
            label: "Overlay court".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Time,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(400_000_000),
                end_us: Some(403_000_000),
                offset_us: 250_000,
            },
            style: MotionElementStyle::Accent {
                shape: crate::editing_studio::AccentShape::Line,
                color_hex: "#FFFFFF".into(),
                thickness_px: 2.0,
                length_percent: 20.0,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        });

        assert_eq!(useful_motion_range(&composition).unwrap(), Some((400_250_000, 403_250_000)));
    }
}
