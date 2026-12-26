//! Plateforme, identité publique et session de navigateur d’une chaîne.
//!
//! Une session de navigateur peut être supprimée ailleurs que dans la chaîne :
//! elle est alors oubliée, jamais remplacée par la session principale.
use serde::Serialize;
use super::*;
use rusqlite::Connection;
use std::path::PathBuf;

/// Les chaînes déjà enregistrées deviennent des chaînes YouTube sans lien.
const LINK_COLUMNS: [(&str, &str); 4] = [
    (
        "platform",
        "ALTER TABLE workspace_channels ADD COLUMN platform TEXT NOT NULL DEFAULT 'youtube'",
    ),
    (
        "cef_session_id",
        "ALTER TABLE workspace_channels ADD COLUMN cef_session_id TEXT",
    ),
    (
        "external_channel_id",
        "ALTER TABLE workspace_channels ADD COLUMN external_channel_id TEXT",
    ),
    (
        "external_handle",
        "ALTER TABLE workspace_channels ADD COLUMN external_handle TEXT",
    ),
];

pub(super) fn ensure_link_columns(connection: &Connection) -> HubResult<()> {
    let mut statement = connection
        .prepare("PRAGMA table_info(workspace_channels)")
        .map_err(database_error)?;
    let existing = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(database_error)?
        .collect::<Result<HashSet<_>, _>>()
        .map_err(database_error)?;
    for (column, statement) in LINK_COLUMNS {
        if !existing.contains(column) {
            crate::storage::add_column(connection, statement).map_err(database_error)?;
        }
    }
    Ok(())
}

/// Catalogue des sessions écrit par le Navigateur, lu ici sans démarrer CEF.
pub fn cef_sessions_catalog_path() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?
        .join("cef-browser")
        .join("browser-sessions.json"))
}

/// Session de navigateur proposée dans la fiche d’une chaîne.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CefSessionSummary {
    pub id: String,
    pub name: String,
}

/// `None` : catalogue illisible. On ne peut alors pas affirmer qu’une session
/// a disparu, donc aucun lien n’est oublié.
pub fn cef_sessions() -> Option<Vec<CefSessionSummary>> {
    parse_sessions(std::fs::read(cef_sessions_catalog_path().ok()?))
}

pub(super) fn known_cef_sessions() -> Option<HashSet<String>> {
    cef_sessions().map(|sessions| sessions.into_iter().map(|session| session.id).collect())
}

fn parse_sessions(catalog: std::io::Result<Vec<u8>>) -> Option<Vec<CefSessionSummary>> {
    #[derive(Deserialize)]
    struct Catalog {
        sessions: Vec<CefSessionSummary>,
    }
    match catalog {
        Ok(bytes) => serde_json::from_slice::<Catalog>(&bytes)
            .ok()
            .map(|catalog| catalog.sessions),
        // Le fichier n’existe qu’après la première session ajoutée.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Some(vec![CefSessionSummary {
                id: MAIN_CEF_SESSION.to_owned(),
                name: "Personnel".to_owned(),
            }])
        }
        Err(_) => None,
    }
}

impl WorkspaceHubStore {
    /// Efface une session supprimée de toutes les chaînes, archivées comprises.
    pub fn unlink_cef_session(&mut self, session_id: &str) -> HubResult<usize> {
        self.database
            .connection
            .execute(
                "UPDATE workspace_channels SET cef_session_id=NULL,updated_at_ms=?2
                 WHERE cef_session_id=?1",
                params![session_id, now_ms()],
            )
            .map_err(database_error)
    }

    /// Masque un lien périmé sans réécrire la base pendant une lecture.
    pub(super) fn forget_missing_sessions(&self, channels: &mut [ChannelRecord]) {
        if channels.iter().all(|channel| channel.cef_session_id.is_none()) {
            return;
        }
        let Some(known) = (self.known_sessions)() else {
            return;
        };
        for channel in channels {
            if channel
                .cef_session_id
                .as_ref()
                .is_some_and(|session_id| !known.contains(session_id))
            {
                channel.cef_session_id = None;
            }
        }
    }

