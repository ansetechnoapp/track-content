use super::*;

impl WorkspaceHubStore {
    pub(super) fn list_channels_raw(
        &self,
        account_id: &str,
        include_archived: bool,
    ) -> HubResult<Vec<ChannelRecord>> {
        if !self.account_exists(account_id)? {
            return Err(HubError::new("account_not_found", "Compte introuvable."));
        }
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {CHANNEL_COLUMNS} FROM workspace_channels
                 WHERE account_id=?1 AND (?2=1 OR archived=0)
                 ORDER BY archived, is_default DESC, name COLLATE NOCASE, channel_id"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(params![account_id, i64::from(include_archived)], channel_from_row)
            .map_err(database_error)?;
        let mut channels = rows
            .map(|row| row.map_err(database_error))
            .collect::<HubResult<Vec<_>>>()?;
        self.forget_missing_sessions(&mut channels);
        let project_map = self.project_channel_map()?;
        for channel in &mut channels {
            channel.project_count = project_map
                .values()
                .filter(|binding| binding.channel_id == channel.channel_id)
                .count();
        }
        Ok(channels)
    }

    pub fn list_channels(
        &self,
        account_id: Option<&str>,
        include_archived: bool,
    ) -> HubResult<Vec<ChannelRecord>> {
        let account_id = match account_id {
            Some(id) if !id.trim().is_empty() => id.trim().to_owned(),
            _ => self.active_ids()?.0,
        };
        let mut channels = self.list_channels_raw(&account_id, include_archived)?;
        self.hydrate_niche_links(&account_id, &mut channels)?;
        Ok(channels)
    }

