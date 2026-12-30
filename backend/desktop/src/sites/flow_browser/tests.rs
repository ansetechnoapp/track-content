//! Tests unitaires de `flow_browser` (cycle de vie, restauration, snapshots et schéma).

use super::{
    DEFAULT_SESSION_ID, FlowBrowser, PageState, ProjectPollResult, SnapshotIoRequest,
    SnapshotIoResult, StartupPage, destination, media_import, project_poll_matches_request,
    session_start_is_current,
};

fn failed_five_page_startup() -> FlowBrowser {
    let mut browser = FlowBrowser {
        startup_pages: vec![
            StartupPage::lazy(PageState::new("https://example.org/one", DEFAULT_SESSION_ID)),
            StartupPage::lazy(PageState::new("https://example.org/two", "work")),
            StartupPage::lazy(PageState::new("https://example.org/three", DEFAULT_SESSION_ID)),
            StartupPage::lazy(PageState::new("https://example.org/four", "research")),
            StartupPage::lazy(PageState::new("https://example.org/five", "work")),
        ],
        startup_active_index: 3,
        requested_url: "https://example.org/four".to_owned(),
        restore_on_next_open: false,
        ..FlowBrowser::default()
    };
    assert!(browser.schedule_startup_retry());
    browser.pending_open = false;
    browser.set_error_feedback("Chromium startup failed again");
    browser
}

#[test]
fn flow_project_results_are_scoped_to_project_and_generation() {
    let result = ProjectPollResult {
        project_id: "project-a".to_owned(),
        generation: 3,
        context: Err("fixture result".to_owned()),
    };

    assert!(project_poll_matches_request(&result, "project-a", 3));
    assert!(!project_poll_matches_request(&result, "project-a", 4));
    assert!(!project_poll_matches_request(&result, "project-b", 3));
}

#[test]
fn chromium_startup_retry_is_limited_to_one_attempt() {
    let mut browser = FlowBrowser::default();

    assert!(browser.schedule_startup_retry());
    assert!(browser.pending_open);
    assert!(browser.startup_retry_used);
    assert!(!browser.schedule_startup_retry());
}

#[test]
fn manual_browser_retry_is_only_offered_after_automatic_startup_retry_fails() {
    let mut browser = FlowBrowser::default();
    browser.set_error_feedback("Flow operation failed");
    assert!(!browser.can_retry_open());

    assert!(browser.schedule_startup_retry());
    browser.pending_open = false;
    browser.set_error_feedback("Chromium startup failed again");
    assert!(browser.can_retry_open());

    browser.pending_open = true;
    assert!(!browser.can_retry_open());
}

