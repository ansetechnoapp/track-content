use super::{
    AccountSummary, ChannelDna, ChannelRecord, CollaborationPreferences, HubError, HubResult,
    MAX_VIDEO_DURATION_SEC, MIN_VIDEO_DURATION_SEC, ProjectChannelBinding,
    WorkspaceBootstrapSummary, auth,
};
use crate::storage::Database;
use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[path = "store_accounts.rs"]
mod store_accounts;
#[path = "store_channel_links.rs"]
mod store_channel_links;
#[path = "store_channels.rs"]
mod store_channels;
#[path = "store_niche_links.rs"]
mod store_niche_links;
#[path = "validation.rs"]
mod validation;
pub use store_channel_links::{CefSessionSummary, cef_sessions, cef_sessions_catalog_path};
pub use store_niche_links::NicheLinkInput;
pub use validation::valid_cef_session_id;
use validation::*;

const ACCOUNT_SCHEMA: &str = include_str!("../../schemas/workspace-account-request.v1.schema.json");
const CHANNEL_SCHEMA: &str = include_str!("../../schemas/workspace-channel-request.v1.schema.json");
const ACTIVE_ACCOUNT_KEY: &str = "workspace.active_account_id";
const ACTIVE_CHANNEL_KEY: &str = "workspace.active_channel_id";
const LOCKED_KEY: &str = "workspace.session_locked";
const DEFAULT_ACCOUNT_ID: &str = "acc_default";
const DEFAULT_CHANNEL_ID: &str = "ch_default";
const DEFAULT_AVATAR_COLOR: &str = "#4E9AF1";
const DEFAULT_ACCENT_COLOR: &str = "#7AC8C5";
const MAIN_CEF_SESSION: &str = "default";
const CHANNEL_COLUMNS: &str = "channel_id,account_id,slug,name,niche_topic,language,target_format,\
description,accent_color,dna_json,is_default,archived,platform,cef_session_id,\
external_channel_id,external_handle";

pub fn validate_json_schema_request(
    payload: &Value,
    schema_raw: &str,
) -> Result<(), String> {
    validation::validate_json_schema_request(payload, schema_raw)
}

