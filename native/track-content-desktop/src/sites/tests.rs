use super::{
    BrowserErrorMessage, BrowserErrorPersistence, BrowserErrorSource,
    IntegratedBrowserErrorSource, ProjectMediaCategory, SiteJobFailureCode, SiteRequest, SitesPollResult,
    SupervisorFailurePersist, ValidatedAction, Workspace, blocked_navigation_message,
    claim_next_job, classify_supervisor_failure_row, cleanup_after_failure,
    cleanup_partial_downloads, clear_recovered_flow_poll_error, combine_secondary_error,
    enqueue_validated, existing_request_response, get_job, hash_existing_download,
    host_allowed, normalize_navigation_url, read_search_result, recover_interrupted,
    reset_jobs_for_project_change, row_to_site_job, runtime_status, safe_media_url,
    safe_url_label, should_show_browser_retry, site_project_exists, sites_job_claim_allowed,
    sites_poll_matches_project, supervisor_failure_is_recorded, transition_job_in_database,
    media_category_for_mime, site_media_filename, validate_action, write_stream_to_staging,
};
use crate::storage::Database;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::sync::{Arc, Barrier};
use std::time::{SystemTime, UNIX_EPOCH};

struct FailingReader;

#[test]
fn provider_media_names_and_categories_follow_the_hub_contract() {
    assert_eq!(media_category_for_mime("video/mp4").unwrap(), ProjectMediaCategory::Broll);
    assert_eq!(media_category_for_mime("image/jpeg; charset=binary").unwrap(), ProjectMediaCategory::Images);
    assert!(media_category_for_mime("application/octet-stream").is_err());
    assert_eq!(
        site_media_filename("pexels", "123", ProjectMediaCategory::Broll, "mp4"),
        "GLOBAL_BROLL_pexels-123_raw.mp4"
    );
    let unsafe_media_id_hash = format!("{:x}", Sha256::digest("1028:unsafe"));
    assert_eq!(
        site_media_filename("pixabay", "1028:unsafe", ProjectMediaCategory::Images, "jpg"),
        format!(
            "GLOBAL_IMG_pixabay-1028-unsafe-{}_raw.jpg",
            &unsafe_media_id_hash[..12]
        )
    );
    assert_ne!(
        site_media_filename("pixabay", "1028:unsafe", ProjectMediaCategory::Images, "jpg"),
        site_media_filename("pixabay", "1028/unsafe", ProjectMediaCategory::Images, "jpg")
    );
}

#[test]
fn integrated_surface_feedback_keeps_source_and_resolution_semantics() {
    let mut sites = Workspace::default();
    let message = "Erreur de rendu vidéo.".to_owned();

    sites.push_integrated_browser_error_event(
        IntegratedBrowserErrorSource::HyperframesStudio,
        message.clone(),
    );
    assert!(!sites.push_integrated_browser_error_event(
        IntegratedBrowserErrorSource::HyperframesStudio,
        message.clone(),
    ));
    assert_eq!(
        sites
            .browser_error_messages()
            .iter()
            .filter(|candidate| candidate.message == message)
            .count(),
        1
    );

    let visible = sites.visible_browser_error_messages().0;
    assert!(
        visible
            .iter()
            .any(|entry| entry.display_text().starts_with("HyperFrames Studio"))
    );
    sites.dismiss_browser_errors(&visible);
    assert!(
        !sites
            .visible_browser_error_messages()
            .0
            .iter()
            .any(|entry| entry.source == BrowserErrorSource::HyperframesStudio)
    );

    sites.replace_integrated_browser_error_state(
        IntegratedBrowserErrorSource::HyperframesStudio,
        Vec::new(),
    );
    sites.replace_integrated_browser_error_state(
        IntegratedBrowserErrorSource::HyperframesStudio,
        [message],
    );
    assert!(
        sites
            .visible_browser_error_messages()
            .0
            .iter()
            .any(|entry| entry.source == BrowserErrorSource::HyperframesStudio)
    );
}

