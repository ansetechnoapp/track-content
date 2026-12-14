//! Bail de zone RAII : acquisition, heartbeat périodique et libération automatique.
//!
//! Un job long (export, file vocale, nettoyage) ou une commande CLI d'écriture
//! prend un bail avant de muter, puis le libère à la sortie de portée. Si un
//! agent externe tenait déjà exactement ce bail (`TC_AGENT_OWNER_ID`), le garde
//! ne le libère pas : il ne possède pas le bail parent.

use super::store::WorkspaceLeaseStore;
use super::{LeaseAcquireRequest, LeaseControlRequest, LeaseError, LeaseResult, ResourceLease};
use crate::ui_bridge::protocol::PushEvent;
use crate::ui_bridge::ws::EventHub;
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Identité de l'agent d'écriture, surchargeable par l'agent externe ré-entrant.
pub fn resolve_cli_owner(default_id: &str, default_label: &str) -> (String, String) {
    resolve_owner_from(
        default_id,
        default_label,
        std::env::var("TC_AGENT_OWNER_ID").ok(),
        std::env::var("TC_AGENT_OWNER_LABEL").ok(),
    )
}

/// Variante pure (sans variable d'environnement) pour les tests déterministes.
pub fn resolve_owner_from(
    default_id: &str,
    default_label: &str,
    env_id: Option<String>,
    env_label: Option<String>,
) -> (String, String) {
    let read = |value: Option<String>, fallback: &str| {
        value
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| fallback.trim().to_owned())
    };
    (
        read(env_id, default_id),
        read(env_label, default_label),
    )
}

pub struct ScopedZoneLease {
    lease: Option<ResourceLease>,
    owned_by_guard: bool,
    hub: Option<Arc<EventHub>>,
    notify_cli: bool,
    last_heartbeat_at: Instant,
    #[cfg(test)]
    test_store: Option<WorkspaceLeaseStore>,
}

impl ScopedZoneLease {
    fn from_parts(
        lease: Option<ResourceLease>,
        owned_by_guard: bool,
        hub: Option<Arc<EventHub>>,
        notify_cli: bool,
    ) -> Self {
        Self {
            lease,
            owned_by_guard,
            hub,
            notify_cli,
            last_heartbeat_at: Instant::now(),
            #[cfg(test)]
            test_store: None,
        }
    }

    /// Acquisition réelle : ouvre la base de baux du profil Desktop.
    ///
    /// Un conflit (`LOCK_HELD_BY_USER`, `RESOURCE_LOCKED`) remonte en erreur :
    /// l'appelant annule son travail au lieu d'écraser la zone.
    #[cfg(not(test))]
    pub fn acquire(
        request: LeaseAcquireRequest,
        hub: Option<Arc<EventHub>>,
        notify_cli: bool,
    ) -> LeaseResult<Self> {
        let mut store = WorkspaceLeaseStore::open()?;
        Self::acquire_with_store(&mut store, request, hub, notify_cli)
    }

    /// Sous `cargo test`, aucun accès à la base du profil : bail inerte.
    #[cfg(test)]
    pub fn acquire(
        _request: LeaseAcquireRequest,
        _hub: Option<Arc<EventHub>>,
        _notify_cli: bool,
    ) -> LeaseResult<Self> {
        Ok(Self::from_parts(None, false, None, false))
    }

    /// Variante non bloquante pour les jobs internes sans projet.
    pub fn acquire_best_effort(
        request: LeaseAcquireRequest,
        hub: Option<Arc<EventHub>>,
        notify_cli: bool,
    ) -> Option<Self> {
        Self::acquire(request, hub, notify_cli).ok()
    }

    fn acquire_with_store(
        store: &mut WorkspaceLeaseStore,
        mut request: LeaseAcquireRequest,
        hub: Option<Arc<EventHub>>,
        notify_cli: bool,
    ) -> LeaseResult<Self> {
        let account_id = request_account(&request);
        request.account_id = Some(account_id.clone());
        let scope = request.scope()?;
        let resource_id = request.resource();
        let owner_id = request.owner_id.trim().to_owned();
        let preexisting = store
            .list_active(&account_id, Some(request.project_id.trim()))?
            .into_iter()
            .any(|lease| {
                lease.owner_id == owner_id
                    && lease.scope_kind == scope
                    && lease.resource_id == resource_id
            });
        let lease = store.acquire(&request)?;
        let scoped = Self::from_parts(Some(lease.clone()), !preexisting, hub, notify_cli);
        scoped.notify("acquire", &lease);
        Ok(scoped)
    }

    /// Test-only: acquisition sur un magasin temporaire, jamais sur le profil.
    #[cfg(test)]
    pub fn acquire_in_store(
        store: WorkspaceLeaseStore,
        request: &LeaseAcquireRequest,
    ) -> LeaseResult<Self> {
        let mut store = store;
        let mut scoped = Self::acquire_with_store(&mut store, request.clone(), None, false)?;
        scoped.test_store = Some(store);
        Ok(scoped)
    }

    pub fn lease_id(&self) -> Option<&str> {
        self.lease.as_ref().map(|lease| lease.lease_id.as_str())
    }

    pub fn owner_label(&self) -> Option<&str> {
        self.lease.as_ref().map(|lease| lease.owner_label.as_str())
    }

