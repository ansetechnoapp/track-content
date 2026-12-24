use super::{
    RuntimeActorShutdownState,
    contract::{Command, Request, validate_url},
    store::{Store, prune_old_events},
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
        .complete(&received, Ok(json!({"disposition":"applied"})), "desktop")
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
        .complete(&completed_request, Ok(json!({"disposition":"applied"})), "desktop")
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
fn prune_old_events_caps_non_messages_while_preserving_recent_dialogue_messages() {
    let store = store();
    for index in 0..20 {
        store
            .event("window", "state.changed", &json!({"index": index}))
            .unwrap();
    }
    for index in 0..5 {
        store
            .event("window", "agent.message", &json!({"index": index}))
            .unwrap();
    }
    prune_old_events(&store.database.connection, 10, 5).unwrap();

    let count_events = |kind: &str| {
        store
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM desktop_agent_events WHERE kind = ?1",
                [kind],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };
    assert_eq!(count_events("state.changed"), 10);
    assert_eq!(count_events("agent.message"), 5);
    let retained_start: i64 = store
        .database
        .connection
        .query_row(
            "SELECT MIN(event_id) FROM desktop_agent_events WHERE kind = 'state.changed'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(retained_start, 11);

    for index in 0..2_075 {
        store
            .event("window", "state.changed", &json!({"index": index}))
            .unwrap();
    }
    assert_eq!(count_events("state.changed"), 2_000);
    assert_eq!(count_events("agent.message"), 5);
    let latest = store.events("window", 2_099).unwrap();
    assert_eq!(latest["events"].as_array().unwrap().len(), 1);
    assert_eq!(latest["events"][0]["event_id"], 2_100);
    assert_eq!(latest["has_more"], false);
    assert_eq!(store.recent_messages().unwrap().len(), 5);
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
        Command::Navigate {
            destination: "dossier".into(),
        },
        Command::Navigate {
            destination: "project-media".into(),
        },
        Command::Navigate {
            destination: "history".into(),
        },
        Command::Navigate {
            destination: "sites".into(),
        },
        Command::Navigate {
            destination: "module:motion".into(),
        },
        Command::SelectProject {
            project_id: "project-a".into(),
        },
        Command::StudioReveal {
            project_id: "project-a".into(),
            view: "comparison".into(),
        },
        Command::StudioReveal {
            project_id: "project-a".into(),
            view: "rhythm".into(),
        },
        Command::StudioReveal {
            project_id: "project-a".into(),
            view: "code_artefacts".into(),
        },
        Command::StudioPanels {
            project_id: "project-a".into(),
            composition_panel: Some("template".into()),
            rhythm_tool: Some("sequencer".into()),
            workspace_panel_open: Some(true),
            inspector_panel_open: Some(false),
            view_visibility: Some(vec![
                super::contract::StudioViewVisibility {
                    view: "rhythm".into(),
                    visible: true,
                },
                super::contract::StudioViewVisibility {
                    view: "code_artefacts".into(),
                    visible: false,
                },
            ]),
            design_board_columns: Some(5),
        },
        Command::StudioTimeline {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            clip_id: None,
            playhead_us: None,
            zoom: Some(0.1),
            start_seconds: Some(0.0),
            selected_clip_ids: None,
            selected_track_id: None,
            snap_enabled: None,
            main_track_magnet_enabled: None,
            work_area: None,
        },
        Command::StudioTimeline {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            clip_id: Some("clip-a".into()),
            playhead_us: Some(1_000_000),
            zoom: None,
            start_seconds: None,
            selected_clip_ids: Some(vec!["clip-a".into(), "clip-b".into()]),
            selected_track_id: Some("track-1".into()),
            snap_enabled: Some(true),
            main_track_magnet_enabled: Some(false),
            work_area: Some(super::contract::WorkAreaCommand::Set {
                in_us: 1_000_000,
                out_us: 4_000_000,
                track_ids: vec!["track-1".into()],
            }),
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::Undo,
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::DeleteSelected { ripple: true },
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::StepFrames { frames: -2 },
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::StepSeconds { seconds: 0.5 },
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::SeekStart,
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::SeekEnd,
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::Create {},
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::Select {
                composition_id: "composition-a".into(),
            },
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::Rename {
                composition_id: "composition-a".into(),
                name: "Chronologie principale".into(),
            },
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::Duplicate {
                composition_id: "composition-a".into(),
            },
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::SetPrimary {
                composition_id: "composition-a".into(),
            },
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::Reorder {
                composition_ids: vec!["composition-b".into(), "composition-a".into()],
            },
        },
        Command::StudioChronology {
            project_id: "project-a".into(),
            operation: super::contract::StudioChronologyOperation::Delete {
                composition_id: "composition-a".into(),
                expected_revision: 7,
            },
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
        Command::Panel {
            tab: "dossier".into(),
        },
        Command::ShellPreferences {
            preferences: super::contract::ShellPreferences {
                ui_appearance: Some(super::contract::ShellAppearance::Auto),
                panel_visible: Some(true),
                panel_dock: Some(super::contract::ShellPanelDock::Right),
                ..super::contract::ShellPreferences::default()
            },
        },
        Command::WorkPanelControl {
            operation: super::contract::WorkPanelOperation::CloseTab {
                tab: "dossier".into(),
            },
        },
        Command::WorkPanelControl {
            operation: super::contract::WorkPanelOperation::OpenDossier {
                folder_id: "00000016".into(),
                active_document: Some("prompt:scene-01.md".into()),
            },
        },
        Command::WorkPanelControl {
            operation: super::contract::WorkPanelOperation::SelectDocument {
                active_document: "users.md".into(),
            },
        },
        Command::WorkPanelControl {
            operation: super::contract::WorkPanelOperation::OpenMedia {
                path: "C:/medias/00000016/01_sources/images/source.png".into(),
            },
        },
        Command::WorkPanelControl {
            operation: super::contract::WorkPanelOperation::OpenArtifactPreview {
                artifact_id: "artifact-0f3b7c21".into(),
            },
        },
        Command::WorkPanelControl {
            operation: super::contract::WorkPanelOperation::CloseMedia {},
        },
        Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action: super::contract::TimelineLiveAction::Play,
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
fn lot1_chronology_and_transport_validation_rejects_unsafe_values() {
    for live_action in [
        super::contract::TimelineLiveAction::StepFrames { frames: 0 },
        super::contract::TimelineLiveAction::StepFrames { frames: 10_001 },
        super::contract::TimelineLiveAction::StepSeconds { seconds: 0.0 },
        super::contract::TimelineLiveAction::StepSeconds { seconds: f64::NAN },
        super::contract::TimelineLiveAction::StepSeconds { seconds: f64::INFINITY },
        super::contract::TimelineLiveAction::StepSeconds { seconds: 3600.1 },
    ] {
        let mut req = request("invalid-transport", "window-a");
        req.command = Command::StudioTimelineAction {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            live_action,
        };
        assert!(req.validate().is_err());
    }

    let mut req = request("invalid-chronology", "window-a");
    req.command = Command::StudioChronology {
        project_id: "project-a".into(),
        operation: super::contract::StudioChronologyOperation::Rename {
            composition_id: "composition-a".into(),
            name: "   ".into(),
        },
    };
    assert!(req.validate().is_err());

    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/desktop-command.v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for live_action in [
        json!({"step_frames": {"frames": 0}}),
        json!({"step_frames": {"frames": 10001}}),
        json!({"step_seconds": {"seconds": 0}}),
        json!({"step_seconds": {"seconds": 3601}}),
        json!({"seek_start": {}}),
    ] {
        let value = json!({
            "schema_version": 1,
            "request_id": "invalid-transport",
            "session_id": "window-a",
            "agent_id": "test-agent",
            "command": {
                "action": "studio_timeline_action",
                "project_id": "project-a",
                "composition_id": "composition-a",
                "live_action": live_action,
            },
        });
        assert!(!validator.is_valid(&value), "schema accepted {value}");
    }

    let mut value = request("invalid-chronology", "window-a");
    value.command = Command::StudioChronology {
        project_id: "project-a".into(),
        operation: super::contract::StudioChronologyOperation::Create {},
    };
    let mut value = serde_json::to_value(value).unwrap();
    value["command"]["operation"]["unexpected"] = json!(true);
    assert!(
        serde_json::from_value::<Request>(value.clone()).is_err(),
        "unknown chronology field accepted: {value}"
    );
    assert!(!validator.is_valid(&value));

    let delete_without_revision = json!({
        "schema_version": 1,
        "request_id": "invalid-chronology",
        "session_id": "window-a",
        "agent_id": "test-agent",
        "command": {
            "action": "studio_chronology",
            "project_id": "project-a",
            "operation": {"action": "delete", "composition_id": "composition-a"},
        },
    });
    assert!(serde_json::from_value::<Request>(delete_without_revision.clone()).is_err());
    assert!(!validator.is_valid(&delete_without_revision));
}

#[test]
fn studio_reveal_and_panel_commands_cover_every_real_view() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/desktop-command.v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for view in [
        "design",
        "frame",
        "video",
        "montage_video",
        "comparison",
        "timeline",
        "text_audio_workbench",
        "audio_workbench",
        "script_visuals",
        "rhythm",
        "code_artefacts",
    ] {
        let mut req = request("studio-view", "window-a");
        req.command = Command::StudioReveal {
            project_id: "project-a".into(),
            view: view.into(),
        };
        req.validate().unwrap_or_else(|error| panic!("{view}: {error}"));
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "schema rejects view {view}: {value}");
    }

    for panel in [
        "sequences", "media", "audio", "text", "texte", "captions", "transitions", "effects",
        "filters", "adjustment", "template", "templates", "quiz", "skills", "library",
    ] {
        let mut req = request("studio-panel", "window-a");
        req.command = Command::StudioPanels {
            project_id: "project-a".into(),
            composition_panel: Some(panel.into()),
            rhythm_tool: None,
            workspace_panel_open: None,
            inspector_panel_open: None,
            view_visibility: None,
            design_board_columns: None,
        };
        req.validate().unwrap_or_else(|error| panic!("{panel}: {error}"));
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "schema rejects panel {panel}: {value}");
    }
    for tool in ["broll", "recap", "sequencer"] {
        let mut req = request("studio-rhythm-tool", "window-a");
        req.command = Command::StudioPanels {
            project_id: "project-a".into(),
            composition_panel: None,
            rhythm_tool: Some(tool.into()),
            workspace_panel_open: None,
            inspector_panel_open: None,
            view_visibility: None,
            design_board_columns: None,
        };
        req.validate().unwrap_or_else(|error| panic!("{tool}: {error}"));
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "schema rejects rhythm tool {tool}: {value}");
    }
    for columns in 1..=6 {
        let mut req = request("studio-columns", "window-a");
        req.command = Command::StudioPanels {
            project_id: "project-a".into(),
            composition_panel: None,
            rhythm_tool: None,
            workspace_panel_open: None,
            inspector_panel_open: None,
            view_visibility: None,
            design_board_columns: Some(columns),
        };
        req.validate().unwrap();
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "schema rejects columns {columns}: {value}");
    }

    let mut req = request("studio-panels", "window-a");
    req.command = Command::StudioPanels {
        project_id: "project-a".into(),
        composition_panel: None,
        rhythm_tool: None,
        workspace_panel_open: None,
        inspector_panel_open: None,
        view_visibility: Some(vec![super::contract::StudioViewVisibility {
            view: "rhythm".into(),
            visible: false,
        }]),
        design_board_columns: None,
    };
    req.validate().unwrap();
    let value = serde_json::to_value(&req).unwrap();
    assert!(validator.is_valid(&value), "schema rejects studio_panels: {value}");

    if let Command::StudioPanels { view_visibility, .. } = &mut req.command {
        *view_visibility = Some(vec![super::contract::StudioViewVisibility {
            view: "unknown".into(),
            visible: true,
        }]);
    }
    assert!(req.validate().is_err());

    req.command = Command::StudioPanels {
        project_id: "project-a".into(),
        composition_panel: None,
        rhythm_tool: None,
        workspace_panel_open: None,
        inspector_panel_open: None,
        view_visibility: None,
        design_board_columns: Some(7),
    };
    assert!(req.validate().is_err());
    if let Command::StudioPanels { design_board_columns, .. } = &mut req.command {
        *design_board_columns = Some(0);
    }
    assert!(req.validate().is_err());

    req.command = Command::StudioPanels {
        project_id: "project-a".into(),
        composition_panel: None,
        rhythm_tool: None,
        workspace_panel_open: None,
        inspector_panel_open: None,
        view_visibility: None,
        design_board_columns: None,
    };
    assert!(req.validate().is_err());
    let value = serde_json::to_value(req).unwrap();
    assert!(!validator.is_valid(&value), "schema accepted empty studio_panels: {value}");
    let value = json!({
        "schema_version": 1,
        "request_id": "lot5-request",
        "session_id": "lot5-session",
        "agent_id": "lot5-test",
        "command": {
            "action": "work_panel_control",
            "operation": {"action": "close_media", "path": "C:/media/source.png"},
        },
    });
    assert!(
        serde_json::from_value::<super::contract::Request>(value.clone()).is_err(),
        "serde accepted close_media with a path: {value}"
    );
    assert!(
        !validator.is_valid(&value),
        "schema accepted close_media with a path: {value}"
    );
}

