//! Tests déterministes des baux de zone (100 % en mémoire, aucun accès au profil utilisateur).

use super::guard::check_ui_rpc_writable;
use super::store::WorkspaceLeaseStore;
use super::{
    DEFAULT_LEASE_TTL_MS, HUMAN_UI_OWNER_ID, LeaseAcquireRequest, LeaseControlRequest,
    LeaseOwnerKind, LeaseScopeKind, LeaseScopeKind::*, ResourceLease,
};
use serde_json::json;

const ACQUIRE_SCHEMA: &str =
    include_str!("../../schemas/workspace-lease-acquire-request.v1.schema.json");
const CONTROL_SCHEMA: &str =
    include_str!("../../schemas/workspace-lease-control-request.v1.schema.json");

fn new_store() -> WorkspaceLeaseStore {
    WorkspaceLeaseStore::open_in_memory().expect("base de baux en mémoire")
}

fn request(project: &str, scope: LeaseScopeKind, resource: &str, owner: &str) -> LeaseAcquireRequest {
    LeaseAcquireRequest {
        project_id: project.to_owned(),
        scope_kind: Some(scope),
        resource_id: Some(resource.to_owned()),
        owner_id: owner.to_owned(),
        owner_label: format!("Agent {owner}"),
        task_summary: "Coupe des clips".to_owned(),
        ..LeaseAcquireRequest::default()
    }
}

fn acquire(
    store: &mut WorkspaceLeaseStore,
    project: &str,
    scope: LeaseScopeKind,
    resource: &str,
    owner: &str,
) -> ResourceLease {
    store
        .acquire(&request(project, scope, resource, owner))
        .expect("bail acquis")
}

fn control(lease: &ResourceLease) -> LeaseControlRequest {
    LeaseControlRequest {
        lease_id: lease.lease_id.clone(),
        ..LeaseControlRequest::default()
    }
}

#[test]
fn project_isolation_allows_parallel_same_scope_on_different_projects() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_montage");
    let second = acquire(&mut store, "proj-2", TimelineAll, "comp-1", "agent_montage");
    assert_eq!(second.project_id, "proj-2");
    let leases = store.list_active("acc_default", None).expect("liste");
    assert_eq!(leases.len(), 2);
    let check = store
        .check_access(
            "acc_default",
            "proj-2",
            TimelineAll,
            "comp-1",
            super::LeaseMode::Exclusive,
            Some("human_ui"),
        )
        .expect("vérification");
    assert!(!check.writable, "proj-2 est tenu par son propre agent");
}

#[test]
fn disjoint_scopes_on_same_project_run_in_parallel() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", Visuals, "*", "agent_visuels");
    acquire(&mut store, "proj-1", AudioVoiceQueue, "*", "agent_audio");
    acquire(&mut store, "proj-1", Script, "*", "agent_script");
    acquire(&mut store, "proj-1", Cleanup, "*", "agent_nettoyage");
    let leases = store.list_active("acc_default", Some("proj-1")).expect("liste");
    assert_eq!(leases.len(), 4);
}

#[test]
fn timeline_all_blocks_timeline_track_on_same_composition() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    let blocked = store
        .acquire(&request(
            "proj-1",
            TimelineTrack,
            "comp-1:voiceover",
            "agent_b",
        ))
        .expect_err("timeline_all bloque la piste de la même composition");
    assert_eq!(blocked.code, "RESOURCE_LOCKED");
    acquire(&mut store, "proj-1", TimelineTrack, "comp-2:voiceover", "agent_b");

    let mut reverse = new_store();
    acquire(&mut reverse, "proj-1", TimelineTrack, "comp-1:voiceover", "agent_a");
    let blocked = reverse
        .acquire(&request("proj-1", TimelineAll, "comp-1", "agent_b"))
        .expect_err("timeline_track bloque timeline_all de la même composition");
    assert_eq!(blocked.code, "RESOURCE_LOCKED");
    acquire(&mut reverse, "proj-1", TimelineAll, "comp-9", "agent_b");

    let mut tracks = new_store();
    acquire(&mut tracks, "proj-1", TimelineTrack, "comp-1:voiceover", "agent_a");
    acquire(&mut tracks, "proj-1", TimelineTrack, "comp-1:music", "agent_b");
    let leases = tracks.list_active("acc_default", Some("proj-1")).expect("liste");
    assert_eq!(leases.len(), 2, "deux pistes distinctes restent parallèles");
}

