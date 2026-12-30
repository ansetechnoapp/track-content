use super::store::DispatchStore;
use super::*;
use serde_json::json;

fn open_temp_store() -> (DispatchStore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "tc-dispatch-test-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let store = DispatchStore::open_at(&dir).expect("open dispatch store");
    (store, dir)
}

fn sample_req(key: &str, lane: QueueLane, priority: i32, idempotent: bool) -> DispatchEnqueueRequest {
    DispatchEnqueueRequest {
        idempotency_key: key.to_owned(),
        kind: "test_step".to_owned(),
        queue_lane: lane,
        account_id: "acc_1".to_owned(),
        channel_id: "chn_1".to_owned(),
        project_id: "proj_1".to_owned(),
        step_key: Some("step_01".to_owned()),
        priority,
        idempotent_retry: idempotent,
        requires_cef: lane == QueueLane::CefBound,
        requires_ui_webview: false,
        resource_memory_mib: 512,
        resource_cpu_threads: 1,
        max_attempts: 3,
        not_before_ms: 0,
        payload_json: json!({ "key": key }),
    }
}

#[test]
fn enqueue_is_idempotent_and_rejects_divergent_payload() {
    let (mut store, dir) = open_temp_store();
    let req = sample_req("idem-1", QueueLane::LlmAgent, 50, true);
    let first = store.enqueue(&req).expect("first enqueue");
    let second = store.enqueue(&req).expect("duplicate enqueue");
    assert_eq!(first.job_id, second.job_id);

    let mut divergent = req;
    divergent.payload_json = json!({ "key": "different" });
    assert!(store.enqueue(&divergent).is_err());

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn claim_respects_kanban_priority_and_lane_capacity() {
    let (mut store, dir) = open_temp_store();
    let mut low = sample_req("low-1", QueueLane::MediaHeavy, kanban_priority_for_phase("ideation"), true);
    low.project_id = "proj_a".to_owned();
    let mut high = sample_req("high-1", QueueLane::MediaHeavy, kanban_priority_for_phase("delivery"), true);
    high.project_id = "proj_b".to_owned();
    store.enqueue(&low).expect("enqueue low");
    store.enqueue(&high).expect("enqueue high");

    let now = now_ms();
    let claimed = store
        .claim_next_ready(QueueLane::MediaHeavy, std::process::id(), now)
        .expect("claim")
        .expect("one job");
    assert_eq!(claimed.idempotency_key, "high-1");
    assert_eq!(claimed.status, JobStatus::Running);
    // MediaHeavy capacity = 1 -> second claim returns None while running.
    assert!(
        store
            .claim_next_ready(QueueLane::MediaHeavy, std::process::id(), now)
            .expect("second claim")
            .is_none()
    );

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn boot_recovery_requeues_idempotent_and_marks_mutating_indeterminate() {
    let (mut store, dir) = open_temp_store();
    let mut idem = sample_req("boot-idem", QueueLane::ApiLight, 60, true);
    idem.project_id = "proj_1".to_owned();
    let mut mutating = sample_req("boot-mut", QueueLane::LlmAgent, 80, false);
    mutating.project_id = "proj_2".to_owned();
    let j1 = store.enqueue(&idem).expect("enqueue idem");
    let j2 = store.enqueue(&mutating).expect("enqueue mut");

    let now = now_ms();
    store.claim_next_ready(QueueLane::ApiLight, 999_991, now).expect("claim 1");
    store.claim_next_ready(QueueLane::LlmAgent, 999_992, now).expect("claim 2");

    let report = store
        .recover_orphaned_jobs_with(|_| false)
        .expect("boot recovery");
    assert_eq!(report.requeued_idempotent, 1);
    assert_eq!(report.marked_indeterminate, 1);
    assert_eq!(store.get_job(&j1.job_id).unwrap().unwrap().status, JobStatus::Queued);
    assert_eq!(
        store.get_job(&j2.job_id).unwrap().unwrap().status,
        JobStatus::EffectIndeterminate
    );

    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cef_and_ui_leases_and_target_bindings_work_cleanly() {
    register_cef_lease("test-cef-job", 30_000);
    assert!(has_active_cef_jobs());
    release_cef_lease("test-cef-job");

    register_ui_lease("test-ui-job", 30_000);
    assert!(has_active_ui_jobs());
    release_ui_lease("test-ui-job");

    bind_cef_target_to_project("target-xyz", "proj_42", 60_000);
    assert_eq!(
        resolve_cef_target_project("target-xyz").as_deref(),
        Some("proj_42")
    );
    unbind_cef_target("target-xyz");
    assert!(resolve_cef_target_project("target-xyz").is_none());
}

#[test]
fn mode_persists_active_drain_paused() {
    let (mut store, dir) = open_temp_store();
    assert_eq!(store.get_mode().expect("default"), SupervisorMode::Paused);
    store.set_mode(SupervisorMode::Active).expect("set active");
    assert_eq!(store.get_mode().expect("active"), SupervisorMode::Active);
    store.set_mode(SupervisorMode::Drain).expect("set drain");
    assert_eq!(store.get_mode().expect("drain"), SupervisorMode::Drain);
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}
