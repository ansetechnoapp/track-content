//! Tests hors-ligne du lot W2 : baux RAII, ré-entrance et checkpoints.
//!
//! Tout tourne dans `temp_dir` : aucune ouverture de `workspace_leases.db`
//! ni de la base Desktop du profil utilisateur.

use super::scoped::{ScopedZoneLease, resolve_owner_from};
use super::snapshots::{
    finalize_checkpoint_after_revision, list_checkpoints, record_composition_checkpoint,
    rollback_checkpoint_with_store,
};
use super::store::WorkspaceLeaseStore;
use super::{
    DEFAULT_ACCOUNT_ID, HUMAN_UI_OWNER_ID, LeaseAcquireRequest, LeaseOwnerKind, LeaseScopeKind,
    ResourceLease,
};
use crate::editing_studio::{Composition, StudioStore};
use std::path::{Path, PathBuf};

const PROJECT_ID: &str = "project_w2";

fn temp_root(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "tc-w2-{label}-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&root).expect("temp root");
    root
}

fn lease_db(root: &Path) -> PathBuf {
    root.join("workspace_leases.db")
}

fn request(
    owner_id: &str,
    owner_kind: LeaseOwnerKind,
    scope: LeaseScopeKind,
    resource_id: &str,
) -> LeaseAcquireRequest {
    LeaseAcquireRequest {
        account_id: Some(DEFAULT_ACCOUNT_ID.to_owned()),
        project_id: PROJECT_ID.to_owned(),
        scope_kind: Some(scope),
        resource_id: Some(resource_id.to_owned()),
        owner_kind: Some(owner_kind),
        owner_id: owner_id.to_owned(),
        owner_label: format!("Agent {owner_id}"),
        owner_pid: None,
        mode: None,
        task_summary: "Lot W2".to_owned(),
        ttl_ms: None,
        progress_current: None,
        progress_total: None,
    }
}

fn active(db: &Path) -> Vec<ResourceLease> {
    WorkspaceLeaseStore::open_at_path(db)
        .expect("store")
        .list_active(DEFAULT_ACCOUNT_ID, Some(PROJECT_ID))
        .expect("list")
}