#[test]
fn desktop_live_capabilities_schema_lists_studio_panels_and_lot_5_controls() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../schemas/agent-capabilities.v1.schema.json"
    ))
    .unwrap();
    let live_schema = schema["$defs"]["nativeFeatures"]["properties"]["desktop_live"].clone();
    let validator = jsonschema::validator_for(&live_schema).unwrap();
    let capabilities = super::contract::capabilities();
    assert!(validator.is_valid(&capabilities), "{capabilities}");
    for action in [
        "studio_panels",
        "studio_chronology",
        "shell_preferences",
        "work_panel_control",
    ] {
        assert!(capabilities["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value.as_str() == Some(action)));
    }
    assert!(capabilities["panel_tabs"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("dossier")));
    assert!(capabilities["destinations"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("dossier")));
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
    store.complete(&request, Ok(json!({"ok":true})), "desktop").unwrap();
    store.complete(&request, Ok(json!({"ok":true})), "desktop").unwrap();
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
        selected_clip_ids: None,
        selected_track_id: None,
        snap_enabled: None,
        main_track_magnet_enabled: None,
        work_area: None,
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

    let over_limit: Vec<String> = (0..257).map(|i| format!("clip-{i}")).collect();
    req.command = Command::StudioTimeline {
        project_id: "project".into(),
        composition_id: "composition".into(),
        clip_id: None,
        playhead_us: None,
        zoom: None,
        start_seconds: None,
        selected_clip_ids: Some(over_limit),
        selected_track_id: None,
        snap_enabled: None,
        main_track_magnet_enabled: None,
        work_area: None,
    };
    assert!(req.validate().is_err());

    req.command = Command::StudioTimeline {
        project_id: "project".into(),
        composition_id: "composition".into(),
        clip_id: Some("clip-a".into()),
        playhead_us: None,
        zoom: None,
        start_seconds: None,
        selected_clip_ids: Some(vec!["clip-b".into()]),
        selected_track_id: None,
        snap_enabled: None,
        main_track_magnet_enabled: None,
        work_area: None,
    };
    assert!(req.validate().is_err());

    assert!(
        serde_json::from_value::<super::contract::TimelineLiveAction>(json!({
            "delete_selected": { "ripple": true, "extra": 1 }
        }))
        .is_err()
    );

    let set_all_tracks = Command::StudioTimeline {
        project_id: "project".into(),
        composition_id: "composition".into(),
        clip_id: None,
        playhead_us: None,
        zoom: None,
        start_seconds: None,
        selected_clip_ids: None,
        selected_track_id: None,
        snap_enabled: None,
        main_track_magnet_enabled: None,
        work_area: Some(super::contract::WorkAreaCommand::SetTracks {
            track_ids: vec![],
        }),
    };
    req.command = set_all_tracks;
    assert!(req.validate().is_ok());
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

#[test]
fn studio_panels_rejects_design_and_frame_duplicate_visibility_override() {
    let command: Command = serde_json::from_value(json!({
        "action": "studio_panels",
        "project_id": "project",
        "view_visibility": [
            { "view": "design", "visible": true },
            { "view": "frame", "visible": false }
        ]
    }))
    .unwrap();
    let mut req = request("studio-panels-dup-view", "window-a");
    req.command = command;
    let error = req.validate().unwrap_err();
    assert!(error.contains("répéter"), "unexpected error: {error}");
}

#[test]
fn lot2_render_silence_and_speech_commands_round_trip_and_validate() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/desktop-command.v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for command in [
        Command::StudioRenderControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioRenderOperation::StartFullExport {
                composition_id: "composition-a".into(),
                expected_revision: 3,
            },
        },
        Command::StudioRenderControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioRenderOperation::CancelExport {},
        },
        Command::StudioRenderControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioRenderOperation::StartWorkAreaSubrender {
                composition_id: "composition-a".into(),
                expected_revision: 3,
                in_us: Some(1_000_000),
                out_us: Some(9_000_000),
            },
        },
        Command::StudioRenderControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioRenderOperation::StopSubrender {},
        },
        Command::StudioSilenceControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSilenceOperation::Analyze {
                composition_id: "composition-a".into(),
                clip_id: "clip-a".into(),
                threshold_db: Some(-36.0),
                minimum_silence_seconds: Some(0.6),
                edge_padding_seconds: Some(0.12),
            },
        },
        Command::StudioSilenceControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSilenceOperation::SetRangeIncluded {
                index: 0,
                included: false,
            },
        },
        Command::StudioSilenceControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSilenceOperation::Apply {
                composition_id: "composition-a".into(),
                expected_revision: 3,
                confirm_full_clip_removal: true,
            },
        },
        Command::StudioSpeechControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSpeechOperation::Analyze {
                composition_id: "composition-a".into(),
                clip_id: "clip-a".into(),
                sensitivity: Some(super::contract::StudioSpeechSensitivity::Agressif),
            },
        },
        Command::StudioSpeechControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSpeechOperation::SetCategory {
                segment_index: 2,
                category: super::contract::StudioSpeechCategory::SpokenHidden,
            },
        },
        Command::StudioSpeechControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSpeechOperation::Reset {},
        },
    ] {
        let mut req = request("lot2", "window-a");
        req.command = command;
        req.validate().unwrap();
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "{value}");
        serde_json::from_value::<Request>(value).unwrap();
    }
}

