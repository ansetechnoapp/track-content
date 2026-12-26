use super::super::controller::{Controller, Phase, PendingImport};
use super::super::media_import::{ImportFailure, ImportReport, Project, ProjectTarget};
use super::*;

fn project() -> Project {
    Project {
        project_id: "project-current".into(),
        title: "Projet courant".into(),
        revision: None,
        draft_id: None,
    }
}

/// Navigateur contrôlé dont le contrôleur est simulé par ses canaux.
fn controlled(phase: Phase, with_project: bool) -> (FlowBrowser, controller::ControllerProbe) {
    let (controller, probe) = Controller::detached(phase);
    let mut browser = FlowBrowser {
        controlled: true,
        controller: Some(controller),
        ..FlowBrowser::default()
    };
    if with_project {
        browser.active_project_id = "project-current".into();
        browser.project = Some(project());
        browser.target_project = Some(ProjectTarget {
            project_id: "project-current".into(),
            title: "Projet courant".into(),
            import_block_reason: None,
        });
    }
    (browser, probe)
}

fn pending(browser: &mut FlowBrowser) {
    browser.controller.as_mut().unwrap().state.pending_import = Some(PendingImport {
        project_id: "project-current".into(),
        operation_id: "browser-op".into(),
        directory: "C:/import/browser-op".into(),
    });
}

fn report(failed_index: usize) -> ImportReport {
    ImportReport {
        operation_id: "browser-op".into(),
        project_id: "project-current".into(),
        project_title: "Projet courant".into(),
        requested_count: 2,
        saved_count: 1,
        deduplicated_count: 0,
        failed_count: 1,
        verified: true,
        directory: "C:/import/browser-op".into(),
        artifacts: vec![],
        failures: vec![ImportFailure {
            selection_index: failed_index,
            name: "media".into(),
            reason: "échec".into(),
        }],
        cleanup_warnings: vec![],
        completed_at_ms: 7,
    }
}

#[test]
fn first_click_switches_mode_and_a_second_click_cancels_the_wait() {
    let mut browser = FlowBrowser::default();
    assert_eq!(browser.toggle_media_picker_for_user(), Ok(PickerToggle::Armed));
    assert!(browser.controlled && browser.resume_picker_after_mode_switch);
    assert!(browser.status.contains("réouverture rapide"), "{}", browser.status);
    assert!(browser.tab_actions_locked());

    assert_eq!(browser.toggle_media_picker_for_user(), Ok(PickerToggle::Cancelled));
    assert!(!browser.tab_actions_locked(), "les onglets ne restent pas verrouillés");
}

#[test]
fn connected_controller_receives_the_picker_command() {
    let (mut browser, probe) = controlled(Phase::Ready, true);
    assert_eq!(browser.toggle_media_picker_for_user(), Ok(PickerToggle::Toggled));
    assert!(matches!(probe.sent(), Some(controller::Command::Picker(true))));
}

#[test]
fn capture_is_refused_with_a_reason_during_an_import() {
    let (mut browser, _probe) = controlled(Phase::Importing { current: 1, total: 2 }, true);
    let error = browser.toggle_media_picker_for_user().unwrap_err();
    assert!(error.contains("import est en cours"), "{error}");
    assert!(!browser.resume_picker_after_mode_switch);

    let (mut browser, _probe) = controlled(Phase::Ready, true);
    pending(&mut browser);
    let error = browser.toggle_media_picker_for_user().unwrap_err();
    assert!(error.contains("Vérifier"), "{error}");
}

#[test]
fn dead_controller_is_replaced_instead_of_waiting_forever() {
    let (mut browser, _probe) = controlled(Phase::Disconnected, true);
    let state = &mut browser.controller.as_mut().unwrap().state;
    state.connected = false;
    state.error = Some("connexion perdue".into());
    assert_eq!(browser.toggle_media_picker_for_user(), Ok(PickerToggle::Armed));
    assert!(browser.controller.is_none());
}

#[test]
fn every_media_action_explains_why_it_cannot_run() {
    let mut browser = FlowBrowser::default();
    for error in [
        browser.trigger_media_import().unwrap_err(),
        browser.reverify_pending_import().unwrap_err(),
        browser.retry_failed_media_imports().unwrap_err(),
        browser.release_pending_import().unwrap_err(),
        browser.open_media_import_folder().unwrap_err(),
        browser.retry_downloads_for_user().unwrap_err(),
    ] {
        assert!(error.ends_with('.'), "{error}");
    }
}

#[test]
fn import_sends_the_exact_selection_of_the_verified_project() {
    let (mut browser, probe) = controlled(Phase::Paused { selected: 2 }, true);
    browser.trigger_media_import().unwrap();
    assert!(matches!(
        probe.sent(),
        Some(controller::Command::ImportDeferred { project, expected_selection_ids })
            if project.project_id == "project-current" && expected_selection_ids.len() == 2
    ));
}