    pub fn create_channel(&mut self, payload: &Value, activate: bool) -> HubResult<ChannelRecord> {
        self.ensure_unlocked()?;
        let active_account = self.active_ids()?.0;
        validate_payload(payload, CHANNEL_SCHEMA)?;
        let request: ChannelCreateRequest = parse_payload(payload)?;
        let account_id = request
            .account_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(&active_account)
            .trim()
            .to_owned();
        if account_id != active_account {
            return Err(HubError::new(
                "account_not_active",
                "Connectez-vous au compte cible avant d’y créer une chaîne.",
            ));
        }
        let name = required_name(&request.name, "name")?;
        let slug = normalize_slug(request.slug.as_deref().unwrap_or(&name))?;
        self.ensure_slug_available(&account_id, &slug, None)?;
        let platform = normalize_platform(request.platform.as_deref().unwrap_or(YOUTUBE))?;
        let target_format = normalize_format(
            request
                .target_format
                .as_deref()
                .unwrap_or_else(|| default_format(platform)),
        )?;
        let cef_session_id = self.linkable_cef_session(request.cef_session_id)?;
        let external_channel_id =
            normalize_external_channel_id(platform, request.external_channel_id)?;
        let external_handle = normalize_external_handle(request.external_handle)?;
        let accent_color = normalize_color(
            request.accent_color.as_deref().unwrap_or_default(),
            DEFAULT_ACCENT_COLOR,
            "accent_color",
        )?;
        let mut dna = request.dna.unwrap_or_default();
        if payload.pointer("/dna/targetDurationSec").is_none() {
            dna.target_duration_sec = default_duration_sec(platform);
        }
        let dna = normalize_dna(dna)?;
        let dna_json = serde_json::to_string(&dna).map_err(serialization_error)?;
        let channel_id = format!("ch_{}", Uuid::new_v4().simple());
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO workspace_channels
                 (channel_id,account_id,slug,name,niche_topic,language,target_format,description,
                  accent_color,dna_json,is_default,archived,created_at_ms,updated_at_ms,
                  platform,cef_session_id,external_channel_id,external_handle)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,0,0,?11,?11,?12,?13,?14,?15)",
                params![
                    channel_id,
                    account_id,
                    slug,
                    name,
                    trim_optional(request.niche_topic),
                    nonempty_or(request.language, "fr"),
                    target_format,
                    trim_optional(request.description),
                    accent_color,
                    dna_json,
                    now,
                    platform,
                    cef_session_id,
                    external_channel_id,
                    external_handle
                ],
            )
            .map_err(database_error)?;
        if activate {
            self.write_setting(ACTIVE_CHANNEL_KEY, &channel_id)?;
        }
        self.channel_by_id(&channel_id)
    }

    pub fn activate_channel(&mut self, channel_id: &str) -> HubResult<Value> {
        self.ensure_unlocked()?;
        let account_id = self.active_ids()?.0;
        let resolved_id = match self.resolve_channel_or_niche(&account_id, channel_id, false) {
            Ok(record) => record.channel_id,
            Err(_) => {
                return Err(HubError::new(
                    "channel_not_available",
                    "La chaîne n’existe pas dans le compte actif ou elle est archivée.",
                ));
            }
        };
        self.write_setting(ACTIVE_CHANNEL_KEY, &resolved_id)?;
        self.status_json()
    }

    pub fn update_channel(&mut self, channel_id: &str, payload: &Value) -> HubResult<ChannelRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, CHANNEL_SCHEMA)?;
        let request: ChannelUpdateRequest = parse_payload(payload)?;
        let account_id = self.active_ids()?.0;
        let resolved = match self.resolve_channel_or_niche(&account_id, channel_id, true) {
            Ok(record) => record,
            Err(_) => {
                return Err(HubError::new(
                    "channel_not_available",
                    "La chaîne n’existe pas dans le compte actif.",
                ));
            }
        };
        let channel_id_owned = resolved.channel_id.clone();
        let channel_id = channel_id_owned.as_str();
        let mut channel = resolved;
        if let Some(name) = request.name {
            channel.name = required_name(&name, "name")?;
        }
        if let Some(slug) = request.slug {
            channel.slug = normalize_slug(&slug)?;
            self.ensure_slug_available(&account_id, &channel.slug, Some(channel_id))?;
        }
        if let Some(topic) = request.niche_topic {
            channel.niche_topic = topic.trim().to_owned();
        }
        if let Some(language) = request.language {
            channel.language = nonempty_or(Some(language), "fr");
        }
        if let Some(target_format) = request.target_format {
            channel.target_format = normalize_format(&target_format)?;
        }
        if let Some(description) = request.description {
            channel.description = description.trim().to_owned();
        }
        if let Some(color) = request.accent_color {
            channel.accent_color = normalize_color(&color, DEFAULT_ACCENT_COLOR, "accent_color")?;
        }
        if let Some(dna) = request.dna {
            channel.dna = normalize_dna(dna)?;
        }
        if let Some(platform) = request.platform {
            let platform = normalize_platform(&platform)?;
            if platform != channel.platform {
                channel.platform = platform.to_owned();
                channel.external_channel_id = None;
                channel.external_handle = None;
            }
        }
        if let Some(session_id) = request.cef_session_id {
            channel.cef_session_id = self.linkable_cef_session(session_id)?;
        }
        if let Some(external_id) = request.external_channel_id {
            channel.external_channel_id =
                normalize_external_channel_id(&channel.platform, external_id)?;
        }
        if let Some(handle) = request.external_handle {
            channel.external_handle = normalize_external_handle(handle)?;
        }
        if request.archived == Some(true) && !channel.archived {
            let active_count: i64 = self
                .database
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM workspace_channels WHERE account_id=?1 AND archived=0",
                    [&account_id],
                    |row| row.get(0),
                )
                .map_err(database_error)?;
            if active_count <= 1 {
                return Err(HubError::new(
                    "last_channel",
                    "Impossible d’archiver la dernière chaîne active du compte.",
                ));
            }
        }
        channel.archived = request.archived.unwrap_or(channel.archived);
        let dna_json = serde_json::to_string(&channel.dna).map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "UPDATE workspace_channels
                 SET slug=?1,name=?2,niche_topic=?3,language=?4,target_format=?5,
                     description=?6,accent_color=?7,dna_json=?8,archived=?9,updated_at_ms=?10,
                     platform=?13,cef_session_id=?14,external_channel_id=?15,external_handle=?16
                 WHERE channel_id=?11 AND account_id=?12",
                params![
                    channel.slug,
                    channel.name,
                    channel.niche_topic,
                    channel.language,
                    channel.target_format,
                    channel.description,
                    channel.accent_color,
                    dna_json,
                    i64::from(channel.archived),
                    now_ms(),
                    channel_id,
                    account_id,
                    channel.platform,
                    channel.cef_session_id,
                    channel.external_channel_id,
                    channel.external_handle
                ],
            )
            .map_err(database_error)?;
        if channel.archived && self.active_ids()?.1 == channel_id {
            let replacement = self.ensure_account_channel(&account_id)?;
            self.write_setting(ACTIVE_CHANNEL_KEY, &replacement)?;
        } else if channel.archived && channel.is_default {
            self.ensure_account_channel(&account_id)?;
        }
        if !channel.archived {
            self.sync_linked_niches_identity(&account_id, channel_id)?;
        }
        let mut channel = self.channel_by_id(channel_id)?;
        channel.project_count = self
            .project_channel_map()?
            .values()
            .filter(|binding| binding.channel_id == channel_id)
            .count();
        Ok(channel)
    }

    pub fn assign_project(
        &mut self,
        project_id: &str,
        channel_id: &str,
        role: &str,
    ) -> HubResult<ProjectChannelBinding> {
        self.ensure_unlocked()?;
        let project_id = project_id.trim();
        if project_id.is_empty() || !matches!(role, "production" | "benchmark") {
            return Err(HubError::new(
                "invalid_params",
                "Le projet et le rôle production ou benchmark sont requis.",
            ));
        }
        if !self.project_exists(project_id)? {
            return Err(HubError::new("project_not_found", "Projet introuvable."));
        }
        let (account_id, _) = self.active_ids()?;
        let resolved_id = match self.resolve_channel_or_niche(&account_id, channel_id, false) {
            Ok(record) => record.channel_id,
            Err(_) => {
                return Err(HubError::new(
                    "channel_not_available",
                    "La chaîne cible n’existe pas dans le compte actif ou elle est archivée.",
                ));
            }
        };
        let channel_id = resolved_id.as_str();
        self.database
            .connection
            .execute(
                "INSERT INTO workspace_channel_projects(project_id,channel_id,account_id,role,assigned_at_ms)
                 VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(project_id) DO UPDATE SET
                   channel_id=excluded.channel_id,account_id=excluded.account_id,
                   role=excluded.role,assigned_at_ms=excluded.assigned_at_ms",
                params![project_id, channel_id, account_id, role, now_ms()],
            )
            .map_err(database_error)?;
        Ok(ProjectChannelBinding {
            channel_id: channel_id.to_owned(),
            account_id,
            role: role.to_owned(),
        })
    }

    pub fn assign_project_to_active_channel(
        &mut self,
        project_id: &str,
        role: &str,
    ) -> HubResult<ProjectChannelBinding> {
        let channel_id = self.active_ids()?.1;
        self.assign_project(project_id, &channel_id, role)
    }
}