#[test]
fn render_blocks_timeline_mutations_on_same_composition() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", Render, "comp-1", "agent_render");
    for scope in [TimelineAll, TimelineTrack] {
        let resource = if scope == TimelineAll {
            "comp-1"
        } else {
            "comp-1:music"
        };
        let blocked = store
            .acquire(&request("proj-1", scope, resource, "agent_b"))
            .expect_err("un rendu interdit les mutations timeline");
        assert_eq!(blocked.code, "RESOURCE_LOCKED");
    }
    acquire(&mut store, "proj-2", TimelineAll, "comp-1", "agent_b");
    acquire(&mut store, "proj-1", Script, "*", "agent_script");

    let mut reverse = new_store();
    acquire(&mut reverse, "proj-1", TimelineAll, "comp-1", "agent_a");
    let blocked = reverse
        .acquire(&request("proj-1", Render, "comp-1", "agent_render"))
        .expect_err("une timeline tenue interdit le rendu de la même composition");
    assert_eq!(blocked.code, "RESOURCE_LOCKED");
}

#[test]
fn reentrant_acquire_by_same_owner_renews_idempotently() {
    let mut store = new_store();
    let first = acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    let second = acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    assert_eq!(first.lease_id, second.lease_id);
    assert_eq!(store.list_active("acc_default", None).expect("liste").len(), 1);
}

#[test]
fn human_ui_lease_returns_lock_held_by_user_to_agents() {
    let mut store = new_store();
    let mut human_request = request("proj-1", TimelineAll, "comp-1", HUMAN_UI_OWNER_ID);
    human_request.owner_kind = Some(LeaseOwnerKind::HumanUi);
    human_request.owner_label = "Utilisateur".to_owned();
    let human = store.acquire(&human_request).expect("micro-bail humain");
    assert!(human.expires_at_ms - human.acquired_at_ms <= super::HUMAN_UI_LEASE_TTL_MS);
    let error = store
        .acquire(&request("proj-1", TimelineAll, "comp-1", "agent_a"))
        .expect_err("l'agent doit attendre la fin du geste humain");
    assert_eq!(error.code, "LOCK_HELD_BY_USER");
    assert!(error.retry_after_ms > 0);
    assert!(error.holder.is_some());
}

#[test]
fn expired_lease_is_auto_purged_and_reacquirable() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    store.advance_clock(DEFAULT_LEASE_TTL_MS + 1_000);
    assert!(store.list_active("acc_default", None).expect("liste").is_empty());
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_b");
}

#[test]
fn dead_owner_pid_is_auto_purged_via_injected_checker() {
    let mut store = WorkspaceLeaseStore::open_in_memory()
        .expect("base en mémoire")
        .with_pid_checker(|pid| pid == 9999);
    let mut dead_request = request("proj-1", TimelineAll, "comp-1", "agent_a");
    dead_request.owner_pid = Some(4242);
    store.acquire(&dead_request).expect("bail avec PID mort");
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_b");
    let leases = store.list_active("acc_default", None).expect("liste");
    assert_eq!(leases.len(), 1);
    assert_eq!(leases[0].owner_id, "agent_b");
}

