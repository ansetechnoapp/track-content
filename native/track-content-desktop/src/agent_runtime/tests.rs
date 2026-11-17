use super::{
    RuntimeActorShutdownState,
    contract::{Command, Request, validate_url},
    store::Store,
};
use crate::storage::Database;
use rusqlite::Connection;
use serde_json::json;

fn store() -> Store {
    Store::from_database(Database {
        connection: Connection::open_in_memory().unwrap(),
    })
    .unwrap()
}
fn request(id: &str, session: &str) -> Request {
    Request {
        schema_version: 1,
        request_id: id.into(),
        session_id: session.into(),
        agent_id: "test-agent".into(),
        expected_project_id: None,
        timeout_ms: 15_000,
        command: Command::Navigate {
            destination: "home".into(),
        },
    }
}

#[test]
fn application_close_waits_for_the_actor_and_requires_a_choice_after_failure() {
    let mut state = RuntimeActorShutdownState::Running;
    assert!(!state.prepare_close(true));
    assert_eq!(state, RuntimeActorShutdownState::Requested);
    assert!(!state.prepare_close(true));

    state = RuntimeActorShutdownState::Failed("close failed".into());
    assert!(!state.prepare_close(false));
    state.stay_open();
    assert_eq!(state, RuntimeActorShutdownState::Running);

    assert!(!state.prepare_close(true));
    state = RuntimeActorShutdownState::Failed("close failed".into());
    state.close_anyway();
    assert_eq!(state, RuntimeActorShutdownState::AllowClose);
    assert!(state.prepare_close(true));
}

#[test]
fn deferred_studio_preview_allows_cold_start_deadline_only_for_preview_commands() {
    let mut preview = request("preview", "window-a");
    preview.timeout_ms = 180_000;
    preview.command = Command::StudioPreview {
        project_id: "project-a".into(),
        composition_id: "composition-a".into(),
        expected_revision: 1,
        start_us: 0,
        end_us: 1_000_000,
        frame_times_us: vec![],
    };
    assert!(preview.validate().is_ok());

    let mut navigation = request("navigation", "window-a");
    navigation.timeout_ms = 180_000;
    assert!(navigation.validate().unwrap_err().contains("60000"));
}

#[test]
fn mailbox_rejects_absent_closed_and_expired_windows() {
    let mut store = store();
    let req = request("one", "window-a");
    assert!(store.enqueue(&req).unwrap_err().contains("absente"));
    store.register("window-a").unwrap();
    store.close("window-a").unwrap();
    assert!(store.enqueue(&req).is_err());
    store.register("window-b").unwrap();
    store
        .database
        .connection
        .execute(
            "UPDATE desktop_agent_sessions SET updated_at_ms=0 WHERE session_id='window-b'",
            [],
        )
        .unwrap();
    assert!(store.enqueue(&request("two", "window-b")).is_err());
    assert_eq!(store.status().unwrap()["running"], false);
}

#[test]
fn command_idempotency_reservation_and_completion_do_not_replay_actions() {
    let mut store = store();
    store.register("window-a").unwrap();
    let req = request("one", "window-a");
    assert_eq!(store.enqueue(&req).unwrap()["status"], "queued");
    store.enqueue(&req).unwrap();
    let mut conflict = req.clone();
    conflict.agent_id = "another-agent".into();
    assert!(
        store
            .enqueue(&conflict)
            .unwrap_err()
            .contains("déjà utilisé")
    );
    let (received, _) = store.take_next("window-a").unwrap().unwrap();
    assert_eq!(received.request_id, "one");
    assert!(store.take_next("window-a").unwrap().is_none());
    store
        .complete(&received, Ok(json!({"disposition":"applied"})))
        .unwrap();
    store.close("window-a").unwrap();
    assert_eq!(store.enqueue(&req).unwrap()["status"], "completed");
    assert_eq!(store.enqueue(&req).unwrap()["session_live"], false);
    assert!(store.take_next("window-a").unwrap().is_none());
}