    pub(super) fn linkable_cef_session(&self, value: Option<String>) -> HubResult<Option<String>> {
        let session_id = normalize_cef_session_id(value)?;
        if let Some(session_id) = session_id.as_ref()
            && (self.known_sessions)().is_some_and(|known| !known.contains(session_id))
        {
            return Err(HubError::new(
                "unknown_browser_session",
                "Cette session de navigateur n’existe plus; choisissez-en une autre ou laissez la chaîne sans session.",
            ));
        }
        Ok(session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SESSION: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
    const OTHER: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    fn sessions(ids: &[&str]) -> Option<HashSet<String>> {
        Some(ids.iter().map(|id| (*id).to_owned()).collect())
    }

    fn store(known: fn() -> Option<HashSet<String>>) -> (WorkspaceHubStore, PathBuf) {
        let root = std::env::temp_dir().join(format!("workspace-links-{}", Uuid::new_v4()));
        let database = Database::open_at(&root).expect("isolated workspace database opens");
        let mut store = WorkspaceHubStore::from_database(database).expect("workspace bootstraps");
        store.known_sessions = known;
        (store, root)
    }

    fn close(store: WorkspaceHubStore, root: PathBuf) {
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn channels_saved_before_the_links_stay_youtube_and_unlinked() {
        let connection = Connection::open_in_memory().expect("memory database");
        connection
            .execute_batch(
                "CREATE TABLE workspace_channels (channel_id TEXT PRIMARY KEY, name TEXT NOT NULL);
                 INSERT INTO workspace_channels VALUES('ch_old','Ancienne');",
            )
            .expect("table d’une version précédente");
        ensure_link_columns(&connection).expect("première ouverture");
        ensure_link_columns(&connection).expect("ouverture suivante");
        let row = connection
            .query_row(
                "SELECT name,platform,cef_session_id,external_channel_id,external_handle
                 FROM workspace_channels",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .expect("chaîne conservée");
        assert_eq!(row, ("Ancienne".into(), "youtube".into(), None, None, None));
    }

    #[test]
    fn a_tiktok_channel_defaults_to_a_short_vertical_format() {
        let (mut store, root) = store(|| sessions(&[MAIN_CEF_SESSION, SESSION]));
        let tiktok = store
            .create_channel(
                &json!({
                    "name": "Courte",
                    "platform": "tiktok",
                    "cefSessionId": SESSION,
                    "externalHandle": "courte.fr",
                }),
                false,
            )
            .expect("tiktok channel");
        assert_eq!(tiktok.platform, "tiktok");
        assert_eq!(tiktok.target_format, "9:16");
        assert_eq!(tiktok.dna.target_duration_sec, 60);
        assert_eq!(tiktok.cef_session_id.as_deref(), Some(SESSION));
        assert_eq!(tiktok.external_handle.as_deref(), Some("@courte.fr"));

        let youtube = store
            .create_channel(&json!({ "name": "Longue" }), false)
            .expect("youtube channel");
        assert_eq!(youtube.platform, "youtube");
        assert_eq!(youtube.target_format, "16:9");
        assert_eq!(youtube.dna.target_duration_sec, 600);
        close(store, root);
    }

    #[test]
    fn one_channel_never_covers_several_platforms() {
        let (mut store, root) = store(|| sessions(&[MAIN_CEF_SESSION]));
        for platform in ["multi", "instagram", ""] {
            let refused = store
                .create_channel(&json!({ "name": "Mixte", "platform": platform }), false)
                .expect_err("plateforme refusée");
            assert_eq!(refused.code, "invalid_request");
        }
        close(store, root);
    }

    #[test]
    fn changing_platform_drops_the_identity_of_the_previous_one() {
        let (mut store, root) = store(|| sessions(&[MAIN_CEF_SESSION]));
        let youtube_id = format!("UC{}", "a".repeat(22));
        let channel = store
            .create_channel(
                &json!({
                    "name": "Déménage",
                    "externalChannelId": youtube_id,
                    "externalHandle": "@demenage",
                }),
                false,
            )
            .expect("youtube channel");
        assert_eq!(channel.external_channel_id.as_deref(), Some(youtube_id.as_str()));

        let same = store
            .update_channel(&channel.channel_id, &json!({ "platform": "youtube" }))
            .expect("même plateforme");
        assert_eq!(same.external_handle.as_deref(), Some("@demenage"));

        let moved = store
            .update_channel(&channel.channel_id, &json!({ "platform": "tiktok" }))
            .expect("autre plateforme");
        assert_eq!(moved.external_channel_id, None);
        assert_eq!(moved.external_handle, None);
        close(store, root);
    }

    #[test]
    fn an_absent_link_is_kept_while_null_or_empty_clears_it() {
        let (mut store, root) = store(|| sessions(&[MAIN_CEF_SESSION, SESSION]));
        let channel_id = store
            .create_channel(&json!({ "name": "Liée", "cef_session_id": SESSION }), false)
            .expect("linked channel")
            .channel_id;
        let renamed = store
            .update_channel(&channel_id, &json!({ "name": "Liée bis" }))
            .expect("rename");
        assert_eq!(renamed.cef_session_id.as_deref(), Some(SESSION));
        for cleared in [json!(null), json!("")] {
            store
                .update_channel(&channel_id, &json!({ "cefSessionId": SESSION }))
                .expect("lien posé");
            let updated = store
                .update_channel(&channel_id, &json!({ "cefSessionId": cleared }))
                .expect("lien retiré");
            assert_eq!(updated.cef_session_id, None);
        }
        close(store, root);
    }

    #[test]
    fn a_deleted_session_is_forgotten_and_never_becomes_the_main_one() {
        let (mut store, root) = store(|| sessions(&[MAIN_CEF_SESSION, SESSION, OTHER]));
        let linked = store
            .create_channel(&json!({ "name": "Supprimée", "cefSessionId": SESSION }), false)
            .expect("linked channel")
            .channel_id;
        let untouched = store
            .create_channel(&json!({ "name": "Autre", "cefSessionId": OTHER }), false)
            .expect("other channel")
            .channel_id;

        // La session disparaît du catalogue avant que la base ne soit prévenue.
        store.known_sessions = || sessions(&[MAIN_CEF_SESSION, OTHER]);
        assert_eq!(store.channel_by_id(&linked).expect("lecture").cef_session_id, None);
        let listed = store.list_channels(None, true).expect("liste");
        assert!(listed.iter().all(|channel| channel.cef_session_id.as_deref() != Some(SESSION)));
        assert!(listed.iter().any(|channel| channel.cef_session_id.as_deref() == Some(OTHER)));

        assert_eq!(store.unlink_cef_session(SESSION).expect("nettoyage"), 1);
        assert_eq!(store.unlink_cef_session(SESSION).expect("déjà nettoyée"), 0);
        assert_eq!(
            store.channel_by_id(&untouched).expect("autre chaîne").cef_session_id.as_deref(),
            Some(OTHER)
        );
        close(store, root);
    }

    #[test]
    fn a_link_needs_a_session_that_exists() {
        let (mut store, root) = store(|| sessions(&[MAIN_CEF_SESSION]));
        let unknown = store
            .create_channel(&json!({ "name": "Perdue", "cefSessionId": SESSION }), false)
            .expect_err("session absente du catalogue");
        assert_eq!(unknown.code, "unknown_browser_session");
        let malformed = store
            .create_channel(&json!({ "name": "Mal formée", "cefSessionId": "../profile" }), false)
            .expect_err("identifiant invalide");
        assert_eq!(malformed.code, "invalid_browser_session");

        store.known_sessions = || None;
        let kept = store
            .create_channel(&json!({ "name": "Catalogue illisible", "cefSessionId": SESSION }), false)
            .expect("rien ne prouve que la session a disparu");
        assert_eq!(kept.cef_session_id.as_deref(), Some(SESSION));
        close(store, root);
    }

    #[test]
    fn the_sessions_file_is_read_without_guessing() {
        let summary = |id: &str, name: &str| CefSessionSummary {
            id: id.to_owned(),
            name: name.to_owned(),
        };
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(
            parse_sessions(Err(missing)),
            Some(vec![summary(MAIN_CEF_SESSION, "Personnel")])
        );
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(parse_sessions(Err(denied)), None);
        assert_eq!(parse_sessions(Ok(b"{".to_vec())), None);
        let catalog = json!({
            "schema_version": 1,
            "sessions": [{ "id": "default", "name": "Personnel" }, { "id": SESSION, "name": "TikTok" }],
        });
        assert_eq!(
            parse_sessions(Ok(catalog.to_string().into_bytes())),
            Some(vec![summary(MAIN_CEF_SESSION, "Personnel"), summary(SESSION, "TikTok")])
        );
    }
}