#[test]
fn browser_retry_is_offered_only_for_visible_retryable_flow_errors() {
    let navigator_error = BrowserErrorMessage {
        source: BrowserErrorSource::Navigator,
        key: "nav-event".to_owned(),
        message: "Navigation interrompue.".to_owned(),
        persistence: BrowserErrorPersistence::Event,
    };
    let flow_error = BrowserErrorMessage {
        source: BrowserErrorSource::Flow,
        key: "flow-start".to_owned(),
        message: "Le navigateur Flow ne peut pas démarrer.".to_owned(),
        persistence: BrowserErrorPersistence::Active,
    };

    assert!(!should_show_browser_retry(
        true,
        std::slice::from_ref(&flow_error.message),
        std::slice::from_ref(&navigator_error),
    ));
    assert!(should_show_browser_retry(
        true,
        std::slice::from_ref(&flow_error.message),
        std::slice::from_ref(&flow_error),
    ));
    assert!(!should_show_browser_retry(
        false,
        std::slice::from_ref(&flow_error.message),
        std::slice::from_ref(&flow_error),
    ));
}

#[cfg(windows)]
#[test]
fn browser_entry_starts_the_session_only_when_the_screen_is_entered() {
    let mut sites = Workspace::default();
    assert!(!sites.flow_browser.background_requested());

    sites.ensure_browser_home_on_entry();

    assert!(sites.flow_browser.background_requested());
    assert_eq!(
        sites.flow_browser.lifecycle_diagnostics()["pending_open"].as_bool(),
        Some(true)
    );
    assert!(sites.flow_mode);
    assert!(!sites.open_requested);
}

#[test]
fn changing_sites_project_invalidates_other_jobs_and_same_project_refresh_keeps_cache() {
    let mut jobs = vec!["project-a job"];
    let mut cached_project_id = "project-a".to_owned();

    assert!(reset_jobs_for_project_change(
        &mut jobs,
        &mut cached_project_id,
        "project-b"
    ));
    assert!(jobs.is_empty());
    assert_eq!(cached_project_id, "project-b");

    jobs.push("project-b job");
    assert!(!reset_jobs_for_project_change(
        &mut jobs,
        &mut cached_project_id,
        "project-b"
    ));
    assert_eq!(jobs, ["project-b job"]);
}

#[test]
fn sites_poll_results_are_scoped_to_project_and_generation() {
    let result = SitesPollResult {
        project_id: "project-a".to_owned(),
        generation: 4,
        data: Err("fixture result".to_owned()),
    };

    assert!(sites_poll_matches_project(&result, "project-a", 4));
    assert!(!sites_poll_matches_project(&result, "project-a", 5));
    assert!(!sites_poll_matches_project(&result, "project-b", 4));
}

#[test]
fn recovered_flow_poll_error_clears_only_its_own_visible_message() {
    let mut last_error = Some("Flow catalog unavailable".to_owned());
    clear_recovered_flow_poll_error(
        &mut last_error,
        Some("Flow catalog unavailable".to_owned()),
    );
    assert_eq!(last_error, None);

    let mut unrelated_error = Some("A different action failed".to_owned());
    clear_recovered_flow_poll_error(
        &mut unrelated_error,
        Some("Flow catalog unavailable".to_owned()),
    );
    assert_eq!(
        unrelated_error.as_deref(),
        Some("A different action failed")
    );
}

#[test]
fn sites_does_not_claim_another_job_until_failed_status_is_persisted() {
    assert!(sites_job_claim_allowed(false, false, false));
    assert!(!sites_job_claim_allowed(true, false, false));
    assert!(!sites_job_claim_allowed(false, true, false));
    assert!(!sites_job_claim_allowed(false, true, true));
    assert!(!sites_job_claim_allowed(false, false, true));
}

#[test]
fn supervisor_failure_is_confirmed_only_for_the_same_durable_failure() {
    assert!(supervisor_failure_is_recorded(
        "failed",
        "runner failed",
        "scheduler_unavailable",
        "runner failed"
    ));
    assert!(!supervisor_failure_is_recorded(
        "completed",
        "runner failed",
        "scheduler_unavailable",
        "runner failed"
    ));
    assert!(!supervisor_failure_is_recorded(
        "failed",
        "another failure",
        "scheduler_unavailable",
        "runner failed"
    ));
}

