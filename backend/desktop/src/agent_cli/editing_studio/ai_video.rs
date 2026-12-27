//! Sous-commandes CLI `editing-studio ai-video pool-status|plan-batch|export-shot-list|record-usage|set-beat-spec|provenance-set|provenance-get|ingest-receipts`.

use std::collections::HashSet;

use serde_json::json;

use crate::agent_cli::{MAX_REQUEST_BYTES, print_json};
use crate::editing_studio::ai_video_pool::planner::{
    export_shot_list_to_canonical_path, ingest_external_drive_receipts, plan_ai_video_batch,
};
use crate::editing_studio::ai_video_pool::provenance_store::{
    get_provenance, list_beat_specs, upsert_beat_spec, upsert_provenance,
};
use crate::editing_studio::ai_video_pool::quota::{
    AiVideoQuotaStore, now_unix_sec, quick_pool_status,
};
use crate::editing_studio::ai_video_pool::{
    AiVideoBeatSpec, EpisodeAiCaps, MediaProvenanceV1, load_builtin_registry,
};
use crate::editing_studio::ScriptVisualDocument;
use crate::google_drive::scope::ProjectLocalRoots;
use crate::project_media_paths::ProjectMediaPaths;
use crate::storage::Database;

pub fn handle(args: &[String]) -> Result<(), String> {
    match args {
        [sub, rest @ ..] if sub == "pool-status" => cmd_pool_status(rest),
        [sub, rest @ ..] if sub == "plan-batch" => cmd_plan_batch(rest),
        [sub, rest @ ..] if sub == "export-shot-list" => cmd_export_shot_list(rest),
        [sub, rest @ ..] if sub == "record-usage" => cmd_record_usage(rest),
        [sub, rest @ ..] if sub == "set-beat-spec" => cmd_set_beat_spec(rest),
        [sub, rest @ ..] if sub == "provenance-set" => cmd_provenance_set(rest),
        [sub, rest @ ..] if sub == "provenance-get" => cmd_provenance_get(rest),
        [sub, rest @ ..] if sub == "ingest-receipts" => cmd_ingest_receipts(rest),
        _ => Err(
            "Usage: editing-studio ai-video <pool-status|plan-batch <project-id> --doc <doc.json>|export-shot-list <project-id> --doc <doc.json>|record-usage --provider <id>|set-beat-spec <project-id> <passage-id> <spec.json>|provenance-set <project-id> <sha256> <prov.json>|provenance-get <sha256>|ingest-receipts <project-id>>"
                .to_owned(),
        ),
    }
}

fn read_json_file<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let meta = std::fs::metadata(path)
        .map_err(|err| format!("Fichier JSON introuvable ({path}) : {err}"))?;
    if meta.len() > MAX_REQUEST_BYTES {
        return Err(format!("Fichier JSON trop volumineux ({path})."));
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|err| format!("Lecture JSON impossible ({path}) : {err}"))?;
    serde_json::from_str(&raw).map_err(|err| format!("JSON invalide ({path}) : {err}"))
}

fn cmd_pool_status(args: &[String]) -> Result<(), String> {
    let mut i = 0;
    let mut project_id: Option<String> = None;
    while i < args.len() {
        match args[i].as_str() {
            "--project-id" | "--project" if i + 1 < args.len() => {
                project_id = Some(args[i + 1].clone());
                i += 2;
            }
            other => return Err(format!("Argument inconnu pour ai-video pool-status : {other}")),
        }
    }
    let report = quick_pool_status()?;
    print_json(&json!({
        "projectId": project_id,
        "report": report,
    }))
}

fn cmd_plan_batch(args: &[String]) -> Result<(), String> {
    let Some(project_id) = args.first() else {
        return Err("Usage: editing-studio ai-video plan-batch <project-id> --doc <doc.json> [--aspect <16:9|9:16>]".to_owned());
    };
    let mut doc_path: Option<String> = None;
    let mut aspect = "16:9".to_owned();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--doc" if i + 1 < args.len() => {
                doc_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--aspect" if i + 1 < args.len() => {
                aspect = args[i + 1].clone();
                i += 2;
            }
            other => return Err(format!("Argument inconnu pour ai-video plan-batch : {other}")),
        }
    }
    let doc: ScriptVisualDocument = read_json_file(
        doc_path
            .as_deref()
            .ok_or("--doc <script-visuals.json> est requis.")?,
    )?;
    let db = Database::open()?;
    let specs = list_beat_specs(&db.connection, project_id)?;
    let registry = load_builtin_registry()?;
    let quota = AiVideoQuotaStore::open_default()?;
    let caps = EpisodeAiCaps::default();
    let plan = plan_ai_video_batch(
        &doc,
        &specs,
        &HashSet::new(),
        &registry,
        &quota,
        &caps,
        &aspect,
        now_unix_sec(),
    );
    print_json(&plan)
}

