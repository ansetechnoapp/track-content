//! Baux de zone (`workspace.lease.*`) : modèle, matrice de conflits et erreurs.
//!
//! Un bail protège une zone d'édition (`timeline_all`, `timeline_track`, `script`,
//! `audio_voice_queue`, `visuals`, `render`, `cleanup`) pour un compte et un projet
//! donnés. Deux projets différents ne se bloquent jamais.

pub mod guard;
pub mod scoped;
pub mod snapshots;
pub mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_w2;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const DEFAULT_LEASE_TTL_MS: i64 = 20_000;
pub const MIN_LEASE_TTL_MS: i64 = 5_000;
pub const MAX_LEASE_TTL_MS: i64 = 120_000;
pub const HUMAN_UI_LEASE_TTL_MS: i64 = 5_000;
pub const RECOMMENDED_HEARTBEAT_MS: i64 = 5_000;
pub const STALE_FORCE_UNLOCK_GRACE_MS: i64 = 10_000;
pub const HUMAN_UI_OWNER_ID: &str = "human_ui";
pub const DEFAULT_ACCOUNT_ID: &str = "acc_default";

pub fn active_account_id() -> String {
    crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_account.account_id)
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_ACCOUNT_ID.to_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseScopeKind {
    TimelineAll,
    TimelineTrack,
    Script,
    AudioVoiceQueue,
    Visuals,
    Render,
    Cleanup,
}

