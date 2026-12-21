use super::*;
use crate::host_window::HostRect;
use crate::ui_bridge::UiBridgeServer;
use std::sync::mpsc;

#[test]
fn inspect_summary_and_full_validate_against_desktop_inspect_v1_schema() {
    let (tx, _rx) = mpsc::channel();
    let ctx = BridgeContext::new(tx, 4321);
    let schema_str = include_str!("../../schemas/desktop-inspect.v1.schema.json");
    let schema: Value = serde_json::from_str(schema_str).expect("valid schema json");
    let validator = jsonschema::validator_for(&schema).expect("valid schema");

    let summary = handle_desktop_inspect(&json!({ "depth": "summary" }), &ctx).expect("summary");
    assert!(validator.is_valid(&summary), "summary failed schema");

    let full = handle_desktop_inspect(&json!({ "depth": "full" }), &ctx).expect("full");
    assert!(validator.is_valid(&full), "full failed schema");

    let headless = build_headless_inspect(&InspectOptions::default()).expect("headless inspect");
    assert!(validator.is_valid(&headless), "headless failed schema");
}

#[test]
fn inspect_rejects_invalid_depth_and_unknown_domain() {
    let err_depth = parse_inspect_options(Some("bogus"), None).unwrap_err();
    assert!(err_depth.contains("summary, full"));

    let err_dom =
        parse_inspect_options(Some("summary"), Some(&["unknown".to_owned()])).unwrap_err();
    assert!(err_dom.contains("window"));
}

#[test]
fn inspect_has_zero_side_effects_on_script_bridge_and_visuals() {
    let (tx, _rx) = mpsc::channel();
    let ctx = BridgeContext::new(tx, 4321);
    let _ = handle_desktop_inspect(&json!({ "depth": "full" }), &ctx).expect("full");
    assert!(ctx.script_bridge.lock().unwrap().is_none());
}

#[test]
fn ui_state_sync_feeds_desktop_inspect_and_live_snapshot() {
    let (tx, _rx) = mpsc::channel();
    let ctx = BridgeContext::new(tx, 4321);
    let sync_payload = json!({
        "timeline": {
            "playhead_us": 4_200_000,
            "selected_clip_ids": ["clip-a"],
            "work_area": { "in_us": 1_000_000, "out_us": 3_000_000, "duration_us": 2_000_000 }
        },
        "studio": {
            "comparison": { "visible_count": 2 }
        }
    });
    handle_ui_state_sync(&sync_payload, &ctx).expect("sync");
    let inspected = handle_desktop_inspect(&json!({}), &ctx).expect("inspect");
    assert_eq!(inspected["timeline"]["playhead_us"], 4_200_000);
    assert_eq!(inspected["timeline"]["selected_clip_ids"], json!(["clip-a"]));
    assert_eq!(inspected["studio"]["comparison"]["visible_count"], 2);

    if let Ok(server) = UiBridgeServer::start_ephemeral() {
        let mut sites = crate::sites::Workspace::default();
        let live = build_live_heartbeat_state(
            &server,
            &mut sites,
            HostRect {
                left: 0.0,
                top: 0.0,
                width: 1280.0,
                height: 720.0,
            },
            1.0,
        );
        assert_eq!(live["ui_host"], "ui_v2_tao");
        assert!(live["studio"]["composition_render"].is_object());
    }
}

#[test]
fn render_controller_cached_status_and_subrender_are_non_blocking() {
    let ctrl = crate::ui_bridge::render_controller::RenderController::new(None);
    let idle = ctrl.cached_status_snapshot("proj-1");
    assert_eq!(idle["running"], false);
    ctrl.record_subrender_request("proj-1", 100, 500);
    let sub = ctrl.subrender_snapshot("proj-1");
    assert_eq!(sub["pending"], true);
    assert_eq!(sub["start_us"], 100);
}

#[test]
fn silence_manager_latest_summary_returns_idle_without_jobs() {
    let mgr = crate::ui_bridge::studio_silence::SilenceJobManager::new(None);
    let summary = mgr.latest_summary_for_project("proj-1");
    assert_eq!(summary["status"], "idle");
    assert_eq!(summary["running"], false);
}

#[test]
fn settings_show_returns_structured_preferences() {
    let (resp, _) = crate::ui_bridge::handlers::dispatch(
        &crate::ui_bridge::protocol::RpcRequest {
            id: "1".to_owned(),
            method: "settings.show".to_owned(),
            params: json!({}),
        },
        &BridgeContext::new(mpsc::channel().0, 4321),
    );
    let val = resp.result.expect("settings.show ok");
    assert_eq!(val["schema_version"], 1);
    assert!(val["settings"].is_object());
}

#[test]
fn registry_rpc_uses_live_bridge_context() {
    let (tx, _rx) = mpsc::channel();
    let context = BridgeContext::new(tx, 0);
    {
        let mut session = context.session.lock().unwrap();
        session.active_screen = "editing_studio".to_owned();
        session.active_studio_view = "montage_video".to_owned();
    }
    let request = crate::ui_bridge::protocol::RpcRequest {
        id: "1".to_owned(),
        method: "agent.registry.search".to_owned(),
        params: json!({"query": "timeline", "limit": 3}),
    };
    let (response, _) = crate::ui_bridge::handlers::dispatch(&request, &context);
    let result = response.result.expect("search RPC succeeds");
    assert_eq!(result["runtime_context"]["desktop_live"].as_bool(), Some(true));
    assert_eq!(
        result["runtime_context"]["active_screen"].as_str(),
        Some("editing_studio")
    );
    assert_eq!(
        result["runtime_context"]["active_studio_view"].as_str(),
        Some("montage_video")
    );
}
