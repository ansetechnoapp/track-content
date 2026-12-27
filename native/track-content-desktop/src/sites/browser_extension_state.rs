//! État réel d’une extension dans chaque session Chromium.
//!
//! Le dossier `Extensions/<id>` ne suffit pas : une extension partagée est
//! relancée par `--load-extension`, et « Supprimer » laisse alors ce dossier en
//! place. Seule la fiche `extensions.settings.<id>` de `Secure Preferences` dit
//! ce qui s’est passé. Ce module n’en lit que `location` et `path`, n’en
//! conserve qu’un état, et n’écrit jamais dans un fichier de Chromium.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::UNIX_EPOCH;

const STATE_FILE: &str = "sync-state.json";
const MAX_PREFERENCES_BYTES: u64 = 32 * 1024 * 1024;
const MAX_STATE_BYTES: u64 = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NativeState {
    /// Installée par Chromium lui-même (Web Store, installation externe).
    Store,
    /// Chargée par le logiciel avec `--load-extension`.
    Shared,
    /// Fiche vidée : l’utilisateur a supprimé l’extension dans cette session.
    Removed,
    /// Composant interne ou externe géré par Chromium.
    Component,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionView {
    pub(crate) modified_ms: i64,
    pub(crate) states: BTreeMap<String, NativeState>,
}

/// Valeurs de `extensions::mojom::ManifestLocation`.
fn classify(entry: &Value) -> Option<NativeState> {
    match entry.get("location").and_then(Value::as_i64) {
        Some(1 | 2 | 3 | 6 | 7 | 9) => Some(NativeState::Store),
        Some(8) => Some(NativeState::Shared),
        Some(5 | 10) => Some(NativeState::Component),
        None if entry.is_object() && entry.get("path").is_none() => Some(NativeState::Removed),
        // 4 : dossier chargé à la main.
        _ => None,
    }
}

fn parse(bytes: &[u8]) -> Option<BTreeMap<String, NativeState>> {
    let root: Value = serde_json::from_slice(bytes).ok()?;
    let Some(settings) = root
        .pointer("/extensions/settings")
        .and_then(Value::as_object)
    else {
        return Some(BTreeMap::new());
    };
    Some(
        settings
            .iter()
            .filter(|(id, _)| super::is_chrome_extension_id(id))
            .filter_map(|(id, entry)| Some((id.clone(), classify(entry)?)))
            .collect(),
    )
}

type CacheEntry = (u64, Option<SessionView>);

/// La surveillance passe toutes les trois secondes : le fichier n’est relu que
/// si sa date ou sa taille a changé. `None` : aucun avis possible.
pub(crate) fn read_session(session_root: &Path) -> Option<SessionView> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, CacheEntry>>> = OnceLock::new();
    let path = session_root.join("Secure Preferences");
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > MAX_PREFERENCES_BYTES {
        return None;
    }
    let since_epoch = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let modified_ms = i64::try_from(since_epoch.as_millis()).ok()?;
    let mut cache = CACHE
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some((len, Some(view))) = cache.get(&path)
        && view.modified_ms == modified_ms
        && *len == meta.len()
    {
        return Some(view.clone());
    }
    let view = parse(&fs::read(&path).ok()?).map(|states| SessionView {
        modified_ms,
        states,
    });
    cache.insert(path, (meta.len(), view.clone()));
    view
}

/// Mémoire de la synchronisation, distincte du catalogue pour que celui-ci
/// reste lisible par une version précédente du logiciel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SyncState {
    /// Premier démarrage du moteur avec chaque extension partagée. Une session
    /// ouverte depuis l’a forcément chargée : une fiche vidée plus récente est une
    /// suppression, une fiche plus ancienne n’est qu’un reste.
    pub(crate) loaded_since_ms: BTreeMap<String, i64>,
    /// Pour une extension retirée : sessions qui portaient encore leur propre
    /// installation. Seule une installation plus récente lève le retrait.
    pub(crate) removed_while_in: BTreeMap<String, BTreeSet<String>>,
    pub(crate) last_update_check_ms: i64,
    /// Versions refusées car elles demandent de nouvelles autorisations.
    pub(crate) blocked_updates: BTreeMap<String, BlockedUpdate>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BlockedUpdate {
    pub(crate) version: String,
    pub(crate) new_permissions: Vec<String>,
}

/// Un état illisible est reconstruit : il ne contient aucune donnée utilisateur.
pub(crate) fn load(shared_root: &Path) -> SyncState {
    let path = shared_root.join(STATE_FILE);
    match fs::metadata(&path) {
        Ok(meta) if meta.len() <= MAX_STATE_BYTES => fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default(),
        _ => SyncState::default(),
    }
}

pub(crate) fn save(shared_root: &Path, state: &SyncState) -> Result<(), String> {
    fs::create_dir_all(shared_root).map_err(|error| error.to_string())?;
    let temporary = shared_root.join(format!(".staging-state-{}", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(state).map_err(|error| error.to_string())?;
    let result = fs::write(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, shared_root.join(STATE_FILE)));
    if let Err(error) = result {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "État de synchronisation des extensions non enregistré : {error}"
        ));
    }
    Ok(())
}
