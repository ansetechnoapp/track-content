//! Surface CLI Agent-First pour le Chat multi-abonnements intégré (`chat ...`).

use super::{desktop_rpc, print_json};
use crate::local_chat::{self, store::LocalChatStore};
use serde_json::json;
use std::time::Duration;

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            return args.get(i + 1).cloned();
        }
        if let Some(rest) = args[i].strip_prefix(&format!("{name}=")) {
            return Some(rest.to_owned());
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

pub fn handle_chat_cli(args: &[String]) -> Result<(), String> {
    match args {
        [action] if action == "status" => print_json(&local_chat::status_snapshot_fast()),
        [action, rest @ ..] if action == "models" => {
            if has_flag(rest, "--refresh") {
                print_json(&local_chat::refresh_all_providers_blocking()?)
            } else {
                print_json(&local_chat::status_snapshot_fast())
            }
        }
        [action, rest @ ..] if action == "threads" => {
            let pid = flag_value(rest, "--project-id");
            let store = LocalChatStore::open()?;
            let threads = store.list_threads(pid.as_deref())?;
            print_json(&json!({ "ok": true, "count": threads.len(), "threads": threads }))
        }
        [action, rest @ ..] if action == "send" => {
            let prompt = flag_value(rest, "--prompt")
                .ok_or("Option obligatoire manquante : --prompt <texte>.")?;
            let project_id = flag_value(rest, "--project-id").unwrap_or_default();
            let provider_id = flag_value(rest, "--provider")
                .unwrap_or_else(|| local_chat::providers::PROVIDER_CLAUDE.to_owned());
            let model_id = flag_value(rest, "--model").unwrap_or_else(|| "sonnet".to_owned());
            let effort = flag_value(rest, "--effort").unwrap_or_else(|| "medium".to_owned());
            let mode = flag_value(rest, "--mode").unwrap_or_else(|| "conseil".to_owned());
            let thread_id = flag_value(rest, "--thread-id");
            let params = json!({
                "projectId": project_id,
                "threadId": thread_id,
                "prompt": prompt,
                "providerId": provider_id,
                "modelId": model_id,
                "effort": effort,
                "mode": mode,
            });
            let result = desktop_rpc::call("chat.send", params, Duration::from_secs(30))?;
            print_json(&result)
        }
        [action, rest @ ..] if action == "cancel" => {
            let thread_id = flag_value(rest, "--thread-id")
                .ok_or("Option obligatoire manquante : --thread-id <id>.")?;
            let result = desktop_rpc::call(
                "chat.cancel",
                json!({ "threadId": thread_id }),
                Duration::from_secs(10),
            )?;
            print_json(&result)
        }
        _ => Err(
            "Sous-commandes attendues : chat <status|models [--refresh]|threads [--project-id <id>]|send --prompt <texte> ...|cancel --thread-id <id>>."
                .to_owned(),
        ),
    }
}
