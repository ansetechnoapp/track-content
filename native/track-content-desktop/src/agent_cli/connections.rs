//! Surface CLI agent-first pour le centre unifié Connexions & Clés API (`connections ...`).

use super::print_json;
use crate::connections_hub;

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == name {
            return args.get(index + 1).cloned();
        }
        if let Some(rest) = args[index].strip_prefix(&format!("{name}=")) {
            return Some(rest.to_owned());
        }
        index += 1;
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

fn required_flag(args: &[String], name: &str) -> Result<String, String> {
    flag_value(args, name)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("Option obligatoire manquante : {name} <valeur>."))
}

pub fn handle_connections_cli(args: &[String]) -> Result<(), String> {
    match args {
        [action] if action == "status" => print_json(&connections_hub::connections_status()?),
        [action, rest @ ..] if action == "guide" => {
            let service = required_flag(rest, "--service")?;
            print_json(&connections_hub::get_guide(&service)?)
        }
        [action, rest @ ..] if action == "open-guide" => {
            let service = required_flag(rest, "--service")?;
            let target = flag_value(rest, "--target");
            print_json(&connections_hub::open_guide_url(&service, target.as_deref())?)
        }
        [action, rest @ ..] if action == "oauth-client-set" => {
            let provider = required_flag(rest, "--provider")?;
            let client_id = flag_value(rest, "--client-id");
            let delete = has_flag(rest, "--delete");
            print_json(&connections_hub::oauth_client_set(
                &provider,
                client_id.as_deref(),
                delete,
            )?)
        }
        [action, rest @ ..] if action == "oauth-start" => {
            let provider = required_flag(rest, "--provider")?;
            print_json(&connections_hub::oauth_start(&provider)?)
        }
        [action, rest @ ..] if action == "oauth-poll" => {
            let provider = required_flag(rest, "--provider")?;
            let session_id = required_flag(rest, "--session-id")?;
            print_json(&connections_hub::oauth_poll(&provider, &session_id)?)
        }
        [action, rest @ ..] if action == "oauth-disconnect" => {
            let provider = required_flag(rest, "--provider")?;
            print_json(&connections_hub::oauth_disconnect(&provider)?)
        }
        _ => Err(
            "Sous-commandes attendues : connections <status|guide|open-guide|oauth-client-set|oauth-start|oauth-poll|oauth-disconnect>."
                .to_owned(),
        ),
    }
}
