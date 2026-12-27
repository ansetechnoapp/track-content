//! Dispatcher CLI `editing-studio frame-studio <subcommand>`.

use crate::agent_cli::print_json;
use crate::editing_studio::frame_studio::{
    components, creative_cloud, decompose, ephemeral_media, inspect, materialize, ops, store,
};
use serde_json::json;
use std::fs;

fn read_json_arg<T: serde::de::DeserializeOwned>(path_or_json: &str) -> Result<T, String> {
    let raw = if std::path::Path::new(path_or_json).is_file() {
        fs::read_to_string(path_or_json)
            .map_err(|e| format!("Lecture fichier JSON impossible ({path_or_json}): {e}"))?
    } else {
        path_or_json.to_owned()
    };
    serde_json::from_str(&raw).map_err(|e| format!("JSON invalide : {e}"))
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

/// Une clé oubliée après `--api-key` est une erreur, pas une option prise pour une clé.
fn strict_flag(args: &[String], name: &str) -> Result<Option<String>, String> {
    if !args.iter().any(|arg| arg == name) {
        return Ok(None);
    }
    flag_value(args, name)
        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
        .map(Some)
        .ok_or_else(|| format!("Valeur manquante pour {name}."))
}

pub fn run(sub: &str, rest: &[String]) -> Result<(), String> {
    let dry_run = rest.iter().any(|a| a == "--dry-run");
    match sub {
        "probe" => {
            let probe = decompose::probe_frame_studio_runtime();
            print_json(&json!({ "ok": true, "probe": probe }))
        }
        "components" => {
            let items = components::editorial_components_catalog();
            print_json(&json!({ "ok": true, "count": items.len(), "components": items }))
        }
        "list" => {
            let pid = flag_value(rest, "--project");
            let docs = store::list_documents(pid.as_deref())?;
            print_json(&json!({ "ok": true, "count": docs.len(), "documents": docs }))
        }
        "get" => {
            let doc_id = rest.first().ok_or("Usage: editing-studio frame-studio get <doc-id>")?;
            let doc = store::load_document(doc_id)?;
            print_json(&json!({ "ok": true, "document": doc }))
        }
        "open" => {
            let req = ops::OpenFrameRequest {
                project_id: flag_value(rest, "--project").unwrap_or_default(),
                composition_id: flag_value(rest, "--composition").unwrap_or_default(),
                timecode_sec: flag_value(rest, "--timecode")
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.0),
                source_path: flag_value(rest, "--source"),
                title: flag_value(rest, "--title"),
            };
            let doc = ops::open_frame_document_at(&req)?;
            print_json(&json!({ "ok": true, "document": doc }))
        }
        "decompose" => {
            let arg = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio decompose <request.json>")?;
            let mut req: decompose::DecomposeRequest = read_json_arg(arg)?;
            if dry_run {
                req.dry_run = true;
            }
            let res = decompose::decompose_frame_document(&req)?;
            print_json(&serde_json::to_value(res).map_err(|e| e.to_string())?)
        }
        "import-layers" => {
            let arg = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio import-layers <request.json>")?;
            let mut req: decompose::ImportLayersRequest = read_json_arg(arg)?;
            if dry_run {
                req.dry_run = true;
            }
            let doc = decompose::import_layers_into_document(&req)?;
            print_json(&json!({ "ok": true, "document": doc }))
        }
        "patch" => {
            let arg = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio patch <request.json> [--dry-run]")?;
            let mut req: ops::FramePatchRequest = read_json_arg(arg)?;
            if dry_run {
                req.dry_run = true;
            }
            let res = ops::apply_frame_patch(&req)?;
            print_json(&serde_json::to_value(res).map_err(|e| e.to_string())?)
        }
        "inspect" => {
            let doc_id = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio inspect <doc-id> [--parallax-test-grid] [--out <png>]")?;
            let grid = rest.iter().any(|a| a == "--parallax-test-grid");
            let out = flag_value(rest, "--out");
            let width = flag_value(rest, "--width")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1280);
            let report = inspect::inspect_frame_document(doc_id, grid, out.as_deref(), width)?;
            print_json(&serde_json::to_value(report).map_err(|e| e.to_string())?)
        }
        "materialize" => {
            let arg = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio materialize <request.json> [--dry-run]")?;
            let mut req: materialize::MaterializeRequest = read_json_arg(arg)?;
            if dry_run {
                req.dry_run = true;
            }
            let res = materialize::materialize_frame_document(&req)?;
            print_json(&serde_json::to_value(res).map_err(|e| e.to_string())?)
        }
        "generate-bg" => {
            let arg = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio generate-bg <request.json> [--dry-run]")?;
            let mut req: creative_cloud::GenerateBgRequest = read_json_arg(arg)?;
            if dry_run {
                req.dry_run = true;
            }
            print_json(&creative_cloud::generate_background_with_cf_flux(&req)?)
        }
        "enhance" => {
            let arg = rest
                .first()
                .ok_or("Usage: editing-studio frame-studio enhance <request.json> [--dry-run]")?;
            let mut req: ephemeral_media::EnhanceFrameRequest = read_json_arg(arg)?;
            if dry_run {
                req.dry_run = true;
            }
            print_json(&ephemeral_media::enhance_frame_document(&req)?)
        }
        "cloud-config" => print_json(&creative_cloud::cloud_config(
            &creative_cloud::CreativeCloudConfigRequest {
                provider: strict_flag(rest, "--provider")?,
                api_key: strict_flag(rest, "--api-key")?,
                cloud_name: strict_flag(rest, "--cloud-name")?,
                api_secret: strict_flag(rest, "--api-secret")?,
                private_key: strict_flag(rest, "--private-key")?,
                url_endpoint: strict_flag(rest, "--url-endpoint")?,
                delete: rest.iter().any(|a| a == "--delete"),
            },
        )?),
        other => Err(format!(
            "Sous-commande frame-studio inconnue : {other}. Attendu : probe|components|list|get|open|decompose|import-layers|patch|inspect|materialize|generate-bg|enhance|cloud-config"
        )),
    }
}