#[test]
fn heartbeat_updates_progress_and_returns_cancel_requested_flag() {
    let mut store = new_store();
    let lease = acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    let cancelled = store.request_cancel(&lease.lease_id).expect("annulation demandée");
    assert!(cancelled.cancel_requested);
    store.advance_clock(1_000);
    let heartbeat = store
        .heartbeat(&LeaseControlRequest {
            task_summary: Some("Insertion des clips".to_owned()),
            progress_current: Some(3),
            progress_total: Some(8),
            ..control(&lease)
        })
        .expect("heartbeat");
    assert!(heartbeat.cancel_requested);
    assert_eq!(heartbeat.progress_current, Some(3));
    assert_eq!(heartbeat.progress_total, Some(8));
    assert_eq!(heartbeat.task_summary, "Insertion des clips");
    assert!(heartbeat.expires_at_ms > lease.expires_at_ms);
}

#[test]
fn release_enforces_owner_id_and_force_unlock_requires_confirm() {
    let mut store = new_store();
    let lease = acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    let forbidden = store
        .release(&lease.lease_id, Some("agent_b"))
        .expect_err("un autre ownerId ne peut pas libérer le bail");
    assert_eq!(forbidden.code, "lease_forbidden");
    let invalid = store
        .force_unlock(&lease.lease_id, false)
        .expect_err("confirm = false est refusé");
    assert_eq!(invalid.code, "invalid_input");
    let released = store.force_unlock(&lease.lease_id, true).expect("déverrouillé");
    assert_eq!(released.lease_id, lease.lease_id);
    assert!(store.list_active("acc_default", None).expect("liste").is_empty());
    let second = acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_a");
    let released = store
        .release(&second.lease_id, Some("agent_a"))
        .expect("libération par le propriétaire");
    assert!(released.is_some());
    assert!(store
        .release(&second.lease_id, None)
        .expect("libération idempotente")
        .is_none());
}

#[test]
fn ui_rpc_guard_blocks_write_but_allows_read_and_other_project() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_montage");
    let params = json!({ "compositionId": "comp-1" });
    let blocked = check_ui_rpc_writable(
        &mut store,
        super::DEFAULT_ACCOUNT_ID,
        "studio.composition.update_clip",
        "proj-1",
        &params,
    )
    .expect_err("une zone tenue par un agent refuse la mutation");
    assert_eq!(blocked.0, "resource_locked");
    assert!(
        check_ui_rpc_writable(
            &mut store,
            super::DEFAULT_ACCOUNT_ID,
            "studio.audio.voice.status",
            "proj-1",
            &params
        )
        .is_ok()
    );
    assert!(
        check_ui_rpc_writable(
            &mut store,
            super::DEFAULT_ACCOUNT_ID,
            "studio.composition.update_clip",
            "proj-2",
            &params
        )
        .is_ok()
    );
    assert!(super::guard::map_ui_rpc_to_write_scope(
        "studio.composition.update_clip",
        "",
        &params
    )
    .is_none());
}

#[test]
fn v1_lease_schemas_validate_valid_and_reject_invalid_payloads() {
    let acquire_schema: serde_json::Value =
        serde_json::from_str(ACQUIRE_SCHEMA).expect("schéma d'acquisition lisible");
    let control_schema: serde_json::Value =
        serde_json::from_str(CONTROL_SCHEMA).expect("schéma de contrôle lisible");
    let acquire = jsonschema::validator_for(&acquire_schema).expect("schéma d'acquisition valide");
    let control = jsonschema::validator_for(&control_schema).expect("schéma de contrôle valide");

    assert!(acquire.is_valid(&json!({
        "projectId": "proj-1",
        "scopeKind": "timeline_track",
        "resourceId": "comp-1:voiceover",
        "ownerKind": "agent",
        "ownerId": "agent_audio",
        "ttlMs": 20000
    })));
    assert!(!acquire.is_valid(&json!({
        "projectId": "proj-1",
        "scopeKind": "timeline_track",
        "ownerId": "agent_audio",
        "unexpected": true
    })));
    assert!(!acquire.is_valid(&json!({
        "projectId": "proj-1",
        "scopeKind": "script",
        "ownerId": "agent_audio",
        "ttlMs": 1000
    })));
    assert!(!acquire.is_valid(&json!({ "scopeKind": "script", "ownerId": "agent" })));

    assert!(control.is_valid(&json!({ "leaseId": "wl_1", "confirm": true })));
    assert!(!control.is_valid(&json!({ "ownerId": "agent" })));
    assert!(!control.is_valid(&json!({ "leaseId": "wl_1", "ttlMs": 200000 })));
}

