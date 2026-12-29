//! Commandes CLI Agent-First pour la File Multi-Projets « Prompts & Génération Assistée » (`assisted *`).

use crate::assisted_generation::contract::{AssistedJobCreateRequest, AssistedJobState};
use crate::assisted_generation::inbox::{AssistedInboxStabilityTracker, poll_assisted_inbox_once};
use crate::assisted_generation::store::AssistedGenerationStore;
use serde_json::json;
use std::path::Path;

fn opt_value<'a>(args: &'a [&'a str], flag: &str) -> Option<&'a str> {
    args.windows(2).find_map(|w| (w[0] == flag).then_some(w[1]))
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let mut store = AssistedGenerationStore::open()?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match refs.as_slice() {
        ["enqueue", request_path] => {
            let raw = std::fs::read_to_string(request_path)
                .map_err(|e| format!("Lecture {request_path} impossible : {e}"))?;
            let req: AssistedJobCreateRequest = serde_json::from_str(&raw)
                .map_err(|e| format!("Requête assisted enqueue invalide : {e}"))?;
            let job = store.enqueue(&req)?;
            super::print_json(&json!({ "ok": true, "job": job }))
        }
        ["list", rest @ ..] => {
            let project_id = opt_value(rest, "--project-id");
            let provider_id = opt_value(rest, "--provider");
            let state = opt_value(rest, "--state").and_then(AssistedJobState::parse);
            let include_done = rest.contains(&"--all") || state.is_some();
            let jobs = store.list(project_id, state, provider_id, include_done)?;
            let summary = store.summary()?;
            super::print_json(&json!({
                "ok": true,
                "summary": summary,
                "jobs": jobs,
            }))
        }
        ["show", job_id] => {
            let job = store
                .get(job_id)?
                .ok_or_else(|| format!("Job assisté introuvable : {job_id}"))?;
            super::print_json(&json!({ "ok": true, "job": job }))
        }
        ["arm", job_id, rest @ ..] => {
            let page_id = opt_value(rest, "--page-id").and_then(|v| v.parse::<i32>().ok());
            let job = store.arm_job(job_id, page_id)?;
            super::print_json(&json!({ "ok": true, "job": job }))
        }
        ["disarm", job_id] => {
            let job = store.disarm_job(job_id)?;
            super::print_json(&json!({ "ok": true, "job": job }))
        }
        ["copy-batch", rest @ ..] => {
            let provider_id = opt_value(rest, "--provider");
            let project_id = opt_value(rest, "--project-id");
            let max_items = opt_value(rest, "--max")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(6);
            let batch = store.build_copy_batch(provider_id, project_id, max_items)?;
            super::print_json(&json!({ "ok": true, "batch": batch }))
        }
        ["deliver", job_id, file_path] => {
            let report = store.deliver_file(job_id, Path::new(file_path), "cli_deliver", None)?;
            super::print_json(&json!({ "ok": true, "delivery": report }))
        }
        ["cancel", job_id] => {
            let job = store.cancel_job(job_id)?;
            super::print_json(&json!({ "ok": true, "job": job }))
        }
        ["poll-inbox"] => {
            let mut tracker = AssistedInboxStabilityTracker::default();
            let report = poll_assisted_inbox_once(&mut store, &mut tracker, None, None, false)?;
            super::print_json(&json!({ "ok": true, "report": report }))
        }
        _ => Err(
            "Usage: assisted enqueue <req.json> | list [--project-id <id>] [--state <s>] [--provider <p>] [--all] | show <id> | arm <id> [--page-id <n>] | disarm <id> | copy-batch [--provider <p>] [--max <n>] | deliver <id> <file> | cancel <id> | poll-inbox"
                .to_owned(),
        ),
    }
}
