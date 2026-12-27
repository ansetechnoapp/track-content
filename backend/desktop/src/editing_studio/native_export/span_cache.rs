//! Cache disque adressé par contenu : `<composition>/.cache/spans/<sha256>.<extension>`.
//!
//! Un fichier n'y porte son nom définitif qu'une fois complet. Son reçu, écrit en dernier,
//! atteste sa taille ; sans reçu valide, l'entrée n'existe pas.
use super::process::CANCELLED;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const SPAN_CACHE_DIR: &str = ".cache/spans";
const ACTIVE_INDEX: &str = "active.json";
const STALE_LOCK_AFTER: Duration = Duration::from_secs(10 * 60);

pub struct SpanCache {
    root: PathBuf,
}

struct SpanPaths {
    lock: PathBuf,
    partial: PathBuf,
    output: PathBuf,
    receipt: PathBuf,
}

/// Droit exclusif de produire une entrée. Rien n'est laissé derrière si le rendu échoue.
pub struct SpanReservation(SpanPaths);

pub enum SpanSlot {
    Ready(PathBuf),
    Reserved(SpanReservation),
}

impl SpanCache {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&root)
            .map_err(|error| format!("Cache des segments inaccessible : {error}"))?;
        Ok(Self { root })
    }

    fn paths(&self, key: &str, extension: &str) -> SpanPaths {
        let file = |suffix: &str| self.root.join(format!("{key}.{suffix}"));
        SpanPaths {
            lock: file("lock"),
            partial: file(&format!("partial.{extension}")),
            output: file(extension),
            receipt: file("receipt.json"),
        }
    }

    /// Rend l'entrée prête, ou le droit de la produire. Attend un autre export qui y travaille.
    pub fn claim(&self, key: &str, extension: &str, stopped: &dyn Fn() -> bool) -> Result<SpanSlot, String> {
        loop {
            let paths = self.paths(key, extension);
            if is_complete(&paths) {
                return Ok(SpanSlot::Ready(paths.output));
            }
            match OpenOptions::new().write(true).create_new(true).open(&paths.lock) {
                Ok(_) => {
                    for leftover in [&paths.partial, &paths.output, &paths.receipt] {
                        let _ = fs::remove_file(leftover);
                    }
                    return Ok(SpanSlot::Reserved(SpanReservation(paths)));
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    if is_stale(&paths.lock) {
                        let _ = fs::remove_file(&paths.lock);
                        continue;
                    }
                }
                Err(error) => {
                    return Err(format!("Réservation d’un segment impossible : {error}"));
                }
            }
            if stopped() {
                return Err(CANCELLED.into());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Détails écrits dans le reçu d'une entrée terminée.
    pub fn details(&self, key: &str) -> Value {
        read_json(&self.paths(key, "").receipt).unwrap_or_default()["details"].take()
    }

    /// Retient les entrées du dernier export complet ; le nettoyage épargne celles-là.
    pub fn mark_active(&self, keys: &BTreeSet<String>) -> Result<(), String> {
        let partial = self.root.join("active.partial.json");
        let bytes = serde_json::to_vec(&json!({ "keys": keys })).map_err(|error| error.to_string())?;
        fs::write(&partial, bytes)
            .and_then(|()| fs::rename(&partial, self.root.join(ACTIVE_INDEX)))
            .map_err(|error| format!("Index du cache des segments impossible à écrire : {error}"))
    }
}

/// Clés du dernier export complet. Vide si aucun export n'a abouti.
pub fn active_keys(root: &Path) -> BTreeSet<String> {
    let index = read_json(&root.join(ACTIVE_INDEX)).unwrap_or_default();
    let keys = index["keys"].as_array().into_iter().flatten();
    keys.filter_map(Value::as_str).map(str::to_owned).collect()
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn is_complete(paths: &SpanPaths) -> bool {
    let Ok(size) = fs::metadata(&paths.output).map(|metadata| metadata.len()) else {
        return false;
    };
    size > 0 && read_json(&paths.receipt).is_some_and(|receipt| receipt["sizeBytes"].as_u64() == Some(size))
}

fn is_stale(lock: &Path) -> bool {
    fs::metadata(lock)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > STALE_LOCK_AFTER)
}

impl SpanReservation {
    /// Fichier à écrire pendant le rendu.
    pub fn partial(&self) -> &Path {
        &self.0.partial
    }

    /// Publie le fichier terminé puis son reçu.
    pub fn commit(self, details: Value) -> Result<PathBuf, String> {
        let failed = |error: std::io::Error| format!("Publication d’un segment impossible : {error}");
        let size = fs::metadata(&self.0.partial).map_err(failed)?.len();
        if size == 0 {
            return Err("Un segment rendu est vide.".into());
        }
        fs::rename(&self.0.partial, &self.0.output).map_err(failed)?;
        let receipt = json!({ "status": "completed", "sizeBytes": size, "details": details });
        fs::write(&self.0.receipt, receipt.to_string()).map_err(failed)?;
        Ok(self.0.output.clone())
    }
}

impl Drop for SpanReservation {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0.partial);
        let _ = fs::remove_file(&self.0.lock);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("tc-spans-{}", uuid::Uuid::new_v4())))
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn reserve(cache: &SpanCache, key: &str) -> SpanReservation {
        match cache.claim(key, "mp4", &|| true).unwrap() {
            SpanSlot::Reserved(reservation) => reservation,
            SpanSlot::Ready(path) => panic!("{} ne devrait pas exister", path.display()),
        }
    }

    #[test]
    fn a_committed_span_is_reused_and_a_truncated_one_is_not() {
        let folder = Folder::new();
        let cache = SpanCache::open(folder.0.clone()).unwrap();
        let reservation = reserve(&cache, "a");
        fs::write(reservation.partial(), b"segment").unwrap();
        let output = reservation.commit(json!({ "frames": 7 })).unwrap();
        assert_eq!(folder.names(), ["a.mp4", "a.receipt.json"]);
        assert!(matches!(cache.claim("a", "mp4", &|| true), Ok(SpanSlot::Ready(path)) if path == output));

        fs::write(&output, b"seg").unwrap();
        drop(reserve(&cache, "a"));
        assert!(folder.names().is_empty());
    }

    #[test]
    fn an_interrupted_render_leaves_nothing_behind() {
        let folder = Folder::new();
        let cache = SpanCache::open(folder.0.clone()).unwrap();
        let reservation = reserve(&cache, "b");
        fs::write(reservation.partial(), b"moitie").unwrap();
        assert_eq!(folder.names(), ["b.lock", "b.partial.mp4"]);
        // Un second export attend le premier, et s'interrompt dès qu'on le lui demande.
        assert!(matches!(cache.claim("b", "mp4", &|| true), Err(error) if error == CANCELLED));
        drop(reservation);
        assert!(folder.names().is_empty());
        let empty = reserve(&cache, "b");
        fs::write(empty.partial(), b"").unwrap();
        assert!(empty.commit(Value::Null).is_err());
        assert!(folder.names().is_empty());
    }

    #[test]
    fn the_active_index_lists_the_last_complete_export() {
        let folder = Folder::new();
        let cache = SpanCache::open(folder.0.clone()).unwrap();
        assert!(active_keys(&folder.0).is_empty());
        let keys = BTreeSet::from(["a".to_owned(), "b".to_owned()]);
        cache.mark_active(&keys).unwrap();
        assert_eq!(active_keys(&folder.0), keys);
    }
}
