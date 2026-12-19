//! Sous-commandes CLI `editing-studio visual-formats list|show|recommend|upsert|delete`.

use crate::agent_cli::print_json;
use crate::editing_studio::visual_formats::{
    VisualFormatListFilter, VisualFormatRecommendQuery, VisualFormatRecord, delete_custom_format,
    list_formats, recommend_formats, show_format, upsert_format,
};
use crate::storage::Database;
use serde_json::json;
use std::fs;
use std::path::Path;

pub fn handle(args: &[String]) -> Result<(), String> {
    let db = Database::open()
        .map_err(|err| format!("Impossible d'ouvrir la base locale : {err}"))?;
    match args {
        [cmd, rest @ ..] if cmd == "list" => cmd_list(&db, rest),
        [cmd, format_id] if cmd == "show" => {
            let record = show_format(&db, format_id)?;
            print_json(&json!({ "ok": true, "format": record }))
        }
        [cmd, rest @ ..] if cmd == "recommend" => cmd_recommend(&db, rest),
        [cmd, req_path] if cmd == "upsert" => cmd_upsert(&db, req_path),
        [cmd, format_id, rest @ ..] if cmd == "delete" => {
            if !rest.iter().any(|a| a == "--confirm") {
                return Err(
                    "La suppression d'un format custom exige le drapeau explicite --confirm."
                        .to_owned(),
                );
            }
            let result = delete_custom_format(&db, format_id)?;
            print_json(&result)
        }
        _ => Err(
            "Usage: editing-studio visual-formats <list|show <id>|recommend --intent <i>|upsert <request.json>|delete <id> --confirm>"
                .to_owned(),
        ),
    }
}

fn cmd_list(db: &Database, args: &[String]) -> Result<(), String> {
    let mut filter = VisualFormatListFilter::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--domain" => {
                i += 1;
                filter.domain = args.get(i).cloned();
            }
            "--family" => {
                i += 1;
                filter.family = args.get(i).cloned();
            }
            "--intent" => {
                i += 1;
                filter.intent = args.get(i).cloned();
            }
            "--maturity" => {
                i += 1;
                filter.maturity = args.get(i).cloned();
            }
            other => return Err(format!("Argument inconnu pour visual-formats list : {other}")),
        }
        i += 1;
    }
    let formats = list_formats(db, &filter)?;
    print_json(&json!({
        "ok": true,
        "count": formats.len(),
        "formats": formats,
    }))
}

fn cmd_recommend(db: &Database, args: &[String]) -> Result<(), String> {
    let mut intent = None;
    let mut domain = None;
    let mut aspect_ratio = None;
    let mut recent_format_ids = Vec::new();
    let mut preferred_format_ids = Vec::new();
    let mut avoid_format_ids = Vec::new();
    let mut zero_cost_first = true;
    let mut limit = 5usize;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--intent" => {
                i += 1;
                intent = args.get(i).cloned();
            }
            "--domain" => {
                i += 1;
                domain = args.get(i).cloned();
            }
            "--aspect" => {
                i += 1;
                aspect_ratio = args.get(i).cloned();
            }
            "--recent" => {
                i += 1;
                if let Some(raw) = args.get(i) {
                    recent_format_ids = raw
                        .split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
            }
            "--prefer" => {
                i += 1;
                if let Some(raw) = args.get(i) {
                    preferred_format_ids = raw
                        .split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
            }
            "--avoid" => {
                i += 1;
                if let Some(raw) = args.get(i) {
                    avoid_format_ids = raw
                        .split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
            }
            "--limit" => {
                i += 1;
                if let Some(raw) = args.get(i) {
                    limit = raw
                        .parse::<usize>()
                        .map_err(|_| format!("--limit invalide : {raw}"))?;
                }
            }
            "--allow-ai" => {
                zero_cost_first = false;
            }
            other => {
                return Err(format!(
                    "Argument inconnu pour visual-formats recommend : {other}"
                ));
            }
        }
        i += 1;
    }

    let query = VisualFormatRecommendQuery {
        intent: intent.ok_or("Argument requis manquant : --intent <scene_intent>")?,
        domain,
        aspect_ratio,
        recent_format_ids,
        preferred_format_ids,
        avoid_format_ids,
        zero_cost_first,
        limit,
    };
    let recommendations = recommend_formats(db, &query)?;
    print_json(&json!({
        "ok": true,
        "intent": query.intent,
        "domain": query.domain,
        "count": recommendations.len(),
        "recommendations": recommendations,
    }))
}

fn cmd_upsert(db: &Database, req_path: &str) -> Result<(), String> {
    let raw = fs::read_to_string(Path::new(req_path))
        .map_err(|err| format!("Impossible de lire '{req_path}' : {err}"))?;
    let record: VisualFormatRecord = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|err| format!("JSON visual-format-upsert invalide : {err}"))?;
    let saved = upsert_format(db, record)?;
    print_json(&json!({ "ok": true, "format": saved }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_accepts_a_utf8_bom_prefixed_json_request() {
        let root = std::env::temp_dir().join(format!(
            "tc-vf-cli-bom-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temporary root");
        let db = Database::open_at(&root).expect("isolated database");
        let mut record = serde_json::to_value(
            crate::editing_studio::visual_formats::builtin_formats()
                .expect("built-in visual formats")
                .into_iter()
                .next()
                .expect("at least one visual format"),
        )
        .expect("record JSON");
        record["formatId"] = json!("custom_bom_test");
        let request_path = root.join("visual-format.json");
        let contents = format!(
            "\u{feff}{}",
            serde_json::to_string(&record).expect("request JSON")
        );
        std::fs::write(&request_path, contents).expect("write BOM request");

        cmd_upsert(&db, request_path.to_str().expect("UTF-8 request path"))
            .expect("BOM request parsed and saved");
        assert_eq!(
            show_format(&db, "custom_bom_test")
                .expect("saved format")
                .format_id,
            "custom_bom_test"
        );

        drop(db);
        std::fs::remove_dir_all(root).expect("remove temporary root");
    }
}