    pub fn project_id(&self) -> Option<&str> {
        self.lease.as_ref().map(|lease| lease.project_id.as_str())
    }

    pub fn owned_by_guard(&self) -> bool {
        self.owned_by_guard
    }

    /// Renouvelle le bail au plus toutes les `min_interval_ms`.
    ///
    /// Retourne `true` quand l'utilisateur a demandé la reprise de main; la
    /// boucle appelante doit alors s'arrêter proprement.
    pub fn heartbeat_if_due(
        &mut self,
        min_interval_ms: u64,
        progress_current: Option<u32>,
        progress_total: Option<u32>,
        summary: Option<&str>,
    ) -> bool {
        if self.last_heartbeat_at.elapsed() < Duration::from_millis(min_interval_ms) {
            return false;
        }
        let Some(previous) = self.lease.clone() else {
            return false;
        };
        let request = LeaseControlRequest {
            lease_id: previous.lease_id.clone(),
            owner_id: Some(previous.owner_id.clone()),
            task_summary: summary
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned),
            progress_current,
            progress_total,
            ..LeaseControlRequest::default()
        };
        let updated = match self.heartbeat_store() {
            Some(mut store) => store.heartbeat(&request),
            None => Err(LeaseError::store_error(
                "Base de baux du profil Desktop indisponible.",
            )),
        };
        let Ok(updated) = updated else {
            return false;
        };
        self.last_heartbeat_at = Instant::now();
        let progress_changed = updated.progress_current != previous.progress_current
            || updated.progress_total != previous.progress_total;
        let summary_changed = updated.task_summary != previous.task_summary;
        let cancel_requested = updated.cancel_requested;
        self.lease = Some(updated.clone());
        if progress_changed || summary_changed {
            self.notify("heartbeat", &updated);
        }
        cancel_requested
    }

    #[cfg(not(test))]
    fn heartbeat_store(&mut self) -> Option<WorkspaceLeaseStore> {
        WorkspaceLeaseStore::open().ok()
    }

    #[cfg(test)]
    fn heartbeat_store(&mut self) -> Option<WorkspaceLeaseStore> {
        None
    }

    /// Lecture rapide de l'état mémorisé, sans requête SQLite.
    pub fn is_cancel_requested(&self) -> bool {
        self.lease
            .as_ref()
            .map(|lease| lease.cancel_requested)
            .unwrap_or(false)
    }

    /// Libère immédiatement le bail si le garde en est propriétaire.
    pub fn release_now(&mut self) {
        if !self.owned_by_guard {
            return;
        }
        let Some(lease) = self.lease.take() else {
            return;
        };
        if let Some(mut store) = self.release_store() {
            let _ = store.release(&lease.lease_id, Some(&lease.owner_id));
        }
        self.notify("release", &lease);
        self.owned_by_guard = false;
    }

    #[cfg(not(test))]
    fn release_store(&mut self) -> Option<WorkspaceLeaseStore> {
        WorkspaceLeaseStore::open().ok()
    }

    #[cfg(test)]
    fn release_store(&mut self) -> Option<WorkspaceLeaseStore> {
        self.test_store.take()
    }

    fn notify(&self, action: &str, lease: &ResourceLease) {
        if let Some(hub) = self.hub.as_ref() {
            hub.broadcast(&PushEvent::new(
                "workspace.leases.changed",
                json!({
                    "projectId": lease.project_id,
                    "leaseId": lease.lease_id,
                    "scopeKind": lease.scope_kind,
                    "action": action,
                }),
            ));
        }
        if self.notify_cli {
            crate::ui_bridge::cli_notify::notify_event(
                "workspace.leases.changed",
                json!({
                    "projectId": lease.project_id,
                    "leaseId": lease.lease_id,
                    "scopeKind": lease.scope_kind,
                    "action": action,
                }),
            );
        }
    }

    /// Heartbeat manuel sur un magasin fourni (tests et jobs injectés).
    #[cfg(test)]
    pub fn heartbeat_in_store(
        &mut self,
        store: &mut WorkspaceLeaseStore,
        progress_current: Option<u32>,
        progress_total: Option<u32>,
    ) -> bool {
        let Some(previous) = self.lease.clone() else {
            return false;
        };
        let request = LeaseControlRequest {
            lease_id: previous.lease_id.clone(),
            owner_id: Some(previous.owner_id.clone()),
            progress_current,
            progress_total,
            ..LeaseControlRequest::default()
        };
        match store.heartbeat(&request) {
            Ok(updated) => {
                self.last_heartbeat_at = Instant::now();
                let cancel_requested = updated.cancel_requested;
                self.lease = Some(updated);
                cancel_requested
            }
            Err(_) => false,
        }
    }
}

impl Drop for ScopedZoneLease {
    fn drop(&mut self) {
        self.release_now();
    }
}

#[cfg(not(test))]
fn request_account(request: &LeaseAcquireRequest) -> String {
    if let Some(account_id) = trimmed(request.account_id.as_deref()) {
        return account_id.to_owned();
    }
    super::active_account_id()
}

#[cfg(test)]
fn request_account(request: &LeaseAcquireRequest) -> String {
    if let Some(account_id) = trimmed(request.account_id.as_deref()) {
        return account_id.to_owned();
    }
    super::DEFAULT_ACCOUNT_ID.to_owned()
}

fn trimmed(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}
