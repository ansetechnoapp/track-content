#![recursion_limit = "256"]

mod agent_cli;
mod agent_contract;
mod app;
mod artifact_access;
mod artifact_jobs;
mod audio_preview;
mod bottom_panel;
mod capcut_workspace;
mod catalog;
mod comparison;
mod desktop_data;
mod domain;
mod dossiers;
mod dynamic_text;
mod frame_animation;
#[cfg(feature = "gui-diagnostics")]
mod gui_diagnostics;
mod hyperframes_resources;
mod layout;
mod media;
mod migration;
#[cfg(test)]
mod migration_tests;
mod motion;
mod motion_templates;
mod planner;
mod project_coordinator;
mod project_registry_sync;
mod project_root;
mod quiz_video;
mod script_bridge;
mod shell_icons;
mod sites;
mod speech;
mod stickman;
mod storage;
mod terminal;
mod tool_catalog;
mod tools_web_workspace;
mod ui_theme;
mod voice_review;
mod webview_host;
mod worker;

fn report_agent_cli_error(command: Option<&str>, message: &str) {
    let (code, message, retryable) =
        if let Some(message) = message.strip_prefix("AGENT_TASK_ALREADY_CLAIMED:") {
            ("task_claimed", message.trim(), Some(true))
        } else if let Some(message) = message.strip_prefix("AGENT_TASK_CLAIM_INVALID:") {
            ("invalid_task_claim", message.trim(), Some(false))
        } else {
            ("command_failed", message, None)
        };
    let error = serde_json::json!({
        "schema_version": 1,
        "ok": false,
        "command": command,
        "error": {
            "code": code,
            "message": message,
            "retryable": retryable,
        }
    });
    eprintln!("{error}");
}

#[cfg(windows)]
fn resume_enabled_visual_variation_watchers() {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    let active = match storage::Database::open()
        .and_then(|database| database.has_enabled_visual_variation_watchers())
    {
        Ok(active) => active,
        Err(error) => {
            eprintln!("Impossible de vérifier les watchers visuels Desktop : {error}");
            return;
        }
    };
    if !active {
        return;
    }

    let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
        eprintln!("LOCALAPPDATA est absent; les watchers visuels ne peuvent pas reprendre.");
        return;
    };
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let Some(install_root) = executable.ancestors().find(|candidate| {
        candidate
            .join("tools/capcut-visual-variation-native-runner.mjs")
            .is_file()
            && candidate
                .join("native/track-content-desktop/runtime/node.exe")
                .is_file()
    }) else {
        eprintln!(
            "Runtime Node ou runner visuel allowlisté absent; la surveillance reste enregistrée."
        );
        return;
    };
    let node = install_root.join("native/track-content-desktop/runtime/node.exe");
    let runner = install_root.join("tools/capcut-visual-variation-native-runner.mjs");
    let data_root = local_app_data.join("TrackContent").join("Desktop");
    let mut command = Command::new(node);
    command
        .arg(runner)
        .args(["--action", "watch-resume"])
        .current_dir(install_root)
        .env(
            "TRACK_CONTENT_DESKTOP_DATA_DIR",
            data_root.to_string_lossy().as_ref(),
        )
        .env("TRACK_CONTENT_VISUAL_WATCHER_STARTUP", "desktop-main-v1")
        .env_remove("TRACK_CONTENT_RESOURCE_LEASE")
        .env_remove("TRACK_AGENT_SCRIPT_RUN_ID")
        .env_remove("TRACK_AGENT_SCRIPT_PROJECT_ID")
        .env_remove("TRACK_AGENT_CANCEL_FILE")
        .env_remove("TRACK_AGENT_DESKTOP_APPROVAL_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000);
    if let Err(error) = command.spawn() {
        eprintln!("Impossible de relancer le service de watcher visuel : {error}");
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "gui-diagnostics")]
    if args
        .first()
        .is_some_and(|argument| argument == "--gui-snapshot")
    {
        let request = match gui_diagnostics::Request::parse(&args) {
            Ok(request) => request,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        };
        return gui_diagnostics::run(request);
    }
    if !args.is_empty() {
        if args.len() == 2 && args[0] == "--sites-worker" {
            if let Err(error) = sites::run_job(&args[1]) {
                report_agent_cli_error(Some("sites-worker"), &error);
                std::process::exit(2);
            }
            return Ok(());
        }
        if let Err(error) = agent_cli::run(&args) {
            let command = args
                .iter()
                .find(|argument| !argument.starts_with('-'))
                .map(String::as_str);
            report_agent_cli_error(command, &error);
            std::process::exit(2);
        }
        return Ok(());
    }

    #[cfg(windows)]
    resume_enabled_visual_variation_watchers();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Track Content Desktop")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([980.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Track Content Desktop",
        options,
        Box::new(|_creation_context| Ok(Box::new(app::TrackContentApp::new()))),
    )
}