#[test]
fn manual_retry_preserves_five_pending_tabs_and_the_active_index_after_startup_failure() {
    let mut browser = failed_five_page_startup();
    let original_generation = browser.session_generation;

    assert!(browser.can_retry_open());
    assert!(browser.retry_pending_startup());

    assert_eq!(browser.startup_pages.len(), 5);
    assert_eq!(browser.startup_active_index, 3);
    assert_eq!(
        browser
            .startup_pages
            .iter()
            .map(|page| (page.state.url.as_str(), page.state.session_id.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("https://example.org/one", DEFAULT_SESSION_ID),
            ("https://example.org/two", "work"),
            ("https://example.org/three", DEFAULT_SESSION_ID),
            ("https://example.org/four", "research"),
            ("https://example.org/five", "work"),
        ]
    );
    assert_eq!(browser.requested_url, "https://example.org/four");
    assert!(browser.pending_open);
    assert!(!browser.startup_retry_used);
    assert_ne!(browser.session_generation, original_generation);
}

#[test]
fn a_new_url_after_failed_startup_starts_a_new_single_page_plan() {
    let mut browser = failed_five_page_startup();

    browser.open("https://example.org/new", false).unwrap();

    assert_eq!(browser.startup_pages.len(), 1);
    assert_eq!(browser.startup_active_index, 0);
    assert_eq!(browser.startup_pages[0].state.url, "https://example.org/new");
    assert_eq!(browser.startup_pages[0].state.session_id, DEFAULT_SESSION_ID);
    assert_eq!(browser.requested_url, "https://example.org/new");
    assert!(browser.pending_open);
}

#[test]
fn flow_import_requires_a_verified_context_for_the_active_project() {
    let mut browser = FlowBrowser {
        active_project_id: "project-a".to_owned(),
        project: Some(media_import::Project {
            project_id: "project-a".to_owned(),
            title: "Project A".to_owned(),
            revision: Some(4),
            draft_id: Some("draft-a".to_owned()),
        }),
        target_project: Some(media_import::ProjectTarget {
            project_id: "project-a".to_owned(),
            title: "Project A".to_owned(),
            import_block_reason: None,
        }),
        ..FlowBrowser::default()
    };
    assert!(browser.has_current_project_context());

    browser.project_poll_error = Some("registry unavailable".to_owned());
    assert!(!browser.has_current_project_context());
    browser.project_poll_error = None;

    browser.active_project_id = "project-b".to_owned();
    assert!(!browser.has_current_project_context());
    browser.active_project_id = "project-a".to_owned();

    browser.target_project.as_mut().unwrap().import_block_reason =
        Some("business data missing".to_owned());
    assert!(!browser.has_current_project_context());
}

#[test]
fn session_start_is_adopted_only_for_the_current_visible_request() {
    assert!(session_start_is_current(4, 4, 4, true, false));
    assert!(!session_start_is_current(3, 3, 4, true, false));
    assert!(!session_start_is_current(4, 4, 4, false, false));
    assert!(!session_start_is_current(4, 4, 4, true, true));
    assert!(!session_start_is_current(5, 4, 4, true, false));
}

#[test]
fn explicit_navigation_during_background_restore_waits_without_restart() {
    let mut browser = FlowBrowser::default();
    browser.request_background_start();
    let generation = browser.session_generation;
    assert!(browser.background_requested());
    assert!(browser.pending_open);
    assert!(matches!(
        browser.pending_snapshot_io,
        Some(SnapshotIoRequest::Load { generation: load_generation })
            if load_generation == generation
    ));

    browser.open("https://example.org/target", false).unwrap();

    assert_eq!(browser.session_generation, generation);
    assert_eq!(browser.snapshot_restore_generation, Some(generation));
    assert_eq!(
        browser.pending_navigation_url.as_deref(),
        Some("https://example.org/target")
    );
    assert_eq!(browser.startup_pages[0].state.url, super::BROWSER_HOME_URL);
    assert!(browser.pending_open);
}

#[test]
fn failed_snapshot_load_preserves_the_file_and_unblocks_requested_url() {
    let mut browser = FlowBrowser {
        session_generation: 7,
        snapshot_restore_generation: Some(7),
        restore_on_next_open: false,
        pending_open: true,
        ..FlowBrowser::default()
    };
    browser.apply_snapshot_io_result(SnapshotIoResult {
        request: SnapshotIoRequest::Load { generation: 7 },
        result: Err("permission denied".into()),
    });

    assert_eq!(browser.snapshot_restore_generation, None);
    assert!(browser.pending_open);
    assert!(browser.restore_on_next_open);
    assert!(browser.status.contains("sauvegarde est conservée"));
}

#[test]
fn explicit_url_does_not_override_or_consume_pending_snapshot_restore() {
    let mut browser = FlowBrowser::default();

    browser.open("https://example.org/watch", false).unwrap();

    assert_eq!(
        browser
            .startup_pages
            .iter()
            .map(|page| page.state.url.as_str())
            .collect::<Vec<_>>(),
        ["https://example.org/watch"]
    );
    assert_eq!(browser.snapshot_restore_generation, None);
    assert!(browser.restore_on_next_open);
}

#[test]
fn disabling_restore_before_catalog_load_does_not_queue_snapshot_deletion() {
    let mut browser = FlowBrowser::default();
    assert!(browser.set_restore_tabs_enabled(false).is_err());
    assert!(browser.restore_tabs_enabled());
    assert!(browser.pending_snapshot_io.is_none());
}

#[test]
fn blank_open_can_request_saved_tab_restoration() {
    let mut browser = FlowBrowser::default();

    browser.open("chrome://bookmarks/", true).unwrap();

    assert_eq!(
        browser.snapshot_restore_generation,
        Some(browser.session_generation)
    );
    assert!(!browser.restore_on_next_open);
}

#[test]
fn active_browser_restore_restarts_after_reading_the_saved_tabs() {
    let mut browser = FlowBrowser::default();

    assert!(browser.should_restore_snapshot(true));
    browser.queue_snapshot_restore("https://www.google.com/");

    assert!(browser.pending_open);
    assert_eq!(browser.startup_pages.len(), 1);
    assert_eq!(browser.startup_pages[0].state.url, "https://www.google.com/");
    assert_eq!(
        browser.snapshot_restore_generation,
        Some(browser.session_generation)
    );
    assert!(matches!(
        browser.pending_snapshot_io,
        Some(SnapshotIoRequest::Load { generation }) if generation == browser.session_generation
    ));
    assert!(!browser.restore_on_next_open);
}

#[test]
fn mode_change_during_startup_preserves_restored_tabs_until_cef_reports_pages() {
    let mut browser = FlowBrowser {
        pending_open: true,
        requested_url: "https://example.org/active".to_owned(),
        startup_pages: vec![
            StartupPage::lazy(PageState::new("https://example.org/first", DEFAULT_SESSION_ID)),
            StartupPage::lazy(PageState::new("https://example.org/second", DEFAULT_SESSION_ID)),
            StartupPage::lazy(PageState::new("https://example.org/active", "work")),
        ],
        startup_active_index: 2,
        ..FlowBrowser::default()
    };

    browser.switch_mode(true).unwrap();

    assert!(browser.controlled);
    assert!(browser.pending_open);
    assert_eq!(browser.startup_active_index, 2);
    assert_eq!(browser.startup_pages.len(), 3);
    assert_eq!(browser.startup_pages[2].state.url, "https://example.org/active");
    assert_eq!(browser.startup_pages[2].state.session_id, "work");
}

#[test]
fn persist_pages_filters_oversized_or_excess_pages_without_clearing_saved_snapshot() {
    let mut browser = FlowBrowser {
        restore_tabs_enabled: true,
        restore_on_next_open: false,
        saved_tabs_known: true,
        active_page_id: Some(1),
        pages: vec![
            super::PageInfo {
                id: 1,
                title: "Valide".into(),
                url: "https://example.org/ok".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                ..super::PageInfo::default()
            },
            super::PageInfo {
                id: 2,
                title: "Trop longue".into(),
                url: format!("https://example.org/{}", "a".repeat(super::super::browser_tabs::MAX_PAGE_URL_BYTES + 10)),
                session_id: DEFAULT_SESSION_ID.into(),
                ..super::PageInfo::default()
            },
        ],
        ..FlowBrowser::default()
    };
    browser.persist_pages(false).unwrap();
    assert!(matches!(
        browser.pending_snapshot_io,
        Some(SnapshotIoRequest::Save { ref snapshot, .. })
            if snapshot.pages.len() == 1 && snapshot.pages[0].url == "https://example.org/ok"
    ));
}

#[test]
fn persist_pages_throttles_title_only_saves_to_30_seconds() {
    let initial_snap = super::Snapshot::new(
        vec![PageState {
            url: "https://example.org/live".into(),
            session_id: DEFAULT_SESSION_ID.into(),
            title: "Initial".into(),
            last_in_session: true,
        }],
        0,
    )
    .unwrap();
    let mut browser = FlowBrowser {
        restore_tabs_enabled: true,
        restore_on_next_open: false,
        saved_tabs_known: true,
        last_saved_snapshot: Some(initial_snap),
        last_title_snapshot_save_at: Some(std::time::Instant::now()),
        active_page_id: Some(1),
        pages: vec![super::PageInfo {
            id: 1,
            title: "Updated (1)".into(),
            url: "https://example.org/live".into(),
            session_id: DEFAULT_SESSION_ID.into(),
            ..super::PageInfo::default()
        }],
        ..FlowBrowser::default()
    };
    browser.persist_pages(false).unwrap();
    assert!(browser.pending_snapshot_io.is_none());

    browser.last_title_snapshot_save_at =
        Some(std::time::Instant::now() - std::time::Duration::from_secs(31));
    browser.persist_pages(false).unwrap();
    assert!(matches!(
        browser.pending_snapshot_io,
        Some(SnapshotIoRequest::Save { .. })
    ));
}

#[test]
fn snapshot_load_prunes_orphan_session_pages_while_keeping_valid_sessions() {
    let orphan_session = "e77b1d4e-e305-4cae-8ec4-0d76ba24aa11";
    let snapshot = super::Snapshot::new(
        vec![
            PageState::new("https://example.org/orphan", orphan_session),
            PageState {
                url: "https://example.org/kept".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "Kept".into(),
                last_in_session: true,
            },
        ],
        1,
    )
    .unwrap();
    let mut browser = FlowBrowser {
        session_catalog: Some(super::super::browser_sessions::Catalog::default()),
        session_generation: 3,
        snapshot_restore_generation: Some(3),
        ..FlowBrowser::default()
    };
    browser.apply_snapshot_io_result(SnapshotIoResult {
        request: SnapshotIoRequest::Load { generation: 3 },
        result: Ok(Some(snapshot)),
    });
    assert!(!browser.snapshot_write_blocked);
    assert_eq!(browser.startup_pages.len(), 1);
    assert_eq!(browser.startup_pages[0].state.url, "https://example.org/kept");
    assert_eq!(browser.startup_pages[0].state.title, "Kept");
    assert_eq!(browser.startup_active_index, 0);
    assert!(!browser.startup_pages[0].load);
}

#[test]
fn active_session_id_falls_back_to_startup_active_page_session() {
    let browser = FlowBrowser {
        startup_pages: vec![
            StartupPage::lazy(PageState::new("https://example.org/0", DEFAULT_SESSION_ID)),
            StartupPage::lazy(PageState::new("https://example.org/1", "session-a")),
        ],
        startup_active_index: 1,
        ..FlowBrowser::default()
    };
    assert_eq!(browser.active_session_id(), Some("session-a"));
}

#[test]
fn mode_switch_and_extension_restart_preserve_titles_and_restore_lazily() {
    let mut browser = FlowBrowser {
        pages: vec![
            super::PageInfo {
                id: 1,
                title: "Tab Zero".into(),
                url: "https://example.org/0".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                ..super::PageInfo::default()
            },
            super::PageInfo {
                id: 2,
                title: "Tab One".into(),
                url: "https://example.org/1".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                ..super::PageInfo::default()
            },
        ],
        active_page_id: Some(2),
        ..FlowBrowser::default()
    };
    browser.switch_mode(true).unwrap();
    assert_eq!(browser.startup_pages.len(), 2);
    assert_eq!(browser.startup_active_index, 1);
    assert_eq!(browser.startup_pages[0].state.title, "Tab Zero");
    assert_eq!(browser.startup_pages[1].state.title, "Tab One");
    assert!(browser.startup_pages.iter().all(|p| !p.load));
}

#[test]
fn switch_mode_drops_pages_from_deleted_sessions() {
    let deleted_session = "e77b1d4e-e305-4cae-8ec4-0d76ba24aa99";
    let mut browser = FlowBrowser {
        session_catalog: Some(super::super::browser_sessions::Catalog::default()),
        pages: vec![
            super::PageInfo {
                id: 1,
                title: "Default Tab".into(),
                url: "https://example.org/default".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                ..super::PageInfo::default()
            },
            super::PageInfo {
                id: 2,
                title: "Deleted Session Tab".into(),
                url: "https://example.org/deleted".into(),
                session_id: deleted_session.into(),
                ..super::PageInfo::default()
            },
        ],
        active_page_id: Some(2),
        ..FlowBrowser::default()
    };
    browser.switch_mode(true).unwrap();
    assert_eq!(browser.startup_pages.len(), 1);
    assert_eq!(browser.startup_pages[0].state.session_id, DEFAULT_SESSION_ID);
    assert_eq!(browser.startup_pages[0].state.url, "https://example.org/default");
    assert_eq!(browser.startup_active_index, 0);
}

#[test]
fn mode_change_during_snapshot_load_requeues_restore_for_new_generation() {
    let mut browser = FlowBrowser::default();
    browser.pending_open = true;
    browser.snapshot_restore_generation = Some(browser.session_generation);
    browser.pending_snapshot_io = Some(SnapshotIoRequest::Load {
        generation: browser.session_generation,
    });

    browser.switch_mode(true).unwrap();

    assert!(browser.controlled);
    assert!(browser.pending_open);
    assert_eq!(
        browser.snapshot_restore_generation,
        Some(browser.session_generation)
    );
    assert!(matches!(
        browser.pending_snapshot_io,
        Some(SnapshotIoRequest::Load { generation }) if generation == browser.session_generation
    ));
}

#[test]
fn set_status_marks_state_push_pending_only_when_changed() {
    let mut browser = FlowBrowser::default();
    assert!(!browser.take_state_push_pending());

    browser.set_status("Canal IPC connecté · création de la vue Chromium…");
    assert!(browser.take_state_push_pending());
    assert!(!browser.take_state_push_pending());

    browser.set_status("Canal IPC connecté · création de la vue Chromium…");
    assert!(!browser.take_state_push_pending());

    browser.set_error_feedback("Erreur temporaire");
    assert!(browser.take_state_push_pending());
    browser.set_status("Erreur temporaire");
    assert!(browser.take_state_push_pending(), "effacer error_feedback pousse un nouvel état");
}

#[test]
fn an_empty_browser_destination_opens_the_native_bookmark_manager() {
    assert_eq!(destination(""), Some("chrome://bookmarks/".to_owned()));
    assert_eq!(
        destination("chrome://bookmarks"),
        Some("chrome://bookmarks/".to_owned())
    );
    assert_eq!(
        destination("chrome://bookmarks/"),
        Some("chrome://bookmarks/".to_owned())
    );
}

#[test]
fn unrelated_browser_internal_pages_remain_blocked() {
    assert_eq!(destination("chrome://settings/"), None);
    assert_eq!(
        destination("https://example.org/path"),
        Some("https://example.org/path".to_owned())
    );
}

#[cfg(test)]
mod session_record_schema_tests {
    use super::super::parse_record;
    use serde_json::json;

    fn base_record(schema_version: u32) -> serde_json::Value {
        json!({
            "schema_version": schema_version,
            "executable": "track-content-browser.exe",
            "process_id": 47364,
            "process_created_at": 42,
            "window": 11477966,
            "parent_window": 14418512,
            "controlled": true
        })
    }

    #[test]
    fn legacy_schema_3_and_4_records_remain_readable_without_parent_identity() {
        for version in [3, 4] {
            let encoded = base_record(version).to_string();
            let record = parse_record(encoded.as_bytes()).unwrap();
            assert_eq!(record.schema_version, version);
            assert_eq!(record.parent_process_id, 0);
            assert_eq!(record.parent_process_created_at, 0);
        }
    }

    #[test]
    fn schema_5_requires_and_reads_the_parent_process_identity() {
        let mut value = base_record(5);
        value["parent_process_id"] = json!(27608);
        value["parent_process_created_at"] = json!(7);

        let record = parse_record(value.to_string().as_bytes()).unwrap();

        assert_eq!(record.parent_process_id, 27608);
        assert_eq!(record.parent_process_created_at, 7);

        value["parent_process_created_at"] = json!(0);
        assert!(parse_record(value.to_string().as_bytes()).is_err());
    }
}
