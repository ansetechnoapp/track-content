use super::print_json;
use crate::workspace_hub::store::{NicheLinkInput, WorkspaceHubStore};
use serde_json::{Value, json};

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let mut store = WorkspaceHubStore::open().map_err(|error| error.to_string())?;
    match args {
        [action] if action == "status" => print_json(
            &store
                .status_json()
                .map_err(|error| error.to_string())?,
        ),
        [group, action] if group == "account" && action == "list" => {
            let accounts = store.list_accounts().map_err(|error| error.to_string())?;
            print_json(&json!({ "accounts": accounts }))
        }
        [group, action, path, rest @ ..] if group == "account" && action == "create" => {
            let payload = read_request(path)?;
            let activate = parse_flag(rest, "--activate")?;
            let account = store
                .create_account(&payload, activate)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&account)
        }
        [group, action, identifier, rest @ ..] if group == "account" && action == "login" => {
            let pin = option_value(rest, "--pin")?;
            let result = store
                .login_account(identifier, pin.as_deref())
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&result)
        }
        [group, action, account_id, path] if group == "account" && action == "update" => {
            let payload = read_request(path)?;
            let account = store
                .update_account(account_id, &payload)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&account)
        }
        [group, action] if group == "account" && action == "lock" => {
            let result = store.lock_account().map_err(|error| error.to_string())?;
            notify_event(&result);
            print_json(&result)
        }
        [group, action, rest @ ..] if group == "account" && action == "unlock" => {
            let pin = option_value(rest, "--pin")?;
            let result = store
                .unlock_account(pin.as_deref())
                .map_err(|error| error.to_string())?;
            notify_event(&result);
            print_json(&result)
        }
        [group, action, rest @ ..] if group == "channel" && action == "list" => {
            let (account_id, include_archived) = channel_list_options(rest)?;
            let channels = store
                .list_channels(account_id.as_deref(), include_archived)
                .map_err(|error| error.to_string())?;
            print_json(&json!({ "channels": channels }))
        }
        [group, action, path, rest @ ..] if group == "channel" && action == "create" => {
            let payload = read_request(path)?;
            let activate = parse_flag(rest, "--activate")?;
            let channel = store
                .create_channel(&payload, activate)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&channel)
        }
        [group, action, channel_id] if group == "channel" && action == "activate" => {
            let result = store
                .activate_channel(channel_id)
                .map_err(|error| error.to_string())?;
            notify_event(&result);
            print_json(&result)
        }
        [group, action, channel_id, path] if group == "channel" && action == "update" => {
            let payload = read_request(path)?;
            let channel = store
                .update_channel(channel_id, &payload)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&channel)
        }
        [group, action, project_id, channel_id, rest @ ..]
            if group == "channel" && action == "assign-project" =>
        {
            let role = option_value(rest, "--role")?.unwrap_or_else(|| "production".to_owned());
            let binding = store
                .assign_project(project_id, channel_id, &role)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&binding)
        }
        [group, action, rest @ ..] if group == "channel" && action == "niches" => {
            let channel_ref = match rest {
                [] => None,
                [reference] if !reference.starts_with("--") => Some(reference.as_str()),
                [flag, value] if flag == "--channel" || flag == "--channel-id" => {
                    Some(value.as_str())
                }
                _ => {
                    return Err(
                        "Usage : workspace channel niches [<channel-id-ou-slug>]".to_owned(),
                    );
                }
            };
            let listing = store
                .list_channel_niches(channel_ref)
                .map_err(|error| error.to_string())?;
            print_json(&listing)
        }
        [group, action, channel_ref, niche_ref, rest @ ..]
            if group == "channel" && action == "link-niche" =>
        {
            let (input, sync_identity) = parse_link_niche_options(niche_ref, rest)?;
            let channel = store
                .link_niche(channel_ref, input, sync_identity)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&channel)
        }
        [group, action, channel_ref, niche_ref]
            if group == "channel" && action == "unlink-niche" =>
        {
            let channel = store
                .unlink_niche(channel_ref, niche_ref)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&channel)
        }
        [group, action, channel_ref, path] if group == "channel" && action == "set-niches" => {
            let payload = read_request(path)?;
            let channel = store
                .set_channel_niches(channel_ref, &payload)
                .map_err(|error| error.to_string())?;
            notify_workspace(&store)?;
            print_json(&channel)
        }
        [group, rest @ ..] if group == "lease" => super::workspace_leases::dispatch(rest),
        _ => Err(
            "Commande workspace invalide. Consultez `workspace status`, `workspace account`, `workspace channel` ou `workspace lease`."
                .to_owned(),
        ),
    }
}

