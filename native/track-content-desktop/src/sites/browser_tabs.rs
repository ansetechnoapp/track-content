use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

pub(super) const MAX_PAGES: usize = 32;
const MAX_PAGE_URL_BYTES: usize = 8192;
const MAX_SNAPSHOT_BYTES: u64 = (MAX_PAGES * MAX_PAGE_URL_BYTES + 4096) as u64;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    schema_version: u32,
    pub pages: Vec<String>,
    pub active_index: usize,
}

impl Snapshot {
    pub fn new(pages: Vec<String>, active_index: usize) -> Result<Self, String> {
        if pages.is_empty() || pages.len() > MAX_PAGES || active_index >= pages.len() {
            return Err(
                "La sauvegarde doit contenir de 1 à 32 pages et une sélection valide.".into(),
            );
        }
        if pages.iter().any(|url| {
            url.len() > MAX_PAGE_URL_BYTES || super::flow_browser::saved_page_url(url).is_none()
        }) {
            return Err("La sauvegarde contient une adresse de page refusée.".into());
        }
        Ok(Self {
            schema_version: 1,
            pages,
            active_index,
        })
    }
}

pub(super) fn load(path: &Path) -> Result<Option<Snapshot>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Sauvegarde des onglets du Navigateur inaccessible : {error}"
            ));
        }
    };
    let mut bytes = Vec::new();
    file.take(MAX_SNAPSHOT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_SNAPSHOT_BYTES {
        return Err("Sauvegarde des onglets du Navigateur trop volumineuse.".into());
    }
    let snapshot: Snapshot = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Sauvegarde des onglets du Navigateur illisible : {error}"))?;
    if snapshot.schema_version != 1 {
        return Err("Version de sauvegarde des onglets du Navigateur inconnue.".into());
    }
    Snapshot::new(snapshot.pages, snapshot.active_index).map(Some)
}

pub(super) fn save(path: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("Dossier de sauvegarde des onglets introuvable.")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temporary = path.with_file_name(format!(
        "browser-tabs-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        serde_json::to_writer(&mut file, snapshot)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok::<_, std::io::Error>(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Sauvegarde des onglets du Navigateur échouée : {error}"
        ));
    }
    Ok(())
}

pub(super) fn clear(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Effacement de la sauvegarde du Navigateur échoué : {error}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{Snapshot, clear, load, save};

    #[test]
    fn snapshot_keeps_page_order_and_selected_index() {
        let snapshot = Snapshot::new(
            vec![
                "https://example.org/one".into(),
                "about:blank".into(),
                "chrome://bookmarks/".into(),
            ],
            1,
        )
        .unwrap();
        let root = std::env::temp_dir().join(format!("browser-tabs-{}", uuid::Uuid::new_v4()));
        let path = root.join("snapshot.json");
        save(&path, &snapshot).unwrap();
        assert_eq!(load(&path).unwrap(), Some(snapshot));
        clear(&path).unwrap();
        assert_eq!(load(&path).unwrap(), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_snapshot_is_rejected_instead_of_partially_restored() {
        let invalid = Snapshot {
            schema_version: 1,
            pages: vec!["javascript:alert(1)".into()],
            active_index: 0,
        };
        assert!(Snapshot::new(invalid.pages, invalid.active_index).is_err());
        assert!(Snapshot::new(vec!["about:blank".into()], 1).is_err());
        assert!(Snapshot::new(Vec::new(), 0).is_err());
        assert!(Snapshot::new(vec!["about:blank".into(); 33], 0).is_err());
        assert!(
            Snapshot::new(vec![format!("https://example.org/{}", "x".repeat(8192))], 0).is_err()
        );
    }

    #[test]
    fn unreadable_snapshot_is_rejected_before_restore() {
        let root =
            std::env::temp_dir().join(format!("browser-tabs-invalid-{}", uuid::Uuid::new_v4()));
        let path = root.join("snapshot.json");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            &path,
            br#"{"schema_version":99,"pages":["javascript:alert(1)"],"active_index":0}"#,
        )
        .unwrap();
        assert!(load(&path).is_err());
        clear(&path).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }
}
