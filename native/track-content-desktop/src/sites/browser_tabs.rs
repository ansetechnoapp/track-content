use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

pub(super) const MAX_PAGES: usize = 32;
pub(super) const MAX_PAGE_URL_BYTES: usize = 8192;
pub(super) const MAX_PAGE_TITLE_BYTES: usize = 512;
const MAX_SESSION_ID_BYTES: usize = 64;
const MAX_SNAPSHOT_BYTES: u64 =
    (MAX_PAGES * (MAX_PAGE_URL_BYTES + MAX_SESSION_ID_BYTES) + 4096 + 36 * 1024) as u64;

fn is_false(value: &bool) -> bool {
    !*value
}

/// Remove control characters, trim whitespace, and truncate to `MAX_PAGE_TITLE_BYTES`
/// on a valid UTF-8 boundary. Never fails on arbitrary titles.
pub(super) fn sanitize_title(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|ch| !ch.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.len() <= MAX_PAGE_TITLE_BYTES {
        return trimmed.to_owned();
    }
    let mut end = MAX_PAGE_TITLE_BYTES;
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    trimmed[..end].trim_end().to_owned()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PageState {
    pub url: String,
    pub session_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub last_in_session: bool,
}

impl PageState {
    pub(super) fn new(url: impl Into<String>, session_id: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            session_id: session_id.into(),
            title: String::new(),
            last_in_session: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    schema_version: u32,
    pub pages: Vec<PageState>,
    pub active_index: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySnapshotV1 {
    schema_version: u32,
    pages: Vec<String>,
    active_index: usize,
}

impl Snapshot {
    pub fn new(mut pages: Vec<PageState>, active_index: usize) -> Result<Self, String> {
        if pages.is_empty() || pages.len() > MAX_PAGES || active_index >= pages.len() {
            return Err(
                "La sauvegarde doit contenir de 1 à 32 pages et une sélection valide.".into(),
            );
        }
        for page in &mut pages {
            page.title = sanitize_title(&page.title);
        }
        if pages.iter().any(|page| {
            page.url.len() > MAX_PAGE_URL_BYTES
                || page.session_id.len() > MAX_SESSION_ID_BYTES
                || !super::browser_sessions::valid_session_id(&page.session_id)
                || super::flow_browser::saved_page_url(&page.url).is_none()
        }) {
            return Err("La sauvegarde contient une adresse ou une session refusée.".into());
        }
        Ok(Self {
            schema_version: 3,
            pages,
            active_index,
        })
    }

    /// Compares everything except dynamic page titles so title-only updates
    /// can be throttled without delaying structural saves.
    pub fn structural_eq(&self, other: &Self) -> bool {
        self.active_index == other.active_index
            && self.pages.len() == other.pages.len()
            && self.pages.iter().zip(other.pages.iter()).all(|(a, b)| {
                a.url == b.url
                    && a.session_id == b.session_id
                    && a.last_in_session == b.last_in_session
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
        return Err(
            "Sauvegarde des onglets du Navigateur trop volumineuse; fichier conservé.".into(),
        );
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| {
        format!("Sauvegarde des onglets du Navigateur illisible; fichier conservé : {error}")
    })?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or("Version de sauvegarde des onglets du Navigateur absente; fichier conservé.")?;
    match version {
        1 => {
            let legacy: LegacySnapshotV1 = serde_json::from_value(value).map_err(|error| {
                format!("Ancienne sauvegarde des onglets illisible; fichier conservé : {error}")
            })?;
            if legacy.schema_version != 1 {
                return Err(
                    "Version de sauvegarde des onglets du Navigateur inconnue; fichier conservé."
                        .into(),
                );
            }
            let pages = legacy
                .pages
                .into_iter()
                .map(|url| PageState::new(url, super::browser_sessions::DEFAULT_SESSION_ID))
                .collect();
            Snapshot::new(pages, legacy.active_index).map(Some)
        }
        2 | 3 => {
            let snapshot: Snapshot = serde_json::from_value(value).map_err(|error| {
                format!(
                    "Sauvegarde des onglets du Navigateur illisible; fichier conservé : {error}"
                )
            })?;
            Snapshot::new(snapshot.pages, snapshot.active_index).map(Some)
        }
        _ => Err(
            "Version de sauvegarde des onglets du Navigateur future ou inconnue; fichier conservé."
                .into(),
        ),
    }
}

pub(super) fn backup_orphan_snapshot(path: &Path) {
    let backup = path.with_file_name("browser-tabs.orphans-backup.json");
    if path.exists() {
        let _ = fs::copy(path, backup);
    }
}

fn backup_v2_snapshot_once(path: &Path) {
    let backup = path.with_file_name("browser-tabs.v2.json");
    if backup.exists() {
        return;
    }
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let is_v2 = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|value| value.get("schema_version").and_then(serde_json::Value::as_u64))
        == Some(2);
    if is_v2 {
        let _ = fs::copy(path, backup);
    }
}

pub(super) fn save(path: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("Dossier de sauvegarde des onglets introuvable.")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    backup_v2_snapshot_once(path);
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

#[cfg(test)]
pub(super) fn clear(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Effacement de la sauvegarde du Navigateur échoué : {error}"
        )),
    }
}

pub(super) fn is_blank_home_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed == "about:blank"
        || trimmed == "https://www.google.com"
        || trimmed == "https://www.google.com/"
        || trimmed == super::flow_browser::BROWSER_HOME_URL
}

/// Deduplicate identical blank/home tabs within each session so restore never
/// reopens 5 duplicate Google tabs in the same profile.
pub(super) fn deduplicate_home_pages(
    pages: Vec<PageState>,
    active_index: usize,
) -> (Vec<PageState>, usize) {
    let mut seen_home_sessions = std::collections::HashSet::new();
    let mut deduped = Vec::with_capacity(pages.len());
    let mut new_active = 0usize;
    for (idx, page) in pages.into_iter().enumerate() {
        if is_blank_home_url(&page.url) && !seen_home_sessions.insert(page.session_id.clone()) {
            if let Some(kept_idx) = deduped.iter().position(|existing: &PageState| {
                existing.session_id == page.session_id && is_blank_home_url(&existing.url)
            }) {
                if page.last_in_session {
                    deduped[kept_idx].last_in_session = true;
                }
                if deduped[kept_idx].title.is_empty() && !page.title.is_empty() {
                    deduped[kept_idx].title = page.title;
                }
                if idx == active_index {
                    new_active = kept_idx;
                }
            }
            continue;
        }
        if idx == active_index {
            new_active = deduped.len();
        }
        deduped.push(page);
    }
    if deduped.is_empty() {
        return (deduped, 0);
    }
    let clamped_active = new_active.min(deduped.len() - 1);
    (deduped, clamped_active)
}

#[cfg(test)]
pub(super) fn clear_validated(path: &Path, session_ids: &[String]) -> Result<(), String> {
    if let Some(snapshot) = load(path)?
        && snapshot
            .pages
            .iter()
            .any(|page| !session_ids.iter().any(|id| id == &page.session_id))
        {
            return Err(
                "La sauvegarde référence une session absente du catalogue; fichier conservé."
                    .into(),
            );
        }
    clear(path)
}

#[cfg(test)]
mod tests {
    use super::{MAX_PAGES, PageState, Snapshot, clear, clear_validated, load, save};
    use crate::sites::browser_sessions::DEFAULT_SESSION_ID;

    fn page(url: &str, session_id: &str) -> PageState {
        PageState::new(url, session_id)
    }

    #[test]
    fn snapshot_keeps_page_order_sessions_and_selected_index() {
        let snapshot = Snapshot::new(
            vec![
                page("https://example.org/one", DEFAULT_SESSION_ID),
                page("about:blank", "e77b1d4e-e305-4cae-8ec4-0d76ba24aa11"),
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
    fn schema_one_migrates_all_pages_to_default() {
        let root = std::env::temp_dir().join(format!("browser-tabs-v1-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("snapshot.json");
        std::fs::write(&path, br#"{"schema_version":1,"pages":["https://example.org/a","https://example.org/b"],"active_index":1}"#).unwrap();
        let migrated = load(&path).unwrap().unwrap();
        assert_eq!(
            migrated
                .pages
                .iter()
                .map(|page| page.session_id.as_str())
                .collect::<Vec<_>>(),
            [DEFAULT_SESSION_ID, DEFAULT_SESSION_ID]
        );
        assert_eq!(migrated.active_index, 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_unknown_session_and_future_version_are_refused_without_rewrite() {
        assert!(Snapshot::new(vec![page("javascript:alert(1)", DEFAULT_SESSION_ID)], 0).is_err());
        assert!(Snapshot::new(vec![page("https://example.org", "unknown")], 0).is_err());
        let root =
            std::env::temp_dir().join(format!("browser-tabs-invalid-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("snapshot.json");
        let future = br#"{"schema_version":99,"pages":[],"active_index":0}"#;
        std::fs::write(&path, future).unwrap();
        assert!(load(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), future);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn snapshot_rejects_empty_oversized_and_invalid_selection() {
        assert!(Snapshot::new(Vec::new(), 0).is_err());
        let pages = (0..=MAX_PAGES)
            .map(|index| page(&format!("https://example.org/{index}"), DEFAULT_SESSION_ID))
            .collect();
        assert!(Snapshot::new(pages, 0).is_err());
        assert!(
            Snapshot::new(vec![page("https://example.org/one", DEFAULT_SESSION_ID)], 1).is_err()
        );
        let valid = (0..MAX_PAGES)
            .map(|index| page(&format!("https://example.org/{index}"), DEFAULT_SESSION_ID))
            .collect();
        assert_eq!(
            Snapshot::new(valid, MAX_PAGES - 1).unwrap().pages.len(),
            MAX_PAGES
        );
    }

    #[test]
    fn clear_refuses_future_and_unknown_session_snapshots_without_removing_bytes() {
        let root =
            std::env::temp_dir().join(format!("browser-tabs-clear-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("snapshot.json");
        let allowed = vec![DEFAULT_SESSION_ID.to_owned()];
        let future = br#"{"schema_version":99,"pages":[],"active_index":0}"#;
        std::fs::write(&path, future).unwrap();
        assert!(clear_validated(&path, &allowed).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), future);

        std::fs::write(&path, br#"{"schema_version":2,"pages":[{"url":"https://example.org","session_id":"e77b1d4e-e305-4cae-8ec4-0d76ba24aa11"}],"active_index":0}"#).unwrap();
        let unknown = std::fs::read(&path).unwrap();
        assert!(clear_validated(&path, &allowed).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), unknown);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn deduplicate_home_pages_collapses_duplicates_per_session_and_remaps_active() {
        let other = "e77b1d4e-e305-4cae-8ec4-0d76ba24aa11";
        let pages = vec![
            page("https://www.google.com/", DEFAULT_SESSION_ID),
            page("https://www.google.com/", DEFAULT_SESSION_ID),
            page("about:blank", DEFAULT_SESSION_ID),
            page("https://example.org/work", DEFAULT_SESSION_ID),
            page("https://www.google.com/", DEFAULT_SESSION_ID),
            page("https://www.google.com/", other),
            page("about:blank", other),
        ];
        let (deduped, active) = super::deduplicate_home_pages(pages, 3);
        assert_eq!(deduped.len(), 3);
        assert_eq!(deduped[0].url, "https://www.google.com/");
        assert_eq!(deduped[0].session_id, DEFAULT_SESSION_ID);
        assert_eq!(deduped[1].url, "https://example.org/work");
        assert_eq!(deduped[2].session_id, other);
        assert_eq!(active, 1);

        let (deduped_home, active_home) = super::deduplicate_home_pages(
            vec![
                page("https://www.google.com/", DEFAULT_SESSION_ID),
                page("https://www.google.com/", DEFAULT_SESSION_ID),
                page("https://www.google.com/", DEFAULT_SESSION_ID),
            ],
            2,
        );
        assert_eq!(deduped_home.len(), 1);
        assert_eq!(active_home, 0);
    }

    #[test]
    fn schema_v1_v2_and_v3_load_with_titles_and_last_in_session() {
        let root = std::env::temp_dir().join(format!("browser-tabs-v123-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("browser-tabs.json");

        std::fs::write(
            &path,
            br#"{"schema_version":1,"pages":["https://example.org/a"],"active_index":0}"#,
        )
        .unwrap();
        let v1 = load(&path).unwrap().unwrap();
        assert_eq!(v1.schema_version, 3);
        assert_eq!(v1.pages[0].title, "");
        assert!(!v1.pages[0].last_in_session);

        std::fs::write(
            &path,
            br#"{"schema_version":2,"pages":[{"url":"https://example.org/b","session_id":"default"}],"active_index":0}"#,
        )
        .unwrap();
        let v2 = load(&path).unwrap().unwrap();
        assert_eq!(v2.schema_version, 3);
        assert_eq!(v2.pages[0].url, "https://example.org/b");
        assert!(!v2.pages[0].last_in_session);

        let v3_snap = Snapshot::new(
            vec![PageState {
                url: "https://example.org/c".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "Onglet C".into(),
                last_in_session: true,
            }],
            0,
        )
        .unwrap();
        save(&path, &v3_snap).unwrap();
        let v3 = load(&path).unwrap().unwrap();
        assert_eq!(v3, v3_snap);
        assert_eq!(v3.pages[0].title, "Onglet C");
        assert!(v3.pages[0].last_in_session);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn sanitize_title_strips_control_chars_and_truncates_utf8_safely() {
        let mut raw = String::from("  Titre\n\t");
        for _ in 0..200 {
            raw.push('é');
        }
        let cleaned = super::sanitize_title(&raw);
        assert!(cleaned.len() <= super::MAX_PAGE_TITLE_BYTES);
        assert!(!cleaned.chars().any(char::is_control));
        assert!(cleaned.starts_with("Titre"));

        let snap = Snapshot::new(
            vec![PageState {
                url: "https://example.org/long".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: raw,
                last_in_session: false,
            }],
            0,
        )
        .unwrap();
        assert_eq!(snap.pages[0].title, cleaned);
    }

    #[test]
    fn saving_v3_over_v2_creates_single_v2_backup() {
        let root =
            std::env::temp_dir().join(format!("browser-tabs-v2bak-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("browser-tabs.json");
        let backup = root.join("browser-tabs.v2.json");
        let original_v2 = br#"{"schema_version":2,"pages":[{"url":"https://example.org/v2","session_id":"default"}],"active_index":0}"#;
        std::fs::write(&path, original_v2).unwrap();

        let snap_a = Snapshot::new(vec![page("https://example.org/v3a", DEFAULT_SESSION_ID)], 0).unwrap();
        save(&path, &snap_a).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), original_v2);

        let snap_b = Snapshot::new(vec![page("https://example.org/v3b", DEFAULT_SESSION_ID)], 0).unwrap();
        save(&path, &snap_b).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), original_v2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn structural_eq_ignores_title_only_changes() {
        let a = Snapshot::new(
            vec![PageState {
                url: "https://example.org/a".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "Old".into(),
                last_in_session: false,
            }],
            0,
        )
        .unwrap();
        let b = Snapshot::new(
            vec![PageState {
                url: "https://example.org/a".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "New dynamic (3)".into(),
                last_in_session: false,
            }],
            0,
        )
        .unwrap();
        let c = Snapshot::new(
            vec![PageState {
                url: "https://example.org/a".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "New dynamic (3)".into(),
                last_in_session: true,
            }],
            0,
        )
        .unwrap();
        assert!(a.structural_eq(&b));
        assert_ne!(a, b);
        assert!(!b.structural_eq(&c));
    }

    #[test]
    fn deduplicate_home_pages_preserves_last_in_session_and_non_empty_title() {
        let pages = vec![
            PageState {
                url: "https://www.google.com/".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: String::new(),
                last_in_session: false,
            },
            PageState {
                url: "about:blank".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "Google".into(),
                last_in_session: true,
            },
        ];
        let (deduped, active) = super::deduplicate_home_pages(pages, 1);
        assert_eq!(deduped.len(), 1);
        assert_eq!(active, 0);
        assert_eq!(deduped[0].title, "Google");
        assert!(deduped[0].last_in_session);
    }

    #[test]
    fn backup_orphan_snapshot_copies_existing_file() {
        let root =
            std::env::temp_dir().join(format!("browser-tabs-orphan-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("browser-tabs.json");
        let content = br#"{"schema_version":3,"pages":[],"active_index":0}"#;
        std::fs::write(&path, content).unwrap();
        super::backup_orphan_snapshot(&path);
        assert_eq!(
            std::fs::read(root.join("browser-tabs.orphans-backup.json")).unwrap(),
            content
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
