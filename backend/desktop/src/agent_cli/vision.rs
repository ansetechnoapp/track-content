//! Commandes CLI Agent-First pour le moteur de visionnage vidéo Cloud (`vision *`).

use crate::vision_missions::batch_queue::{
    plan_ready_chat_batches, reserve_and_build_next_chat_batch,
};
use crate::vision_missions::contract::MissionState;
use crate::vision_missions::inbox_watcher::check_vision_inbox_now;
use crate::vision_missions::niche_cache::compute_niche_freshness;
use crate::vision_missions::outbox::{
    OutboxPushRequest, outbox_status, purge_all_outbox_binaries, purge_project_outbox_binaries,
    push_mission_to_outbox,
};
use crate::vision_missions::policy::{
    VisionPolicyPatch, resolve_effective_policy, update_policy_scope,
};
use crate::vision_missions::preview::VISION_PREVIEW_SHORT_SIDE_PX;
use crate::vision_missions::runner::{apply_accepted_report, run_mission_with_api};
use crate::vision_missions::store::{EnsureMissionRequest, VisionMissionStore};
use crate::vision_missions::{default_reports_dir, ensure_workspace_unlocked, sha256_hex};
use serde::Serialize;
use serde_json::json;

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let mut store = VisionMissionStore::open().map_err(|e| e.to_string())?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match refs.as_slice() {
        ["ensure", request_path, rest @ ..] => {
            let run_api = !rest.contains(&"--no-api");
            let raw = read_json_file(request_path)?;
            let mut req: EnsureMissionRequest = serde_json::from_str(&raw)
                .map_err(|e| format!("Requête vision ensure invalide : {e}"))?;
            if req.account_id.trim().is_empty() {
                req.account_id = active_account_id();
            }
            let mission = store.ensure_mission(req).map_err(|e| e.to_string())?;
            notify_queue_changed(&mission.mission_id);
            if run_api && mission.state == MissionState::Queued {
                let outcome = run_mission_with_api(
                    &mut store,
                    &mission.mission_id,
                    default_reports_dir().as_deref(),
                )
                    .map_err(|e| e.to_string())?;
                notify_queue_changed(&outcome.mission.mission_id);
                return print(&outcome);
            }
            print(&mission)
        }
        ["list", rest @ ..] => {
            let state = opt_value(rest, "--state").and_then(MissionState::parse);
            let project_id = opt_value(rest, "--project-id");
            let channel_id = opt_value(rest, "--channel-id");
            let missions = store
                .list_missions(state, project_id, channel_id)
                .map_err(|e| e.to_string())?;
            let ready: Vec<_> = missions
                .iter()
                .filter(|m| m.state == MissionState::ReadyChat)
                .cloned()
                .collect();
            let batches = plan_ready_chat_batches(&ready);
            print(&json!({
                "missions": missions,
                "readyBatches": batches,
            }))
        }
        ["show", mission_id, rest @ ..] => {
            let video_ref = opt_value(rest, "--video");
            let section = opt_value(rest, "--section").unwrap_or("summary");
            let from_ms = opt_value(rest, "--from").and_then(|v| v.parse::<i64>().ok());
            let to_ms = opt_value(rest, "--to").and_then(|v| v.parse::<i64>().ok());
            let payload = store
                .show_section(mission_id, video_ref, section, from_ms, to_ms)
                .map_err(|e| e.to_string())?;
            super::print_json(&payload)
        }
        ["run", mission_id] => {
            let out = run_mission_with_api(&mut store, mission_id, default_reports_dir().as_deref())
                .map_err(|e| e.to_string())?;
            notify_queue_changed(&out.mission.mission_id);
            print(&out)
        }
        ["copy-batch", rest @ ..] => {
            let explicit: Option<Vec<String>> = opt_value(rest, "--mission-id").map(|id| vec![id.to_owned()]);
            let batch = reserve_and_build_next_chat_batch(&mut store, explicit.as_deref())
                .map_err(|e| e.to_string())?;
            for id in &batch.mission_ids {
                notify_queue_changed(id);
            }
            print(&batch)
        }
        ["release", mission_id, rest @ ..] => {
            let return_to_api = rest.contains(&"--to-api");
            let released = store
                .release_chat_reservation(mission_id, return_to_api)
                .map_err(|e| e.to_string())?;
            notify_queue_changed(mission_id);
            print(&json!({ "missionId": mission_id, "released": released, "returnToApi": return_to_api }))
        }
        ["attach-mp4", source_url, local_path, rest @ ..] => {
            let duration_ms = opt_value(rest, "--duration-ms")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            let bytes = std::fs::read(local_path)
                .map_err(|e| format!("Fichier MP4 introuvable ({local_path}) : {e}"))?;
            let sha = sha256_hex(&bytes);
            let (asset, promoted) = store
                .attach_asset(source_url, local_path, duration_ms, &sha)
                .map_err(|e| e.to_string())?;
            notify_queue_changed(&asset.asset_id);
            print(&json!({ "asset": asset, "promotedMissions": promoted }))
        }
        ["import", report_json_path] => {
            let raw = read_json_file(report_json_path)?;
            let out = store
                .ingest_report_part(&raw, default_reports_dir().as_deref())
                .map_err(|e| e.to_string())?;
            notify_queue_changed(&out.mission.mission_id);
            print(&out)
        }
        ["apply", mission_id, rest @ ..] => {
            // Sans les mots de l'utilisateur, la commande suit la politique : un agent ne peut pas
            // se donner l'accord lui-même.
            let words = user_authorization(rest)?;
            ensure_workspace_unlocked().map_err(|e| e.to_string())?;
            if words.is_some() {
                super::desktop_rpc::authorize("vision.apply", words)?;
            }
            let out = apply_accepted_report(&mut store, mission_id, words.is_some())
                .map_err(|e| e.to_string())?;
            notify_queue_changed(&out.mission_id);
            print(&out)
        }
        ["poll-inbox", rest @ ..] => {
            let force = rest.contains(&"--force");
            let report =
                check_vision_inbox_now(&mut store, default_reports_dir().as_deref(), force)
                    .map_err(|e| e.to_string())?;
            for id in &report.updated_mission_ids {
                notify_queue_changed(id);
            }
            print(&report)
        }
        ["policy", "get", rest @ ..] => {
            let project_id = opt_value(rest, "--project-id");
            let mission_id = opt_value(rest, "--mission-id");
            let eff = resolve_effective_policy(&store.database, project_id, mission_id)
                .map_err(|e| e.to_string())?;
            print(&eff)
        }
        ["policy", "set", scope, rest @ ..] => {
            let scope_id = opt_value(rest, "--id");
            let patch = VisionPolicyPatch {
                gemini_api_consent: opt_bool(rest, "--consent")?,
                auto_continue_after_report: opt_bool(rest, "--auto-continue")?,
                cloud_replaces_step16: opt_bool(rest, "--replace-step16")?,
                hook_audit_mode: opt_value(rest, "--hook-mode").map(str::to_owned),
                max_auto_fix_cycles: opt_value(rest, "--max-cycles")
                    .and_then(|v| v.parse::<u32>().ok()),
                auto_push_outbox_on_human_gate: opt_bool(rest, "--auto-push-outbox")?,
            };
            let words = user_authorization(rest)?;
            if enables_automation(&patch) {
                if words.is_none() {
                    return Err(
                        "USER_AUTHORIZATION_REQUIRED: activer --consent, --auto-continue ou --replace-step16 est une décision de l'utilisateur. Si l'utilisateur l'a demandé, ajouter --user-authorization \"<ses mots exacts>\"."
                            .to_owned(),
                    );
                }
                super::desktop_rpc::authorize("vision.policy.set", words)?;
            }
            ensure_workspace_unlocked().map_err(|e| e.to_string())?;
            let eff = update_policy_scope(&mut store.database, scope, scope_id, &patch)
                .map_err(|e| e.to_string())?;
            print(&eff)
        }
        ["cache-status", channel_id] => {
            let status = compute_niche_freshness(&store.database, channel_id)
                .map_err(|e| e.to_string())?;
            print(&status)
        }
        ["outbox", "push", rest @ ..] => {
            let resolution = opt_value(rest, "--resolution")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(VISION_PREVIEW_SHORT_SIDE_PX);
            let req = OutboxPushRequest {
                mission_id: opt_value(rest, "--mission-id").map(str::to_owned),
                project_id: opt_value(rest, "--project-id").map(str::to_owned),
                composition_id: opt_value(rest, "--composition-id").map(str::to_owned),
                resolution,
                include_storyboard: !rest.contains(&"--no-storyboard"),
                force: rest.contains(&"--force"),
                storyboard_zip_path: opt_value(rest, "--storyboard-zip").map(str::to_owned),
            };
            let receipt = push_mission_to_outbox(&mut store, &req).map_err(|e| e.to_string())?;
            notify_queue_changed(&receipt.mission_id);
            print(&receipt)
        }
        ["outbox", "status", rest @ ..] => {
            let project_id = opt_value(rest, "--project-id");
            let report = outbox_status(&store, project_id).map_err(|e| e.to_string())?;
            print(&report)
        }
        ["outbox", "purge", rest @ ..] => {
            let report = if rest.contains(&"--all") {
                purge_all_outbox_binaries(&store).map_err(|e| e.to_string())?
            } else if let Some(pid) = opt_value(rest, "--project-id") {
                purge_project_outbox_binaries(&store, pid).map_err(|e| e.to_string())?
            } else {
                return Err(
                    "vision outbox purge exige --project-id <id> ou --all.".to_owned(),
                );
            };
            print(&report)
        }
        _ => Err(
            "Commande vision invalide. Sous-commandes : ensure, list, show, run, copy-batch, release, attach-mp4, import, apply, poll-inbox, policy get|set, cache-status, outbox push|status|purge."
                .to_owned(),
        ),
    }
}