#[test]
fn commands_for_a_previous_window_never_move_to_its_replacement() {
    let mut store = store();
    store.register("old").unwrap();
    store.enqueue(&request("one", "old")).unwrap();
    store.close("old").unwrap();
    store.register("new").unwrap();
    assert!(store.take_next("new").unwrap().is_none());
    assert_eq!(store.result("one").unwrap()["session_live"], false);
}

#[test]
fn unconfirmed_sessions_mark_pending_effects_without_changing_receipt_status() {
    let mut store = store();

    store.register("queued-window").unwrap();
    store.enqueue(&request("queued", "queued-window")).unwrap();
    store
        .database
        .connection
        .execute(
            "UPDATE desktop_agent_sessions SET updated_at_ms=0 WHERE session_id='queued-window'",
            [],
        )
        .unwrap();
    let queued = store.result("queued").unwrap();
    assert_eq!(queued["status"], "queued");
    assert_eq!(queued["session_live"], false);
    assert_eq!(queued["result_state"], "effect_indeterminate");
    assert_eq!(queued["effect_verification_required"], true);

    store.register("running-window").unwrap();
    store
        .enqueue(&request("running", "running-window"))
        .unwrap();
    assert!(store.take_next("running-window").unwrap().is_some());
    store
        .database
        .connection
        .execute(
            "UPDATE desktop_agent_sessions SET updated_at_ms=0 WHERE session_id='running-window'",
            [],
        )
        .unwrap();
    let running = store.result("running").unwrap();
    assert_eq!(running["status"], "running");
    assert_eq!(running["session_live"], false);
    assert_eq!(running["result_state"], "effect_indeterminate");
    assert_eq!(running["effect_verification_required"], true);

    store.register("completed-window").unwrap();
    store
        .enqueue(&request("completed", "completed-window"))
        .unwrap();
    let (completed_request, _) = store.take_next("completed-window").unwrap().unwrap();
    store
        .complete(&completed_request, Ok(json!({"disposition":"applied"})))
        .unwrap();
    store
        .database
        .connection
        .execute(
            "UPDATE desktop_agent_sessions SET updated_at_ms=0 WHERE session_id='completed-window'",
            [],
        )
        .unwrap();
    let completed = store.result("completed").unwrap();
    assert_eq!(completed["status"], "completed");
    assert_eq!(completed["result_state"], "completed");
    assert_eq!(completed["effect_verification_required"], false);

    store.register("replacement-window").unwrap();
    assert!(store.take_next("replacement-window").unwrap().is_none());
    assert_eq!(store.result("queued").unwrap()["status"], "queued");
    assert_eq!(store.result("running").unwrap()["status"], "running");
}