#[test]
fn lot2_audio_analysis_commands_reject_out_of_range_values_and_unknown_fields() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/desktop-command.v1.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();

    let mut req = request("silence", "window-a");
    req.command = Command::StudioSilenceControl {
        project_id: "project-a".into(),
        operation: super::contract::StudioSilenceOperation::Analyze {
            composition_id: "composition-a".into(),
            clip_id: "clip-a".into(),
            threshold_db: Some(-5.0),
            minimum_silence_seconds: None,
            edge_padding_seconds: None,
        },
    };
    assert!(req.validate().is_err());
    if let Command::StudioSilenceControl {
        operation: super::contract::StudioSilenceOperation::Analyze { threshold_db, .. },
        ..
    } = &mut req.command
    {
        *threshold_db = Some(-36.0);
    }
    req.validate().unwrap();
    if let Command::StudioSilenceControl {
        operation: super::contract::StudioSilenceOperation::Analyze {
            minimum_silence_seconds,
            ..
        },
        ..
    } = &mut req.command
    {
        *minimum_silence_seconds = Some(0.1);
    }
    assert!(req.validate().is_err());
    if let Command::StudioSilenceControl {
        operation: super::contract::StudioSilenceOperation::Analyze {
            minimum_silence_seconds,
            edge_padding_seconds,
            ..
        },
        ..
    } = &mut req.command
    {
        *minimum_silence_seconds = Some(0.6);
        *edge_padding_seconds = Some(0.75);
    }
    assert!(req.validate().is_err());

    let mut req = request("render", "window-a");
    req.command = Command::StudioRenderControl {
        project_id: "project-a".into(),
        operation: super::contract::StudioRenderOperation::StartWorkAreaSubrender {
            composition_id: "composition-a".into(),
            expected_revision: 1,
            in_us: Some(0),
            out_us: None,
        },
    };
    assert!(req.validate().is_err());
    if let Command::StudioRenderControl {
        operation: super::contract::StudioRenderOperation::StartWorkAreaSubrender { out_us, .. },
        ..
    } = &mut req.command
    {
        *out_us = Some(500_000);
    }
    assert!(req.validate().is_err());
    if let Command::StudioRenderControl {
        operation: super::contract::StudioRenderOperation::StartWorkAreaSubrender { out_us, .. },
        ..
    } = &mut req.command
    {
        *out_us = Some(31_000_000);
    }
    assert!(req.validate().is_err());
    if let Command::StudioRenderControl {
        operation: super::contract::StudioRenderOperation::StartWorkAreaSubrender { out_us, .. },
        ..
    } = &mut req.command
    {
        *out_us = Some(4_000_000);
    }
    req.validate().unwrap();

    let partial_range = json!({
        "schema_version": 1,
        "request_id": "render",
        "session_id": "window-a",
        "agent_id": "test-agent",
        "command": {
            "action": "studio_render_control",
            "project_id": "project-a",
            "operation": {
                "action": "start_work_area_subrender",
                "composition_id": "composition-a",
                "expected_revision": 1,
                "in_us": 0
            }
        }
    });
    assert!(
        !validator.is_valid(&partial_range),
        "schema accepted a half-open work area range"
    );

    let invalid_category = json!({
        "schema_version": 1,
        "request_id": "speech",
        "session_id": "window-a",
        "agent_id": "test-agent",
        "command": {
            "action": "studio_speech_control",
            "project_id": "project-a",
            "operation": {"action": "set_category", "segment_index": 0, "category": "spoken"}
        }
    });
    assert!(serde_json::from_value::<Request>(invalid_category.clone()).is_err());
    assert!(!validator.is_valid(&invalid_category));

    let unknown_field = json!({
        "schema_version": 1,
        "request_id": "silence",
        "session_id": "window-a",
        "agent_id": "test-agent",
        "command": {
            "action": "studio_silence_control",
            "project_id": "project-a",
            "operation": {"action": "cancel", "index": 0}
        }
    });
    assert!(serde_json::from_value::<Request>(unknown_field.clone()).is_err());
    assert!(!validator.is_valid(&unknown_field));
}