#[test]
fn supervisor_zero_row_update_distinguishes_transition_missing_and_uncertain() {
    assert_eq!(
        classify_supervisor_failure_row(
            Some((
                "failed".into(),
                Some("runner failed".into()),
                Some("scheduler_unavailable".into())
            )),
            "runner failed"
        ),
        Ok(SupervisorFailurePersist::AlreadyRecorded)
    );
    assert_eq!(
        classify_supervisor_failure_row(
            Some(("cancelled".into(), None, None)),
            "runner failed"
        ),
        Ok(SupervisorFailurePersist::AlreadyTransitioned(
            "cancelled".into()
        ))
    );
    assert_eq!(
        classify_supervisor_failure_row(None, "runner failed"),
        Ok(SupervisorFailurePersist::Missing)
    );
    assert!(
        classify_supervisor_failure_row(Some(("running".into(), None, None)), "runner failed")
            .is_err()
    );
}

impl Read for FailingReader {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other(
            "injected read failure",
        ))
    }
}

#[test]
fn site_job_failure_codes_preserve_known_prefixes_and_fallback() {
    let cases = [
        ("quota_exhausted: details", "quota_exhausted"),
        ("credential_invalid: details", "credential_invalid"),
        ("provider_error: details", "provider_error"),
        (
            "unavailable_adapter_not_verified: details",
            "unavailable_adapter_not_verified",
        ),
        ("download_interrupted: details", "download_interrupted"),
        ("download_failed: details", "download_failed"),
        ("an unprefixed failure", "generation_failed"),
        ("unknown_code: details", "generation_failed"),
    ];

    for (message, expected_code) in cases {
        assert_eq!(
            SiteJobFailureCode::from_error_message(message).as_str(),
            expected_code,
            "message: {message}"
        );
    }
}

#[test]
fn secondary_error_details_are_appended_without_replacing_the_primary_failure() {
    assert_eq!(
        combine_secondary_error(
            "download_interrupted: réseau arrêté",
            "Nettoyage du fichier temporaire impossible.",
            "accès refusé"
        ),
        "download_interrupted: réseau arrêté Nettoyage du fichier temporaire impossible. : accès refusé"
    );

    let missing_is_already_clean = cleanup_after_failure(
        "échec primaire".to_owned(),
        "nettoyage impossible",
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "déjà supprimé",
        )),
    );
    assert_eq!(missing_is_already_clean, "échec primaire");

    let cleanup_failure = cleanup_after_failure(
        "échec primaire".to_owned(),
        "nettoyage impossible",
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "accès refusé",
        )),
    );
    assert_eq!(
        cleanup_failure,
        "échec primaire nettoyage impossible : accès refusé"
    );
}

#[test]
fn failed_download_read_keeps_the_io_cause_and_removes_its_partial_file() {
    let root = test_root();
    std::fs::create_dir_all(&root).unwrap();
    let staging = root.join("media.part");

    let error = write_stream_to_staging(FailingReader, 0, &staging, |_, _| Ok(())).unwrap_err();

    assert!(error.contains("download_interrupted"));
    assert!(error.contains("injected read failure"));
    assert!(!staging.exists());
    std::fs::remove_dir_all(root).unwrap();
}

fn request(provider: &str, action: &str, params: serde_json::Value) -> SiteRequest {
    SiteRequest {
        schema_version: 1,
        request_id: "req-1".into(),
        project_id: "project-1".into(),
        provider: provider.into(),
        action: action.into(),
        params,
    }
}

#[test]
fn search_requests_are_versioned_bounded_and_closed_to_unknown_fields() {
    assert!(matches!(
        validate_action(&request(
            "pexels",
            "media.search",
            json!({"media_type":"videos","query":"ocean"})
        ))
        .unwrap(),
        ValidatedAction::Search(_)
    ));
    assert!(
        validate_action(&request(
            "pexels",
            "media.search",
            json!({"media_type":"videos","query":"ocean","shell":"cmd.exe"})
        ))
        .is_err()
    );
    assert!(
        validate_action(&request(
            "pixabay",
            "media.search",
            json!({"media_type":"anything","query":"ocean"})
        ))
        .is_err()
    );
    assert!(
        validate_action(&request(
            "pixabay",
            "media.search",
            json!({"media_type":"photos","query":" "})
        ))
        .is_err()
    );
}

