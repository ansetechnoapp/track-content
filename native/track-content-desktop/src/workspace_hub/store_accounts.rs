use super::*;

impl WorkspaceHubStore {
    pub fn create_account(&mut self, payload: &Value, activate: bool) -> HubResult<AccountSummary> {
        self.ensure_unlocked()?;
        validate_payload(payload, ACCOUNT_SCHEMA)?;
        let request: AccountCreateRequest = parse_payload(payload)?;
        let handle = normalize_handle(&request.handle)?;
        let display_name = required_name(&request.display_name, "display_name")?;
        let email = normalize_email(request.email.as_deref().unwrap_or_default())?;
        let avatar_color = normalize_color(
            request.avatar_color.as_deref().unwrap_or_default(),
            DEFAULT_AVATAR_COLOR,
            "avatar_color",
        )?;
        let preferences = normalize_preferences(request.collab_preferences.unwrap_or_default())?;
        let (pin_salt, pin_hash) = match request.pin.as_deref().filter(|pin| !pin.is_empty()) {
            Some(pin) => {
                let salt = auth::new_salt();
                let hash = auth::hash_secret(pin, &salt)?;
                (Some(salt), Some(hash))
            }
            None => (None, None),
        };
        let exists: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM workspace_accounts WHERE handle=?1)",
                [&handle],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if exists {
            return Err(HubError::new("handle_exists", "Ce handle est déjà utilisé."));
        }
        let account_id = format!("acc_{}", Uuid::new_v4().simple());
        let preferences_json =
            serde_json::to_string(&preferences).map_err(serialization_error)?;
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO workspace_accounts
                 (account_id,handle,display_name,email,avatar_color,pin_salt,pin_hash,
                  collab_preferences_json,is_default,created_at_ms,updated_at_ms,last_login_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,0,?9,?9,?9)",
                params![
                    account_id,
                    handle,
                    display_name,
                    email,
                    avatar_color,
                    pin_salt,
                    pin_hash,
                    preferences_json,
                    now
                ],
            )
            .map_err(database_error)?;
        let channel_id = self.ensure_account_channel(&account_id)?;
        if activate {
            self.write_setting(ACTIVE_ACCOUNT_KEY, &account_id)?;
            self.write_setting(ACTIVE_CHANNEL_KEY, &channel_id)?;
            self.write_setting(LOCKED_KEY, "false")?;
        }
        self.account_by_id(&account_id)
    }

    pub fn login_account(&mut self, handle_or_id: &str, pin: Option<&str>) -> HubResult<Value> {
        let identifier = handle_or_id.trim();
        if identifier.is_empty() {
            return Err(HubError::new("invalid_params", "Le handle ou l’identifiant du compte est requis."));
        }
        let row = self
            .database
            .connection
            .query_row(
                "SELECT account_id,handle,display_name,email,avatar_color,pin_salt,pin_hash,
                        collab_preferences_json,is_default
                 FROM workspace_accounts WHERE account_id=?1 OR handle=?1 COLLATE NOCASE LIMIT 1",
                [identifier],
                account_record_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| HubError::new("account_not_found", "Compte introuvable."))?;
        verify_record_pin(&row, pin)?;
        let channel_id = self.ensure_account_channel(&row.summary.account_id)?;
        self.database
            .connection
            .execute(
                "UPDATE workspace_accounts SET last_login_at_ms=?1 WHERE account_id=?2",
                params![now_ms(), row.summary.account_id],
            )
            .map_err(database_error)?;
        self.write_setting(ACTIVE_ACCOUNT_KEY, &row.summary.account_id)?;
        self.write_setting(ACTIVE_CHANNEL_KEY, &channel_id)?;
        self.write_setting(LOCKED_KEY, "false")?;
        self.status_json()
    }

    pub fn update_account(&mut self, account_id: &str, payload: &Value) -> HubResult<AccountSummary> {
        self.ensure_unlocked()?;
        validate_payload(payload, ACCOUNT_SCHEMA)?;
        let request: AccountUpdateRequest = parse_payload(payload)?;
        let active_id = self.active_ids()?.0;
        if account_id != active_id {
            return Err(HubError::new(
                "account_not_active",
                "Connectez-vous au compte avant de modifier son profil.",
            ));
        }
        let mut current = self.account_record(account_id)?;
        let pin_field_present = payload.get("pin").is_some();
        let clearing_pin = payload.get("pin") == Some(&Value::Null);
        if current.summary.has_pin && pin_field_present {
            let current_pin = request.current_pin.as_deref().ok_or_else(|| {
                HubError::new("invalid_pin", "Le code PIN actuel est requis.")
            })?;
            verify_record_pin(&current, Some(current_pin))?;
        }

        if let Some(value) = request.display_name {
            current.summary.display_name = required_name(&value, "display_name")?;
        }
        if let Some(value) = request.email {
            current.summary.email = normalize_email(&value)?;
        }
        if let Some(value) = request.avatar_color {
            current.summary.avatar_color =
                normalize_color(&value, DEFAULT_AVATAR_COLOR, "avatar_color")?;
        }
        if let Some(preferences) = request.collab_preferences {
            current.summary.collab_preferences = normalize_preferences(preferences)?;
        }

        let mut pin_salt = current.pin_salt.clone();
        let mut pin_hash = current.pin_hash.clone();
        if clearing_pin {
            pin_salt = None;
            pin_hash = None;
        } else if let Some(pin) = request.pin {
            if pin.is_empty() {
                pin_salt = None;
                pin_hash = None;
            } else {
                let salt = auth::new_salt();
                pin_hash = Some(auth::hash_secret(&pin, &salt)?);
                pin_salt = Some(salt);
            }
        }
        let preferences_json = serde_json::to_string(&current.summary.collab_preferences)
            .map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "UPDATE workspace_accounts
                 SET display_name=?1,email=?2,avatar_color=?3,pin_salt=?4,pin_hash=?5,
                     collab_preferences_json=?6,updated_at_ms=?7
                 WHERE account_id=?8",
                params![
                    current.summary.display_name,
                    current.summary.email,
                    current.summary.avatar_color,
                    pin_salt,
                    pin_hash,
                    preferences_json,
                    now_ms(),
                    account_id
                ],
            )
            .map_err(database_error)?;
        if clearing_pin {
            self.write_setting(LOCKED_KEY, "false")?;
        }
        self.account_by_id(account_id)
    }

    pub fn lock_account(&mut self) -> HubResult<Value> {
        let account = self.account_by_id(&self.active_ids()?.0)?;
        if !account.has_pin {
            return Err(HubError::new(
                "pin_required",
                "Définissez d'abord un code PIN ou mot de passe pour verrouiller ce compte.",
            ));
        }
        self.write_setting(LOCKED_KEY, "true")?;
        self.status_json()
    }

    pub fn unlock_account(&mut self, pin: Option<&str>) -> HubResult<Value> {
        let account = self.account_record(&self.active_ids()?.0)?;
        verify_record_pin(&account, pin)?;
        self.write_setting(LOCKED_KEY, "false")?;
        self.status_json()
    }
}
