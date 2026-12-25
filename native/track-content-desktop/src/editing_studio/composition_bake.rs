//! Baking of a bare `Composition` into a cached MP4 through the native Studio engine.
//!
//! The playback motion cache and the timeline teaser need the same guarantees: a
//! content-addressed key, a manifest and outputs confined to the composition folder, one
//! lock per key, and a verified receipt before a baked file is ever reused.

use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant, SystemTime},
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::native_export::{
    AudioMode, ExportStep, NativeRenderRequest, engine_fingerprint, execute_native_unified_render,
};
use crate::editing_studio::Composition;

const RECEIPT_FORMAT: &str = "track-content-studio-native-render";
const STALE_JOB_LOCK_AFTER: Duration = Duration::from_secs(60 * 60);
const LOCK_HEARTBEAT_EVERY: Duration = Duration::from_secs(15);

/// French wording shared by the callers of this machinery. `noun` names the render inside
/// a sentence, `store` names the folder or file the user would recognise.
#[derive(Clone, Copy, Debug)]
pub struct BakeVocabulary {
    pub noun: &'static str,
    pub store: &'static str,
    /// Whether the baked file carries the composition's sound.
    pub audio: AudioMode,
}

#[derive(Clone)]
pub struct BakeJob {
    key: String,
    composition: Composition,
    render_start_us: i64,
    render_end_us: i64,
    manifest_bytes: Vec<u8>,
    manifest_sha256: String,
    composition_root: PathBuf,
    manifest_path: PathBuf,
    output_path: PathBuf,
    report_path: PathBuf,
    lock_path: PathBuf,
    vocabulary: &'static BakeVocabulary,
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

        let mut hasher = Sha256::new();
        hasher.update(version_tag.as_bytes());
        hasher.update(engine_fingerprint()?.as_bytes());
        hasher.update(&manifest_bytes);
        hasher.update(render_start_us.to_le_bytes());
        hasher.update(render_end_us.to_le_bytes());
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
            composition_root,
            manifest_path: stem.with_extension("manifest.json"),
            output_path: stem.with_extension("mp4"),
            report_path: stem.with_extension("report.json"),
            lock_path: stem.with_extension("lock"),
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
        for path in [&self.output_path, &self.report_path] {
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
                "Le moteur du Studio s’est terminé sans produire un {} vérifié.",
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
        let mut last_heartbeat = Instant::now();
        let mut tick = |step: Option<ExportStep>| {
            if let Some(step) = step {
                progress(step.message);
            }
            if last_heartbeat.elapsed() >= LOCK_HEARTBEAT_EVERY {
                lock.heartbeat()?;
                last_heartbeat = Instant::now();
            }
            Ok(())
        };
        let request = NativeRenderRequest {
            composition: &self.composition,
            range_us: Some((self.render_start_us, self.render_end_us)),
            output: &self.output_path,
            composition_root: &self.composition_root,
            output_size: None,
            audio: self.vocabulary.audio,
        };
        let outcome = execute_native_unified_render(&request, cancel, &mut tick);
        if cancel.load(Ordering::Acquire) {
            return Err(format!("Rendu {} annulé.", self.vocabulary.noun));
        }
        let outcome = outcome?;
        let receipt = json!({
            "format": RECEIPT_FORMAT,
            "status": "completed",
            "compositionId": self.composition.composition_id,
            "manifestSha256": self.manifest_sha256,
            "requestedRange": { "startUs": self.render_start_us, "endUs": self.render_end_us },
            "renderedVideo": { "sizeBytes": outcome.size_bytes, "sha256": outcome.sha256 },
            "native": outcome.receipt(),
        });
        fs::write(&self.report_path, receipt.to_string()).map_err(|error| {
            format!(
                "Impossible d’écrire le reçu du {} : {error}",
                self.vocabulary.store
            )
        })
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
        let valid_receipt = report.get("format").and_then(Value::as_str) == Some(RECEIPT_FORMAT)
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

pub fn parse_cache_receipt(bytes: &[u8]) -> Option<Value> {
    (bytes.len() <= 1024 * 1024)
        .then(|| serde_json::from_slice(bytes).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::{CacheJobLock, parse_cache_receipt};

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
}