pub struct WorkspaceHubStore {
    database: Database,
    /// Sessions que le Navigateur connaît encore; `None` si on ne peut pas le savoir.
    known_sessions: fn() -> Option<HashSet<String>>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct AccountCreateRequest {
    handle: String,
    #[serde(alias = "displayName")]
    display_name: String,
    email: Option<String>,
    #[serde(alias = "avatarColor")]
    avatar_color: Option<String>,
    pin: Option<String>,
    #[serde(alias = "collabPreferences")]
    collab_preferences: Option<CollaborationPreferences>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct AccountUpdateRequest {
    #[serde(alias = "displayName")]
    display_name: Option<String>,
    email: Option<String>,
    #[serde(alias = "avatarColor")]
    avatar_color: Option<String>,
    pin: Option<String>,
    #[serde(alias = "currentPin")]
    current_pin: Option<String>,
    #[serde(alias = "collabPreferences")]
    collab_preferences: Option<CollaborationPreferences>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct ChannelCreateRequest {
    #[serde(alias = "accountId")]
    account_id: Option<String>,
    name: String,
    slug: Option<String>,
    #[serde(alias = "nicheTopic")]
    niche_topic: Option<String>,
    language: Option<String>,
    #[serde(alias = "targetFormat")]
    target_format: Option<String>,
    description: Option<String>,
    #[serde(alias = "accentColor")]
    accent_color: Option<String>,
    dna: Option<ChannelDna>,
    platform: Option<String>,
    #[serde(alias = "cefSessionId")]
    cef_session_id: Option<String>,
    #[serde(alias = "externalChannelId")]
    external_channel_id: Option<String>,
    #[serde(alias = "externalHandle")]
    external_handle: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct ChannelUpdateRequest {
    name: Option<String>,
    slug: Option<String>,
    #[serde(alias = "nicheTopic")]
    niche_topic: Option<String>,
    language: Option<String>,
    #[serde(alias = "targetFormat")]
    target_format: Option<String>,
    description: Option<String>,
    #[serde(alias = "accentColor")]
    accent_color: Option<String>,
    dna: Option<ChannelDna>,
    archived: Option<bool>,
    platform: Option<String>,
    #[serde(alias = "cefSessionId", deserialize_with = "clearable")]
    cef_session_id: Option<Option<String>>,
    #[serde(alias = "externalChannelId", deserialize_with = "clearable")]
    external_channel_id: Option<Option<String>>,
    #[serde(alias = "externalHandle", deserialize_with = "clearable")]
    external_handle: Option<Option<String>>,
}

/// Un champ absent reste inchangé; `null` l’efface.
fn clearable<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(deserializer).map(Some)
}

impl WorkspaceHubStore {
    pub fn open() -> HubResult<Self> {
        let database = Database::open().map_err(database_error)?;
        Self::from_database(database)
    }

    pub fn from_database(database: Database) -> HubResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        let mut store = Self {
            database,
            known_sessions: store_channel_links::known_cef_sessions,
        };
        store.initialize()?;
        store.ensure_default_workspace()?;
        Ok(store)
    }

    fn initialize(&mut self) -> HubResult<()> {
        self.database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS workspace_accounts (
                    account_id TEXT PRIMARY KEY,
                    handle TEXT NOT NULL UNIQUE,
                    display_name TEXT NOT NULL,
                    email TEXT NOT NULL DEFAULT '',
                    avatar_color TEXT NOT NULL DEFAULT '#4E9AF1',
                    pin_salt TEXT,
                    pin_hash TEXT,
                    collab_preferences_json TEXT NOT NULL DEFAULT '{}',
                    is_default INTEGER NOT NULL DEFAULT 0,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    last_login_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS workspace_channels (
                    channel_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    slug TEXT NOT NULL,
                    name TEXT NOT NULL,
                    niche_topic TEXT NOT NULL DEFAULT '',
                    language TEXT NOT NULL DEFAULT 'fr',
                    target_format TEXT NOT NULL DEFAULT '16:9',
                    description TEXT NOT NULL DEFAULT '',
                    accent_color TEXT NOT NULL DEFAULT '#7AC8C5',
                    dna_json TEXT NOT NULL DEFAULT '{}',
                    is_default INTEGER NOT NULL DEFAULT 0,
                    archived INTEGER NOT NULL DEFAULT 0,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    UNIQUE(account_id, slug)
                );
                CREATE INDEX IF NOT EXISTS idx_workspace_channels_account
                    ON workspace_channels(account_id, archived, updated_at_ms DESC);
                CREATE TABLE IF NOT EXISTS workspace_channel_projects (
                    project_id TEXT PRIMARY KEY,
                    channel_id TEXT NOT NULL,
                    account_id TEXT NOT NULL,
                    role TEXT NOT NULL DEFAULT 'production',
                    assigned_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_workspace_channel_projects_channel
                    ON workspace_channel_projects(channel_id, role);",
            )
            .map_err(database_error)?;
        store_channel_links::ensure_link_columns(&self.database.connection)?;
        store_niche_links::ensure_niche_links_schema(&self.database.connection)
    }

    fn ensure_default_workspace(&mut self) -> HubResult<()> {
        let now = now_ms();
        let count: i64 = self
            .database
            .connection
            .query_row("SELECT COUNT(*) FROM workspace_accounts", [], |row| row.get(0))
            .map_err(database_error)?;
        if count == 0 {
            let preferences = serde_json::to_string(&CollaborationPreferences::default())
                .map_err(serialization_error)?;
            self.database
                .connection
                .execute(
                    "INSERT INTO workspace_accounts
                        (account_id,handle,display_name,email,avatar_color,pin_salt,pin_hash,
                         collab_preferences_json,is_default,created_at_ms,updated_at_ms,last_login_at_ms)
                     VALUES(?1,'principal','Créateur Principal','','#4E9AF1',NULL,NULL,?2,1,?3,?3,?3)",
                    params![DEFAULT_ACCOUNT_ID, preferences, now],
                )
                .map_err(database_error)?;
        }

        let default_account = self
            .database
            .connection
            .query_row(
                "SELECT account_id FROM workspace_accounts
                 ORDER BY is_default DESC, created_at_ms, account_id LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .map_err(database_error)?;
        self.database
            .connection
            .execute(
                "UPDATE workspace_accounts SET is_default=CASE WHEN account_id=?1 THEN 1 ELSE 0 END",
                [&default_account],
            )
            .map_err(database_error)?;

        let active_setting = self.read_setting(ACTIVE_ACCOUNT_KEY)?;
        let active_exists = match active_setting.as_deref() {
            Some(id) => self.account_exists(id)?,
            None => false,
        };
        let active_account = if active_exists {
            active_setting.unwrap_or_else(|| default_account.clone())
        } else {
            default_account.clone()
        };
        if !active_exists {
            self.write_setting(ACTIVE_ACCOUNT_KEY, &active_account)?;
            self.write_setting(LOCKED_KEY, "false")?;
        } else if self.read_setting(LOCKED_KEY)?.is_none() {
            self.write_setting(LOCKED_KEY, "false")?;
        }

        let default_channel = self.ensure_account_channel(&active_account)?;
        let active_channel = self.read_setting(ACTIVE_CHANNEL_KEY)?;
        let valid_channel = if let Some(channel_id) = active_channel.as_deref() {
            self.channel_belongs_to(channel_id, &active_account, false)?
        } else {
            false
        };
        if !valid_channel {
            self.write_setting(ACTIVE_CHANNEL_KEY, &default_channel)?;
        }
        Ok(())
    }

    fn ensure_account_channel(&mut self, account_id: &str) -> HubResult<String> {
        let channel = self
            .database
            .connection
            .query_row(
                "SELECT channel_id FROM workspace_channels
                 WHERE account_id=?1 AND archived=0
                 ORDER BY is_default DESC, created_at_ms, channel_id LIMIT 1",
                [account_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(database_error)?;
        if let Some(channel_id) = channel {
            self.database
                .connection
                .execute(
                    "UPDATE workspace_channels SET is_default=CASE WHEN channel_id=?1 THEN 1 ELSE 0 END
                     WHERE account_id=?2 AND archived=0",
                    params![channel_id, account_id],
                )
                .map_err(database_error)?;
            return Ok(channel_id);
        }

        let channel_id = if account_id == DEFAULT_ACCOUNT_ID {
            DEFAULT_CHANNEL_ID.to_owned()
        } else {
            format!("ch_{}", Uuid::new_v4().simple())
        };
        let now = now_ms();
        let dna = serde_json::to_string(&ChannelDna::default()).map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "INSERT INTO workspace_channels
                    (channel_id,account_id,slug,name,niche_topic,language,target_format,description,
                     accent_color,dna_json,is_default,archived,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,'principale','Chaîne Principale','Général','fr','16:9','','#7AC8C5',?3,1,0,?4,?4)",
                params![channel_id, account_id, dna, now],
            )
            .map_err(database_error)?;
        Ok(channel_id)
    }

    pub fn bootstrap_summary(&self) -> HubResult<WorkspaceBootstrapSummary> {
        let (account_id, channel_id) = self.active_ids()?;
        let active_account = self.account_by_id(&account_id)?;
        let accounts = self.list_accounts()?;
        let channels = self.list_channels(Some(&account_id), false)?;
        let project_channel_map = self.project_channel_map()?;
        let mut active_channel = match channels.iter().find(|c| c.channel_id == channel_id) {
            Some(found) => found.clone(),
            None => self.channel_by_id(&channel_id)?,
        };
        active_channel.project_count = project_channel_map
            .values()
            .filter(|binding| binding.channel_id == active_channel.channel_id)
            .count();
        let channel_niche_links = self.list_account_niche_links(&account_id)?;
        let account_count = accounts.len();
        let channel_count: i64 = self
            .database
            .connection
            .query_row("SELECT COUNT(*) FROM workspace_channels", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(database_error)?;
        let channel_count = usize::try_from(channel_count).map_err(database_error)?;
        let project_count = self.project_ids()?.len();
        Ok(WorkspaceBootstrapSummary {
            active_account,
            active_channel,
            accounts,
            channels,
            project_channel_map,
            channel_niche_links,
            locked: self.is_locked()?,
            account_count,
            channel_count,
            project_count,
        })
    }

    pub fn status_json(&self) -> HubResult<Value> {
        serde_json::to_value(self.bootstrap_summary()?).map_err(serialization_error)
    }

    pub fn list_accounts(&self) -> HubResult<Vec<AccountSummary>> {
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT account_id,handle,display_name,email,avatar_color,pin_salt,pin_hash,
                        collab_preferences_json,is_default
                 FROM workspace_accounts ORDER BY is_default DESC, created_at_ms, account_id",
            )
            .map_err(database_error)?;
        let rows = statement
            .query_map([], account_from_row)
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<HubResult<Vec<_>>>()
    }

    fn account_record(&self, account_id: &str) -> HubResult<AccountRecord> {
        self.database
            .connection
            .query_row(
                "SELECT account_id,handle,display_name,email,avatar_color,pin_salt,pin_hash,
                        collab_preferences_json,is_default
                 FROM workspace_accounts WHERE account_id=?1",
                [account_id],
                account_record_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| HubError::new("account_not_found", "Compte introuvable."))
    }

    fn account_by_id(&self, account_id: &str) -> HubResult<AccountSummary> {
        Ok(self.account_record(account_id)?.summary)
    }

    fn channel_by_id(&self, channel_id: &str) -> HubResult<ChannelRecord> {
        let mut channel = self
            .database
            .connection
            .query_row(
                &format!("SELECT {CHANNEL_COLUMNS} FROM workspace_channels WHERE channel_id=?1"),
                [channel_id],
                channel_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| HubError::new("channel_not_found", "Chaîne introuvable."))?;
        self.forget_missing_sessions(std::slice::from_mut(&mut channel));
        self.hydrate_single_channel(&mut channel)?;
        Ok(channel)
    }

    fn ensure_slug_available(
        &self,
        account_id: &str,
        slug: &str,
        except_channel: Option<&str>,
    ) -> HubResult<()> {
        let exists: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workspace_channels
                    WHERE account_id=?1 AND slug=?2 AND (?3 IS NULL OR channel_id<>?3)
                )",
                params![account_id, slug, except_channel],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if exists {
            return Err(HubError::new(
                "slug_exists",
                "Cette chaîne possède déjà une niche avec ce slug.",
            ));
        }
        Ok(())
    }

    fn channel_belongs_to(
        &self,
        channel_id: &str,
        account_id: &str,
        include_archived: bool,
    ) -> HubResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workspace_channels
                    WHERE channel_id=?1 AND account_id=?2 AND (?3=1 OR archived=0)
                )",
                params![channel_id, account_id, i64::from(include_archived)],
                |row| row.get(0),
            )
            .map_err(database_error)
    }

    fn account_exists(&self, account_id: &str) -> HubResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM workspace_accounts WHERE account_id=?1)",
                [account_id],
                |row| row.get(0),
            )
            .map_err(database_error)
    }

    fn project_exists(&self, project_id: &str) -> HubResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM projects WHERE project_id=?1
                    UNION ALL
                    SELECT 1 FROM project_registry WHERE project_id=?1
                )",
                [project_id],
                |row| row.get(0),
            )
            .map_err(database_error)
    }

    fn project_ids(&self) -> HubResult<HashSet<String>> {
        let mut statement = self
            .database
            .connection
            .prepare("SELECT project_id FROM projects UNION SELECT project_id FROM project_registry")
            .map_err(database_error)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<HubResult<HashSet<_>>>()
    }

    fn project_channel_map(&self) -> HubResult<BTreeMap<String, ProjectChannelBinding>> {
        let projects = self.project_ids()?;
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT project_id,channel_id,account_id,role
                 FROM workspace_channel_projects ORDER BY project_id",
            )
            .map_err(database_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    ProjectChannelBinding {
                        channel_id: row.get(1)?,
                        account_id: row.get(2)?,
                        role: row.get(3)?,
                    },
                ))
            })
            .map_err(database_error)?;
        let mut map = rows
            .map(|row| row.map_err(database_error))
            .collect::<HubResult<BTreeMap<_, _>>>()?;
        let legacy_default = self
            .database
            .connection
            .query_row(
                "SELECT c.channel_id,c.account_id FROM workspace_channels c
                 JOIN workspace_accounts a ON a.account_id=c.account_id
                 WHERE a.is_default=1 AND c.is_default=1 AND c.archived=0 LIMIT 1",
                [],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(database_error)?;
        if let Some((channel_id, account_id)) = legacy_default {
            for project_id in projects {
                map.entry(project_id).or_insert_with(|| ProjectChannelBinding {
                    channel_id: channel_id.clone(),
                    account_id: account_id.clone(),
                    role: "production".to_owned(),
                });
            }
        }
        Ok(map)
    }

    fn active_ids(&self) -> HubResult<(String, String)> {
        let account_id = self
            .read_setting(ACTIVE_ACCOUNT_KEY)?
            .ok_or_else(|| HubError::new("workspace_unavailable", "Aucun compte actif."))?;
        let channel_id = self
            .read_setting(ACTIVE_CHANNEL_KEY)?
            .ok_or_else(|| HubError::new("workspace_unavailable", "Aucune chaîne active."))?;
        Ok((account_id, channel_id))
    }

    fn is_locked(&self) -> HubResult<bool> {
        Ok(self
            .read_setting(LOCKED_KEY)?
            .is_some_and(|value| value == "true"))
    }

    fn ensure_unlocked(&self) -> HubResult<()> {
        if self.is_locked()? && self.account_by_id(&self.active_ids()?.0)?.has_pin {
            return Err(HubError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de le modifier.",
            ));
        }
        Ok(())
    }

    fn read_setting(&self, key: &str) -> HubResult<Option<String>> {
        self.database
            .setting_value(key)
            .map_err(database_error)?
            .map(|value| {
                value
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| HubError::new("invalid_setting", format!("Le réglage {key} est invalide.")))
            })
            .transpose()
    }

    fn write_setting(&mut self, key: &str, value: &str) -> HubResult<()> {
        self.database
            .set_setting_text(key, value)
            .map_err(database_error)
    }
}