#[test]
fn ui_rpc_guard_allows_readonly_state_and_check_under_active_leases() {
    let mut store = new_store();
    acquire(&mut store, "proj-1", LeaseScopeKind::Script, "proj-1", "agent_script");
    acquire(&mut store, "proj-1", LeaseScopeKind::Visuals, "proj-1", "agent_visuals");
    acquire(&mut store, "proj-1", TimelineAll, "comp-1", "agent_montage");
    acquire(&mut store, "proj-1", LeaseScopeKind::Render, "comp-2", "agent_render");
    let params = json!({ "compositionId": "comp-1" });
    let params_render = json!({ "compositionId": "comp-2" });

    for readonly in [
        "studio.text_audio.state",
        "studio.visuals.state",
        "studio.visuals.check",
        "studio.stage.world_list",
        "studio.composition.export_motion_scene_json",
        "studio.composition.export_cancel",
    ] {
        assert!(
            check_ui_rpc_writable(&mut store, super::DEFAULT_ACCOUNT_ID, readonly, "proj-1", &params)
                .is_ok(),
            "{readonly} doit rester en lecture seule"
        );
    }

    assert_eq!(
        check_ui_rpc_writable(
            &mut store,
            super::DEFAULT_ACCOUNT_ID,
            "studio.audio.duck_track",
            "proj-1",
            &params
        )
        .expect_err("duck_track doit être gardé")
        .0,
        "resource_locked"
    );
    assert_eq!(
        check_ui_rpc_writable(
            &mut store,
            super::DEFAULT_ACCOUNT_ID,
            "studio.composition.export",
            "proj-1",
            &params_render
        )
        .expect_err("export doit être gardé par render")
        .0,
        "resource_locked"
    );
}

#[test]
fn shared_read_upgrade_to_exclusive_blocked_by_other_reader() {
    let mut store = new_store();
    let req_a = LeaseAcquireRequest {
        project_id: "proj-1".to_owned(),
        scope_kind: Some(TimelineAll),
        resource_id: Some("comp-1".to_owned()),
        owner_id: "reader_a".to_owned(),
        owner_label: "Reader A".to_owned(),
        mode: Some(super::LeaseMode::SharedRead),
        task_summary: "Lecture A".to_owned(),
        ..LeaseAcquireRequest::default()
    };
    let req_b = LeaseAcquireRequest {
        owner_id: "reader_b".to_owned(),
        owner_label: "Reader B".to_owned(),
        task_summary: "Lecture B".to_owned(),
        ..req_a.clone()
    };
    let lease_a = store.acquire(&req_a).expect("reader A");
    let lease_b = store.acquire(&req_b).expect("reader B");

    let upgrade_a = LeaseAcquireRequest {
        mode: Some(super::LeaseMode::Exclusive),
        task_summary: "Upgrade A".to_owned(),
        ..req_a.clone()
    };
    let err = store
        .acquire(&upgrade_a)
        .expect_err("upgrade Exclusive bloqué tant que reader B tient la ressource");
    assert_eq!(err.code, "RESOURCE_LOCKED");

    store.release(&lease_b.lease_id, Some("reader_b")).expect("release B");
    let upgraded = store.acquire(&upgrade_a).expect("upgrade A après release B");
    assert_eq!(upgraded.lease_id, lease_a.lease_id);
    assert_eq!(upgraded.mode, super::LeaseMode::Exclusive);
}
