//! Baking of a bare `Composition` into a cached MP4 through the Studio runners.
//!
//! The playback motion cache and the timeline teaser need the same guarantees: a
//! content-addressed key, a manifest and outputs confined to the composition folder, one
//! lock per key, and a verified receipt before a baked file is ever reused.

use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::editing_studio::{
    Composition, CompositionRenderEngine, native_motion_scene::RenderEngineKind,
};

pub const ACTIVE_UNIFIED_ENGINE: RenderEngineKind = RenderEngineKind::NativeUnified;

const MAX_REPORTED_STDERR_BYTES: u64 = 64 * 1024;
const STALE_JOB_LOCK_AFTER: Duration = Duration::from_secs(60 * 60);

/// French wording shared by the callers of this machinery. `noun` names the render inside
/// a sentence, `store` names the folder or file the user would recognise.
#[derive(Clone, Copy, Debug)]
pub struct BakeVocabulary {
    pub noun: &'static str,
    pub store: &'static str,
}

pub struct BakeJob {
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
    vocabulary: &'static BakeVocabulary,
}

impl Clone for BakeJob {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            composition: self.composition.clone(),
            render_start_us: self.render_start_us,
            render_end_us: self.render_end_us,
            manifest_bytes: self.manifest_bytes.clone(),
            manifest_sha256: self.manifest_sha256.clone(),
            desktop_root: self.desktop_root.clone(),
            distribution_root: self.distribution_root.clone(),
            manifest_path: self.manifest_path.clone(),
            raw_path: self.raw_path.clone(),
            output_path: self.output_path.clone(),
            report_path: self.report_path.clone(),
            lock_path: self.lock_path.clone(),
            render_engine: self.render_engine,
            node: self.node.clone(),
            runner: self.runner.clone(),
            vocabulary: self.vocabulary,
        }
    }
}

struct CacheJobLock {
    path: PathBuf,
    owner_marker: String,
    noun: &'static str,
}

impl CacheJobLock {
    fn heartbeat(&self) -> Result<(), String> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.path)
            .map_err(|error| {
                format!("Impossible de renouveler le verrou {} : {error}", self.noun)
            })?;
        let mut current_owner = String::new();
        file.read_to_string(&mut current_owner)
            .map_err(|error| format!("Impossible de vérifier le verrou {} : {error}", self.noun))?;
        if current_owner.trim() != self.owner_marker {
            return Err(format!(
                "Le verrou {} a changé de propriétaire pendant le rendu.",
                self.noun
            ));
        }
        file.set_len(0)
            .and_then(|()| file.seek(SeekFrom::Start(0)).map(|_| ()))
            .and_then(|()| writeln!(file, "{}", self.owner_marker))
            .map_err(|error| format!("Impossible de renouveler le verrou {} : {error}", self.noun))
    }
}

