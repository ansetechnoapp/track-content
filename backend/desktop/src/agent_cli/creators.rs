use crate::creators_radar::{RadarError, store::CreatorsRadarStore};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
    flags: HashSet<String>,
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let store = CreatorsRadarStore::open().map_err(display_error)?;
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    match args.as_slice() {
        ["sponsors", "summary", rest @ ..] => {
            let parsed = parse(rest, &["--channel-id", "--limit"], &[])?;
            require_positionals(&parsed, 0)?;
            let channel_id = parsed.values.get("--channel-id").map(String::as_str);
            let limit = parsed
                .values
                .get("--limit")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(20);
            let summary = store
                .sponsors_summary(channel_id, limit)
                .map_err(display_error)?;
            print(&summary)
        }
        ["references", "top3", rest @ ..] => {
            let parsed = parse(
                rest,
                &["--channel-id", "--count", "--window-days"],
                &["--prefer-faceless", "--all-formats"],
            )?;
            require_positionals(&parsed, 0)?;
            let channel_id = parsed
                .values
                .get("--channel-id")
                .map(String::as_str)
                .unwrap_or("");
            let count = parsed
                .values
                .get("--count")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(3);
            let window_days = parsed
                .values
                .get("--window-days")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(90);
            let prefer_faceless = if parsed.flags.contains("--all-formats") {
                false
            } else if parsed.flags.contains("--prefer-faceless") {
                true
            } else {
                let ch = if channel_id.trim().is_empty() {
                    None
                } else {
                    Some(channel_id)
                };
                crate::niche_forge::store::NicheForgeStore::open()
                    .ok()
                    .and_then(|nf| nf.style_get(ch).ok().flatten())
                    .map(|style| style.visual_grammar.design_tokens.prefer_faceless_references)
                    .unwrap_or(false)
            };
            let pack = crate::creators_radar::select_niche_reference_pack_with_options(
                &store,
                channel_id,
                count,
                window_days,
                240,
                prefer_faceless,
            )
            .map_err(display_error)?;
            print(&pack)
        }
        ["set-faceless", creator_id, rest @ ..] => {
            let parsed = parse(rest, &["--faceless", "--channel-id"], &[])?;
            require_positionals(&parsed, 0)?;
            let is_faceless = match parsed.values.get("--faceless").map(String::as_str) {
                None | Some("true") => true,
                Some("false") => false,
                Some(_) => return Err("--faceless accepte uniquement true ou false.".to_owned()),
            };
            let channel_id = parsed.values.get("--channel-id").map(String::as_str);
            let creator = store
                .set_creator_faceless(channel_id, creator_id, is_faceless)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&creator)
        }
        [action, rest @ ..] if *action == "summary" || *action == "list" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            require_positionals(&parsed, 0)?;
            let channel_id = parsed.values.get("--channel-id").map(String::as_str);
            if *action == "summary" {
                let summary = store.summary_json(channel_id).map_err(display_error)?;
                print(&summary)
            } else {
                let creators = store.list_creators(channel_id).map_err(display_error)?;
                print(&json!({ "creators": creators }))
            }
        }
        [action, rest @ ..] if *action == "add" => {
            let parsed = parse(rest, &[], &[])?;
            require_positionals(&parsed, 1)?;
            let request = read_request(&parsed.positional[0])?;
            let creator = store.add_creator(None, &request).map_err(display_error)?;
            notify_updated(&store)?;
            print(&creator)
        }
        [action, creator_id, rest @ ..] if *action == "update" => {
            let parsed = parse(rest, &[], &[])?;
            require_positionals(&parsed, 1)?;
            let request = read_request(&parsed.positional[0])?;
            let creator = store
                .update_creator(None, creator_id, &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&creator)
        }
        [action, rest @ ..] if *action == "health" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            require_positionals(&parsed, 0)?;
            let channel_id = parsed.values.get("--channel-id").map(String::as_str);
            let report = store.health_report_json(channel_id).map_err(display_error)?;
            print(&report)
        }
        [action, creator_id, rest @ ..] if *action == "remove" => {
            let parsed = parse(rest, &[], &[])?;
            require_positionals(&parsed, 0)?;
            store
                .remove_creator(None, creator_id)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&json!({ "removed": true, "creatorId": creator_id }))
        }
        [action, rest @ ..] if *action == "sync" => {
            let parsed = parse(rest, &["--creator-id"], &["--include-shorts"])?;
            require_positionals(&parsed, 0)?;
            let report = store
                .sync(
                    None,
                    parsed.values.get("--creator-id").map(String::as_str),
                    parsed.flags.contains("--include-shorts"),
                )
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&report)
        }
        ["videos", "list", rest @ ..] => {
            let parsed = parse(
                rest,
                &["--tab", "--creator-id", "--limit", "--tier", "--published-within-days"],
                &["--include-shorts"],
            )?;
            require_positionals(&parsed, 0)?;
            let tab = parsed.values.get("--tab").map(String::as_str).unwrap_or("followed");
            let limit = parsed
                .values
                .get("--limit")
                .map(|value| {
                    value
                        .parse::<usize>()
                        .map_err(|_| "--limit doit être un entier positif.".to_owned())
                })
                .transpose()?
                .unwrap_or(50);
            let published_within_days = parsed
                .values
                .get("--published-within-days")
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "--published-within-days doit être un entier positif.".to_owned())
                })
                .transpose()?;
            let videos = store
                .list_videos(
                    None,
                    tab,
                    parsed.values.get("--creator-id").map(String::as_str),
                    parsed.flags.contains("--include-shorts"),
                    limit,
                    parsed.values.get("--tier").map(String::as_str),
                    published_within_days,
                )
                .map_err(display_error)?;
            print(&json!({ "videos": videos }))
        }
        ["videos", "add-url", rest @ ..] => {
            let parsed = parse(
                rest,
                &["--status", "--title", "--creator-title"],
                &[],
            )?;
            require_positionals(&parsed, 1)?;
            let video = store
                .add_video_by_url(
                    None,
                    &parsed.positional[0],
                    parsed
                        .values
                        .get("--status")
                        .map(String::as_str)
                        .unwrap_or("to_study"),
                    parsed.values.get("--title").map(String::as_str),
                    parsed.values.get("--creator-title").map(String::as_str),
                )
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&video)
        }
        ["videos", "update", video_id, rest @ ..] => {
            let parsed = parse(rest, &["--status", "--watched", "--notes"], &[])?;
            require_positionals(&parsed, 0)?;
            let watched = parsed
                .values
                .get("--watched")
                .map(|value| match value.as_str() {
                    "true" => Ok(true),
                    "false" => Ok(false),
                    _ => Err("--watched accepte uniquement true ou false.".to_owned()),
                })
                .transpose()?;
            let video = store
                .update_video(
                    None,
                    video_id,
                    parsed.values.get("--status").map(String::as_str),
                    watched,
                    parsed.values.get("--notes").map(String::as_str),
                )
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&video)
        }
        ["discover", query, rest @ ..] => {
            let parsed = parse(
                rest,
                &["--max-results", "--tier", "--lang", "--max-subs", "--published-within-days"],
                &[],
            )?;
            require_positionals(&parsed, 0)?;
            let max_results = parsed
                .values
                .get("--max-results")
                .map(|value| {
                    value
                        .parse::<usize>()
                        .map_err(|_| "--max-results doit être un entier positif.".to_owned())
                })
                .transpose()?
                .unwrap_or(20);
            let max_subs = parsed
                .values
                .get("--max-subs")
                .map(|value| {
                    value
                        .parse::<i64>()
                        .map_err(|_| "--max-subs doit être un entier positif.".to_owned())
                })
                .transpose()?;
            let published_within_days = parsed
                .values
                .get("--published-within-days")
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "--published-within-days doit être un entier positif.".to_owned())
                })
                .transpose()?;
            let videos = store
                .discover_with_options(
                    None,
                    query,
                    crate::creators_radar::store::store_discovery::DiscoverOptions {
                        max_results,
                        tier: parsed.values.get("--tier").cloned(),
                        lang: parsed.values.get("--lang").cloned(),
                        max_subs,
                        published_within_days,
                    },
                )
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&json!({ "videos": videos }))
        }
        ["patterns", "list", video_id] => {
            let patterns = store
                .list_patterns(None, video_id)
                .map_err(display_error)?;
            print(&json!({ "patterns": patterns }))
        }
        ["patterns", "add", video_id, request_path] => {
            let request = read_request(request_path)?;
            let pattern = store
                .add_pattern(None, video_id, &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&pattern)
        }
        ["patterns", "delete", pattern_id] => {
            store
                .delete_pattern(None, pattern_id)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&json!({ "deleted": true, "patternId": pattern_id }))
        }
        ["api-key", "status"] => {
            let status = store.api_key_status().map_err(display_error)?;
            print(&status)
        }
        ["api-key", "save", key] => {
            let status = store.save_api_key(key).map_err(display_error)?;
            notify_updated(&store)?;
            print(&status)
        }
        ["api-key", "delete"] => {
            let status = store.delete_api_key().map_err(display_error)?;
            notify_updated(&store)?;
            print(&status)
        }
        _ => Err(
            "Commande creators invalide. Consultez `creators summary`, `creators set-faceless`, `creators videos` ou `creators patterns`."
                .to_owned(),
        ),
    }
}

