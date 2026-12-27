//! Relation N-vers-M entre Chaînes de publication et Niches éditoriales.
//!
//! Une même chaîne (YouTube ou TikTok, reliée à une session navigateur CEF) peut
//! exploiter plusieurs niches distinctes (`core`, `adjacent`, `experiment`), et
//! une même niche peut aussi alimenter plusieurs chaînes (ex. YouTube long + TikTok court).
//! La hiérarchie reste un graphe orienté strict à 2 niveaux (Chaîne -> Niches) :
//! ni auto-liaison, ni niche imbriquée dans une autre niche.

use super::super::{
    ChannelNicheBinding, ChannelNicheLinkRecord, ChannelParentBinding, NICHE_LINK_ROLES,
};
use super::*;
use rusqlite::Connection;
use serde_json::json;
use std::collections::HashMap;

const CHANNEL_NICHES_SCHEMA: &str =
    include_str!("../../schemas/workspace-channel-niches-request.v1.schema.json");

pub(super) fn ensure_niche_links_schema(connection: &Connection) -> HubResult<()> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS workspace_channel_niches (
                channel_id TEXT NOT NULL,
                niche_id TEXT NOT NULL,
                account_id TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'core',
                share_pct INTEGER NOT NULL DEFAULT 0,
                is_primary INTEGER NOT NULL DEFAULT 0,
                position INTEGER NOT NULL DEFAULT 0,
                notes TEXT NOT NULL DEFAULT '',
                linked_at_ms INTEGER NOT NULL,
                PRIMARY KEY (channel_id, niche_id)
            );
            CREATE INDEX IF NOT EXISTS idx_workspace_channel_niches_account
                ON workspace_channel_niches(account_id, channel_id, position ASC);
            CREATE INDEX IF NOT EXISTS idx_workspace_channel_niches_niche
                ON workspace_channel_niches(account_id, niche_id);",
        )
        .map_err(database_error)
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct SetChannelNichesRequest {
    #[serde(alias = "syncIdentity")]
    sync_identity: Option<bool>,
    niches: Vec<NicheLinkEntryRequest>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct NicheLinkEntryRequest {
    niche: Option<String>,
    #[serde(alias = "nicheId")]
    niche_id: Option<String>,
    role: Option<String>,
    #[serde(alias = "sharePct")]
    share_pct: Option<u32>,
    #[serde(alias = "isPrimary")]
    is_primary: Option<bool>,
    notes: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NicheLinkInput {
    pub niche_ref: String,
    pub role: Option<String>,
    pub share_pct: Option<u32>,
    pub is_primary: Option<bool>,
    pub notes: Option<String>,
}

fn normalize_niche_role(raw: Option<&str>) -> HubResult<String> {
    let role = raw.unwrap_or("core").trim().to_ascii_lowercase();
    let role = if role.is_empty() { "core".to_owned() } else { role };
    if !NICHE_LINK_ROLES.contains(&role.as_str()) {
        return Err(HubError::new(
            "invalid_niche_role",
            "Le rôle de la niche doit être core, adjacent ou experiment.",
        ));
    }
    Ok(role)
}

fn normalize_share_pct(raw: Option<u32>) -> HubResult<u32> {
    let pct = raw.unwrap_or(0);
    if pct > 100 {
        return Err(HubError::new(
            "invalid_share_pct",
            "La part éditoriale (share_pct) doit être comprise entre 0 et 100.",
        ));
    }
    Ok(pct)
}

fn normalize_link_notes(raw: Option<&str>) -> HubResult<String> {
    let notes = raw.unwrap_or_default().trim().to_owned();
    if notes.chars().count() > 500 {
        return Err(HubError::new(
            "invalid_notes",
            "Les notes de liaison d'une niche sont limitées à 500 caractères.",
        ));
    }
    Ok(notes)
}

impl WorkspaceHubStore {
    /// Résout une chaîne ou une niche par son `channel_id`, son `slug`, son `@handle`
    /// ou son `external_channel_id` dans le compte indiqué.
    pub fn resolve_channel_or_niche(
        &self,
        account_id: &str,
        reference: &str,
        include_archived: bool,
    ) -> HubResult<ChannelRecord> {
        let needle = reference.trim();
        if needle.is_empty() {
            return Err(HubError::new(
                "invalid_params",
                "L’identifiant ou le slug de la chaîne/niche est requis.",
            ));
        }
        let handle_candidate = format!("@{}", needle.trim_start_matches('@'));
        let channel_id: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT channel_id FROM workspace_channels
                 WHERE account_id=?1
                   AND (?2=1 OR archived=0)
                   AND (
                        channel_id=?3
                     OR slug=?3 COLLATE NOCASE
                     OR external_channel_id=?3
                     OR external_handle=?4 COLLATE NOCASE
                   )
                 ORDER BY CASE
                     WHEN channel_id=?3 THEN 0
                     WHEN slug=?3 COLLATE NOCASE THEN 1
                     WHEN external_channel_id=?3 THEN 2
                     ELSE 3
                 END
                 LIMIT 1",
                params![
                    account_id,
                    i64::from(include_archived),
                    needle,
                    handle_candidate
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        match channel_id {
            Some(id) => self.channel_by_id(&id),
            None => Err(HubError::new(
                "channel_not_found",
                format!("Aucune chaîne ou niche active ne correspond à « {needle} »."),
            )),
        }
    }

    pub(super) fn list_account_niche_links(
        &self,
        account_id: &str,
    ) -> HubResult<Vec<ChannelNicheLinkRecord>> {
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT l.channel_id, l.niche_id, l.account_id, l.role, l.share_pct,
                        l.is_primary, l.position, l.notes, l.linked_at_ms
                 FROM workspace_channel_niches l
                 JOIN workspace_channels c ON c.channel_id = l.channel_id AND c.account_id = l.account_id
                 JOIN workspace_channels n ON n.channel_id = l.niche_id AND n.account_id = l.account_id
                 WHERE l.account_id = ?1 AND c.archived = 0 AND n.archived = 0
                 ORDER BY l.channel_id, l.is_primary DESC, l.position ASC, l.linked_at_ms ASC",
            )
            .map_err(database_error)?;
        let rows = statement
            .query_map([account_id], |row| {
                Ok(ChannelNicheLinkRecord {
                    channel_id: row.get(0)?,
                    niche_id: row.get(1)?,
                    account_id: row.get(2)?,
                    role: row.get(3)?,
                    share_pct: u32::try_from(row.get::<_, i64>(4)?.max(0)).unwrap_or(0),
                    is_primary: row.get::<_, i64>(5)? != 0,
                    position: u32::try_from(row.get::<_, i64>(6)?.max(0)).unwrap_or(0),
                    notes: row.get(7)?,
                    linked_at_ms: row.get(8)?,
                })
            })
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error)).collect()
    }

    /// Hydrate `linked_niches` et `parent_channels` sur une liste de chaînes/niches
    /// déjà chargées, et fait hériter la session navigateur / identité publique de
    /// la chaîne parente principale lorsqu'une niche n'a pas de liaison propre.
    pub(super) fn hydrate_niche_links(
        &self,
        account_id: &str,
        channels: &mut [ChannelRecord],
    ) -> HubResult<Vec<ChannelNicheLinkRecord>> {
        let links = self.list_account_niche_links(account_id)?;
        if links.is_empty() || channels.is_empty() {
            return Ok(links);
        }
        let snapshot: HashMap<String, ChannelRecord> = channels
            .iter()
            .map(|channel| (channel.channel_id.clone(), channel.clone()))
            .collect();

        for channel in channels.iter_mut() {
            channel.linked_niches = links
                .iter()
                .filter(|link| link.channel_id == channel.channel_id)
                .filter_map(|link| {
                    let niche = snapshot.get(&link.niche_id)?;
                    Some(ChannelNicheBinding {
                        niche_id: niche.channel_id.clone(),
                        niche_slug: niche.slug.clone(),
                        niche_name: niche.name.clone(),
                        niche_topic: niche.niche_topic.clone(),
                        accent_color: niche.accent_color.clone(),
                        role: link.role.clone(),
                        share_pct: link.share_pct,
                        is_primary: link.is_primary,
                        position: link.position,
                        notes: link.notes.clone(),
                        project_count: niche.project_count,
                    })
                })
                .collect();

            channel.parent_channels = links
                .iter()
                .filter(|link| link.niche_id == channel.channel_id)
                .filter_map(|link| {
                    let parent = snapshot.get(&link.channel_id)?;
                    Some(ChannelParentBinding {
                        channel_id: parent.channel_id.clone(),
                        channel_slug: parent.slug.clone(),
                        channel_name: parent.name.clone(),
                        platform: parent.platform.clone(),
                        cef_session_id: parent.cef_session_id.clone(),
                        external_channel_id: parent.external_channel_id.clone(),
                        external_handle: parent.external_handle.clone(),
                        role: link.role.clone(),
                        share_pct: link.share_pct,
                        is_primary: link.is_primary,
                    })
                })
                .collect();

            if let Some(primary_parent) = channel
                .parent_channels
                .iter()
                .find(|parent| parent.is_primary)
                .or_else(|| channel.parent_channels.first())
            {
                if channel.cef_session_id.is_none() {
                    channel.cef_session_id = primary_parent.cef_session_id.clone();
                }
                if channel.external_channel_id.is_none()
                    && channel.platform == primary_parent.platform
                {
                    channel.external_channel_id = primary_parent.external_channel_id.clone();
                }
                if channel.external_handle.is_none() && channel.platform == primary_parent.platform
                {
                    channel.external_handle = primary_parent.external_handle.clone();
                }
            }
        }
        Ok(links)
    }

    pub(super) fn hydrate_single_channel(&self, channel: &mut ChannelRecord) -> HubResult<()> {
        let mut all = self.list_channels_raw(&channel.account_id, true)?;
        self.hydrate_niche_links(&channel.account_id, &mut all)?;
        if let Some(enriched) = all
            .into_iter()
            .find(|item| item.channel_id == channel.channel_id)
        {
            *channel = enriched;
        }
        Ok(())
    }

    fn ensure_valid_hierarchy(
        &self,
        account_id: &str,
        channel_id: &str,
        niche_id: &str,
    ) -> HubResult<()> {
        if channel_id == niche_id {
            return Err(HubError::new(
                "cannot_link_self",
                "Une chaîne ne peut pas être reliée à elle-même comme niche.",
            ));
        }
        let parent_is_child: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workspace_channel_niches
                    WHERE account_id=?1 AND niche_id=?2
                )",
                params![account_id, channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if parent_is_child {
            return Err(HubError::new(
                "nested_niche_forbidden",
                "Cette entrée est déjà reliée comme niche d’une chaîne; rattachez la nouvelle niche directement à la chaîne parente.",
            ));
        }
        let child_is_parent: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workspace_channel_niches
                    WHERE account_id=?1 AND channel_id=?2
                )",
                params![account_id, niche_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if child_is_parent {
            return Err(HubError::new(
                "channel_cannot_be_niche",
                "Cette entrée exploite déjà plusieurs niches en tant que chaîne; elle ne peut pas devenir sous-niche d’une autre chaîne.",
            ));
        }
        Ok(())
    }

    /// Propage la plateforme, la session navigateur et l’identité publique d’une
    /// chaîne vers ses niches liées (lorsque cette chaîne est leur parent principal
    /// ou unique).
    pub(super) fn sync_linked_niches_identity(
        &mut self,
        account_id: &str,
        channel_id: &str,
    ) -> HubResult<()> {
        let parent: Option<(String, Option<String>, Option<String>, Option<String>)> = self
            .database
            .connection
            .query_row(
                "SELECT platform, cef_session_id, external_channel_id, external_handle
                 FROM workspace_channels WHERE account_id=?1 AND channel_id=?2",
                params![account_id, channel_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(database_error)?;
        let Some((platform, cef_session_id, external_channel_id, external_handle)) = parent else {
            return Ok(());
        };
        if cef_session_id.is_none()
            && external_channel_id.is_none()
            && external_handle.is_none()
        {
            return Ok(());
        }
        let niche_ids: Vec<String> = {
            let mut stmt = self
                .database
                .connection
                .prepare(
                    "SELECT niche_id FROM workspace_channel_niches
                     WHERE account_id=?1 AND channel_id=?2",
                )
                .map_err(database_error)?;
            let rows = stmt
                .query_map(params![account_id, channel_id], |row| row.get(0))
                .map_err(database_error)?;
            rows.map(|r| r.map_err(database_error))
                .collect::<HubResult<Vec<_>>>()?
        };
        let now = now_ms();
        for niche_id in niche_ids {
            let first_parent: Option<String> = self
                .database
                .connection
                .query_row(
                    "SELECT channel_id FROM workspace_channel_niches
                     WHERE account_id=?1 AND niche_id=?2
                     ORDER BY is_primary DESC, linked_at_ms ASC LIMIT 1",
                    params![account_id, niche_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(database_error)?;
            if first_parent.as_deref() != Some(channel_id) {
                continue;
            }
            self.database
                .connection
                .execute(
                    "UPDATE workspace_channels
                     SET platform=?1,
                         cef_session_id=COALESCE(?2, cef_session_id),
                         external_channel_id=COALESCE(?3, external_channel_id),
                         external_handle=COALESCE(?4, external_handle),
                         updated_at_ms=?5
                     WHERE account_id=?6 AND channel_id=?7",
                    params![
                        platform,
                        cef_session_id,
                        external_channel_id,
                        external_handle,
                        now,
                        account_id,
                        niche_id
                    ],
                )
                .map_err(database_error)?;
        }
        Ok(())
    }

    pub fn link_niche(
        &mut self,
        channel_ref: &str,
        input: NicheLinkInput,
        sync_identity: bool,
    ) -> HubResult<ChannelRecord> {
        self.ensure_unlocked()?;
        let account_id = self.active_ids()?.0;
        let channel = self.resolve_channel_or_niche(&account_id, channel_ref, false)?;
        let niche = self.resolve_channel_or_niche(&account_id, &input.niche_ref, false)?;
        self.ensure_valid_hierarchy(&account_id, &channel.channel_id, &niche.channel_id)?;

        let role = normalize_niche_role(input.role.as_deref())?;
        let share_pct = normalize_share_pct(input.share_pct)?;
        let notes = normalize_link_notes(input.notes.as_deref())?;

        let existing_count: i64 = self
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM workspace_channel_niches
                 WHERE account_id=?1 AND channel_id=?2 AND niche_id<>?3",
                params![account_id, channel.channel_id, niche.channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        let existing_position: Option<i64> = self
            .database
            .connection
            .query_row(
                "SELECT position FROM workspace_channel_niches
                 WHERE account_id=?1 AND channel_id=?2 AND niche_id=?3",
                params![account_id, channel.channel_id, niche.channel_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        let position = existing_position.unwrap_or(existing_count);
        let make_primary = input.is_primary.unwrap_or(existing_count == 0);
        if make_primary {
            self.database
                .connection
                .execute(
                    "UPDATE workspace_channel_niches SET is_primary=0
                     WHERE account_id=?1 AND channel_id=?2",
                    params![account_id, channel.channel_id],
                )
                .map_err(database_error)?;
        }
        self.database
            .connection
            .execute(
                "INSERT INTO workspace_channel_niches
                 (channel_id, niche_id, account_id, role, share_pct, is_primary, position, notes, linked_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(channel_id, niche_id) DO UPDATE SET
                   role=excluded.role,
                   share_pct=excluded.share_pct,
                   is_primary=CASE
                       WHEN ?10=1 THEN excluded.is_primary
                       ELSE workspace_channel_niches.is_primary
                   END,
                   notes=excluded.notes",
                params![
                    channel.channel_id,
                    niche.channel_id,
                    account_id,
                    role,
                    i64::from(share_pct),
                    i64::from(make_primary),
                    position,
                    notes,
                    now_ms(),
                    i64::from(input.is_primary.is_some() || existing_count == 0),
                ],
            )
            .map_err(database_error)?;

        if sync_identity {
            self.sync_linked_niches_identity(&account_id, &channel.channel_id)?;
        }
        self.channel_by_id(&channel.channel_id)
    }

    pub fn unlink_niche(&mut self, channel_ref: &str, niche_ref: &str) -> HubResult<ChannelRecord> {
        self.ensure_unlocked()?;
        let account_id = self.active_ids()?.0;
        let channel = self.resolve_channel_or_niche(&account_id, channel_ref, true)?;
        let niche = self.resolve_channel_or_niche(&account_id, niche_ref, true)?;
        self.database
            .connection
            .execute(
                "DELETE FROM workspace_channel_niches
                 WHERE account_id=?1 AND channel_id=?2 AND niche_id=?3",
                params![account_id, channel.channel_id, niche.channel_id],
            )
            .map_err(database_error)?;
        let has_primary: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM workspace_channel_niches
                    WHERE account_id=?1 AND channel_id=?2 AND is_primary=1
                )",
                params![account_id, channel.channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if !has_primary {
            let next_primary: Option<String> = self
                .database
                .connection
                .query_row(
                    "SELECT niche_id FROM workspace_channel_niches
                     WHERE account_id=?1 AND channel_id=?2
                     ORDER BY position ASC, linked_at_ms ASC LIMIT 1",
                    params![account_id, channel.channel_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(database_error)?;
            if let Some(niche_id) = next_primary {
                self.database
                    .connection
                    .execute(
                        "UPDATE workspace_channel_niches SET is_primary=1
                         WHERE account_id=?1 AND channel_id=?2 AND niche_id=?3",
                        params![account_id, channel.channel_id, niche_id],
                    )
                    .map_err(database_error)?;
            }
        }
        self.channel_by_id(&channel.channel_id)
    }

    pub fn set_channel_niches(
        &mut self,
        channel_ref: &str,
        payload: &Value,
    ) -> HubResult<ChannelRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, CHANNEL_NICHES_SCHEMA)?;
        if payload.get("syncIdentity").is_some() && payload.get("sync_identity").is_some() {
            return Err(HubError::new(
                "invalid_request",
                "Ne combinez pas syncIdentity et sync_identity.",
            ));
        }
        let request: SetChannelNichesRequest = parse_payload(payload)?;
        let sync_identity = request.sync_identity.unwrap_or(true);
        let account_id = self.active_ids()?.0;
        let channel = self.resolve_channel_or_niche(&account_id, channel_ref, false)?;

        let mut prepared = Vec::with_capacity(request.niches.len());
        let mut seen = HashSet::new();
        let mut explicit_primary_index: Option<usize> = None;
        for (index, entry) in request.niches.iter().enumerate() {
            let raw_ref = entry
                .niche
                .as_deref()
                .or(entry.niche_id.as_deref())
                .unwrap_or("");
            let niche = self.resolve_channel_or_niche(&account_id, raw_ref, false)?;
            if !seen.insert(niche.channel_id.clone()) {
                return Err(HubError::new(
                    "duplicate_niche",
                    format!("La niche « {} » apparaît plusieurs fois dans la liste.", niche.name),
                ));
            }
            self.ensure_valid_hierarchy(&account_id, &channel.channel_id, &niche.channel_id)?;
            let role = normalize_niche_role(entry.role.as_deref())?;
            let share_pct = normalize_share_pct(entry.share_pct)?;
            let notes = normalize_link_notes(entry.notes.as_deref())?;
            if entry.is_primary == Some(true) && explicit_primary_index.is_none() {
                explicit_primary_index = Some(index);
            }
            prepared.push((niche.channel_id, role, share_pct, notes));
        }
        let primary_index = explicit_primary_index.unwrap_or(0);
        let total_share: u32 = prepared.iter().map(|(_, _, share, _)| *share).sum();
        if total_share > 100 {
            return Err(HubError::new(
                "invalid_share_pct",
                format!(
                    "La somme des parts éditoriales des niches ({total_share} %) dépasse 100 %."
                ),
            ));
        }

        let tx = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(database_error)?;
        tx.execute(
            "DELETE FROM workspace_channel_niches WHERE account_id=?1 AND channel_id=?2",
            params![account_id, channel.channel_id],
        )
        .map_err(database_error)?;
        let now = now_ms();
        for (index, (niche_id, role, share_pct, notes)) in prepared.into_iter().enumerate() {
            tx.execute(
                "INSERT INTO workspace_channel_niches
                 (channel_id, niche_id, account_id, role, share_pct, is_primary, position, notes, linked_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    channel.channel_id,
                    niche_id,
                    account_id,
                    role,
                    i64::from(share_pct),
                    i64::from(index == primary_index),
                    i64::try_from(index).unwrap_or(0),
                    notes,
                    now
                ],
            )
            .map_err(database_error)?;
        }
        tx.commit().map_err(database_error)?;

        if sync_identity {
            self.sync_linked_niches_identity(&account_id, &channel.channel_id)?;
        }
        self.channel_by_id(&channel.channel_id)
    }

    pub fn list_channel_niches(&self, channel_ref: Option<&str>) -> HubResult<Value> {
        let account_id = self.active_ids()?.0;
        if let Some(reference) = channel_ref.map(str::trim).filter(|s| !s.is_empty()) {
            let channel = self.resolve_channel_or_niche(&account_id, reference, false)?;
            let total_share_pct: u32 = channel.linked_niches.iter().map(|n| n.share_pct).sum();
            return Ok(json!({
                "accountId": account_id,
                "channelId": channel.channel_id,
                "channelSlug": channel.slug,
                "channelName": channel.name,
                "platform": channel.platform,
                "cefSessionId": channel.cef_session_id,
                "externalChannelId": channel.external_channel_id,
                "externalHandle": channel.external_handle,
                "nicheCount": channel.linked_niches.len(),
                "totalSharePct": total_share_pct,
                "niches": channel.linked_niches,
                "parentChannels": channel.parent_channels,
            }));
        }

        let channels = self.list_channels(Some(&account_id), false)?;
        let links = self.list_account_niche_links(&account_id)?;
        let publication_channels: Vec<Value> = channels
            .iter()
            .filter(|c| {
                !c.linked_niches.is_empty()
                    || (c.parent_channels.is_empty()
                        && (c.cef_session_id.is_some()
                            || c.external_channel_id.is_some()
                            || c.external_handle.is_some()))
            })
            .map(|c| {
                json!({
                    "channelId": c.channel_id,
                    "slug": c.slug,
                    "name": c.name,
                    "platform": c.platform,
                    "cefSessionId": c.cef_session_id,
                    "externalChannelId": c.external_channel_id,
                    "externalHandle": c.external_handle,
                    "nicheCount": c.linked_niches.len(),
                    "niches": c.linked_niches,
                })
            })
            .collect();
        let unlinked_niches: Vec<Value> = channels
            .iter()
            .filter(|c| c.parent_channels.is_empty() && c.linked_niches.is_empty() && !c.is_default)
            .map(|n| {
                json!({
                    "nicheId": n.channel_id,
                    "slug": n.slug,
                    "name": n.name,
                    "nicheTopic": n.niche_topic,
                    "projectCount": n.project_count,
                })
            })
            .collect();
        Ok(json!({
            "accountId": account_id,
            "publicationChannels": publication_channels,
            "unlinkedNiches": unlinked_niches,
            "linksCount": links.len(),
            "links": links,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const SESS_A: &str = "11111111-1111-1111-1111-111111111111";
    const SESS_B: &str = "22222222-2222-2222-2222-222222222222";

    fn open_store() -> (WorkspaceHubStore, PathBuf) {
        let root = std::env::temp_dir().join(format!("workspace-niche-links-{}", Uuid::new_v4()));
        let database = Database::open_at(&root).expect("isolated db");
        let mut store = WorkspaceHubStore::from_database(database).expect("store opens");
        store.known_sessions = || {
            Some(
                [MAIN_CEF_SESSION, SESS_A, SESS_B]
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
            )
        };
        (store, root)
    }

    #[test]
    fn channel_can_exploit_multiple_niches_and_propagate_session_identity() {
        let (mut store, root) = open_store();
        let yt_channel = store
            .create_channel(
                &json!({
                    "name": "drop tech",
                    "slug": "drop-tech",
                    "platform": "youtube",
                    "cefSessionId": SESS_A,
                    "externalChannelId": "UC6mnUxFMzex-m76vmT9GzSw",
                    "externalHandle": "@droptech9921"
                }),
                false,
            )
            .expect("create channel");
        let n1 = store
            .create_channel(
                &json!({ "name": "BenchLab IA", "slug": "benchlab-ia", "nicheTopic": "Outils IA" }),
                false,
            )
            .expect("n1");
        let n2 = store
            .create_channel(
                &json!({ "name": "Cyber Enquêtes", "slug": "cyber-enquetes", "nicheTopic": "Cyber" }),
                false,
            )
            .expect("n2");

        // Link by slug and @handle!
        let updated = store
            .link_niche(
                "@droptech9921",
                NicheLinkInput {
                    niche_ref: "benchlab-ia".into(),
                    role: Some("core".into()),
                    share_pct: Some(70),
                    is_primary: Some(true),
                    notes: Some("Pilier principal".into()),
                },
                true,
            )
            .expect("link n1");
        assert_eq!(updated.linked_niches.len(), 1);
        assert!(updated.linked_niches[0].is_primary);

        let updated = store
            .link_niche(
                "drop-tech",
                NicheLinkInput {
                    niche_ref: n2.channel_id.clone(),
                    role: Some("adjacent".into()),
                    share_pct: Some(30),
                    is_primary: None,
                    notes: None,
                },
                true,
            )
            .expect("link n2");
        assert_eq!(updated.linked_niches.len(), 2);
        assert_eq!(updated.linked_niches[0].niche_slug, "benchlab-ia");
        assert_eq!(updated.linked_niches[1].niche_slug, "cyber-enquetes");

        // Both niches inherited the CEF session and external identity of drop tech
        let reloaded_n1 = store
            .resolve_channel_or_niche(&yt_channel.account_id, "benchlab-ia", false)
            .expect("n1");
        assert_eq!(reloaded_n1.channel_id, n1.channel_id);
        assert_eq!(reloaded_n1.cef_session_id.as_deref(), Some(SESS_A));
        assert_eq!(
            reloaded_n1.external_channel_id.as_deref(),
            Some("UC6mnUxFMzex-m76vmT9GzSw")
        );
        assert_eq!(reloaded_n1.external_handle.as_deref(), Some("@droptech9921"));
        assert_eq!(reloaded_n1.parent_channels.len(), 1);
        assert_eq!(reloaded_n1.parent_channels[0].channel_slug, "drop-tech");

        // Updating parent session propagates to linked niches
        store
            .update_channel(&yt_channel.channel_id, &json!({ "cefSessionId": SESS_B }))
            .expect("update parent session");
        let reloaded_n2 = store
            .resolve_channel_or_niche(&yt_channel.account_id, "cyber-enquetes", false)
            .expect("n2");
        assert_eq!(reloaded_n2.cef_session_id.as_deref(), Some(SESS_B));

        // Hierarchy guards: cannot link self, cannot nest niche under niche
        assert_eq!(
            store
                .link_niche(
                    "drop-tech",
                    NicheLinkInput {
                        niche_ref: "drop-tech".into(),
                        role: None,
                        share_pct: None,
                        is_primary: None,
                        notes: None,
                    },
                    false,
                )
                .expect_err("self link rejected")
                .code,
            "cannot_link_self"
        );
        let n3 = store
            .create_channel(&json!({ "name": "Sous-niche", "slug": "sous-niche" }), false)
            .expect("n3");
        assert_eq!(
            store
                .link_niche(
                    "benchlab-ia",
                    NicheLinkInput {
                        niche_ref: n3.channel_id,
                        role: None,
                        share_pct: None,
                        is_primary: None,
                        notes: None,
                    },
                    false,
                )
                .expect_err("nested niche rejected")
                .code,
            "nested_niche_forbidden"
        );

        // Atomic set_channel_niches and unlink
        let batch = store
            .set_channel_niches(
                "drop-tech",
                &json!({
                    "niches": [
                        { "niche": "cyber-enquetes", "role": "core", "sharePct": 60, "isPrimary": true },
                        { "niche": "benchlab-ia", "role": "adjacent", "sharePct": 40 }
                    ]
                }),
            )
            .expect("set_channel_niches");
        assert_eq!(batch.linked_niches.len(), 2);
        assert_eq!(batch.linked_niches[0].niche_slug, "cyber-enquetes");
        assert!(batch.linked_niches[0].is_primary);

        let after_unlink = store
            .unlink_niche("drop-tech", "cyber-enquetes")
            .expect("unlink primary promotes remaining");
        assert_eq!(after_unlink.linked_niches.len(), 1);
        assert_eq!(after_unlink.linked_niches[0].niche_slug, "benchlab-ia");
        assert!(after_unlink.linked_niches[0].is_primary);

        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }
}