fn opt_value<'a>(args: &[&'a str], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1])
}

/// Mots exacts de l'utilisateur. Un drapeau présent mais vide est une erreur, pas un accord.
fn user_authorization<'a>(args: &[&'a str]) -> Result<Option<&'a str>, String> {
    if !args.contains(&"--user-authorization") {
        return Ok(None);
    }
    opt_value(args, "--user-authorization")
        .map(str::trim)
        .filter(|words| !words.is_empty() && !words.starts_with("--"))
        .map(Some)
        .ok_or_else(|| {
            "USER_AUTHORIZATION_REQUIRED: --user-authorization attend les mots exacts de l'utilisateur."
                .to_owned()
        })
}

fn enables_automation(patch: &VisionPolicyPatch) -> bool {
    [
        patch.gemini_api_consent,
        patch.auto_continue_after_report,
        patch.cloud_replaces_step16,
        patch.auto_push_outbox_on_human_gate,
    ]
    .contains(&Some(true))
}

fn opt_bool(args: &[&str], flag: &str) -> Result<Option<bool>, String> {
    match opt_value(args, flag) {
        None => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(other) => Err(format!("{flag} attend true ou false (reçu `{other}`).")),
    }
}

fn read_json_file(path: &str) -> Result<String, String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Fichier `{path}` illisible : {e}"))?;
    if meta.len() > 5 * 1024 * 1024 {
        return Err("Le fichier JSON Vision dépasse 5 Mo.".to_owned());
    }
    std::fs::read_to_string(path).map_err(|e| format!("Lecture `{path}` impossible : {e}"))
}