fn parse(
    args: &[&str],
    value_options: &[&str],
    flag_options: &[&str],
) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        positional: Vec::new(),
        values: HashMap::new(),
        flags: HashSet::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let value = args[index];
        if value_options.contains(&value) {
            if parsed.values.contains_key(value) {
                return Err(format!("L’option {value} ne peut apparaître qu’une fois."));
            }
            let option_value = args
                .get(index + 1)
                .filter(|next| !next.starts_with("--"))
                .ok_or_else(|| format!("Une valeur est requise après {value}."))?;
            parsed.values.insert(value.to_owned(), (*option_value).to_owned());
            index += 2;
        } else if flag_options.contains(&value) {
            if !parsed.flags.insert(value.to_owned()) {
                return Err(format!("L’option {value} ne peut apparaître qu’une fois."));
            }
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

fn require_positionals(args: &Arguments, expected: usize) -> Result<(), String> {
    if args.positional.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "Nombre d’arguments incorrect : {} reçu(s), {expected} attendu(s).",
            args.positional.len()
        ))
    }
}

fn read_request(path: &str) -> Result<Value, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    if metadata.len() > 1024 * 1024 {
        return Err("La requête creators dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(contents.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn notify_updated(store: &CreatorsRadarStore) -> Result<(), String> {
    let summary = store.summary_json(None).map_err(display_error)?;
    crate::events::cli_notify::notify_event("creators.updated", summary);
    Ok(())
}

fn display_error(error: RadarError) -> String {
    error.to_string()
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse creators : {error}"))?;
    super::print_json(&value)
}