#[test]
fn desktop_live_capabilities_advertise_the_lot2_studio_controls() {
    let capabilities = super::contract::capabilities();
    let actions = capabilities["actions"].as_array().unwrap();
    for action in [
        "studio_render_control",
        "studio_silence_control",
        "studio_speech_control",
    ] {
        assert!(
            actions.iter().any(|value| value.as_str() == Some(action)),
            "capabilities miss {action}"
        );
    }
    for key in ["render_control", "silence_control", "speech_control"] {
        assert!(
            capabilities["studio"].get(key).is_some(),
            "capabilities studio.{key} is missing"
        );
    }
}

#[test]
fn desktop_live_capabilities_advertise_the_lot3_studio_controls() {
    let capabilities = super::contract::capabilities();
    let actions = capabilities["actions"].as_array().unwrap();
    for action in [
        "studio_video_capture_control",
        "studio_script_visuals_control",
    ] {
        assert!(
            actions.iter().any(|value| value.as_str() == Some(action)),
            "capabilities miss {action}"
        );
    }
    for key in ["video_capture_control", "script_visuals_control"] {
        assert!(
            capabilities["studio"].get(key).is_some(),
            "capabilities studio.{key} is missing"
        );
    }
}
fn lot4_validator() -> jsonschema::Validator {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/desktop-command.v1.schema.json")).unwrap();
    jsonschema::validator_for(&schema).unwrap()
}