impl Drop for CacheJobLock {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path).is_ok_and(|owner| owner.trim() == self.owner_marker) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl BakeJob {
    /// Prepares a content-addressed bake of `normalized` inside
    /// `<composition folder>/.cache/<cache_dir>`. The composition must already carry the
    /// project and composition ids of the folder it is written to.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        normalized: &Composition,
        manifest_bytes: Vec<u8>,
        render_start_us: i64,
        render_end_us: i64,
        cache_dir: &str,
        version_tag: &str,
        vocabulary: &'static BakeVocabulary,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        normalized.validate_render_support()?;
        let project_id = super::composition::safe_path_component(&normalized.project_id)?;
        let composition_id = super::composition::safe_path_component(&normalized.composition_id)?;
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
            .map_err(|error| format!("Impossible de préparer le {} : {error}", vocabulary.store))?;
        let composition_root = composition_root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre le dossier du montage : {error}"))?;
        if !composition_root.starts_with(&desktop_root) {
            return Err("Le dossier de composition sort du profil Desktop.".to_owned());
        }
        let cache_root = composition_root.join(".cache").join(cache_dir);
        fs::create_dir_all(&cache_root)
            .map_err(|error| format!("Impossible de préparer .cache/{cache_dir} : {error}"))?;
        let cache_root = cache_root
            .canonicalize()
            .map_err(|error| format!("Impossible de résoudre .cache/{cache_dir} : {error}"))?;
        if !cache_root.starts_with(&composition_root) {
            return Err(format!(
                "Le {store} sort du dossier de composition.",
                store = vocabulary.store
            ));
        }

        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
        let distribution_root = crate::runtime_paths::distribution_root(&executable)?;
        let (runner_relative, engine_sources): (&str, &[&str]) = match normalized.render_engine {
            CompositionRenderEngine::Hyperframes => (
                "tools/studio-hyperframes-composition-render.mjs",
                &[
                    "tools/studio-hyperframes-composition-render.mjs",
                    "tools/hyperframes-native-runner.mjs",
                    "tools/canonical-paths.mjs",
                    "tools/studio-hyperframes-scene.mjs",
                    "tools/studio-code-motion.mjs",
                    "native/track-content-desktop/resources/motion-runtimes/html-css-1/runtime.js",
                    "native/track-content-desktop/resources/motion-runtimes/motion-timeline-1/runtime.js",
                    "native/track-content-desktop/resources/motion-runtimes/gsap-3.14.2/gsap.min.js",
                    "native/track-content-desktop/resources/motion-runtimes/three-0.180.0/three.module.min.js",
                    "tools/studio-hyperframes-image-sequencer.mjs",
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
                    "native/track-content-desktop/resources/motion-runtimes/native-scene-bridge.js",
                    "native/track-content-desktop/resources/ui-v2/src/lib/studio/webgl2Compositor.ts",
                    "native/track-content-desktop/src/editing_studio/creative-motion-renderer.js",
                ],
            ),
        };
        let runner = distribution_root.join(runner_relative);
        if !runner.is_file() {
            return Err(format!(
                "Le runner {} est absent : {}.",
                render_engine_label(normalized.render_engine),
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
        hasher.update(version_tag.as_bytes());
        hasher.update(format!("{:?}", normalized.render_engine).as_bytes());
        hasher.update(&manifest_bytes);
        hasher.update(render_start_us.to_le_bytes());
        hasher.update(render_end_us.to_le_bytes());
        for relative in engine_sources {
            if cancel.load(Ordering::Acquire) {
                return Err(format!("Rendu {} annulé.", vocabulary.noun));
            }
            let path = distribution_root.join(relative);
            let bytes = fs::read(&path).map_err(|error| {
                format!(
                    "Impossible de vérifier la version du moteur {} ({relative}) : {error}",
                    vocabulary.noun
                )
            })?;
            hasher.update(relative.as_bytes());
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
        }
        for asset in &normalized.assets {
            if cancel.load(Ordering::Acquire) {
                return Err(format!("Rendu {} annulé.", vocabulary.noun));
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
        Ok(Self {
            key,
            composition: normalized.clone(),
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
            render_engine: normalized.render_engine,
            node,
            runner,
            vocabulary,
        })
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn output_path(&self) -> &Path {
        &self.output_path
    }

    pub fn render_range(&self) -> (i64, i64) {
        (self.render_start_us, self.render_end_us)
    }

    /// Bakes when the cache is cold, reuses the verified file when it is warm.
    pub fn run(
        &self,
        progress: &mut dyn FnMut(String),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        if cancel.load(Ordering::Acquire) {
            return Err(format!("Rendu {} annulé.", self.vocabulary.noun));
        }
        progress(format!(
            "Vérification des médias du {}…",
            self.vocabulary.store
        ));
        self.verify_manifest_assets(cancel)?;
        if self.is_valid()? {
            return Ok(());
        }
        let Some(lock) = self.acquire_job_lock(progress, cancel)? else {
            return Ok(());
        };
        if cancel.load(Ordering::Acquire) {
            return Err(format!("Rendu {} annulé.", self.vocabulary.noun));
        }
        self.verify_manifest_assets(cancel)?;
        if self.is_valid()? {
            drop(lock);
            return Ok(());
        }

        // All paths are derived from the validated content key and remain in the
        // composition's private cache folder.
        for path in [&self.raw_path, &self.output_path, &self.report_path] {
            if path.exists() {
                fs::remove_file(path).map_err(|error| {
                    format!(
                        "Impossible de nettoyer un {} incomplet : {error}",
                        self.vocabulary.store
                    )
                })?;
            }
        }
        let mut manifest = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&self.manifest_path)
            .map_err(|error| {
                format!(
                    "Impossible d’écrire le manifeste {} : {error}",
                    self.vocabulary.noun
                )
            })?;
        manifest.write_all(&self.manifest_bytes).map_err(|error| {
            format!(
                "Impossible d’écrire le manifeste {} : {error}",
                self.vocabulary.noun
            )
        })?;
        drop(manifest);

        progress(format!(
            "Génération du rendu {} en arrière-plan…",
            self.vocabulary.noun
        ));
        self.run_renderer(progress, cancel, &lock)?;
        self.verify_manifest_assets(cancel)?;
        if !self.is_valid()? {
            return Err(format!(
                "Le runner {} s’est terminé sans produire un {} vérifié.",
                render_engine_label(self.render_engine),
                self.vocabulary.store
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
                    "L’empreinte SHA-256 de « {} » est absente ou invalide; le {} ne peut pas être réutilisé.",
                    asset.name, self.vocabulary.store
                ));
            }
            let actual = super::media::hash_file_cancellable(Path::new(&asset.path), cancel)?;
            if !actual.eq_ignore_ascii_case(&asset.sha256) {
                return Err(format!(
                    "Le média « {} » a changé depuis l’empreinte du manifeste; actualise sa source avant de lire le {}.",
                    asset.name, self.vocabulary.store
                ));
            }
        }
        Ok(())
    }

    fn acquire_job_lock(
        &self,
        progress: &mut dyn FnMut(String),
        cancel: &AtomicBool,
    ) -> Result<Option<CacheJobLock>, String> {
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(format!("Rendu {} annulé.", self.vocabulary.noun));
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
                        return Err(format!(
                            "Impossible d’écrire le verrou {} : {error}",
                            self.vocabulary.noun
                        ));
                    }
                    return Ok(Some(CacheJobLock {
                        path: self.lock_path.clone(),
                        owner_marker,
                        noun: self.vocabulary.noun,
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
                    progress(format!(
                        "Un autre rendu {} est déjà en cours de préparation…",
                        self.vocabulary.noun
                    ));
                    thread::sleep(Duration::from_secs(1));
                }
                Err(error) => {
                    return Err(format!(
                        "Impossible de réserver le {} : {error}",
                        self.vocabulary.store
                    ));
                }
            }
        }
    }

    fn run_renderer(
        &self,
        progress: &mut dyn FnMut(String),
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
            .ok_or_else(|| format!("Le runner {} n’a pas ouvert stdout.", self.vocabulary.noun))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| format!("Le runner {} n’a pas ouvert stderr.", self.vocabulary.noun))?;
        let yielded_messages: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        let stdout_messages = Arc::clone(&yielded_messages);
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
                    "progress" | "waiting" | "resource" => {
                        let message = value
                            .get("progress")
                            .and_then(Value::as_str)
                            .or_else(|| value.get("message").and_then(Value::as_str));
                        if let Some(message) = message {
                            stdout_messages
                                .lock()
                                .unwrap_or_else(|entry| entry.into_inner())
                                .push(message.to_owned());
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
            for message in drain(&yielded_messages) {
                progress(message);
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
                    return Err(format!(
                        "Impossible d’attendre le runner {} : {error}",
                        self.vocabulary.noun
                    ));
                }
            }
        };
        drop(stdin);
        for message in drain(&yielded_messages) {
            progress(message);
        }
        let reported_error = stdout_reader.join().ok().flatten();
        let stderr = stderr_reader.join().unwrap_or_default();
        if cancel_sent {
            return Err(format!("Rendu {} annulé.", self.vocabulary.noun));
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
            .map_err(|error| format!("Impossible de lire le {} : {error}", self.vocabulary.store))?
            .len();
        if output_size == 0 {
            return Ok(false);
        }
        let report_bytes = fs::read(&self.report_path).map_err(|error| {
            format!(
                "Impossible de lire le reçu du {} : {error}",
                self.vocabulary.store
            )
        })?;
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
        let actual = super::media::hash_file(&self.output_path)?;
        Ok(actual.eq_ignore_ascii_case(expected))
    }
}

fn drain(messages: &Arc<std::sync::Mutex<Vec<String>>>) -> Vec<String> {
    std::mem::take(&mut *messages.lock().unwrap_or_else(|entry| entry.into_inner()))
}

pub fn render_engine_label(engine: CompositionRenderEngine) -> &'static str {
    match (ACTIVE_UNIFIED_ENGINE, engine) {
        (RenderEngineKind::NativeUnified, CompositionRenderEngine::Hyperframes) => "HyperFrames",
        (RenderEngineKind::NativeUnified, CompositionRenderEngine::PixiWebcodecs) => "PixiJS",
    }
}

pub fn parse_cache_receipt(bytes: &[u8]) -> Option<Value> {
    (bytes.len() <= 1024 * 1024)
        .then(|| serde_json::from_slice(bytes).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, sync::Arc};

    use super::{CacheJobLock, drain, parse_cache_receipt};

    fn test_lock_path() -> PathBuf {
        std::env::temp_dir()
            .join(format!("track-content-bake-lock-{}", uuid::Uuid::new_v4()))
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
            noun: "motion",
        };

        lock.heartbeat().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().trim(), owner_marker);
        fs::write(&path, "43:replacement-lock\n").unwrap();
        drop(lock);

        assert!(path.exists());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn queued_runner_messages_are_handed_over_once() {
        let messages = Arc::new(std::sync::Mutex::new(vec!["HyperFrames 42 %".to_owned()]));
        assert_eq!(drain(&messages).len(), 1);
        assert!(drain(&messages).is_empty());
    }
}