#[test]
fn event_cursor_is_lossless_across_pages_and_other_window_events() {
    let store = store();
    store.register("one").unwrap();
    store.register("two").unwrap();
    for n in 0..125 {
        store
            .event(
                "one",
                "user.message",
                &json!({"text":format!("message {n}")}),
            )
            .unwrap();
        store.event("two", "state.changed", &json!({})).unwrap();
    }
    let first = store.events("one", 0).unwrap();
    assert_eq!(first["events"].as_array().unwrap().len(), 100);
    assert_eq!(first["has_more"], true);
    let second = store
        .events("one", first["next_event_id"].as_i64().unwrap())
        .unwrap();
    assert_eq!(second["events"].as_array().unwrap().len(), 26);
    assert_eq!(second["has_more"], false);
    assert_eq!(
        second["events"].as_array().unwrap().last().unwrap()["payload"]["text"],
        "message 124"
    );
    assert!(
        store
            .events("one", second["next_event_id"].as_i64().unwrap())
            .unwrap()["events"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn dialogue_survives_session_close_with_original_author_and_project() {
    let store = store();
    store.register("one").unwrap();
    store
        .event(
            "one",
            "user.message",
            &json!({"agent_id":"user","text":"Trouve un plan de coupe","project_id":"project-a"}),
        )
        .unwrap();
    store.event("one","agent.message",&json!({"agent_id":"external-agent","text":"Recherche terminée","project_id":"project-a"})).unwrap();
    store.close("one").unwrap();
    store.register("two").unwrap();
    let messages = store.recent_messages().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["payload"]["agent_id"], "user");
    assert_eq!(messages[1]["payload"]["project_id"], "project-a");
}

#[test]
fn invalid_requests_and_unknown_fields_are_refused_before_enqueue() {
    let mut req = request("one", "one");
    req.schema_version = 2;
    assert!(req.validate().is_err());
    req.schema_version = 1;
    req.timeout_ms = 100;
    assert!(req.validate().is_err());
    req.timeout_ms = 1000;
    req.expected_project_id = Some(String::new());
    assert!(req.validate().is_ok());
    let mut value = serde_json::to_value(req).unwrap();
    value["shell"] = json!("anything");
    assert!(serde_json::from_value::<Request>(value).is_err());
    assert!(validate_url("https://example.com/arbitrary-domain").is_ok());
    for url in [
        "file:///C:/test",
        "javascript:1",
        "https://user:password@example.com",
    ] {
        assert!(validate_url(url).is_err());
    }
}

#[test]
fn request_schema_and_serde_agree_on_all_command_variants() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/desktop-command.v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for command in [
        Command::Navigate {
            destination: "module:motion".into(),
        },
        Command::SelectProject {
            project_id: "project-a".into(),
        },
        Command::StudioTimeline {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            clip_id: None,
            playhead_us: None,
            zoom: Some(0.1),
            start_seconds: Some(0.0),
        },
        Command::CanvasRendererAcquire {
            project_id: "project-a".into(),
            lease_id: "lease-a".into(),
            owner_run_id: "run-a".into(),
        },
        Command::CanvasRendererRelease {
            project_id: "project-a".into(),
            lease_id: "lease-a".into(),
            owner_run_id: "run-a".into(),
        },
        Command::CanvasRendererAuthorize {
            project_id: "project-a".into(),
            lease_id: "lease-a".into(),
            owner_run_id: "run-a".into(),
            url: "http://127.0.0.1:3000/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=project-a&runId=run-a&compositionId=composition-a&revision=1&renderMode=cef_osr&tcRenderer=1".into(),
        },
        Command::CanvasRendererQuarantine {
            project_id: "project-a".into(),
            lease_id: "lease-a".into(),
            owner_run_id: "run-a".into(),
        },
        Command::Panel {
            tab: "agents".into(),
        },
        Command::BrowserNavigate {
            url: "https://example.com".into(),
        },
        Command::BrowserMode { controlled: true },
        Command::Refresh,
        Command::Snapshot,
        Command::Input {
            expected_destination: "home".into(),
            event: super::contract::InputEvent::Click { x: 10.0, y: 20.0 },
        },
        Command::Message {
            text: "Résultat".into(),
            project_id: None,
            links: vec![],
            reveal: false,
        },
    ] {
        let mut req = request("one", "one");
        req.command = command;
        req.validate().unwrap();
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "{value}");
        serde_json::from_value::<Request>(value).unwrap();
    }
}