#[test]
fn lot4_gemini_skills_capcut_and_browser_commands_round_trip_and_validate() {
    let validator = lot4_validator();
    for command in [
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::OpenGemini {
                text: "Bonjour".into(),
                voice: "Kore".into(),
                style: String::new(),
                model: String::new(),
                max_chars_per_chunk: Some(6_000),
            },
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::GenerateGemini {
                text: "Bonjour".into(),
                purpose: super::contract::StudioTtsPurpose::Audition,
                voice: "Kore".into(),
                style: "posé".into(),
                model: String::new(),
                max_chars_per_chunk: None,
                authorization: "demande-explicite".into(),
            },
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::ApproveGemini {
                purpose: super::contract::StudioTtsPurpose::Narration,
            },
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::InsertGemini {},
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::ResetGemini {},
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::RegenerateCandidate {
                clip_id: "clip-a".into(),
                text: Some("Nouveau texte".into()),
                edge_rate: Some(-10),
            },
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::RefreshProjectResults {},
        },
        Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::ReviewProjectResult {
                request_id: "request-a".into(),
                composition_id: "composition-a".into(),
                review_status: "approved".into(),
            },
        },
        Command::StudioSkillsControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSkillsOperation::OpenGuide {
                section: crate::editing_studio::SkillSection::TextMotion,
                skill_id: "kinetic_title".into(),
            },
        },
        Command::StudioSkillsControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSkillsOperation::RestoreAll {
                section: crate::editing_studio::SkillSection::Audio,
            },
        },
        Command::StudioSkillsControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioSkillsOperation::HardDelete {
                section: crate::editing_studio::SkillSection::Audio,
                id: "custom_old_1".into(),
                confirm: true,
            },
        },
        Command::StudioCapcutControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioCapcutOperation::RunPreflight {},
        },
        Command::StudioCapcutControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioCapcutOperation::ImportCaptions {},
        },
        Command::StudioCapcutControl {
            project_id: "project-a".into(),
            operation: super::contract::StudioCapcutOperation::SetTransitionWorkspace { open: true },
        },
        Command::BrowserControl {
            operation: super::contract::BrowserControlOperation::NewTab {},
        },
        Command::BrowserControl {
            operation: super::contract::BrowserControlOperation::ActivateTab {
                page_id: "12".into(),
            },
        },
        Command::BrowserControl {
            operation: super::contract::BrowserControlOperation::Navigation {
                direction: super::contract::BrowserNavDirection::Reload,
            },
        },
        Command::BrowserControl {
            operation: super::contract::BrowserControlOperation::CreateSession {
                name: "Veille".into(),
            },
        },
        Command::BrowserControl {
            operation: super::contract::BrowserControlOperation::EnsureBookmarkFolder {
                request_id: "request-a".into(),
            },
        },
    ] {
        let mut req = request("lot4", "window-a");
        req.command = command;
        req.validate().unwrap();
        let value = serde_json::to_value(req).unwrap();
        assert!(validator.is_valid(&value), "{value}");
        serde_json::from_value::<Request>(value).unwrap();
    }
}

