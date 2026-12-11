    use super::{
        AgentLiveBridge, AgentWorkspace, build_live_state_snapshot, execute_live_request,
        map_destination_to_screen, map_screen_to_destination, map_studio_view,
    };
    use crate::agent_runtime::actor::UiDecision;
    use crate::agent_runtime::contract::{Command, Request as PendingRequest};
    use crate::host_window::{HostRect, HostWakeup};
    use crate::ui_bridge::UiBridgeServer;

    fn test_pending_request() -> PendingRequest {
        PendingRequest {
            schema_version: 1,
            request_id: "fast-tick-test".to_owned(),
            agent_id: "agent-test".to_owned(),
            session_id: "session-test".to_owned(),
            expected_project_id: None,
            timeout_ms: 500,
            command: Command::Navigate {
                destination: "home".to_owned(),
            },
        }
    }

    #[test]
    fn agent_live_fast_tick_only_tracks_pending_work() {
        let mut live = AgentLiveBridge {
            workspace: AgentWorkspace::default(),
            last_poll_at: None,
            deferred_ui_request: None,
            last_published_status: None,
            osr_leases: crate::ui_v2::agent_live_osr::CanvasRendererLeaseManager::default(),
        };
        assert!(!live.needs_fast_tick());

        live.deferred_ui_request = Some((test_pending_request(), i64::MAX));
        assert!(live.needs_fast_tick());
        live.deferred_ui_request = None;

        live.workspace.pending_completion =
            Some((test_pending_request(), Ok(serde_json::json!({}))));
        assert!(live.needs_fast_tick());
    }

    fn run_test_req(
        req: PendingRequest,
        expires: i64,
        snapshot: &serde_json::Value,
        bridge: &UiBridgeServer,
        sites: &mut crate::sites::Workspace,
        wakeup: &HostWakeup,
    ) -> UiDecision {
        execute_live_request(
            req,
            expires,
            snapshot,
            bridge,
            sites,
            wakeup,
            &mut None,
            &mut crate::ui_v2::agent_live_osr::CanvasRendererLeaseManager::default(),
            #[cfg(windows)]
            &mut crate::webview_host::EmbeddedWebViewHost::default(),
            #[cfg(windows)]
            None,
            1.0,
        )
    }

    #[test]
    fn live_state_snapshot_satisfies_agent_control_contract() {
        let bridge = UiBridgeServer::start_ephemeral().unwrap();
        let mut sites = crate::sites::Workspace::default();
        let hyperframes = crate::hyperframes_studio::Workspace::default();
        let snapshot = build_live_state_snapshot(
            &bridge,
            &mut sites,
            &hyperframes,
            HostRect::from_min_size(0.0, 0.0, 1360.0, 860.0),
            1.0,
        );
        assert_eq!(snapshot["live_contract_revision"], 1);
        assert_eq!(snapshot["ui_host"], "ui_v2_tao");
        assert!(snapshot.get("project_id").is_some());
        assert!(snapshot.get("studio").is_some());
        assert!(snapshot.get("destination").is_some());
    }

    #[test]
    fn destination_and_studio_view_mapping_covers_all_canonical_aliases() {
        assert_eq!(map_destination_to_screen("editing-studio"), Some("editing_studio"));
        assert_eq!(map_destination_to_screen("sites"), Some("browser"));
        assert_eq!(map_destination_to_screen("scripts"), Some("agent_scripts"));
        assert_eq!(map_screen_to_destination("browser"), "sites");
        assert_eq!(map_studio_view("design"), "frame_review");
        assert_eq!(map_studio_view("frame"), "frame_review");
        assert_eq!(map_studio_view("text_audio_workbench"), "text_audio_workshop");
        assert_eq!(map_studio_view("audio_workbench"), "audio_workshop");
    }

    #[test]
    fn navigate_and_message_commands_emit_push_events_and_complete() {
        let bridge = UiBridgeServer::start_ephemeral().unwrap();
        let mut sites = crate::sites::Workspace::default();
        let hyperframes = crate::hyperframes_studio::Workspace::default();
        let wakeup = HostWakeup::noop();
        let snapshot = build_live_state_snapshot(
            &bridge,
            &mut sites,
            &hyperframes,
            HostRect::from_min_size(0.0, 0.0, 1360.0, 860.0),
            1.0,
        );
        let future = crate::agent_runtime::store::now_ms() + 60_000;

        let nav_req = PendingRequest {
            schema_version: 1,
            request_id: "req-nav-1".to_owned(),
            agent_id: "agent-1".to_owned(),
            session_id: "sess-1".to_owned(),
            expected_project_id: None,
            timeout_ms: 5_000,
            command: Command::Navigate {
                destination: "editing-studio".to_owned(),
            },
        };
        let nav_decision = run_test_req(nav_req, future, &snapshot, &bridge, &mut sites, &wakeup);
        assert!(matches!(nav_decision, UiDecision::Completed { .. }));
        assert_eq!(bridge.active_screen(), "editing_studio");

        let msg_req = PendingRequest {
            schema_version: 1,
            request_id: "req-msg-1".to_owned(),
            agent_id: "agent-1".to_owned(),
            session_id: "sess-1".to_owned(),
            expected_project_id: None,
            timeout_ms: 5_000,
            command: Command::Message {
                text: "Bonjour depuis Lot A1".to_owned(),
                project_id: None,
                links: Vec::new(),
                reveal: true,
            },
        };
        let msg_decision = run_test_req(msg_req, future, &snapshot, &bridge, &mut sites, &wakeup);
        match msg_decision {
            UiDecision::Completed { event, .. } => {
                assert_eq!(event.as_ref().map(|(name, _)| name.as_str()), Some("agent.message"));
            }
            other => panic!("Expected Completed, got {other:?}"),
        }
    }

    #[test]
    fn shell_preferences_maps_to_settings_and_layout_rpcs() {
        let bridge = UiBridgeServer::start_ephemeral().unwrap();
        let mut sites = crate::sites::Workspace::default();
        let hyperframes = crate::hyperframes_studio::Workspace::default();
        let wakeup = HostWakeup::noop();
        let snapshot = build_live_state_snapshot(
            &bridge,
            &mut sites,
            &hyperframes,
            HostRect::from_min_size(0.0, 0.0, 1360.0, 860.0),
            1.0,
        );
        let future = crate::agent_runtime::store::now_ms() + 60_000;
        let prefs = crate::agent_runtime::contract::ShellPreferences {
            browser_restore_tabs: Some(true),
            panel_visible: Some(false),
            ..Default::default()
        };
        let req = PendingRequest {
            schema_version: 1,
            request_id: "req-prefs-1".to_owned(),
            agent_id: "agent-1".to_owned(),
            session_id: "sess-1".to_owned(),
            expected_project_id: None,
            timeout_ms: 5_000,
            command: Command::ShellPreferences { preferences: prefs },
        };
        let decision = run_test_req(req, future, &snapshot, &bridge, &mut sites, &wakeup);
        match decision {
            UiDecision::Completed { outcome, .. } => {
                let val = outcome.expect("ShellPreferences should succeed");
                assert!(val.get("settings").is_some());
                assert!(val.get("layout").is_some());
            }
            other => panic!("Expected Completed, got {other:?}"),
        }
    }