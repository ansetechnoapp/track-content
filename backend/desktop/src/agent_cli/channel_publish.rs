//! Commandes CLI `channel-publish *` (Lot 3B — parité 1:1 avec `channel_publish.*`).

use crate::channel_analytics::ChannelScope;
use crate::channel_publish::{
    self, PublishError, YouTubeUploadRequest, oauth, youtube_upload,
};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;

const USAGE: &str = "Usage : track-content-desktop channel-publish \
status [--channel-id <id>] | \
oauth-start [--channel-id <id>] [--open-browser] | \
oauth-disconnect [--channel-id <id>] | \
youtube-upload <request.json> [--channel-id <id>] | \
open-studio <video-id> [--channel-id <id>]";

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
    flags: Vec<String>,
}

impl Arguments {
    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
    }

    fn expect(&self, count: usize) -> Result<(), String> {
        if self.positional.len() == count {
            Ok(())
        } else {
            Err(format!(
                "Nombre d’arguments incorrect : {} reçu(s), {count} attendu(s).",
                self.positional.len()
            ))
        }
    }
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let (action, rest) = args.split_first().ok_or(USAGE)?;
    match action.as_str() {
        "status" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            parsed.expect(0)?;
            let summary =
                channel_publish::status_summary(parsed.value("--channel-id")).map_err(display)?;
            print(&summary)
        }
        "oauth-start" => {
            let parsed = parse(rest, &["--channel-id"], &["--open-browser"])?;
            parsed.expect(0)?;
            let scope = ChannelScope::load(parsed.value("--channel-id"))
                .map_err(|err| format!("{} : {}", err.code, err.message))?;
            let attempt = oauth::UploadOAuthAttempt::begin(&scope).map_err(display)?;
            if parsed.flag("--open-browser") {
                crate::google_drive::oauth::open_in_system_browser(&attempt.authorize_url)?;
            } else {
                eprintln!(
                    "Ouvre ce lien dans le navigateur (ou la session CEF de la chaîne) pour autoriser YouTube Upload :\n{}",
                    attempt.authorize_url
                );
            }
            let identity = attempt
                .finish(&scope.channel.channel_id)
                .map_err(display)?;
            print(&json!({
                "connected": true,
                "channelId": scope.channel.channel_id,
                "externalChannelId": identity.external_channel_id,
                "title": identity.title,
                "externalHandle": identity.external_handle,
            }))
        }
        "oauth-disconnect" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            parsed.expect(0)?;
            let scope = ChannelScope::load(parsed.value("--channel-id"))
                .map_err(|err| format!("{} : {}", err.code, err.message))?;
            oauth::disconnect(&scope).map_err(display)?;
            print(&json!({
                "disconnected": true,
                "channelId": scope.channel.channel_id,
            }))
        }
        "youtube-upload" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            parsed.expect(1)?;
            let req = read_upload_request(&parsed.positional[0])?;
            let report =
                youtube_upload::upload_video(parsed.value("--channel-id"), &req).map_err(display)?;
            if report.linked_item_id.is_some()
                && let Ok(plan_store) = crate::channel_plan::store::ChannelPlanStore::open()
                && let Ok(summary) = plan_store.summary_json(Some(&report.channel_id))
            {
                crate::events::cli_notify::notify_event("channel_plan.updated", summary);
            }
            print(&report)
        }
        "open-studio" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            parsed.expect(1)?;
            let target = channel_publish::studio_bridge_target(
                parsed.value("--channel-id"),
                &parsed.positional[0],
            )
            .map_err(display)?;
            print(&target)
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn read_upload_request(path: &str) -> Result<YouTubeUploadRequest, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    if metadata.len() > 1024 * 1024 {
        return Err("La requête channel-publish dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(contents.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn parse(args: &[String], value_options: &[&str], flag_options: &[&str]) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        positional: Vec::new(),
        values: HashMap::new(),
        flags: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let value = args[index].as_str();
        if value_options.contains(&value) {
            if parsed.values.contains_key(value) {
                return Err(format!("L’option {value} ne peut apparaître qu’une fois."));
            }
            let next = args
                .get(index + 1)
                .filter(|next| !next.starts_with("--"))
                .ok_or_else(|| format!("Une valeur est requise après {value}."))?;
            parsed.values.insert(value.to_owned(), next.clone());
            index += 2;
        } else if flag_options.contains(&value) {
            parsed.flags.push(value.to_owned());
            index += 1;
        } else if value.starts_with("--") {
            return Err(format!("Option inconnue : {value}"));
        } else {
            parsed.positional.push(value.to_owned());
            index += 1;
        }
    }
    Ok(parsed)
}

fn display(error: PublishError) -> String {
    format!("{} : {}", error.code, error.message)
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse channel-publish : {error}"))?;
    super::print_json(&value)
}
