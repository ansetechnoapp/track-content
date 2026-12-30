use crate::creators_radar::store::CreatorsRadarStore;
use crate::niche_forge::{ForgeError, split_channel_id, store::NicheForgeStore};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

const USAGE: &str = "Commande niche-forge invalide. Consultez `niche-forge summary`, `study-pack`, `channels import-batch`, `style get|save|golden-list|golden-show|golden-save|golden-delete`, `skills`, `template`, `bootstrap`, `pack export` ou `sync-dna`.";

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
    flags: Vec<String>,
}

impl Arguments {
    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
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
    let mut store = NicheForgeStore::open().map_err(display_error)?;
    let channel = ["--channel-id"];
    match args {
        [action, rest @ ..] if action == "summary" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(0)?;
            print(&store.summary(parsed.value("--channel-id")).map_err(display_error)?)
        }
        [action, rest @ ..] if action == "study-pack" => {
            let parsed = parse(
                rest,
                &["--channel-id", "--max-videos-per-creator", "--window-days"],
                &["--include-stale"],
            )?;
            parsed.expect(0)?;
            let max = match parsed.value("--max-videos-per-creator") {
                Some(raw) => raw
                    .parse::<usize>()
                    .map_err(|_| "--max-videos-per-creator doit être un entier.".to_owned())?,
                None => 8,
            };
            let window_days = parsed
                .value("--window-days")
                .map(|raw| {
                    raw.parse::<u32>()
                        .map_err(|_| "--window-days doit être un entier positif ou nul.".to_owned())
                })
                .transpose()?;
            let include_stale = parsed.flags.iter().any(|flag| flag == "--include-stale");
            print(
                &store
                    .study_pack(parsed.value("--channel-id"), max, window_days, include_stale)
                    .map_err(display_error)?,
            )
        }
        [section, action, rest @ ..] if section == "channels" && action == "import-batch" => {
            let (channel, request) = read_request(rest)?;
            let report = store
                .import_channels_batch(channel.as_deref(), &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            let creators = CreatorsRadarStore::open()
                .and_then(|radar| radar.summary_json(None))
                .map_err(|error| error.to_string())?;
            crate::events::cli_notify::notify_event("creators.updated", creators);
            print(&report)
        }
        [section, action, rest @ ..] if section == "style" && action == "get" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(0)?;
            let style = store.style_get(parsed.value("--channel-id")).map_err(display_error)?;
            print(&json!({ "style": style }))
        }
        [section, action, rest @ ..] if section == "style" && action == "save" => {
            let (channel, request) = read_request(rest)?;
            let style = store.save_style(channel.as_deref(), &request).map_err(display_error)?;
            notify_updated(&store)?;
            notify_workspace_changed()?;
            print(&style)
        }
        [section, action, rest @ ..] if section == "style" && action == "golden-list" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(0)?;
            let examples = store
                .golden_examples_list(parsed.value("--channel-id"))
                .map_err(display_error)?;
            print(&json!({ "examples": examples }))
        }
        [section, action, rest @ ..] if section == "style" && action == "golden-show" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(1)?;
            let detail = store
                .golden_example_show(parsed.value("--channel-id"), &parsed.positional[0])
                .map_err(display_error)?;
            print(&detail)
        }
        [section, action, rest @ ..] if section == "style" && action == "golden-save" => {
            let (channel, request) = read_request(rest)?;
            let saved = store
                .golden_example_upsert(channel.as_deref(), &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&saved)
        }
        [section, action, rest @ ..] if section == "style" && action == "golden-delete" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(1)?;
            let deleted = store
                .golden_example_delete(parsed.value("--channel-id"), &parsed.positional[0])
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&deleted)
        }
        [section, action, rest @ ..] if section == "skills" && action == "list" => {
            let parsed = parse(rest, &["--channel-id", "--phase"], &["--enabled-only"])?;
            parsed.expect(0)?;
            let skills = store
                .skills_list(
                    parsed.value("--channel-id"),
                    parsed.value("--phase"),
                    parsed.flags.iter().any(|flag| flag == "--enabled-only"),
                )
                .map_err(display_error)?;
            print(&json!({ "skills": skills }))
        }
        [section, action, rest @ ..] if section == "skills" && action == "upsert" => {
            let (channel, request) = read_request(rest)?;
            let skill = store.upsert_skill(channel.as_deref(), &request).map_err(display_error)?;
            notify_updated(&store)?;
            notify_workspace_changed()?;
            print(&skill)
        }
        [section, action, skill_id] if section == "skills" && action == "delete" => {
            let deleted = store.delete_skill(skill_id).map_err(display_error)?;
            notify_updated(&store)?;
            notify_workspace_changed()?;
            print(&deleted)
        }
        [section, action, rest @ ..] if section == "template" && action == "get" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(0)?;
            let template = store.template_get(parsed.value("--channel-id")).map_err(display_error)?;
            print(&json!({ "template": template }))
        }
        [section, action, rest @ ..] if section == "template" && action == "compile" => {
            let (channel, request) = if rest.is_empty() {
                (None, None)
            } else {
                let (channel, request) = read_request(rest)?;
                (channel, Some(request))
            };
            let template = store
                .compile_template(channel.as_deref(), request.as_ref())
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&template)
        }
        [action, rest @ ..] if action == "bootstrap" => {
            let (_, request) = read_request(rest)?;
            let report = store.bootstrap_niche(&request).map_err(display_error)?;
            let summary = store
                .summary_json(Some(&report.channel_id))
                .map_err(display_error)?;
            crate::events::cli_notify::notify_event("niche_forge.updated", summary);
            notify_workspace_changed()?;
            let creators = CreatorsRadarStore::open()
                .and_then(|radar| radar.summary_json(Some(&report.channel_id)))
                .map_err(|error| error.to_string())?;
            crate::events::cli_notify::notify_event("creators.updated", creators);
            print(&report)
        }
        [section, action, rest @ ..] if section == "pack" && action == "export" => {
            let parsed = parse(rest, &channel, &[])?;
            parsed.expect(0)?;
            print(&store.pack_export(parsed.value("--channel-id")).map_err(display_error)?)
        }
        [action] if action == "sync-dna" => {
            let report = store.sync_dna(None).map_err(display_error)?;
            notify_updated(&store)?;
            let workspace = crate::workspace_hub::bootstrap_summary_json()?;
            crate::events::cli_notify::notify_event("workspace.changed", workspace);
            print(&report)
        }
        _ => Err(USAGE.to_owned()),
    }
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

/// Lit `<request.json>` (1 Mio max) et en extrait `channelId`.
fn read_request(args: &[String]) -> Result<(Option<String>, Value), String> {
    let [path] = args else {
        return Err("Un unique fichier <request.json> est requis.".to_owned());
    };
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    if metadata.len() > 1024 * 1024 {
        return Err("La requête niche-forge dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    let value: Value = serde_json::from_str(contents.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))?;
    split_channel_id(&value).map_err(display_error)
}

fn notify_updated(store: &NicheForgeStore) -> Result<(), String> {
    let summary = store.summary_json(None).map_err(display_error)?;
    crate::events::cli_notify::notify_event("niche_forge.updated", summary);
    Ok(())
}

fn notify_workspace_changed() -> Result<(), String> {
    let workspace = crate::workspace_hub::bootstrap_summary_json()?;
    crate::events::cli_notify::notify_event("workspace.changed", workspace);
    Ok(())
}

fn display_error(error: ForgeError) -> String {
    error.to_string()
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse niche-forge : {error}"))?;
    super::print_json(&value)
}