fn active_account_id() -> String {
    crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_account.account_id)
        .unwrap_or_else(|| "default".to_owned())
}

fn notify_queue_changed(mission_id: &str) {
    crate::events::cli_notify::notify_event(
        "vision.queue.changed",
        json!({ "missionId": mission_id }),
    );
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let val = serde_json::to_value(value)
        .map_err(|e| format!("Sérialisation réponse vision impossible : {e}"))?;
    super::print_json(&val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_vision_automation_needs_the_users_words() {
        let on = |patch: VisionPolicyPatch| enables_automation(&patch);
        assert!(on(VisionPolicyPatch { gemini_api_consent: Some(true), ..Default::default() }));
        assert!(on(VisionPolicyPatch { auto_continue_after_report: Some(true), ..Default::default() }));
        assert!(on(VisionPolicyPatch { cloud_replaces_step16: Some(true), ..Default::default() }));
        assert!(!on(VisionPolicyPatch { gemini_api_consent: Some(false), ..Default::default() }));

        assert_eq!(user_authorization(&["--consent", "true"]), Ok(None));
        assert_eq!(user_authorization(&["--user-authorization", "oui, active"]), Ok(Some("oui, active")));
        assert!(user_authorization(&["--user-authorization", "  "]).is_err());
        assert!(user_authorization(&["--user-authorization"]).is_err());
        assert!(user_authorization(&["--user-authorization", "--consent"]).is_err());
    }
}
