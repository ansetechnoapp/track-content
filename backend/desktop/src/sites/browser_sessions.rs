//! Stable identities and durable metadata for isolated Chromium request contexts.
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

pub(super) const DEFAULT_SESSION_ID: &str = "default";
const SCHEMA_VERSION: u32 = 1;
const MAX_SESSIONS: usize = 32;
const MAX_NAME_CHARS: usize = 48;
const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BrowserSession {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Catalog {
    schema_version: u32,
    sessions: Vec<BrowserSession>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            sessions: vec![BrowserSession {
                id: DEFAULT_SESSION_ID.to_owned(),
                name: "Personnel".to_owned(),
            }],
        }
    }
}

impl Catalog {
    pub fn sessions(&self) -> &[BrowserSession] {
        &self.sessions
    }

    pub fn contains(&self, id: &str) -> bool {
        self.sessions.iter().any(|session| session.id == id)
    }

    pub fn create(&mut self, name: &str) -> Result<BrowserSession, String> {
        let name = validate_name(name, &self.sessions)?;
        if self.sessions.len() >= MAX_SESSIONS {
            return Err("Le navigateur est limité à 32 sessions.".into());
        }
        let session = BrowserSession {
            id: uuid::Uuid::new_v4().to_string(),
            name,
        };
        self.sessions.push(session.clone());
        Ok(session)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        if !self.contains(id) {
            return Err("Session navigateur inconnue.".into());
        }
        let existing = self
            .sessions
            .iter()
            .filter(|session| session.id != id)
            .cloned()
            .collect::<Vec<_>>();
        let name = validate_name(name, &existing)?;
        self.sessions
            .iter_mut()
            .find(|session| session.id == id)
            .expect("session already checked")
            .name = name;
        Ok(())
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        if id == DEFAULT_SESSION_ID {
            return Err("La session principale par défaut ne peut pas être supprimée.".into());
        }
        let before = self.sessions.len();
        self.sessions.retain(|session| session.id != id);
        if self.sessions.len() == before {
            return Err("Session navigateur inconnue.".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION
            || self.sessions.is_empty()
            || self.sessions.len() > MAX_SESSIONS
        {
            return Err("Catalogue des sessions navigateur invalide ou d’une version future; fichier conservé.".into());
        }
        let default_count = self
            .sessions
            .iter()
            .filter(|session| session.id == DEFAULT_SESSION_ID)
            .count();
        if default_count != 1 {
            return Err(
                "Le catalogue doit contenir exactement la session historique; fichier conservé."
                    .into(),
            );
        }
        let mut ids = std::collections::HashSet::new();
        for (index, session) in self.sessions.iter().enumerate() {
            if !valid_id(&session.id) || !ids.insert(session.id.as_str()) {
                return Err("Le catalogue contient un identifiant de session invalide ou répété; fichier conservé.".into());
            }
            let name = validate_name(&session.name, &self.sessions[..index])?;
            if name != session.name {
                return Err(
                    "Le catalogue contient un nom de session non normalisé; fichier conservé."
                        .into(),
                );
            }
        }
        if self.sessions[0].id != DEFAULT_SESSION_ID {
            return Err(
                "La session historique doit rester en première position; fichier conservé.".into(),
            );
        }
        Ok(())
    }
}

fn valid_id(id: &str) -> bool {
    super::flow_browser::embed::protocol::valid_session_id(id)
}

pub(super) fn valid_session_id(id: &str) -> bool {
    valid_id(id)
}

/// La session vient de quitter le catalogue. Si la base refuse l’écriture, la
/// lecture des chaînes ignore déjà ce lien : la suppression reste valable.
pub(super) fn unlink_from_channels(session_id: &str) {
    let unlinked = crate::workspace_hub::store::WorkspaceHubStore::open()
        .and_then(|mut store| store.unlink_cef_session(session_id));
    if let Err(error) = unlinked {
        eprintln!("[browser_sessions] Lien de chaîne non effacé : {error}");
    }
}

fn validate_name(name: &str, existing: &[BrowserSession]) -> Result<String, String> {
    let normalized = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return Err("Saisis un nom de session.".into());
    }
    if normalized.chars().count() > MAX_NAME_CHARS {
        return Err("Le nom de session doit contenir au plus 48 caractères.".into());
    }
    if normalized.chars().any(char::is_control) {
        return Err("Le nom de session contient un caractère interdit.".into());
    }
    if existing
        .iter()
        .any(|session| session.name.to_lowercase() == normalized.to_lowercase())
    {
        return Err("Ce nom de session est déjà utilisé.".into());
    }
    Ok(normalized)
}

pub(super) fn load(path: &Path) -> Result<Catalog, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Catalog::default()),
        Err(error) => {
            return Err(format!(
                "Catalogue des sessions navigateur inaccessible : {error}"
            ));
        }
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Catalogue des sessions trop volumineux; fichier conservé.".into());
    }
    let catalog: Catalog = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Catalogue des sessions illisible; fichier conservé : {error}"))?;
    catalog.validate()?;
    Ok(catalog)
}

pub(super) fn save_if_current(
    path: &Path,
    expected: &Catalog,
    catalog: &Catalog,
) -> Result<(), String> {
    catalog.validate()?;
    expected.validate()?;
    with_catalog_lock(path, || {
        let current = load(path)?;
        if &current != expected {
            return Err("Le catalogue a changé dans une autre fenêtre; recharge les sessions avant de réessayer.".into());
        }
        save_unlocked(path, catalog)
    })
}