struct AccountRecord {
    summary: AccountSummary,
    pin_salt: Option<String>,
    pin_hash: Option<String>,
}

fn account_record_from_row(row: &Row<'_>) -> rusqlite::Result<AccountRecord> {
    let salt = row.get::<_, Option<String>>(5)?;
    let hash = row.get::<_, Option<String>>(6)?;
    let preferences: String = row.get(7)?;
    let collab_preferences = serde_json::from_str(&preferences).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            7,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })?;
    Ok(AccountRecord {
        summary: AccountSummary {
            account_id: row.get(0)?,
            handle: row.get(1)?,
            display_name: row.get(2)?,
            email: row.get(3)?,
            avatar_color: row.get(4)?,
            collab_preferences,
            has_pin: salt.is_some() && hash.is_some(),
            is_default: row.get::<_, i64>(8)? != 0,
        },
        pin_salt: salt,
        pin_hash: hash,
    })
}

fn account_from_row(row: &Row<'_>) -> rusqlite::Result<AccountSummary> {
    Ok(account_record_from_row(row)?.summary)
}

fn channel_from_row(row: &Row<'_>) -> rusqlite::Result<ChannelRecord> {
    let dna_json: String = row.get(9)?;
    let dna = serde_json::from_str(&dna_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            9,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })?;
    Ok(ChannelRecord {
        channel_id: row.get(0)?,
        account_id: row.get(1)?,
        slug: row.get(2)?,
        name: row.get(3)?,
        niche_topic: row.get(4)?,
        language: row.get(5)?,
        target_format: row.get(6)?,
        description: row.get(7)?,
        accent_color: row.get(8)?,
        dna,
        is_default: row.get::<_, i64>(10)? != 0,
        archived: row.get::<_, i64>(11)? != 0,
        project_count: 0,
        platform: row.get(12)?,
        cef_session_id: row.get(13)?,
        external_channel_id: row.get(14)?,
        external_handle: row.get(15)?,
        linked_niches: Vec::new(),
        parent_channels: Vec::new(),
    })
}

