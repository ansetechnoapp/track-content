//! Portée d'exécution explicite multi-chaînes (`ExecutionScope`).
//!
//! Permet aux workers autonomes du superviseur d'opérer sur un triplet
//! `(account_id, channel_id, project_id)` vérifié sans lire ni muter le curseur UI
//! global (`active_channel` / `active_project_id`), tout en préservant à 100 %
//! les gardes `project_scope_mismatch` / `channel_not_active` en mode UI humain.

use serde::{Deserialize, Serialize};

pub const ENV_EXECUTION_SCOPE: &str = "TC_EXECUTION_SCOPE";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionOrigin {
    #[default]
    HumanUi,
    AutonomousWorker,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionScope {
    pub account_id: String,
    pub channel_id: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub origin: ExecutionOrigin,
}

impl ExecutionScope {
    pub fn autonomous(
        account_id: impl Into<String>,
        channel_id: impl Into<String>,
        project_id: Option<String>,
    ) -> Self {
        Self {
            account_id: account_id.into(),
            channel_id: channel_id.into(),
            project_id,
            origin: ExecutionOrigin::AutonomousWorker,
        }
    }

    pub fn human(
        account_id: impl Into<String>,
        channel_id: impl Into<String>,
        project_id: Option<String>,
    ) -> Self {
        Self {
            account_id: account_id.into(),
            channel_id: channel_id.into(),
            project_id,
            origin: ExecutionOrigin::HumanUi,
        }
    }

    pub fn is_autonomous(&self) -> bool {
        self.origin == ExecutionOrigin::AutonomousWorker
    }

    pub fn validate(&self) -> Result<(), String> {
        let account = self.account_id.trim();
        let channel = self.channel_id.trim();
        if account.is_empty() || account.chars().count() > 128 {
            return Err("ExecutionScope.accountId invalide (1..=128 caractères requis).".to_owned());
        }
        if channel.is_empty() || channel.chars().count() > 128 {
            return Err("ExecutionScope.channelId invalide (1..=128 caractères requis).".to_owned());
        }
        if let Some(pid) = self.project_id.as_deref() {
            let trimmed = pid.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 128 {
                return Err("ExecutionScope.projectId invalide (1..=128 caractères).".to_owned());
            }
        }
        Ok(())
    }

    pub fn to_env_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|error| format!("Sérialisation TC_EXECUTION_SCOPE impossible : {error}"))
    }

    pub fn parse_json(raw: &str) -> Result<Self, String> {
        let parsed: Self = serde_json::from_str(raw.trim())
            .map_err(|error| format!("TC_EXECUTION_SCOPE illisible : {error}"))?;
        parsed.validate()?;
        Ok(parsed)
    }

    /// Lit `TC_EXECUTION_SCOPE` depuis l'environnement courant (retourne `None` si absent/vide).
    pub fn from_env() -> Result<Option<Self>, String> {
        let Ok(raw) = std::env::var(ENV_EXECUTION_SCOPE) else {
            return Ok(None);
        };
        if raw.trim().is_empty() {
            return Ok(None);
        }
        Self::parse_json(&raw).map(Some)
    }

    /// Retourne la portée explicite uniquement lorsqu'un worker autonome est actif.
    pub fn autonomous_from_env() -> Result<Option<Self>, String> {
        match Self::from_env()? {
            Some(scope) if scope.is_autonomous() => Ok(Some(scope)),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_autonomous_scope_json_and_validates() {
        let scope = ExecutionScope::autonomous("acc_1", "chn_tech", Some("proj_42".to_owned()));
        assert!(scope.is_autonomous());
        let encoded = scope.to_env_json().expect("encode");
        let decoded = ExecutionScope::parse_json(&encoded).expect("decode");
        assert_eq!(decoded, scope);
    }

    #[test]
    fn rejects_empty_account_or_channel() {
        let bad = ExecutionScope::autonomous("", "chn_1", None);
        assert!(bad.validate().is_err());
        let bad_ch = ExecutionScope::human("acc_1", "   ", None);
        assert!(bad_ch.validate().is_err());
    }
}