fn read_request(path: &str) -> Result<Value, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    if metadata.len() > 1024 * 1024 {
        return Err("La requête workspace dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(contents.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn option_value(args: &[String], name: &str) -> Result<Option<String>, String> {
    let mut found = None;
    let mut index = 0;
    while index < args.len() {
        if args[index] == name {
            if found.is_some() {
                return Err(format!("L’option {name} ne peut apparaître qu’une fois."));
            }
            let value = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
                .ok_or_else(|| format!("Une valeur est requise après {name}."))?;
            found = Some(value.clone());
            index += 2;
        } else {
            if args[index].starts_with("--") {
                return Err(format!("Option inconnue : {}", args[index]));
            }
            return Err(format!("Argument inattendu : {}", args[index]));
        }
    }
    Ok(found)
}

fn parse_flag(args: &[String], name: &str) -> Result<bool, String> {
    match args {
        [] => Ok(false),
        [flag] if flag == name => Ok(true),
        [flag] if flag.starts_with("--") => Err(format!("Option inconnue : {flag}")),
        [argument] => Err(format!("Argument inattendu : {argument}")),
        _ => Err(format!("Options invalides pour cette commande : {}", args.join(" "))),
    }
}

fn channel_list_options(args: &[String]) -> Result<(Option<String>, bool), String> {
    let mut account_id = None;
    let mut include_archived = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--account-id" if account_id.is_none() => {
                let value = args
                    .get(index + 1)
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| "Une valeur est requise après --account-id.".to_owned())?;
                account_id = Some(value.clone());
                index += 2;
            }
            "--include-archived" if !include_archived => {
                include_archived = true;
                index += 1;
            }
            option if option.starts_with("--") => {
                return Err(format!("Option inconnue ou dupliquée : {option}"));
            }
            argument => return Err(format!("Argument inattendu : {argument}")),
        }
    }
    Ok((account_id, include_archived))
}

fn notify_workspace(store: &WorkspaceHubStore) -> Result<(), String> {
    let summary = store.status_json().map_err(|error| error.to_string())?;
    notify_event(&summary);
    Ok(())
}

fn notify_event(summary: &Value) {
    crate::events::cli_notify::notify_event("workspace.changed", summary.clone());
}

fn parse_link_niche_options(
    niche_ref: &str,
    args: &[String],
) -> Result<(NicheLinkInput, bool), String> {
    let mut role = None;
    let mut share_pct = None;
    let mut is_primary = None;
    let mut notes = None;
    let mut sync_identity = true;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--role" if role.is_none() => {
                let value = args
                    .get(index + 1)
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| "Une valeur est requise après --role.".to_owned())?;
                role = Some(value.clone());
                index += 2;
            }
            "--share-pct" if share_pct.is_none() => {
                let value = args
                    .get(index + 1)
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| "Un entier (0..100) est requis après --share-pct.".to_owned())?;
                let parsed: u32 = value
                    .parse()
                    .map_err(|_| "--share-pct attend un entier entre 0 et 100.".to_owned())?;
                share_pct = Some(parsed);
                index += 2;
            }
            "--notes" if notes.is_none() => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "Un texte est requis après --notes.".to_owned())?;
                notes = Some(value.clone());
                index += 2;
            }
            "--primary" if is_primary.is_none() => {
                is_primary = Some(true);
                index += 1;
            }
            "--not-primary" if is_primary.is_none() => {
                is_primary = Some(false);
                index += 1;
            }
            "--no-sync-identity" => {
                sync_identity = false;
                index += 1;
            }
            other => {
                return Err(format!(
                    "Option inconnue ou dupliquée pour link-niche : {other}"
                ));
            }
        }
    }
    Ok((
        NicheLinkInput {
            niche_ref: niche_ref.to_owned(),
            role,
            share_pct,
            is_primary,
            notes,
        },
        sync_identity,
    ))
}
