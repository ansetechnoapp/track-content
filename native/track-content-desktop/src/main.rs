#![recursion_limit = "256"]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod agent_cli;
mod agent_contract;
mod agent_runtime;
mod app;
mod artifact_access;
mod artifact_jobs;
mod audio_preview;
mod bottom_panel;
mod browser_cdp;
mod capcut_workspace;
mod catalog;
mod comparison;
mod desktop_data;
mod domain;
mod dossiers;
mod dynamic_text;
mod editing_studio;
mod frame_animation;
#[cfg(feature = "gui-diagnostics")]
mod gui_diagnostics;
mod hyperframes_resources;
mod hyperframes_studio;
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
mod work_panel;
mod worker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AgentCliErrorKind {
    CommandFailed,
    TaskClaimed,
    InvalidTaskClaim,
}

impl AgentCliErrorKind {
    const fn code(self) -> &'static str {
        match self {
            Self::CommandFailed => "command_failed",
            Self::TaskClaimed => "task_claimed",
            Self::InvalidTaskClaim => "invalid_task_claim",
        }
    }

    const fn retryable(self) -> Option<bool> {
        match self {
            Self::CommandFailed => None,
            Self::TaskClaimed => Some(true),
            Self::InvalidTaskClaim => Some(false),
        }
    }
}

struct AgentCliError<'a> {
    kind: AgentCliErrorKind,
    message: &'a str,
}

impl<'a> AgentCliError<'a> {
    fn from_legacy_message(message: &'a str) -> Self {
        if let Some(message) = message.strip_prefix("AGENT_TASK_ALREADY_CLAIMED:") {
            Self {
                kind: AgentCliErrorKind::TaskClaimed,
                message: message.trim(),
            }
        } else if let Some(message) = message.strip_prefix("AGENT_TASK_CLAIM_INVALID:") {
            Self {
                kind: AgentCliErrorKind::InvalidTaskClaim,
                message: message.trim(),
            }
        } else {
            Self {
                kind: AgentCliErrorKind::CommandFailed,
                message,
            }
        }
    }
}

fn agent_cli_error_response(command: Option<&str>, message: &str) -> serde_json::Value {
    let error = AgentCliError::from_legacy_message(message);
    serde_json::json!({
        "schema_version": 1,
        "ok": false,
        "command": command,
        "error": {
            "code": error.kind.code(),
            "message": error.message,
            "retryable": error.kind.retryable(),
        }
    })
}

fn report_agent_cli_error(command: Option<&str>, message: &str) {
    eprintln!("{}", agent_cli_error_response(command, message));
}

#[cfg(test)]
mod error_contract_tests {
    use super::agent_cli_error_response;
    use serde_json::json;

    #[test]
    fn cli_error_adapter_preserves_versioned_codes_messages_and_retryability() {
        assert_eq!(
            agent_cli_error_response(
                Some("tasks"),
                "AGENT_TASK_ALREADY_CLAIMED:  tâche déjà attribuée "
            ),
            json!({
                "schema_version": 1,
                "ok": false,
                "command": "tasks",
                "error": {
                    "code": "task_claimed",
                    "message": "tâche déjà attribuée",
                    "retryable": true
                }
            })
        );
        assert_eq!(
            agent_cli_error_response(
                Some("tasks"),
                "AGENT_TASK_CLAIM_INVALID: signature incorrecte"
            ),
            json!({
                "schema_version": 1,
                "ok": false,
                "command": "tasks",
                "error": {
                    "code": "invalid_task_claim",
                    "message": "signature incorrecte",
                    "retryable": false
                }
            })
        );
        assert_eq!(
            agent_cli_error_response(None, "argument inconnu"),
            json!({
                "schema_version": 1,
                "ok": false,
                "command": null,
                "error": {
                    "code": "command_failed",
                    "message": "argument inconnu",
                    "retryable": null
                }
            })
        );
    }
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
        eprintln!(
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les watchers visuels ne peuvent pas reprendre."
        );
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
    #[cfg(windows)]
    attach_console_for_interactive_cli(&args);
    #[cfg(all(windows, feature = "gui-diagnostics"))]
    if args
        .first()
        .is_some_and(|argument| argument == "--gui-dock-resize-check")
    {
        if !matches!(args.len(), 2..=4)
            || args
                .get(2)
                .is_some_and(|dock| !matches!(dock.as_str(), "bottom" | "right"))
            || (args.len() == 4
                && !matches!(
                    args[3].as_str(),
                    "home"
                        | "terminal"
                        | "journal"
                        | "ports"
                        | "output"
                        | "browser"
                        | "browser-geometry"
                        | "artifact-preview"
                        | "media-viewer"
                ))
        {
            eprintln!(
                "Usage : --gui-dock-resize-check <rapport.json absolu sous work/> [bottom|right] [home|terminal|journal|ports|output|browser|browser-geometry|artifact-preview|media-viewer]."
            );
            std::process::exit(2);
        }
        let dock = if args.get(2).is_some_and(|dock| dock == "bottom") {
            crate::layout::DockPosition::Bottom
        } else {
            crate::layout::DockPosition::Right
        };
        let tab = match args.get(3).map(String::as_str).unwrap_or("browser") {
            "home" => crate::work_panel::Tab::Home,
            "terminal" => crate::work_panel::Tab::Terminal,
            "journal" => crate::work_panel::Tab::Journal,
            "ports" => crate::work_panel::Tab::Ports,
            "output" => crate::work_panel::Tab::Output,
            "browser" | "browser-geometry" => crate::work_panel::Tab::Browser,
            "artifact-preview" => crate::work_panel::Tab::ArtifactPreview,
            "media-viewer" => crate::work_panel::Tab::MediaViewer,
            _ => unreachable!("tab names validated above"),
        };
        let validate_pixels = args.get(3).is_none_or(|tab| tab == "browser");
        return gui_diagnostics::dock_resize::run(&args[1], dock, tab, validate_pixels);
    }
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

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Track Content Desktop")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([980.0, 680.0]);
    #[cfg(windows)]
    {
        // The custom egui titlebar uses the Windows caption area without
        // displaying the native window title text.
        viewport = viewport.with_decorations(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Track Content Desktop",
        options,
        Box::new(|_creation_context| Ok(Box::new(app::TrackContentApp::new()))),
    )
}

#[cfg(windows)]
fn attach_console_for_interactive_cli(args: &[String]) {
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
            STD_OUTPUT_HANDLE,
        },
    };
    if args.is_empty() {
        return;
    }
    // A Node/API invocation already supplies redirected handles. Attaching its
    // parent console would replace or interfere with the CLI's JSON pipes.
    let has_inherited_stdio = unsafe {
        [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE]
            .into_iter()
            .any(|kind| {
                let handle = GetStdHandle(kind);
                !handle.is_null() && handle != INVALID_HANDLE_VALUE
            })
    };
    if !has_inherited_stdio {
        // The GUI subsystem intentionally starts without a console. Only a
        // command-line invocation with no inherited streams joins its parent.
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}