#[test]
fn import_without_project_waits_for_the_selector() {
    let (mut browser, probe) = controlled(Phase::Paused { selected: 1 }, false);
    browser.trigger_media_import().unwrap();
    assert!(probe.sent().is_none(), "rien ne part avant le choix du projet");
    assert!(browser.import_after_project_choice.is_some());
    assert_eq!(browser.ui_signals()["projectSelector"], 1);
    assert_eq!(browser.ui_signals()["projectSelector"], 1, "relire ne consomme pas");
}

#[test]
fn import_without_selection_is_refused() {
    let (mut browser, _probe) = controlled(Phase::Ready, true);
    assert_eq!(browser.trigger_media_import().unwrap_err(), NOTHING_SELECTED);
}

#[test]
fn pending_import_is_reverified_then_can_be_released() {
    let (mut browser, probe) = controlled(Phase::Failed { selected: 1 }, true);
    pending(&mut browser);
    browser.trigger_media_import().unwrap();
    assert!(matches!(
        probe.sent(),
        Some(controller::Command::Reverify { operation_id, .. }) if operation_id == "browser-op"
    ));
    let error = browser.release_pending_import().unwrap_err();
    assert!(error.contains("en cours"), "libération refusée pendant la vérification : {error}");

    browser.controller.as_mut().unwrap().state.phase = Phase::Failed { selected: 1 };
    browser.release_pending_import().unwrap();
    assert!(browser.controller.as_ref().unwrap().state.pending_import.is_none());
    assert!(browser.status.contains("C:/import/browser-op"));
}

#[test]
fn reverify_refuses_another_project() {
    let (mut browser, probe) = controlled(Phase::Failed { selected: 0 }, true);
    pending(&mut browser);
    browser.project.as_mut().unwrap().project_id = "project-other".into();
    assert!(browser.reverify_pending_import().unwrap_err().contains("Reviens au projet"));
    assert!(probe.sent().is_none());
}

#[test]
fn retry_targets_only_the_failed_media() {
    let (mut browser, probe) = controlled(Phase::Partial { selected: 1 }, true);
    browser.controller.as_mut().unwrap().state.import_report = Some(report(2));
    browser.retry_failed_media_imports().unwrap();
    assert!(matches!(
        probe.sent(),
        Some(controller::Command::RetryImport { selection_indexes, .. }) if selection_indexes == [2]
    ));

    let (mut browser, _probe) = controlled(Phase::Partial { selected: 0 }, true);
    browser.controller.as_mut().unwrap().state.import_report = Some(report(0));
    assert!(browser.retry_failed_media_imports().unwrap_err().contains("Aucun média en échec"));
}

#[test]
fn finished_import_notifies_the_studio_once_per_report() {
    let (mut browser, _probe) = controlled(Phase::Partial { selected: 1 }, true);
    browser.controller.as_mut().unwrap().state.import_report = Some(report(2));
    browser.poll_controller();
    browser.poll_controller();
    assert_eq!(browser.ui_signals()["mediaImported"], 1);
    assert_eq!(browser.ui_signals()["importedProjectId"], "project-current");

    // Une reprise garde l’identifiant d’opération mais produit un autre rapport.
    browser.controller.as_mut().unwrap().state.import_report.as_mut().unwrap().completed_at_ms = 8;
    browser.poll_controller();
    assert_eq!(browser.ui_signals()["mediaImported"], 2);
}

#[test]
fn action_errors_do_not_replace_a_starting_or_live_view() {
    let mut browser = FlowBrowser {
        pending_open: true,
        ..FlowBrowser::default()
    };
    browser.set_error_feedback("Ce nom de session est déjà utilisé.");
    assert_eq!(browser.presentation_phase_label(), "hidden");

    browser.pending_open = false;
    assert_eq!(browser.presentation_phase_label(), "error", "aucune vue ni démarrage");
}

#[test]
fn import_folder_is_bounded_to_the_media_storage() {
    let base = std::env::temp_dir().join(format!("tc-import-folder-{}", uuid::Uuid::new_v4()));
    let root = base.join("artifacts/sites");
    let import = root.join("projet/browser-op");
    let outside = base.join("ailleurs");
    std::fs::create_dir_all(&import).unwrap();
    std::fs::create_dir_all(&outside).unwrap();

    let opened = bounded_import_folder(&import, &root).unwrap();
    assert!(opened.is_dir());
    assert!(!opened.to_string_lossy().starts_with(r"\\?\"));
    for refused in [outside, root.join("projet/../../../ailleurs"), root.clone()] {
        assert!(bounded_import_folder(&refused, &root).unwrap_err().contains("hors du stockage"));
    }
    assert!(bounded_import_folder(&root.join("absent"), &root).unwrap_err().contains("introuvable"));
    std::fs::remove_dir_all(base).unwrap();
}