fn with_catalog_lock<T>(
    path: &Path,
    action: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    use std::fs::TryLockError;

    let parent = path
        .parent()
        .ok_or("Dossier du catalogue navigateur introuvable.")?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Dossier du catalogue navigateur inaccessible : {error}"))?;
    let lock_path = path.with_file_name("browser-sessions.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|error| format!("Verrouillage du catalogue impossible : {error}"))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err("Le catalogue des sessions est modifié dans une autre fenêtre; réessaie après son rechargement.".into());
        }
        Err(TryLockError::Error(error)) => {
            return Err(format!("Verrouillage du catalogue impossible : {error}"));
        }
    }
    let result = action();
    drop(file);
    result
}

fn save_unlocked(path: &Path, catalog: &Catalog) -> Result<(), String> {
    catalog.validate()?;
    let parent = path
        .parent()
        .ok_or("Dossier du catalogue navigateur introuvable.")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temporary = path.with_file_name(format!(
        "browser-sessions-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        serde_json::to_writer(&mut file, catalog)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok::<_, std::io::Error>(())
    })();
    if let Err(error) = result {
        let cleanup = fs::remove_file(&temporary);
        return Err(format!(
            "Écriture du catalogue des sessions échouée : {error}{}",
            match cleanup {
                Err(cleanup) if cleanup.kind() != std::io::ErrorKind::NotFound =>
                    format!("; nettoyage échoué : {cleanup}"),
                _ => String::new(),
            }
        ));
    }
    Ok(())
}

use std::io::Read;

#[cfg(test)]
mod tests {
    use super::{Catalog, DEFAULT_SESSION_ID, load, save_if_current, valid_session_id};

    #[test]
    fn a_channel_accepts_exactly_the_sessions_of_the_browser() {
        let created = Catalog::default().create("Travail").unwrap().id;
        let upper = created.to_uppercase();
        let shifted = format!("{}-{}", &created[..7], &created[7..35]);
        for id in [
            DEFAULT_SESSION_ID,
            created.as_str(),
            upper.as_str(),
            shifted.as_str(),
            &created[..35],
            "",
            "multi",
            "../profile",
        ] {
            assert_eq!(
                crate::workspace_hub::store::valid_cef_session_id(id),
                valid_session_id(id),
                "{id}"
            );
        }
    }

    #[test]
    fn creation_and_rename_keep_stable_ids_and_normalized_unique_names() {
        let mut catalog = Catalog::default();
        let created = catalog.create("  Compte   travail ").unwrap();
        catalog.rename(&created.id, "Travail équipe").unwrap();
        assert_eq!(catalog.sessions()[1].id, created.id);
        assert_eq!(catalog.sessions()[1].name, "Travail équipe");
        assert_eq!(catalog.sessions()[0].id, DEFAULT_SESSION_ID);
        assert!(catalog.create(" travail équipe ").is_err());
        catalog
            .rename(DEFAULT_SESSION_ID, "Personnel quotidien")
            .unwrap();
        assert!(catalog.sessions()[0].id == DEFAULT_SESSION_ID);
    }

    #[test]
    fn catalogue_round_trips_and_future_version_is_preserved_on_refusal() {
        let root = std::env::temp_dir().join(format!("browser-sessions-{}", uuid::Uuid::new_v4()));
        let path = root.join("sessions.json");
        let mut catalog = Catalog::default();
        catalog.create("Travail").unwrap();
        save_if_current(&path, &Catalog::default(), &catalog).unwrap();
        assert_eq!(load(&path).unwrap(), catalog);
        let future = br#"{"schema_version":99,"sessions":[]}"#;
        std::fs::write(&path, future).unwrap();
        assert!(load(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), future);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn stale_catalog_writer_cannot_overwrite_another_window_update() {
        let root = std::env::temp_dir().join(format!(
            "browser-sessions-conflict-{}",
            uuid::Uuid::new_v4()
        ));
        let path = root.join("sessions.json");
        let expected = Catalog::default();
        let mut first = expected.clone();
        first.create("Travail").unwrap();
        save_if_current(&path, &expected, &first).unwrap();

        let mut stale_update = expected.clone();
        stale_update.create("Personnel bis").unwrap();
        let error = save_if_current(&path, &expected, &stale_update).unwrap_err();
        assert!(error.contains("une autre fenêtre"));
        assert_eq!(load(&path).unwrap(), first);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn delete_custom_session_keeps_valid_catalog() {
        let mut catalog = Catalog::default();
        let created = catalog.create("Recherche B-roll").unwrap();
        assert_eq!(catalog.sessions().len(), 2);
        catalog.delete(&created.id).unwrap();
        assert_eq!(catalog.sessions().len(), 1);
        assert!(!catalog.contains(&created.id));
        assert!(catalog.validate().is_ok());
        assert!(catalog.delete(&created.id).is_err());
    }

    #[test]
    fn delete_default_session_is_rejected() {
        let mut catalog = Catalog::default();
        let error = catalog.delete(DEFAULT_SESSION_ID).unwrap_err();
        assert!(error.contains("principale par défaut"));
        assert!(catalog.contains(DEFAULT_SESSION_ID));
        assert!(catalog.validate().is_ok());
    }
}