fn verify_record_pin(record: &AccountRecord, pin: Option<&str>) -> HubResult<()> {
    match (record.pin_salt.as_deref(), record.pin_hash.as_deref()) {
        (Some(salt), Some(hash)) => {
            let pin = pin.ok_or_else(|| HubError::new("invalid_pin", "Le code PIN est requis."))?;
            if auth::verify_secret(pin, salt, hash) {
                Ok(())
            } else {
                Err(HubError::new("invalid_pin", "Le code PIN est incorrect."))
            }
        }
        (None, None) => Ok(()),
        _ => Err(HubError::new(
            "invalid_account_security",
            "Les paramètres de sécurité du compte sont incomplets.",
        )),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn database_error(error: impl std::fmt::Display) -> HubError {
    HubError::new("database_error", format!("Erreur de stockage workspace : {error}"))
}

fn serialization_error(error: impl std::fmt::Display) -> HubError {
    HubError::new("serialization_error", format!("Données workspace invalides : {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;
    use serde_json::json;
    use std::path::PathBuf;

    fn store() -> (WorkspaceHubStore, PathBuf) {
        let root = std::env::temp_dir().join(format!("workspace-hub-{}", Uuid::new_v4()));
        let database = Database::open_at(&root).expect("isolated workspace database opens");
        let store = WorkspaceHubStore::from_database(database).expect("workspace bootstraps");
        (store, root)
    }

    fn create_account(store: &mut WorkspaceHubStore, handle: &str, pin: Option<&str>) -> AccountSummary {
        store
            .create_account(
                &json!({
                    "handle": handle,
                    "display_name": format!("Compte {handle}"),
                    "pin": pin,
                }),
                false,
            )
            .expect("account created")
    }

    #[test]
    fn default_workspace_bootstraps_idempotently_without_locking() {
        let (mut store, root) = store();
        let first = store.bootstrap_summary().expect("first summary");
        store.ensure_default_workspace().expect("second bootstrap");
        let second = store.bootstrap_summary().expect("second summary");
        assert_eq!(first.active_account.account_id, DEFAULT_ACCOUNT_ID);
        assert_eq!(first.active_channel.channel_id, DEFAULT_CHANNEL_ID);
        assert!(!first.locked);
        assert_eq!(first.account_count, second.account_count);
        assert_eq!(first.channel_count, second.channel_count);
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pin_hashing_uses_unique_salt_verifies_and_never_leaks_hash() {
        let (mut store, root) = store();
        let first = create_account(&mut store, "alice", Some("2468"));
        let second = create_account(&mut store, "bob", Some("2468"));
        let first_record = store.account_record(&first.account_id).expect("first record");
        let second_record = store.account_record(&second.account_id).expect("second record");
        assert_ne!(first_record.pin_salt, second_record.pin_salt);
        assert_ne!(first_record.pin_hash, second_record.pin_hash);
        assert!(auth::verify_secret(
            "2468",
            first_record.pin_salt.as_deref().unwrap(),
            first_record.pin_hash.as_deref().unwrap(),
        ));
        assert!(!auth::verify_secret(
            "wrong",
            first_record.pin_salt.as_deref().unwrap(),
            first_record.pin_hash.as_deref().unwrap(),
        ));
        let mut summary = serde_json::to_value(&first).expect("account summary serializes");
        let raw_json = serde_json::to_string(&summary).expect("account summary encodes");
        assert!(!raw_json.contains(first_record.pin_hash.as_deref().unwrap()));
        assert!(!raw_json.contains(first_record.pin_salt.as_deref().unwrap()));
        if let Some(obj) = summary.as_object_mut() {
            for forbidden in ["pin", "pinHash", "pin_hash", "pinSalt", "pin_salt"] {
                assert!(
                    obj.get(forbidden).is_none(),
                    "unexpected secret field {forbidden}"
                );
            }
            // A random hex UUID in `accountId` can legitimately contain "2468".
            obj.remove("accountId");
            obj.remove("account_id");
        }
        let redacted_json = serde_json::to_string(&summary).expect("redacted summary encodes");
        assert!(!redacted_json.contains("2468"));
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn lock_blocks_mutations_until_valid_unlock() {
        let (mut store, root) = store();
        let account = create_account(&mut store, "locked", Some("9876"));
        store.login_account(&account.account_id, Some("9876")).expect("login");
        store.lock_account().expect("lock");
        let create_result = store.create_channel(&json!({"unexpected":true}), false);
        assert_eq!(create_result.expect_err("locked create rejected").code, "account_locked");
        let channel_id = store.bootstrap_summary().expect("summary").active_channel.channel_id;
        let update_result = store.update_channel(&channel_id, &json!({"unexpected":true}));
        assert_eq!(update_result.expect_err("locked update rejected").code, "account_locked");
        let account_result = store.update_account(&account.account_id, &json!({"unexpected":true}));
        assert_eq!(account_result.expect_err("locked account update rejected").code, "account_locked");
        store.unlock_account(Some("9876")).expect("unlock");
        store.create_channel(&json!({"name":"Niche ouverte"}), false).expect("create after unlock");
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn channels_are_strictly_isolated_per_account_with_unique_slugs() {
        let (mut store, root) = store();
        let alice = create_account(&mut store, "alice", None);
        store.login_account(&alice.account_id, None).expect("alice login");
        let alice_channel = store
            .create_channel(&json!({"account_id":alice.account_id,"name":"Tech","slug":"tech"}), false)
            .expect("alice channel");
        let bob = create_account(&mut store, "bob", None);
        store.login_account(&bob.account_id, None).expect("bob login");
        let bob_channel = store
            .create_channel(&json!({"account_id":bob.account_id,"name":"Tech","slug":"tech"}), false)
            .expect("bob channel");
        assert_ne!(alice_channel.channel_id, bob_channel.channel_id);
        assert!(store.list_channels(Some(&alice.account_id), false).expect("alice channels").iter().any(|channel| channel.slug == "tech"));
        assert!(!store.list_channels(Some(&alice.account_id), false).expect("alice channels").iter().any(|channel| channel.channel_id == bob_channel.channel_id));
        store.login_account(&alice.account_id, None).expect("alice login");
        let duplicate = store.create_channel(&json!({"name":"Doublon","slug":"tech"}), false);
        assert_eq!(duplicate.expect_err("duplicate slug rejected").code, "slug_exists");
        let solo = create_account(&mut store, "solo", None);
        store.login_account(&solo.account_id, None).expect("solo login");
        let only_channel = store.bootstrap_summary().expect("summary").active_channel.channel_id;
        let archive = store.update_channel(&only_channel, &json!({"archived":true}));
        assert_eq!(archive.expect_err("last active channel protected").code, "last_channel");
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn channel_dna_persists_and_clamps_numeric_bounds() {
        let (mut store, root) = store();
        let channel = store
            .create_channel(
                &json!({
                    "name":"Documentaire",
                    "dna":{
                        "editorialPromise":"Angle clair",
                        "targetAudience":"Curieux",
                        "targetDurationSec":9000,
                        "targetCutIntervalSec":0.1,
                        "targetLufs":-40.0,
                        "defaultWorldId":"doc-paper",
                        "avoidRules":["Sans sources"],
                        "toneKeywords":["précis"]
                    }
                }),
                false,
            )
            .expect("channel created");
        let saved = store.channel_by_id(&channel.channel_id).expect("channel reload");
        assert_eq!(saved.dna.target_duration_sec, 7200);
        assert_eq!(saved.dna.target_cut_interval_sec, 0.5);
        assert_eq!(saved.dna.target_lufs, -24.0);
        assert_eq!(saved.dna.default_world_id.as_deref(), Some("doc-paper"));
        assert_eq!(saved.dna.avoid_rules, ["Sans sources"]);
        assert_eq!(saved.dna.tone_keywords, ["précis"]);
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn project_assignment_supports_production_and_benchmark_roles() {
        let (mut store, root) = store();
        store.database.connection.execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-1','Projet',1,1)",
            [],
        ).expect("fixture project inserted");
        let first = store.bootstrap_summary().expect("summary").active_channel;
        let second = store.create_channel(&json!({"name":"Benchmark"}), false).expect("channel created");
        let benchmark = store.assign_project("project-1", &first.channel_id, "benchmark").expect("benchmark assignment");
        assert_eq!(benchmark.role, "benchmark");
        let production = store.assign_project("project-1", &second.channel_id, "production").expect("production assignment");
        assert_eq!(production.role, "production");
        let map = store.bootstrap_summary().expect("summary").project_channel_map;
        assert_eq!(map["project-1"].channel_id, second.channel_id);
        assert_eq!(map["project-1"].role, "production");
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn workspace_request_payloads_validate_against_v1_schemas() {
        let account_schema: Value = serde_json::from_str(ACCOUNT_SCHEMA).expect("account schema parses");
        let channel_schema: Value = serde_json::from_str(CHANNEL_SCHEMA).expect("channel schema parses");
        let account_validator = jsonschema::validator_for(&account_schema).expect("account schema valid");
        let channel_validator = jsonschema::validator_for(&channel_schema).expect("channel schema valid");
        assert!(account_validator.is_valid(&json!({"handle":"niche","display_name":"Niche"})));
        assert!(channel_validator.is_valid(&json!({"name":"Niche","dna":{"targetDurationSec":600}})));
        assert!(!account_validator.is_valid(&json!({"handle":"niche","display_name":"Niche","unexpected":true})));
        assert!(!channel_validator.is_valid(&json!({"name":"Niche","unexpected":true})));
        assert!(validate_payload(&json!({"handle":"niche","display_name":"Niche"}), ACCOUNT_SCHEMA).is_ok());
        assert!(validate_payload(&json!({"name":"Niche","dna":{"targetDurationSec":600}}), CHANNEL_SCHEMA).is_ok());
        assert!(validate_payload(&json!({"handle":"niche","display_name":"Niche","unexpected":true}), ACCOUNT_SCHEMA).is_err());
        assert!(validate_payload(&json!({"name":"Niche","dna":{"unknown":true}}), CHANNEL_SCHEMA).is_err());
    }

    #[test]
    fn pin_update_and_clear_enforces_current_pin_only_for_pin_changes() {
        let (mut store, root) = store();
        let account = create_account(&mut store, "pin-editor", Some("2468"));
        store
            .login_account(&account.account_id, Some("2468"))
            .expect("unlocked session");
        let profile = store
            .update_account(
                &account.account_id,
                &json!({
                    "display_name": "Profil modifié",
                    "collab_preferences": {
                        "autonomyMode": "guided",
                        "preferredLanguage": "fr",
                        "decisionStyle": "concise",
                        "autoOpenReviewTimecode": false,
                        "agentDirectives": ["Rester concis"]
                    }
                }),
            )
            .expect("profile edit without current pin");
        assert_eq!(profile.display_name, "Profil modifié");
        assert_eq!(profile.collab_preferences.agent_directives, ["Rester concis"]);
        assert!(profile.has_pin);
        let pin_change = store.update_account(&account.account_id, &json!({"pin":"5678"}));
        assert_eq!(
            pin_change.expect_err("pin change requires current pin").code,
            "invalid_pin"
        );
        let pin_clear = store.update_account(&account.account_id, &json!({"pin":null}));
        assert_eq!(
            pin_clear.expect_err("pin clear requires current pin").code,
            "invalid_pin"
        );
        let cleared = store
            .update_account(&account.account_id, &json!({"pin":null,"current_pin":"2468"}))
            .expect("pin clear with current pin");
        assert!(!cleared.has_pin);
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }
}
