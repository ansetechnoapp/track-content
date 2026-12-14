pub mod active_planner;
mod agent_cli;
mod agent_contract;
pub mod agent_registry;
mod agent_runtime;
mod artifact_access;
pub mod autopilot;
mod browser_cdp;
pub mod capability_lab;
mod catalog;
pub mod channel_plan;
pub mod creators_radar;
mod demo_media;
mod desktop_data;
mod domain;
mod dossiers;
mod dynamic_text_cli_support;
mod editing_studio;
mod google_drive;
mod host_window;
mod hyperframes_cli_resources;
mod hyperframes_studio;
mod layout;
mod media;
mod migration;
#[cfg(test)]
mod migration_tests;
mod motion;
mod motion_templates;
pub mod niche_forge;
#[allow(clippy::duplicate_mod)]
mod offscreen_renderer_contract;
mod planner;
mod project_coordinator;
mod project_media_paths;
mod project_registry_sync;
mod project_root;
mod quiz_video;
mod script_bridge;
mod services;
mod sites;
mod speech;
mod storage;
pub(crate) mod system_command;
mod terminal;
mod tool_catalog;
mod ui_bridge;
mod ui_v2;
mod webview_host;
mod worker;
pub mod workspace_hub;
pub mod workspace_leases;
mod worktree_runtime;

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

#[derive(Clone, Debug, PartialEq, Eq)]
enum LaunchMode {
    UiV2 { dev_url: Option<String> },
    UiBridgeOnly { dev_url: Option<String> },
    Cli(Vec<String>),
}

fn is_legacy_egui_flag(args: &[String]) -> bool {
    args.iter()
        .any(|argument| argument == "--ui=egui" || argument == "--ui-egui")
}

fn resolve_launch_mode(args: &[String]) -> LaunchMode {
    let ui_bridge_only_requested = args
        .iter()
        .any(|argument| argument == "--ui-bridge-only" || argument == "--ui=v2-bridge");
    let dev_url = args
        .iter()
        .find_map(|argument| argument.strip_prefix("--ui-v2-dev-url=").map(str::to_owned));
    let remaining: Vec<String> = args
        .iter()
        .filter(|argument| {
            !matches!(
                argument.as_str(),
                "--ui=v2" | "--ui-v2" | "--ui-bridge-only" | "--ui=v2-bridge"
            ) && !argument.starts_with("--ui-v2-dev-url=")
        })
        .cloned()
        .collect();

    if ui_bridge_only_requested {
        LaunchMode::UiBridgeOnly { dev_url }
    } else if remaining.is_empty() {
        LaunchMode::UiV2 { dev_url }
    } else {
        LaunchMode::Cli(remaining)
    }
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    attach_console_for_interactive_cli(&raw_args);

    if is_legacy_egui_flag(&raw_args) {
        report_agent_cli_error(
            Some("launch"),
            "Le mode egui a été supprimé : lancez Track Content Desktop sans flag (UI v2 est l'interface unique).",
        );
        std::process::exit(2);
    }

    let args = match resolve_launch_mode(&raw_args) {
        LaunchMode::UiV2 { dev_url } => {
            if let Err(error) = ui_v2::run(dev_url) {
                eprintln!("Démarrage de Track Content Desktop impossible : {error}");
                std::process::exit(1);
            }
            return;
        }
        LaunchMode::UiBridgeOnly { dev_url } => {
            if let Err(error) = ui_bridge::run_bridge_only(dev_url) {
                report_agent_cli_error(Some("ui-bridge-only"), &error);
                std::process::exit(1);
            }
            return;
        }
        LaunchMode::Cli(cli_args) => cli_args,
    };

    if args
        .first()
        .is_some_and(|argument| argument == "--project-artifacts-cli")
    {
        if let Err(error) = editing_studio::run_code_artifacts_cli(&args[1..]) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }
    if args.len() == 2 && args[0] == "--sites-worker" {
        if let Err(error) = sites::run_job(&args[1]) {
            report_agent_cli_error(Some("sites-worker"), &error);
            std::process::exit(2);
        }
        return;
    }
    if let Err(error) = agent_cli::run(&args) {
        let command = args
            .iter()
            .find(|argument| !argument.starts_with('-'))
            .map(String::as_str);
        report_agent_cli_error(command, &error);
        std::process::exit(2);
    }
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

#[cfg(test)]
mod error_contract_tests {
    use super::{LaunchMode, agent_cli_error_response, resolve_launch_mode};
    use serde_json::json;

    #[test]
    fn cli_error_adapter_preserves_versioned_codes_messages_and_retryability() {
        assert_eq!(
            agent_cli_error_response(
                Some("tasks"),
                "AGENT_TASK_ALREADY_CLAIMED: tâche déjà attribuée "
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

    #[test]
    fn ui_v2_is_default_with_cli_and_bridge_preserved() {
        assert_eq!(resolve_launch_mode(&[]), LaunchMode::UiV2 { dev_url: None });
        assert_eq!(
            resolve_launch_mode(&["--ui=v2".to_owned()]),
            LaunchMode::UiV2 { dev_url: None }
        );
        assert_eq!(
            resolve_launch_mode(&["--ui-bridge-only".to_owned()]),
            LaunchMode::UiBridgeOnly { dev_url: None }
        );
        assert!(super::is_legacy_egui_flag(&["--ui=egui".to_owned()]));
        assert!(super::is_legacy_egui_flag(&["--ui-egui".to_owned()]));
        assert_eq!(
            resolve_launch_mode(&[
                "--ui=v2".to_owned(),
                "--ui-v2-dev-url=http://127.0.0.1:5173".to_owned()
            ]),
            LaunchMode::UiV2 {
                dev_url: Some("http://127.0.0.1:5173".to_owned())
            }
        );
        assert_eq!(
            resolve_launch_mode(&["projects".to_owned(), "list".to_owned()]),
            LaunchMode::Cli(vec!["projects".to_owned(), "list".to_owned()])
        );
    }
}