fn cmd_export_shot_list(args: &[String]) -> Result<(), String> {
    let Some(project_id) = args.first() else {
        return Err("Usage: editing-studio ai-video export-shot-list <project-id> --doc <doc.json> [--domain <d>] [--aspect <16:9|9:16>]".to_owned());
    };
    let mut doc_path: Option<String> = None;
    let mut domain = "documentary_investigation".to_owned();
    let mut aspect = "16:9".to_owned();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--doc" if i + 1 < args.len() => {
                doc_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--domain" if i + 1 < args.len() => {
                domain = args[i + 1].clone();
                i += 2;
            }
            "--aspect" if i + 1 < args.len() => {
                aspect = args[i + 1].clone();
                i += 2;
            }
            other => return Err(format!("Argument inconnu pour ai-video export-shot-list : {other}")),
        }
    }
    let doc: ScriptVisualDocument = read_json_file(
        doc_path
            .as_deref()
            .ok_or("--doc <script-visuals.json> est requis.")?,
    )?;
    let media_paths = ProjectMediaPaths::for_project_id(project_id)?;
    let roots = ProjectLocalRoots::discover_for_folder(&media_paths.folder_id)?;
    let db = Database::open()?;
    let specs = list_beat_specs(&db.connection, project_id)?;
    let target = export_shot_list_to_canonical_path(&roots.project_dir, &doc, &specs, &domain, &aspect)?;
    print_json(&json!({
        "ok": true,
        "projectId": project_id,
        "path": target.to_string_lossy(),
    }))
}

fn cmd_record_usage(args: &[String]) -> Result<(), String> {
    let mut provider: Option<String> = None;
    let mut model: Option<String> = None;
    let mut clips: u32 = 1;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--provider" if i + 1 < args.len() => {
                provider = Some(args[i + 1].clone());
                i += 2;
            }
            "--model" if i + 1 < args.len() => {
                model = Some(args[i + 1].clone());
                i += 2;
            }
            "--clips" if i + 1 < args.len() => {
                clips = args[i + 1]
                    .parse::<u32>()
                    .map_err(|_| "--clips doit être un entier positif.".to_owned())?;
                i += 2;
            }
            other => return Err(format!("Argument inconnu pour ai-video record-usage : {other}")),
        }
    }
    let provider_id = provider.ok_or("--provider <id> est requis.")?;
    let registry = load_builtin_registry()?;
    let mut store = AiVideoQuotaStore::open_default()?;
    let status = store.record_clip_usage(
        &registry,
        &provider_id,
        model.as_deref(),
        clips,
        now_unix_sec(),
    )?;
    print_json(&status)
}

fn cmd_set_beat_spec(args: &[String]) -> Result<(), String> {
    let [project_id, passage_id, file_path] = args else {
        return Err(
            "Usage: editing-studio ai-video set-beat-spec <project-id> <passage-id> <spec.json>"
                .to_owned(),
        );
    };
    let spec: AiVideoBeatSpec = read_json_file(file_path)?;
    let db = Database::open()?;
    let saved = upsert_beat_spec(&db.connection, project_id, passage_id, &spec)?;
    print_json(&json!({
        "ok": true,
        "projectId": project_id,
        "passageId": passage_id,
        "spec": saved,
    }))
}

fn cmd_provenance_set(args: &[String]) -> Result<(), String> {
    let [project_id, sha256, file_path] = args else {
        return Err(
            "Usage: editing-studio ai-video provenance-set <project-id> <sha256> <prov.json>"
                .to_owned(),
        );
    };
    let prov: MediaProvenanceV1 = read_json_file(file_path)?;
    let db = Database::open()?;
    let saved = upsert_provenance(&db.connection, sha256, project_id, &prov)?;
    print_json(&json!({
        "ok": true,
        "sha256": sha256,
        "provenance": saved,
    }))
}

fn cmd_provenance_get(args: &[String]) -> Result<(), String> {
    let [sha256] = args else {
        return Err("Usage: editing-studio ai-video provenance-get <sha256>".to_owned());
    };
    let db = Database::open()?;
    let found = get_provenance(&db.connection, sha256)?;
    print_json(&json!({
        "sha256": sha256,
        "found": found.is_some(),
        "provenance": found,
    }))
}

fn cmd_ingest_receipts(args: &[String]) -> Result<(), String> {
    let [project_id] = args else {
        return Err("Usage: editing-studio ai-video ingest-receipts <project-id>".to_owned());
    };
    let media_paths = ProjectMediaPaths::for_project_id(project_id)?;
    let roots = ProjectLocalRoots::discover_for_folder(&media_paths.folder_id)?;
    let media_dir = roots
        .media_dir
        .ok_or_else(|| "Hub média introuvable pour ce projet.".to_owned())?;
    let db = Database::open()?;
    let report =
        ingest_external_drive_receipts(&db.connection, project_id, &roots.project_dir, &media_dir)?;
    print_json(&report)
}