#[test]
fn cancellation_is_atomic_and_completion_retries_do_not_duplicate_events() {
    let mut store = store();
    store.register("one").unwrap();
    store.enqueue(&request("queued", "one")).unwrap();
    assert_eq!(store.cancel("queued").unwrap()["status"], "cancelled");
    assert_eq!(store.cancel("queued").unwrap()["status"], "cancelled");
    assert!(store.take_next("one").unwrap().is_none());
    store.enqueue(&request("active", "one")).unwrap();
    let (request, _) = store.take_next("one").unwrap().unwrap();
    assert!(store.cancel("active").is_err());
    store.complete(&request, Ok(json!({"ok":true}))).unwrap();
    store.complete(&request, Ok(json!({"ok":true}))).unwrap();
    let page = store.events("one", 0).unwrap();
    assert_eq!(
        page["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["kind"] == "command.completed")
            .count(),
        2
    );
}

#[test]
fn timeline_view_command_rejects_invalid_numeric_ranges() {
    let mut req = request("timeline-view", "window-a");
    req.command = Command::StudioTimeline {
        project_id: "project".into(),
        composition_id: "composition".into(),
        clip_id: None,
        playhead_us: Some(17_300_000),
        zoom: Some(16.0),
        start_seconds: Some(16.0),
    };
    assert!(req.validate().is_ok());
    if let Command::StudioTimeline { zoom, .. } = &mut req.command {
        *zoom = Some(0.1);
    }
    assert!(req.validate().is_ok());
    if let Command::StudioTimeline { zoom, .. } = &mut req.command {
        *zoom = Some(0.099);
    }
    assert!(req.validate().is_err());
    if let Command::StudioTimeline { zoom, .. } = &mut req.command {
        *zoom = Some(f32::NAN);
    }
    assert!(req.validate().is_err());
    if let Command::StudioTimeline {
        zoom, playhead_us, ..
    } = &mut req.command
    {
        *zoom = Some(1.0);
        *playhead_us = Some(-1);
    }
    assert!(req.validate().is_err());
}

#[test]
fn studio_reveal_accepts_text_audio_workbench_view() {
    let mut req = request("studio-text-audio", "window-a");
    req.command = Command::StudioReveal {
        project_id: "project".into(),
        view: "text_audio_workbench".into(),
    };
    assert!(req.validate().is_ok());
}

#[test]
fn studio_reveal_accepts_montage_video_view() {
    let mut req = request("studio-montage-video", "window-a");
    req.command = Command::StudioReveal {
        project_id: "project".into(),
        view: "montage_video".into(),
    };
    assert!(req.validate().is_ok());

    req.command = Command::StudioReveal {
        project_id: "project".into(),
        view: "unknown".into(),
    };
    assert!(req.validate().unwrap_err().contains("montage_video"));
}

#[test]
fn studio_preview_command_validates_range_and_target_frames() {
    let mut req = request("studio-preview", "window-a");
    req.command = Command::StudioPreview {
        project_id: "project".into(),
        composition_id: "composition".into(),
        expected_revision: 7,
        start_us: 0,
        end_us: 180_000_000,
        frame_times_us: vec![1_200_000, 2_700_000],
    };
    assert!(req.validate().is_ok());
    if let Command::StudioPreview { end_us, .. } = &mut req.command {
        *end_us = 180_000_001;
    }
    assert!(req.validate().is_err());
}

#[test]
fn studio_preview_command_allows_an_omitted_range_for_native_auto_selection() {
    let command: Command = serde_json::from_value(json!({
        "action": "studio_preview",
        "project_id": "project",
        "composition_id": "composition",
        "expected_revision": 7
    }))
    .unwrap();
    let mut req = request("studio-preview-auto", "window-a");
    req.command = command;
    assert!(req.validate().is_ok());

    if let Command::StudioPreview {
        start_us,
        end_us,
        frame_times_us,
        ..
    } = &req.command
    {
        assert_eq!((*start_us, *end_us), (-1, -1));
        assert!(frame_times_us.is_empty());
    } else {
        panic!("expected a StudioPreview command");
    }

    let partial: Command = serde_json::from_value(json!({
        "action": "studio_preview",
        "project_id": "project",
        "composition_id": "composition",
        "expected_revision": 7,
        "end_us": 1_000_000
    }))
    .unwrap();
    req.command = partial;
    assert!(req.validate().is_err());
}