fn seeded_studio(root: &Path) -> (StudioStore, Composition) {
    let mut studio = StudioStore::from_root(root).expect("studio store");
    studio
        .database_ref()
        .connection
        .execute(
            "INSERT OR IGNORE INTO project_registry
             (folder_id,project_id,title,draft_id,archived,link_status,
              observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
             VALUES(?1,?2,?3,NULL,0,'missing',NULL,NULL,?4,1)",
            rusqlite::params![
                format!("folder-{PROJECT_ID}"),
                PROJECT_ID,
                "Projet W2",
                "0".repeat(64)
            ],
        )
        .expect("project registry");
    let saved = studio
        .save_composition(&Composition::blank(PROJECT_ID, "Timeline"))
        .expect("blank composition");
    (studio, saved)
}

#[test]
fn scoped_lease_auto_acquires_heartbeats_and_releases_on_drop() {
    let root = temp_root("scoped");
    let db = lease_db(&root);
    let req = request(
        "agent_w2",
        LeaseOwnerKind::Agent,
        LeaseScopeKind::TimelineAll,
        "comp_w2",
    );
    let store = WorkspaceLeaseStore::open_at_path(&db).expect("store");
    let mut lease = ScopedZoneLease::acquire_in_store(store, &req).expect("acquire");
    assert!(lease.owned_by_guard());
    let lease_id = lease.lease_id().expect("lease id").to_owned();
    assert_eq!(active(&db).len(), 1);

    let mut writer = WorkspaceLeaseStore::open_at_path(&db).expect("writer");
    writer.request_cancel(&lease_id).expect("cancel request");

    let mut reader = WorkspaceLeaseStore::open_at_path(&db).expect("reader");
    assert!(
        lease.heartbeat_in_store(&mut reader, Some(50), Some(100)),
        "heartbeat must report the pending cancel request"
    );
    let lease_after = active(&db).pop().expect("lease still active");
    assert_eq!(lease_after.progress_current, Some(50));
    assert_eq!(lease_after.progress_total, Some(100));
    assert!(lease_after.cancel_requested);

    drop(lease);
    assert!(active(&db).is_empty(), "drop must release the lease");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn scoped_lease_reentrant_does_not_release_outer_agent_lease() {
    let root = temp_root("reentrant");
    let db = lease_db(&root);
    let req = request(
        "agent_codex",
        LeaseOwnerKind::Agent,
        LeaseScopeKind::TimelineAll,
        "comp_w2",
    );
    let parent = WorkspaceLeaseStore::open_at_path(&db)
        .expect("store")
        .acquire(&req)
        .expect("parent lease");

    let inner = ScopedZoneLease::acquire_in_store(
        WorkspaceLeaseStore::open_at_path(&db).expect("inner store"),
        &req,
    )
    .expect("inner lease");
    assert!(
        !inner.owned_by_guard(),
        "a lease created by the outer agent must not belong to the guard"
    );
    assert_eq!(inner.lease_id(), Some(parent.lease_id.as_str()));
    drop(inner);

    let remaining = active(&db);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].lease_id, parent.lease_id);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn scoped_lease_respects_human_ui_lock_with_lock_held_by_user() {
    let root = temp_root("human");
    let db = lease_db(&root);
    let human = WorkspaceLeaseStore::open_at_path(&db)
        .expect("store")
        .acquire(&request(
            HUMAN_UI_OWNER_ID,
            LeaseOwnerKind::HumanUi,
            LeaseScopeKind::TimelineAll,
            "comp_w2",
        ))
        .expect("human lease");

    let outcome = ScopedZoneLease::acquire_in_store(
        WorkspaceLeaseStore::open_at_path(&db).expect("agent store"),
        &request(
            "agent_w2",
            LeaseOwnerKind::Agent,
            LeaseScopeKind::TimelineAll,
            "comp_w2",
        ),
    );
    match outcome {
        Ok(_) => panic!("an agent must not take a zone held by the user"),
        Err(error) => assert_eq!(error.code, "LOCK_HELD_BY_USER"),
    }
    assert_eq!(active(&db)[0].lease_id, human.lease_id);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn checkpoint_deduplicates_per_lease_and_prunes_beyond_20() {
    let root = temp_root("checkpoints");
    let db = lease_db(&root);
    let composition = Composition::blank(PROJECT_ID, "Timeline");

    let first = record_composition_checkpoint(
        Some(&db),
        "batch_1",
        DEFAULT_ACCOUNT_ID,
        PROJECT_ID,
        &composition,
        "agent_w2",
        "Agent W2",
        "Édition timeline",
    )
    .expect("first checkpoint");
    assert!(!first.is_empty());
    let second = record_composition_checkpoint(
        Some(&db),
        "batch_1",
        DEFAULT_ACCOUNT_ID,
        PROJECT_ID,
        &composition,
        "agent_w2",
        "Agent W2",
        "Édition timeline",
    )
    .expect("deduplicated checkpoint");
    assert_eq!(first, second, "one checkpoint per lease and composition");

    finalize_checkpoint_after_revision(Some(&db), "batch_1", &composition.composition_id, 4)
        .expect("finalize");
    let listed = list_checkpoints(Some(&db), DEFAULT_ACCOUNT_ID, Some(PROJECT_ID), 50)
        .expect("list checkpoints");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].after_revision, 4);

    for index in 0..25 {
        record_composition_checkpoint(
            Some(&db),
            &format!("batch_{index}"),
            DEFAULT_ACCOUNT_ID,
            PROJECT_ID,
            &composition,
            "agent_w2",
            "Agent W2",
            "Édition timeline",
        )
        .expect("checkpoint");
    }
    let bounded = list_checkpoints(Some(&db), DEFAULT_ACCOUNT_ID, Some(PROJECT_ID), 50)
        .expect("list checkpoints");
    assert_eq!(bounded.len(), 20, "the project keeps at most 20 checkpoints");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn rollback_checkpoint_restores_composition_and_marks_rolled_back() {
    let root = temp_root("rollback");
    let db = lease_db(&root);
    let (mut studio, saved) = seeded_studio(&root);
    let checkpoint = record_composition_checkpoint(
        Some(&db),
        "batch_rollback",
        DEFAULT_ACCOUNT_ID,
        PROJECT_ID,
        &saved,
        "agent_w2",
        "Agent W2",
        "Édition timeline",
    )
    .expect("checkpoint");

    let mut modified = saved.clone();
    modified.name = "Montage modifié".to_owned();
    let after_mutation = studio.save_composition(&modified).expect("mutation");
    assert_eq!(after_mutation.name, "Montage modifié");

    let restored = rollback_checkpoint_with_store(
        Some(&db),
        DEFAULT_ACCOUNT_ID,
        &checkpoint,
        true,
        &mut studio,
    )
    .expect("rollback");
    assert_eq!(restored["ok"], true);
    assert_eq!(restored["restoredFromRevision"].as_u64(), Some(saved.revision));
    let new_revision = restored["newRevision"].as_u64().expect("revision");
    assert_eq!(new_revision, after_mutation.revision + 1);

    let current = studio
        .list_compositions(PROJECT_ID)
        .expect("list")
        .into_iter()
        .find(|composition| composition.composition_id == saved.composition_id)
        .expect("composition");
    assert_eq!(current.name, saved.name);
    assert_eq!(current.revision, new_revision);

    match rollback_checkpoint_with_store(
        Some(&db),
        DEFAULT_ACCOUNT_ID,
        &checkpoint,
        true,
        &mut studio,
    ) {
        Ok(_) => panic!("a rolled back checkpoint cannot be replayed"),
        Err(error) => assert_eq!(error.code, "invalid_input"),
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn rollback_checkpoint_requires_confirm_and_blocks_if_timeline_locked() {
    let root = temp_root("rollback-locked");
    let db = lease_db(&root);
    let (mut studio, saved) = seeded_studio(&root);
    let checkpoint = record_composition_checkpoint(
        Some(&db),
        "batch_locked",
        DEFAULT_ACCOUNT_ID,
        PROJECT_ID,
        &saved,
        "agent_w2",
        "Agent W2",
        "Édition timeline",
    )
    .expect("checkpoint");

    match rollback_checkpoint_with_store(
        Some(&db),
        DEFAULT_ACCOUNT_ID,
        &checkpoint,
        false,
        &mut studio,
    ) {
        Ok(_) => panic!("rollback must require an explicit confirmation"),
        Err(error) => assert_eq!(error.code, "invalid_input"),
    }

    WorkspaceLeaseStore::open_at_path(&db)
        .expect("store")
        .acquire(&request(
            "agent_lock",
            LeaseOwnerKind::Agent,
            LeaseScopeKind::TimelineAll,
            &saved.composition_id,
        ))
        .expect("agent lease");

    match rollback_checkpoint_with_store(
        Some(&db),
        DEFAULT_ACCOUNT_ID,
        &checkpoint,
        true,
        &mut studio,
    ) {
        Ok(_) => panic!("rollback must fail while an agent owns the timeline"),
        Err(error) => assert_eq!(error.code, "RESOURCE_LOCKED"),
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn resolve_cli_owner_prefers_env_override_and_falls_back_cleanly() {
    assert_eq!(
        resolve_owner_from("cli_timeline", "Agent Timeline", None, None),
        ("cli_timeline".to_owned(), "Agent Timeline".to_owned())
    );
    assert_eq!(
        resolve_owner_from(
            "cli_timeline",
            "Agent Timeline",
            Some("agent_codex".to_owned()),
            Some("Codex".to_owned())
        ),
        ("agent_codex".to_owned(), "Codex".to_owned())
    );
    assert_eq!(
        resolve_owner_from(
            "cli_timeline",
            "Agent Timeline",
            Some("   ".to_owned()),
            Some(String::new())
        ),
        ("cli_timeline".to_owned(), "Agent Timeline".to_owned())
    );
    let (owner_id, owner_label) = super::scoped::resolve_cli_owner("cli_visuals", "Agent Visuels");
    assert!(!owner_id.is_empty());
    assert!(!owner_label.is_empty());
}

#[test]
fn rollback_v1_schema_validates_valid_and_rejects_invalid_payloads() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../schemas/workspace-lease-rollback-request.v1.schema.json"
    ))
    .expect("schema json");
    let validator = jsonschema::validator_for(&schema).expect("schema compiles");

    for valid in [
        serde_json::json!({ "checkpointId": "cp_1", "confirm": true }),
        serde_json::json!({ "checkpointId": "cp_1", "confirm": false, "accountId": "acc_default" }),
    ] {
        assert!(validator.is_valid(&valid), "valid payload rejected: {valid}");
    }
    for invalid in [
        serde_json::json!({ "checkpointId": "", "confirm": true }),
        serde_json::json!({ "checkpointId": "cp_1" }),
        serde_json::json!({ "checkpointId": "cp_1", "confirm": "yes" }),
        serde_json::json!({ "confirm": true }),
        serde_json::json!({ "checkpointId": "cp_1", "confirm": true, "extra": 1 }),
    ] {
        assert!(
            !validator.is_valid(&invalid),
            "invalid payload accepted: {invalid}"
        );
    }
}

#[test]
fn cli_checkpoints_and_check_accept_multi_option_combinations() {
    use crate::agent_cli::workspace_leases::{parse_check_options, parse_checkpoints_options};

    let s = |items: &[&str]| items.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>();
    assert_eq!(parse_checkpoints_options(&s(&["--limit", "5"])), Ok((None, 5)));
    assert_eq!(
        parse_checkpoints_options(&s(&["--project-id", "p1", "--limit", "5"])),
        Ok((Some("p1".to_owned()), 5))
    );
    assert!(parse_checkpoints_options(&s(&["--limit", "5", "--limit", "6"])).is_err());
    assert!(parse_checkpoints_options(&s(&["--unknown", "1"])).is_err());

    assert_eq!(
        parse_check_options(&s(&["--owner-id", "agent_a"])),
        Ok(("*".to_owned(), Some("agent_a".to_owned())))
    );
    assert_eq!(
        parse_check_options(&s(&["--resource-id", "c1", "--owner-id", "agent_a"])),
        Ok(("c1".to_owned(), Some("agent_a".to_owned())))
    );
    assert!(parse_check_options(&s(&["--owner-id", "a", "--owner-id", "b"])).is_err());
    assert!(parse_check_options(&s(&["--unknown", "1"])).is_err());
}

#[test]
fn scoped_lease_heartbeat_blank_summary_preserves_existing_task_summary() {
    let root = temp_root("blank-summary");
    let db = lease_db(&root);
    let store = WorkspaceLeaseStore::open_at_path(&db).expect("store");
    let mut req = request(
        "render_worker",
        LeaseOwnerKind::BackgroundJob,
        LeaseScopeKind::Render,
        "comp_1",
    );
    req.task_summary = "Rendu de la composition".to_owned();
    let mut scoped = ScopedZoneLease::acquire_in_store(store, &req).expect("acquire");
    let _ = scoped.heartbeat_if_due(0, Some(25), Some(100), Some("   "));
    let active = WorkspaceLeaseStore::open_at_path(&db)
        .expect("store")
        .list_active(DEFAULT_ACCOUNT_ID, Some(PROJECT_ID))
        .expect("active");
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].task_summary, "Rendu de la composition");
    drop(scoped);
    let _ = std::fs::remove_dir_all(root);
}
