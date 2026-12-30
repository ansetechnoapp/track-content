pub use tc_core::{
    artifact_access, catalog, desktop_data, domain, events, media,
    offscreen_renderer_contract, project_media_paths, project_root, runtime_paths, system_command,
    worktree_runtime, worker, workspace_hub,
};
pub use tc_studio::{
    active_planner, assisted_generation, autopilot, capability_lab, channel_analytics,
    channel_plan, channel_publish, connections_hub, creators_radar,
    dossiers, editing_studio, google_drive, local_chat, motion, motion_templates, niche_forge,
    planner, project_coordinator, project_registry_sync, quiz_video, services, speech,
    vision_missions,
};
pub use tc_agent_cli::{
    agent_cli, agent_contract, agent_registry, agent_runtime, dynamic_text_cli_support,
    script_bridge, storage, tool_catalog, workspace_leases,
};
mod browser_agent_cli;
mod browser_extensions_cli;
mod browser_cdp;
mod demo_media;
mod desktop_cli_host;
mod hyperframes_cli_resources;
mod host_window;
mod layout;
mod sites;
mod ui_bridge;
mod ui_v2;
mod webview_host;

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

struct DesktopCliHost;

impl agent_cli::DesktopCommandHost for DesktopCliHost {
    fn set_compact_output(&self, compact: bool) {
        desktop_cli_host::set_compact_output(compact);
    }

    fn settings_show(&self) -> Result<serde_json::Value, String> {
        ui_bridge::inspect::handle_settings_show().map_err(|(_, message)| message)
    }

    fn settings_update(&self, args: &[String]) -> Result<serde_json::Value, String> {
        ui_bridge::inspect::handle_settings_update_cli(args)
    }

    fn dispatch_desktop_command(
        &self,
        args: &[String],
    ) -> Result<agent_cli::HostCommandResult, String> {
        if args.first().is_some_and(|command| command == "desktop") {
            desktop_cli_host::dispatch(&args[1..])?;
            return Ok(agent_cli::HostCommandResult::Handled);
        }
        let value = match args {
            [command, action] if command == "sites" && action == "catalog" => {
                Some(sites::catalog())
            }
            [command, action] if command == "sites" && action == "runtime" => {
                Some(sites::runtime_status())
            }
            [command, action, provider] if command == "sites" && action == "open" => {
                Some(sites::open_provider(provider)?)
            }
            [command, provider] if command == "sites" && provider != "catalog" => {
                Some(sites::open_provider(provider)?)
            }
            [command, action, path] if command == "sites" && action == "preflight" => {
                Some(sites::preflight_file(path)?)
            }
            [command, action, path] if command == "sites" && action == "submit" => {
                Some(sites::submit_file(path)?)
            }
            [command, action, path, flag]
                if command == "sites" && action == "submit" && flag == "--execute-now" =>
            {
                Some(sites::submit_and_execute_file(path)?)
            }
            [command, action, flag, path]
                if command == "sites" && action == "submit" && flag == "--execute-now" =>
            {
                Some(sites::submit_and_execute_file(path)?)
            }
            [command, action, request_id] if command == "sites" && action == "task" => {
                Some(sites::show_job(request_id)?)
            }
            [command, action, request_id]
                if command == "sites"
                    && matches!(action.as_str(), "pause" | "resume" | "cancel") =>
            {
                Some(sites::transition_job(request_id, action)?)
            }
            [command, rest @ ..]
                if command == "browser" && rest.first().is_some_and(|a| a != "page") =>
            {
                Some(browser_agent_cli::dispatch(rest)?)
            }
            [command, action] if command == "hyperframes" && action == "resources" => {
                Some(hyperframes_cli_resources::catalog())
            }
            [command, action, resource, destination]
                if command == "hyperframes" && action == "export-reference" =>
            {
                Some(hyperframes_cli_resources::export(
                    resource,
                    std::path::Path::new(destination),
                )?)
            }
            _ => None,
        };
        Ok(value
            .map(agent_cli::HostCommandResult::Json)
            .unwrap_or(agent_cli::HostCommandResult::NotHandled))
    }

    fn sites_catalog(&self) -> serde_json::Value {
        sites::catalog()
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
    if let Err(error) = agent_cli::run_with_host(&args, &DesktopCliHost) {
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