#[test]
fn unverified_generation_requests_parse_but_remain_unavailable() {
    assert!(matches!(
        validate_action(&request(
            "meta-ai",
            "images.generate",
            json!({"prompt":"A quiet forest"})
        ))
        .unwrap(),
        ValidatedAction::Unsupported
    ));
    assert!(matches!(
        validate_action(&request(
            "google-flow",
            "videos.generate",
            json!({"prompt":"A slow camera move"})
        ))
        .unwrap(),
        ValidatedAction::Unsupported
    ));
    assert!(matches!(
        validate_action(&request(
            "google-vids",
            "videos.prepare-export",
            json!({"brief":"A short explainer"})
        ))
        .unwrap(),
        ValidatedAction::Unsupported
    ));
}

#[test]
fn download_hosts_are_allowlisted_and_https_only() {
    assert!(host_allowed("pexels", "images.pexels.com"));
    assert!(!host_allowed("pexels", "evil.example"));
    assert!(safe_media_url("pixabay", "https://cdn.pixabay.com/photo/example.jpg").is_ok());
    assert!(safe_media_url("pixabay", "http://cdn.pixabay.com/photo/example.jpg").is_err());
    assert!(
        safe_media_url("pixabay", "https://cdn.pixabay.com:444/photo/example.jpg").is_err()
    );
    assert!(safe_media_url("pixabay", "https://127.0.0.1/private").is_err());
    assert_eq!(
        safe_url_label("https://cdn.pixabay.com/get?token=secret"),
        "https://cdn.pixabay.com/…"
    );
}

#[test]
fn integrated_navigation_allows_web_domains_and_rejects_unsafe_schemes() {
    for url in [
        "https://www.meta.ai/",
        "https://flow.google.com/",
        "https://docs.google.com/document/d/example",
        "https://www.pexels.com/videos/",
        "https://pixabay.com/fr/",
        "https://example.com/",
        "https://accounts.google.com/",
        "http://example.org:8080/path",
        "example.net/path",
        "example.net:8080/path",
    ] {
        assert!(normalize_navigation_url(url).is_ok(), "{url}");
    }
    for url in [
        "javascript:alert(1)",
        "file:///C:/private.txt",
        "data:text/html,example",
        "ftp://example.com/file",
        "https://user:secret@example.com/",
    ] {
        assert!(normalize_navigation_url(url).is_err(), "{url}");
    }
    let diagnostic = blocked_navigation_message("https://accounts.google.com/…");
    assert!(diagnostic.contains("Navigation bloquée"));
    assert!(diagnostic.contains("HTTP et HTTPS"));
}

#[test]
fn webview_runtime_probe_reports_status_without_offer_to_download() {
    let status = runtime_status();
    assert_eq!(status["schema_version"], 1);
    assert!(status["available"].is_boolean());
    assert_eq!(status["automatic_download"], false);
}

fn test_root() -> std::path::PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "track-content-sites-{stamp}-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn add_project(database: &Database, project_id: &str) {
    database.connection.execute(
        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',1,1)",
        rusqlite::params![project_id, project_id],
    ).unwrap();
}

#[test]
fn site_job_row_keeps_a_sql_null_as_missing_outputs() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let job = connection
        .query_row(
            "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,NULL,0,1,NULL,NULL",
            [],
            row_to_site_job,
        )
        .unwrap();

    assert_eq!(job.outputs, None);
}

#[test]
fn site_job_row_parses_valid_outputs_json() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let job = connection
        .query_row(
            "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,?1,0,1,NULL,NULL",
            [r#"{"items":[]}"#],
            row_to_site_job,
        )
        .unwrap();

    assert_eq!(job.outputs, Some(serde_json::json!({"items": []})));
}

#[test]
fn site_job_row_reports_corrupt_outputs_as_a_conversion_error() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let error = connection
        .query_row(
            "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,?1,0,1,NULL,NULL",
            ["{ invalid"],
            row_to_site_job,
        )
        .unwrap_err();

    match error {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, cause) => {
            assert!(cause.to_string().contains("line 1 column"));
        }
        other => panic!("expected outputs_json conversion error, got {other}"),
    }
}