#[test]
fn lot4_gemini_regeneration_and_browser_values_are_rejected() {
    let mut gemini = request("gemini", "window-a");
    gemini.command = Command::StudioAudioTts {
        project_id: "project-a".into(),
        operation: super::contract::StudioAudioTtsOperation::GenerateGemini {
            text: "Bonjour".into(),
            purpose: super::contract::StudioTtsPurpose::Audition,
            voice: "Kore".into(),
            style: String::new(),
            model: String::new(),
            max_chars_per_chunk: None,
            authorization: String::new(),
        },
    };
    assert!(
        gemini
            .validate()
            .unwrap_err()
            .contains("demande-explicite")
    );

    for max_chars in [Some(499), Some(12_001)] {
        gemini.command = Command::StudioAudioTts {
            project_id: "project-a".into(),
            operation: super::contract::StudioAudioTtsOperation::OpenGemini {
                text: "Bonjour".into(),
                voice: "Kore".into(),
                style: String::new(),
                model: String::new(),
                max_chars_per_chunk: max_chars,
            },
        };
        assert!(gemini.validate().unwrap_err().contains("500"));
    }

    let mut candidate = request("candidate", "window-a");
    candidate.command = Command::StudioAudioTts {
        project_id: "project-a".into(),
        operation: super::contract::StudioAudioTtsOperation::RegenerateCandidate {
            clip_id: "clip-a".into(),
            text: Some("   ".into()),
            edge_rate: Some(101),
        },
    };
    assert!(candidate.validate().is_err());

    let mut review = request("review", "window-a");
    review.command = Command::StudioAudioTts {
        project_id: "project-a".into(),
        operation: super::contract::StudioAudioTtsOperation::ReviewProjectResult {
            request_id: "request-a".into(),
            composition_id: "composition-a".into(),
            review_status: "published".into(),
        },
    };
    assert!(review.validate().unwrap_err().contains("review_status"));

    let mut session = request("session", "window-a");
    session.command = Command::BrowserControl {
        operation: super::contract::BrowserControlOperation::CreateSession {
            name: "x".repeat(49),
        },
    };
    assert!(session.validate().unwrap_err().contains("48"));

    session.command = Command::BrowserControl {
        operation: super::contract::BrowserControlOperation::RenameSession {
            session_id: "session-a".into(),
            name: "   ".into(),
        },
    };
    assert!(session.validate().is_err());

    session.command = Command::BrowserControl {
        operation: super::contract::BrowserControlOperation::ActivateTab {
            page_id: "invalid page".into(),
        },
    };
    assert!(session.validate().is_err());

    let mut skill = request("skill", "window-a");
    skill.command = Command::StudioSkillsControl {
        project_id: "project-a".into(),
        operation: super::contract::StudioSkillsOperation::Create {
            section: crate::editing_studio::SkillSection::VideoMontage,
            skill: super::contract::StudioSkillInput {
                name_fr: String::new(),
                category_fr: "Montage".into(),
                summary_fr: "Résumé".into(),
                intent_fr: "Intention".into(),
                use_when_fr: "Quand".into(),
                prompt_template_fr: "Prompt".into(),
                markdown_guide: String::new(),
            },
        },
    };
    assert!(skill.validate().unwrap_err().contains("name_fr"));
}

#[test]
fn lot4_capabilities_advertise_skills_capcut_and_browser_and_match_the_schema_enum() {
    let capabilities = super::contract::capabilities();
    let actions = capabilities["actions"].as_array().unwrap();
    for action in [
        "studio_skills_control",
        "studio_capcut_control",
        "browser_control",
    ] {
        assert!(
            actions.iter().any(|value| value.as_str() == Some(action)),
            "capabilities miss {action}"
        );
    }
    for key in ["skills_control", "capcut_control", "audio_gemini"] {
        assert!(
            capabilities["studio"].get(key).is_some(),
            "capabilities studio.{key} is missing"
        );
    }
    assert!(capabilities["browser"]["control"].is_string());

    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../schemas/agent-capabilities.v1.schema.json"))
            .unwrap();
    let published = schema["$defs"]["nativeFeatures"]["properties"]["desktop_live"]["properties"]
        ["actions"]["items"]["enum"]
        .as_array()
        .unwrap();
    for action in ["studio_skills_control", "studio_capcut_control", "browser_control"] {
        assert!(
            published.iter().any(|value| value.as_str() == Some(action)),
            "agent-capabilities schema miss {action}"
        );
    }
}