impl LeaseScopeKind {
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::TimelineAll => "Timeline",
            Self::TimelineTrack => "Piste de timeline",
            Self::Script => "Script",
            Self::AudioVoiceQueue => "File audio",
            Self::Visuals => "Visuels",
            Self::Render => "Rendu",
            Self::Cleanup => "Nettoyage",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "timeline_all" => Some(Self::TimelineAll),
            "timeline_track" => Some(Self::TimelineTrack),
            "script" => Some(Self::Script),
            "audio_voice_queue" => Some(Self::AudioVoiceQueue),
            "visuals" => Some(Self::Visuals),
            "render" => Some(Self::Render),
            "cleanup" => Some(Self::Cleanup),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseOwnerKind {
    #[default]
    Agent,
    BackgroundJob,
    HumanUi,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseMode {
    #[default]
    Exclusive,
    SharedRead,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceLease {
    pub lease_id: String,
    pub account_id: String,
    pub project_id: String,
    pub scope_kind: LeaseScopeKind,
    #[serde(default = "star_resource")]
    pub resource_id: String,
    pub owner_kind: LeaseOwnerKind,
    pub owner_id: String,
    pub owner_label: String,
    pub owner_pid: Option<u32>,
    #[serde(default)]
    pub mode: LeaseMode,
    pub task_summary: String,
    pub progress_current: Option<u32>,
    pub progress_total: Option<u32>,
    pub cancel_requested: bool,
    pub cancel_requested_at_ms: Option<i64>,
    pub acquired_at_ms: i64,
    pub heartbeat_at_ms: i64,
    pub expires_at_ms: i64,
}

fn star_resource() -> String {
    "*".to_owned()
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LeaseAcquireRequest {
    #[serde(alias = "account_id")]
    pub account_id: Option<String>,
    #[serde(alias = "project_id")]
    pub project_id: String,
    #[serde(alias = "scope", alias = "scope_kind")]
    pub scope_kind: Option<LeaseScopeKind>,
    #[serde(alias = "resource_id")]
    pub resource_id: Option<String>,
    #[serde(alias = "owner_kind")]
    pub owner_kind: Option<LeaseOwnerKind>,
    #[serde(alias = "owner_id")]
    pub owner_id: String,
    #[serde(alias = "owner_label")]
    pub owner_label: String,
    #[serde(alias = "owner_pid")]
    pub owner_pid: Option<u32>,
    pub mode: Option<LeaseMode>,
    #[serde(alias = "task_summary")]
    pub task_summary: String,
    #[serde(alias = "ttl_ms")]
    pub ttl_ms: Option<i64>,
    #[serde(alias = "progress_current")]
    pub progress_current: Option<u32>,
    #[serde(alias = "progress_total")]
    pub progress_total: Option<u32>,
}

impl LeaseAcquireRequest {
    pub fn scope(&self) -> LeaseResult<LeaseScopeKind> {
        self.scope_kind.ok_or_else(|| {
            LeaseError::invalid_input(
                "scopeKind est requis (timeline_all, timeline_track, script, audio_voice_queue, visuals, render, cleanup).",
            )
        })
    }

    pub fn resource(&self) -> String {
        let resource = self.resource_id.as_deref().unwrap_or("*").trim();
        if resource.is_empty() {
            star_resource()
        } else {
            resource.to_owned()
        }
    }

    pub fn ttl(&self) -> i64 {
        clamp_ttl(self.ttl_ms, self.owner_kind.unwrap_or_default())
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LeaseControlRequest {
    #[serde(alias = "lease_id")]
    pub lease_id: String,
    #[serde(alias = "owner_id")]
    pub owner_id: Option<String>,
    #[serde(alias = "ttl_ms")]
    pub ttl_ms: Option<i64>,
    #[serde(alias = "task_summary")]
    pub task_summary: Option<String>,
    #[serde(alias = "progress_current")]
    pub progress_current: Option<u32>,
    #[serde(alias = "progress_total")]
    pub progress_total: Option<u32>,
    pub confirm: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaseCheckResult {
    pub writable: bool,
    pub blocking_lease: Option<ResourceLease>,
    pub retry_after_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseErrorKind {
    InvalidInput,
    NotFound,
    Forbidden,
    StoreError,
    LockedByUser,
    Locked,
}

impl LeaseErrorKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::NotFound => "lease_not_found",
            Self::Forbidden => "lease_forbidden",
            Self::StoreError => "lease_store_error",
            Self::LockedByUser => "LOCK_HELD_BY_USER",
            Self::Locked => "RESOURCE_LOCKED",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LeaseError {
    pub kind: LeaseErrorKind,
    pub code: &'static str,
    pub message: String,
    pub holder: Option<Box<ResourceLease>>,
    pub retry_after_ms: i64,
}

impl LeaseError {
    fn base(kind: LeaseErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            code: kind.code(),
            message: message.into(),
            holder: None,
            retry_after_ms: 0,
        }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::base(LeaseErrorKind::InvalidInput, message)
    }

    pub fn not_found(lease_id: &str) -> Self {
        Self::base(
            LeaseErrorKind::NotFound,
            format!("Bail introuvable : {lease_id}."),
        )
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::base(LeaseErrorKind::Forbidden, message)
    }

    pub fn store_error(error: impl std::fmt::Display) -> Self {
        Self::base(
            LeaseErrorKind::StoreError,
            format!("Erreur de stockage des baux : {error}"),
        )
    }

    pub fn locked_by_user(holder: ResourceLease, retry_after_ms: i64) -> Self {
        let mut error = Self::base(
            LeaseErrorKind::LockedByUser,
            format!("Zone tenue par l'utilisateur ({}) : réessaie dans {retry_after_ms} ms.", holder.owner_label),
        );
        error.holder = Some(Box::new(holder));
        error.retry_after_ms = retry_after_ms;
        error
    }

    pub fn locked(holder: ResourceLease, retry_after_ms: i64) -> Self {
        let mut error = Self::base(
            LeaseErrorKind::Locked,
            format!(
                "Zone {} déjà tenue par {} ({}).",
                holder.scope_kind.label_fr(),
                holder.owner_label,
                holder.task_summary
            ),
        );
        error.holder = Some(Box::new(holder));
        error.retry_after_ms = retry_after_ms;
        error
    }

    pub fn to_json(&self) -> Value {
        json!({
            "ok": false,
            "code": self.code,
            "kind": self.kind.code(),
            "message": self.message,
            "retryAfterMs": self.retry_after_ms,
            "holder": self.holder,
        })
    }
}

impl std::fmt::Display for LeaseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type LeaseResult<T> = Result<T, LeaseError>;

pub fn clamp_ttl(ttl_ms: Option<i64>, owner_kind: LeaseOwnerKind) -> i64 {
    let fallback = if owner_kind == LeaseOwnerKind::HumanUi {
        HUMAN_UI_LEASE_TTL_MS
    } else {
        DEFAULT_LEASE_TTL_MS
    };
    ttl_ms
        .unwrap_or(fallback)
        .clamp(MIN_LEASE_TTL_MS, MAX_LEASE_TTL_MS)
}

fn same_or_wildcard(left: &str, right: &str) -> bool {
    left == right || left == "*" || right == "*"
}

fn composition_prefix(resource_id: &str) -> &str {
    resource_id.split(':').next().unwrap_or(resource_id)
}

/// Recouvrement de deux portées, dans le même compte et le même projet.
pub fn scopes_overlap(
    existing_scope: LeaseScopeKind,
    existing_resource: &str,
    requested_scope: LeaseScopeKind,
    requested_resource: &str,
) -> bool {
    use LeaseScopeKind::*;
    match (existing_scope, requested_scope) {
        (TimelineAll, TimelineTrack) | (TimelineTrack, TimelineAll) => same_or_wildcard(
            composition_prefix(existing_resource),
            composition_prefix(requested_resource),
        ),
        (TimelineTrack, TimelineTrack) => {
            existing_resource == requested_resource
                || existing_resource == "*"
                || requested_resource == "*"
        }
        (Render, TimelineAll | TimelineTrack | Render) | (TimelineAll | TimelineTrack, Render) => {
            same_or_wildcard(
                composition_prefix(existing_resource),
                composition_prefix(requested_resource),
            )
        }
        (Cleanup, Cleanup) => true,
        (Cleanup, _) | (_, Cleanup) => {
            matches!(existing_scope, Render) || matches!(requested_scope, Render)
        }
        (first, second) if first == second => {
            same_or_wildcard(existing_resource, requested_resource)
        }
        _ => false,
    }
}

/// Matrice exacte de conflits ; l'isolation compte/projet est appliquée en premier.
pub fn leases_conflict(
    existing: &ResourceLease,
    req_account: &str,
    req_project: &str,
    req_scope: LeaseScopeKind,
    req_resource: &str,
    req_mode: LeaseMode,
    req_owner_id: &str,
) -> bool {
    if existing.account_id != req_account || existing.project_id != req_project {
        return false;
    }
    if existing.owner_id == req_owner_id {
        return false;
    }
    if existing.mode == LeaseMode::SharedRead && req_mode == LeaseMode::SharedRead {
        return false;
    }
    scopes_overlap(
        existing.scope_kind,
        &existing.resource_id,
        req_scope,
        req_resource,
    )
}