#[test]
fn request_id_is_idempotent_and_cannot_be_reused_with_other_parameters() {
    let root = test_root();
    let mut database = Database::open_at(&root).unwrap();
    add_project(&database, "project-1");
    let request = request(
        "pexels",
        "media.search",
        json!({"media_type":"photos","query":"forest"}),
    );
    let first = enqueue_validated(&mut database, request.clone()).unwrap();
    let repeated = enqueue_validated(&mut database, request.clone()).unwrap();
    assert_eq!(first["job"]["job_id"], repeated["job"]["job_id"]);
    let submitted_again = existing_request_response(&database, &request)
        .unwrap()
        .unwrap();
    assert_eq!(submitted_again["job"]["job_id"], first["job"]["job_id"]);
    let changed = SiteRequest {
        params: json!({"media_type":"photos","query":"ocean"}),
        ..request
    };
    assert!(existing_request_response(&database, &changed).is_err());
    assert!(enqueue_validated(&mut database, changed).is_err());
    let count: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM site_jobs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
    drop(database);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn completed_pixabay_searches_are_reused_for_24_hours_by_exact_request_scope() {
    let root = test_root();
    let mut database = Database::open_at(&root).unwrap();
    add_project(&database, "project-1");
    add_project(&database, "project-2");
    let original_request = request(
        "pixabay",
        "media.search",
        json!({"media_type":"videos","query":"deep forest","per_page":20,"page":1}),
    );
    enqueue_validated(&mut database, original_request.clone()).unwrap();
    let completed_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    database.connection.execute(
        "UPDATE site_jobs SET status='completed',outputs_json=?1,completed_at_ms=?2,updated_at_ms=?2 WHERE request_id=?3",
        rusqlite::params![json!({"items":[]}).to_string(), completed_at_ms, original_request.request_id],
    ).unwrap();

    let repeated_request = SiteRequest {
        request_id: "req-2".into(),
        ..original_request.clone()
    };
    let reused = enqueue_validated(&mut database, repeated_request).unwrap();
    assert_eq!(reused["cache_hit"], true);
    assert_eq!(reused["requested_request_id"], "req-2");
    assert_eq!(reused["cached_from_request_id"], "req-1");
    assert_eq!(reused["job"]["request_id"], "req-1");

    let changed_query = SiteRequest {
        request_id: "req-3".into(),
        params: json!({"media_type":"videos","query":"forest at sunrise","per_page":20,"page":1}),
        ..original_request.clone()
    };
    assert_eq!(
        enqueue_validated(&mut database, changed_query).unwrap()["existing"],
        false
    );

    let other_project = SiteRequest {
        request_id: "req-4".into(),
        project_id: "project-2".into(),
        ..original_request.clone()
    };
    assert_eq!(
        enqueue_validated(&mut database, other_project).unwrap()["existing"],
        false
    );

    let expired_at_ms = completed_at_ms - super::MEDIA_SEARCH_CACHE_TTL_MS - 1;
    database
        .connection
        .execute(
            "UPDATE site_jobs SET completed_at_ms=?1 WHERE request_id='req-1'",
            [expired_at_ms],
        )
        .unwrap();
    let expired_request = SiteRequest {
        request_id: "req-5".into(),
        ..original_request
    };
    let expired = enqueue_validated(&mut database, expired_request).unwrap();
    assert_eq!(expired["existing"], false);
    assert_ne!(expired["job"]["request_id"], "req-1");

    let count: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM site_jobs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 4);
    drop(database);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn media_preflight_accepts_active_canonical_registry_projects() {
    let root = test_root();
    let database = Database::open_at(&root).unwrap();
    add_project(&database, "legacy-native-project");
    database.connection.execute(
        "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
         VALUES('00000099','canonical-registry-project','Canonical registry project','draft-99',0,'verified',?1,1)",
        ["a".repeat(64)],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
         VALUES('00000100','archived-registry-project','Archived registry project','draft-100',1,'verified',?1,1)",
        ["b".repeat(64)],
    ).unwrap();

    assert!(site_project_exists(&database, "legacy-native-project").unwrap());
    assert!(site_project_exists(&database, "canonical-registry-project").unwrap());
    assert!(!site_project_exists(&database, "archived-registry-project").unwrap());
    assert!(!site_project_exists(&database, "unknown-project").unwrap());

    drop(database);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_queued_site_job_can_be_claimed_only_once_across_connections() {
    let root = test_root();
    let mut database = Database::open_at(&root).unwrap();
    add_project(&database, "project-1");
    enqueue_validated(
        &mut database,
        request(
            "pexels",
            "media.search",
            json!({"media_type":"videos","query":"river"}),
        ),
    )
    .unwrap();
    drop(database);
    let barrier = Arc::new(Barrier::new(3));
    let mut workers = Vec::new();
    for _ in 0..2 {
        let root = root.clone();
        let barrier = barrier.clone();
        workers.push(std::thread::spawn(move || {
            let mut database = Database::open_at(&root).unwrap();
            barrier.wait();
            claim_next_job(&mut database).unwrap()
        }));
    }
    barrier.wait();
    let claimed = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .filter(Option::is_some)
        .count();
    assert_eq!(claimed, 1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn pause_resume_cancel_and_project_isolation_are_enforced() {
    let root = test_root();
    let mut database = Database::open_at(&root).unwrap();
    add_project(&database, "project-1");
    add_project(&database, "project-2");
    enqueue_validated(
        &mut database,
        request(
            "pexels",
            "media.search",
            json!({"media_type":"photos","query":"forest"}),
        ),
    )
    .unwrap();
    let paused = transition_job_in_database(&mut database, "req-1", "pause").unwrap();
    assert_eq!(paused["job"]["status"], "paused");
    let resumed = transition_job_in_database(&mut database, "req-1", "resume").unwrap();
    assert_eq!(resumed["job"]["status"], "queued");
    let cancelled = transition_job_in_database(&mut database, "req-1", "cancel").unwrap();
    assert_eq!(cancelled["job"]["status"], "cancelled");

    let outputs = json!({"items":[{"id":"44","download_url":"https://images.pexels.com/photo.jpg","source_url":"https://pexels.com/photo"}]});
    database.connection.execute(
        "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,outputs_json,created_at_ms,updated_at_ms) VALUES('source-job','source-search','project-1','pexels','media.search','{}','completed',?1,1,1)",
        [outputs.to_string()],
    ).unwrap();
    assert!(
        read_search_result(&database, "project-1", "pexels", "source-search", "44").is_ok()
    );
    assert!(
        read_search_result(&database, "project-2", "pexels", "source-search", "44").is_err()
    );
    drop(database);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn interrupted_safe_jobs_requeue_but_cancelled_and_uncertain_jobs_do_not_resubmit() {
    let root = test_root();
    let mut database = Database::open_at(&root).unwrap();
    add_project(&database, "project-1");
    enqueue_validated(
        &mut database,
        request(
            "pexels",
            "media.search",
            json!({"media_type":"photos","query":"forest"}),
        ),
    )
    .unwrap();
    let claimed = claim_next_job(&mut database).unwrap().unwrap();
    database
        .connection
        .execute(
            "UPDATE site_jobs SET status='cancel_requested',cancel_requested=1 WHERE job_id=?1",
            [&claimed.job_id],
        )
        .unwrap();
    database
        .connection
        .execute(
            "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,created_at_ms,updated_at_ms) VALUES('uncertain-job','uncertain-request','project-1','meta-ai','images.generate','{}','running',1,1)",
            [],
        )
        .unwrap();

    assert_eq!(recover_interrupted(&mut database).unwrap(), 2);
    assert_eq!(
        get_job(&database, "req-1").unwrap().unwrap().status,
        "cancelled"
    );
    let uncertain = get_job(&database, "uncertain-request").unwrap().unwrap();
    assert_eq!(uncertain.status, "interrupted");
    assert!(uncertain.submission_uncertain);
    assert!(transition_job_in_database(&mut database, "uncertain-request", "resume").is_err());
    drop(database);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn interrupted_partial_download_removes_the_staging_file() {
    let root = test_root();
    let staging = root.join("media.part");
    let mut checks = 0;
    let result =
        write_stream_to_staging(Cursor::new(b"partially-read"), 0, &staging, |_, _| {
            checks += 1;
            if checks > 1 {
                Err("control_cancelled: test".to_owned())
            } else {
                Ok(())
            }
        });
    assert!(result.is_err());
    assert!(!staging.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn recovery_reuses_a_hash_checked_final_file_and_removes_crash_partials() {
    let root = test_root();
    let completed = root.join("pexels-44.jpg");
    std::fs::write(&completed, b"verified-media").unwrap();
    let (size, sha256) = hash_existing_download(&completed).unwrap();
    assert_eq!(size, b"verified-media".len() as u64);
    assert_eq!(sha256, format!("{:x}", Sha256::digest(b"verified-media")));

    let partial = root.join(".download-crash.part");
    std::fs::write(&partial, b"partial").unwrap();
    assert_eq!(cleanup_partial_downloads(&root).unwrap(), 1);
    assert!(!partial.exists());
    assert!(completed.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn normalize_pixabay_and_pexels_extract_titles_tags_and_image_thumbnails() {
    let pixabay_videos = super::normalize_pixabay(
        &json!({"hits":[{
            "id": 48657,
            "pageURL": "https://pixabay.com/videos/id-48657/",
            "tags": "man, portrait, studio",
            "duration": 24,
            "user": "thuamvc",
            "videos": {
                "large": {"url": "https://cdn.pixabay.com/video/large.mp4", "width": 1920, "height": 1080},
                "small": {"url": "https://cdn.pixabay.com/video/small.mp4", "thumbnail": "https://cdn.pixabay.com/vimeo/48657_640x360.jpg"}
            }
        }]}),
        "videos",
    );
    assert_eq!(pixabay_videos.len(), 1);
    assert_eq!(pixabay_videos[0]["title"], "Man, portrait, studio");
    assert_eq!(pixabay_videos[0]["tags"], "man, portrait, studio");
    assert_eq!(
        pixabay_videos[0]["thumbnail_url"],
        "https://cdn.pixabay.com/vimeo/48657_640x360.jpg"
    );
    assert_eq!(pixabay_videos[0]["width"], 1920);

    let pixabay_picture_id_fallback = super::normalize_pixabay(
        &json!({"hits":[{
            "id": 99,
            "pageURL": "https://pixabay.com/videos/man-walking-99/",
            "picture_id": "555111",
            "duration": 10,
            "user": "author",
            "videos": {
                "medium": {"url": "https://cdn.pixabay.com/video/medium.mp4", "width": 1280, "height": 720}
            }
        }]}),
        "videos",
    );
    assert_eq!(pixabay_picture_id_fallback[0]["title"], "Man walking");
    assert_eq!(
        pixabay_picture_id_fallback[0]["thumbnail_url"],
        "https://i.vimeocdn.com/video/555111_640x360.jpg"
    );

    let pexels_videos = super::normalize_pexels(
        &json!({"videos":[{
            "id": 3195394,
            "url": "https://www.pexels.com/video/a-man-looking-at-a-laptop-3195394/",
            "image": "https://images.pexels.com/videos/3195394/free-video-3195394.jpg",
            "duration": 15,
            "user": {"name": "PexelsCreator"},
            "video_files": [{"file_type": "video/mp4", "quality": "hd", "width": 1920, "height": 1080, "link": "https://videos.pexels.com/3195394.mp4"}]
        }]}),
        "videos",
    );
    assert_eq!(pexels_videos[0]["title"], "A man looking at a laptop");
    assert_eq!(
        pexels_videos[0]["thumbnail_url"],
        "https://images.pexels.com/videos/3195394/free-video-3195394.jpg"
    );
}

#[test]
fn stale_search_cache_without_normalizer_version_is_refreshed() {
    let root = test_root();
    let mut database = Database::open_at(&root).unwrap();
    add_project(&database, "project-1");
    let original_request = request(
        "pixabay",
        "media.search",
        json!({"media_type":"videos","query":"guy","per_page":20,"page":1}),
    );
    enqueue_validated(&mut database, original_request.clone()).unwrap();
    let completed_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    database.connection.execute(
        "UPDATE site_jobs SET status='completed',outputs_json=?1,completed_at_ms=?2,updated_at_ms=?2 WHERE request_id=?3",
        rusqlite::params![
            json!({"items":[{"id":"48657","title":"Vidéo Pixabay 48657"}]}).to_string(),
            completed_at_ms,
            original_request.request_id
        ],
    ).unwrap();

    let retry = SiteRequest {
        request_id: "req-refresh".into(),
        ..original_request
    };
    let result = enqueue_validated(&mut database, retry).unwrap();
    assert_eq!(result["existing"], false);
    assert_ne!(result["job"]["request_id"], "req-1");
    drop(database);
    let _ = std::fs::remove_dir_all(root);
}
