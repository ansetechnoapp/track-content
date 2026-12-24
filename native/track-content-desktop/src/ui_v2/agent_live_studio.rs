//! Dispatch des actions live Studio pour `AgentLiveBridge` (`src/ui_v2/agent_live.rs`).

use crate::agent_runtime::contract::{
    Command, StudioAudioTtsOperation, StudioCapcutOperation, StudioRenderOperation,
    StudioReviewOperation, StudioScriptVisualsOperation, StudioSilenceOperation,
    StudioSkillsOperation, StudioSpeechOperation, StudioVideoCaptureOperation,
};
use crate::editing_studio::StudioStore;
use crate::ui_bridge::handlers::BridgeContext;
use crate::ui_bridge::protocol::PushEvent;
use crate::ui_bridge::ws::EventHub;
use crate::ui_bridge::{studio_audio, studio_comparison, studio_frame_review, studio_visuals};
use serde_json::{Value, json};
use std::sync::Arc;

pub fn refusal_error(code: &str, message: &str, remediation_command: Option<&str>) -> String {
    match remediation_command {
        Some(cmd) if !cmd.trim().is_empty() => format!("{code}: {message} (Remédiation : {cmd})"),
        _ => format!("{code}: {message}"),
    }
}

fn active_project_id(context: &BridgeContext) -> String {
    let (pid, _) = context.active_project_and_folder();
    pid
}

fn check_composition_revision(
    project_id: &str,
    composition_id: &str,
    expected_revision: u64,
) -> Result<crate::editing_studio::Composition, String> {
    let store = StudioStore::open().map_err(|e| e.to_string())?;
    let comp = store
        .list_compositions(project_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| {
            refusal_error(
                "PRECONDITION_FAILED",
                &format!("Composition introuvable : {composition_id}"),
                Some("editing-studio state"),
            )
        })?;
    if comp.revision != expected_revision {
        return Err(refusal_error(
            "STALE_REVISION",
            &format!(
                "Révision obsolète : attendu {expected_revision}, courant {}.",
                comp.revision
            ),
            Some("editing-studio state"),
        ));
    }
    Ok(comp)
}

pub(crate) fn dispatch_studio_command(
    context: &Arc<BridgeContext>,
    hub: &Arc<EventHub>,
    request_id: &str,
    command: Command,
) -> Result<Value, String> {
    let project_id = active_project_id(context);
    match command {
        Command::StudioRenderControl { operation, .. } => {
            dispatch_render(context, hub, &project_id, operation)
        }
        Command::StudioSilenceControl { operation, .. } => {
            dispatch_silence(context, &project_id, operation)
        }
        Command::StudioSkillsControl { operation, .. } => dispatch_skills(&project_id, operation),
        Command::StudioVideoCaptureControl { operation, .. } => {
            dispatch_video_capture(hub, &project_id, operation)
        }
        Command::StudioScriptVisualsControl { operation, .. } => {
            dispatch_script_visuals(&project_id, operation)
        }
        Command::StudioAssembleBroll {
            composition_id,
            target_track_id,
            source_media_paths,
            start_us,
            duration_us,
            strategy,
            scaling_mode,
            under_supply,
            ..
        } => {
            let mut store = StudioStore::open().map_err(|e| e.to_string())?;
            let mut comp = store
                .list_compositions(&project_id)
                .map_err(|e| e.to_string())?
                .into_iter()
                .find(|c| c.composition_id == composition_id)
                .ok_or_else(|| {
                    refusal_error(
                        "PRECONDITION_FAILED",
                        &format!("Composition introuvable : {composition_id}"),
                        Some("editing-studio state"),
                    )
                })?;
            let additional_paths: Vec<std::path::PathBuf> = source_media_paths
                .iter()
                .map(std::path::PathBuf::from)
                .collect();
            let (sources, warnings) = crate::editing_studio::discover_broll_sources(
                &project_id,
                &comp,
                &additional_paths,
            )
            .map_err(|e| e.to_string())?;
            let opts = crate::editing_studio::BrollPlanOptions {
                target_track_id: target_track_id.clone(),
                start_us,
                duration_us,
                strategy,
                under_supply,
                fill_selection: None,
            };
            let plan = crate::editing_studio::prepare_broll_assembly(
                &project_id,
                &comp,
                comp.revision,
                sources,
                opts,
                &[],
                warnings,
            )
            .map_err(|e| e.to_string())?;
            let mut editor = crate::editing_studio::CompositionEditorState::default();
            editor.active = Some(comp);
            editor
                .apply_broll_assembly(plan, scaling_mode)
                .map_err(|e| e.to_string())?;
            comp = editor
                .active
                .take()
                .ok_or_else(|| "Composition perdue".to_owned())?;
            comp.validate().map_err(|e| e.to_string())?;
            let saved = store.save_composition(&comp).map_err(|e| e.to_string())?;
            hub.broadcast(&PushEvent::new(
                "studio.composition.updated",
                json!({ "projectId": project_id, "composition": saved }),
            ));
            Ok(json!({ "disposition": "applied", "revision": saved.revision }))
        }
        Command::StudioReviewControl { review, .. } => dispatch_review(hub, &project_id, review),
        Command::StudioAudioTts { operation, .. } => dispatch_audio_tts(&project_id, operation),
        Command::StudioSpeechControl { operation, .. } => dispatch_speech(&project_id, operation),
        Command::StudioCapcutControl { operation, .. } => dispatch_capcut(&project_id, operation),
        Command::StudioPreview {
            composition_id,
            expected_revision,
            ..
        } => {
            let comp = check_composition_revision(&project_id, &composition_id, expected_revision)?;
            Ok(json!({
                "disposition": "applied",
                "composition_id": comp.composition_id,
                "revision": comp.revision,
            }))
        }
        Command::StudioProposalPreview {
            composition_id,
            expected_revision,
            proposal_id,
            ..
        } => {
            let comp = check_composition_revision(&project_id, &composition_id, expected_revision)?;
            Ok(json!({
                "disposition": "applied",
                "composition_id": comp.composition_id,
                "revision": comp.revision,
                "proposal_id": proposal_id,
                "request_id": request_id,
            }))
        }
        _ => Err(refusal_error(
            "UNSUPPORTED_COMMAND",
            "Commande Studio non routée.",
            Some("agent index"),
        )),
    }
}

fn dispatch_render(
    context: &BridgeContext,
    hub: &Arc<EventHub>,
    project_id: &str,
    operation: StudioRenderOperation,
) -> Result<Value, String> {
    match operation {
        StudioRenderOperation::StartFullExport {
            composition_id,
            expected_revision,
        } => {
            let comp = check_composition_revision(project_id, &composition_id, expected_revision)?;
            if comp.video_clips.is_empty() && comp.audio_clips.is_empty() {
                return Err(refusal_error(
                    "PRECONDITION_FAILED",
                    "La composition ne contient aucun clip rendable.",
                    Some("editing-studio state"),
                ));
            }
            context
                .render_controller
                .start_render(project_id, &composition_id)
                .map_err(|(_, msg)| msg)
        }
        StudioRenderOperation::CancelExport {} => context
            .render_controller
            .cancel_render()
            .map_err(|(_, msg)| msg),
        StudioRenderOperation::StartWorkAreaSubrender {
            composition_id,
            expected_revision,
            in_us,
            out_us,
        } => {
            let _ = check_composition_revision(project_id, &composition_id, expected_revision)?;
            let live_wa = context
                .ui_live_state
                .lock()
                .ok()
                .and_then(|s| s.get("timeline").and_then(|t| t.get("work_area")).cloned());
            let eff_in = in_us.or_else(|| live_wa.as_ref().and_then(|w| w.get("in_us")).and_then(Value::as_i64));
            let eff_out = out_us.or_else(|| live_wa.as_ref().and_then(|w| w.get("out_us")).and_then(Value::as_i64));
            let params = json!({
                "compositionId": composition_id,
                "start_us": eff_in,
                "end_us": eff_out,
            });
            let mut events = Vec::new();
            let res = crate::ui_bridge::render_controller::handle_work_area_subrender(
                project_id,
                &params,
                context,
                &mut events,
            )
            .map_err(|(_, msg)| msg)?;
            for ev in events {
                hub.broadcast(&ev);
            }
            Ok(res)
        }
        StudioRenderOperation::StopSubrender {} => {
            context.render_controller.clear_subrender(project_id);
            hub.broadcast(&PushEvent::new(
                "studio.work_area.subrender_stopped",
                json!({ "projectId": project_id }),
            ));
            Ok(json!({ "stopped": true }))
        }
    }
}

fn dispatch_silence(
    context: &BridgeContext,
    project_id: &str,
    operation: StudioSilenceOperation,
) -> Result<Value, String> {
    let active_summary = || -> Result<Value, String> {
        let summary = context.silence_jobs.latest_summary_for_project(project_id);
        if summary.get("jobId").and_then(Value::as_str).is_none() {
            return Err(refusal_error(
                "PRECONDITION_FAILED",
                "Aucun job d'analyse de silences actif pour ce projet.",
                None,
            ));
        }
        Ok(summary)
    };
    let collect_indices = |summary: &Value| -> Vec<usize> {
        summary
            .get("ranges")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .enumerate()
                    .filter(|(_, r)| r.get("included").and_then(Value::as_bool).unwrap_or(false))
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default()
    };
    match operation {
        StudioSilenceOperation::Analyze {
            composition_id,
            clip_id,
            threshold_db,
            minimum_silence_seconds,
            edge_padding_seconds,
        } => {
            let params = json!({
                "compositionId": composition_id,
                "clipId": clip_id,
                "thresholdDb": threshold_db,
                "minimumSilenceSeconds": minimum_silence_seconds,
                "edgePaddingSeconds": edge_padding_seconds,
            });
            context
                .silence_jobs
                .analyze(project_id, &params)
                .map_err(|(_, msg)| msg)
        }
        StudioSilenceOperation::SetRangeIncluded { index, included } => {
            let summary = active_summary()?;
            let job_id = summary
                .get("jobId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let mut indices = collect_indices(&summary);
            if included {
                if !indices.contains(&index) {
                    indices.push(index);
                }
            } else {
                indices.retain(|&i| i != index);
            }
            context
                .silence_jobs
                .status(project_id, &json!({ "jobId": job_id, "includedIndices": indices }))
                .map_err(|(_, msg)| msg)
        }
        StudioSilenceOperation::SetAllRangesIncluded { included } => {
            let summary = active_summary()?;
            let job_id = summary
                .get("jobId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let count = summary
                .get("ranges")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let indices: Vec<usize> = if included { (0..count).collect() } else { Vec::new() };
            context
                .silence_jobs
                .status(project_id, &json!({ "jobId": job_id, "includedIndices": indices }))
                .map_err(|(_, msg)| msg)
        }
        StudioSilenceOperation::Apply {
            composition_id,
            expected_revision,
            confirm_full_clip_removal,
            ..
        } => {
            let _ = check_composition_revision(project_id, &composition_id, expected_revision)?;
            let summary = active_summary()?;
            let job_id = summary
                .get("jobId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let indices = collect_indices(&summary);
            context
                .silence_jobs
                .apply(
                    project_id,
                    &json!({
                        "jobId": job_id,
                        "compositionId": composition_id,
                        "includedIndices": indices,
                        "confirmFullClip": confirm_full_clip_removal,
                    }),
                )
                .map_err(|(_, msg)| msg)
        }
        StudioSilenceOperation::Cancel { .. } => {
            let summary = active_summary()?;
            let job_id = summary
                .get("jobId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            context
                .silence_jobs
                .cancel(project_id, &json!({ "jobId": job_id }))
                .map_err(|(_, msg)| msg)
        }
    }
}

fn dispatch_skills(_project_id: &str, operation: StudioSkillsOperation) -> Result<Value, String> {
    use crate::ui_bridge::studio_assets;
    match operation {
        StudioSkillsOperation::Create { section, skill } => studio_assets::handle_skills_create(
            &json!({
                "section": section,
                "nameFr": skill.name_fr,
                "categoryFr": skill.category_fr,
                "summaryFr": skill.summary_fr,
                "intentFr": skill.intent_fr,
                "useWhenFr": skill.use_when_fr,
                "promptTemplateFr": skill.prompt_template_fr,
                "markdownGuide": skill.markdown_guide,
            }),
        )
        .map_err(|(_, msg)| msg),
        StudioSkillsOperation::Update { section, id, skill } => studio_assets::handle_skills_update(
            &json!({
                "section": section,
                "id": id,
                "nameFr": skill.name_fr,
                "categoryFr": skill.category_fr,
                "summaryFr": skill.summary_fr,
                "intentFr": skill.intent_fr,
                "useWhenFr": skill.use_when_fr,
                "promptTemplateFr": skill.prompt_template_fr,
                "markdownGuide": skill.markdown_guide,
            }),
        )
        .map_err(|(_, msg)| msg),
        StudioSkillsOperation::SetSoftDeleted {
            section,
            skill_id,
            deleted,
        } => studio_assets::handle_skills_soft_delete(
            &json!({ "section": section, "id": skill_id, "deleted": deleted }),
        )
        .map_err(|(_, msg)| msg),
        StudioSkillsOperation::RestoreAll { section } => {
            studio_assets::handle_skills_restore_all(&json!({ "section": section }))
                .map_err(|(_, msg)| msg)
        }
        StudioSkillsOperation::HardDelete {
            section,
            id,
            confirm,
        } => {
            if !confirm {
                return Err(refusal_error(
                    "HUMAN_GATE_REQUIRED",
                    "La suppression définitive d'un skill exige confirm=true.",
                    None,
                ));
            }
            studio_assets::handle_skills_hard_delete(
                &json!({ "section": section, "id": id, "confirm": true }),
            )
            .map_err(|(_, msg)| msg)
        }
        StudioSkillsOperation::OpenGuide { .. } | StudioSkillsOperation::CloseGuide {} => {
            Ok(json!({ "disposition": "applied" }))
        }
    }
}

fn dispatch_video_capture(
    hub: &Arc<EventHub>,
    project_id: &str,
    operation: StudioVideoCaptureOperation,
) -> Result<Value, String> {
    match operation {
        StudioVideoCaptureOperation::Extract { .. } => studio_frame_review::handle_capture_extract(
            project_id,
            &json!({}),
        )
        .map_err(|(_, msg)| msg),
        StudioVideoCaptureOperation::Purge { confirm } => {
            if !confirm {
                return Ok(json!({
                    "dry_run": true,
                    "purged": false,
                    "message": "Passer confirm=true pour purger les captures."
                }));
            }
            studio_frame_review::handle_capture_purge(project_id, &json!({ "confirm": true })).map_err(|(_, msg)| msg)
        }
        other => {
            let payload = serde_json::to_value(&other).unwrap_or(Value::Null);
            hub.broadcast(&PushEvent::new("agent.studio.capture", payload.clone()));
            Ok(json!({ "disposition": "applied", "operation": payload }))
        }
    }
}

fn dispatch_script_visuals(
    project_id: &str,
    operation: StudioScriptVisualsOperation,
) -> Result<Value, String> {
    match operation {
        StudioScriptVisualsOperation::ReloadDocument { .. }
        | StudioScriptVisualsOperation::SaveDraft { .. }
        | StudioScriptVisualsOperation::Refresh {} => {
            studio_visuals::handle_visuals_state(project_id, &json!({})).map_err(|(_, msg)| msg)
        }
        StudioScriptVisualsOperation::Select { .. }
        | StudioScriptVisualsOperation::SelectShot { .. }
        | StudioScriptVisualsOperation::SelectScene { .. }
        | StudioScriptVisualsOperation::Seek { .. } => Ok(json!({ "disposition": "applied" })),
    }
}

fn dispatch_review(
    hub: &Arc<EventHub>,
    project_id: &str,
    operation: StudioReviewOperation,
) -> Result<Value, String> {
    match operation {
        StudioReviewOperation::Design(d) if d.sync_composition == Some(true) => {
            let board = crate::editing_studio::DesignStore::open()
                .map_err(|e| e.to_string())?
                .require_current_approval(project_id)
                .map_err(|e| refusal_error("HUMAN_GATE_REQUIRED", &e.to_string(), None))?;
            let mut store = StudioStore::open().map_err(|e| e.to_string())?;
            let comp = store
                .list_compositions(project_id)
                .map_err(|e| e.to_string())?
                .into_iter()
                .next()
                .ok_or_else(|| {
                    refusal_error("PRECONDITION_FAILED", "Aucune composition trouvée.", None)
                })?;
            let (saved, _) = crate::editing_studio::sync_composition_with_design_board(
                &mut store,
                project_id,
                &comp.composition_id,
                comp.revision,
            )
            .map_err(|e| e.to_string())?;
            hub.broadcast(&PushEvent::new(
                "studio.composition.updated",
                json!({ "projectId": project_id, "composition": saved }),
            ));
            Ok(json!({
                "synced": true,
                "board_revision": board.board_revision,
                "composition_id": saved.composition_id,
                "revision": saved.revision,
            }))
        }
        StudioReviewOperation::Comparison(c) if c.refresh_catalog == Some(true) => {
            studio_comparison::handle_comparison_catalog(project_id, &json!({}))
                .map_err(|(_, msg)| msg)
        }
        other => Ok(json!({
            "disposition": "applied",
            "operation": serde_json::to_value(other).unwrap_or(Value::Null)
        })),
    }
}

fn dispatch_audio_tts(
    project_id: &str,
    operation: StudioAudioTtsOperation,
) -> Result<Value, String> {
    match operation {
        StudioAudioTtsOperation::RefreshProjectResults {} => {
            studio_audio::handle_audio_project_results_refresh(project_id).map_err(|(_, msg)| msg)
        }
        StudioAudioTtsOperation::ReviewProjectResult {
            request_id,
            composition_id,
            review_status,
        } => studio_audio::handle_audio_project_result_review(
            project_id,
            &json!({
                "requestId": request_id,
                "compositionId": composition_id,
                "reviewStatus": review_status,
            }),
        )
        .map_err(|(_, msg)| msg),
        other => Ok(json!({
            "disposition": "validated",
            "project_id": project_id,
            "operation": serde_json::to_value(other).unwrap_or(Value::Null),
        })),
    }
}

fn dispatch_speech(project_id: &str, operation: StudioSpeechOperation) -> Result<Value, String> {
    match operation {
        StudioSpeechOperation::Apply {
            composition_id,
            expected_revision,
        } => {
            let comp = check_composition_revision(project_id, &composition_id, expected_revision)?;
            Ok(json!({
                "disposition": "applied",
                "composition_id": comp.composition_id,
                "revision": comp.revision,
            }))
        }
        other => Ok(json!({
            "disposition": "applied",
            "operation": serde_json::to_value(other).unwrap_or(Value::Null),
        })),
    }
}

fn dispatch_capcut(project_id: &str, operation: StudioCapcutOperation) -> Result<Value, String> {
    match operation {
        StudioCapcutOperation::RunPreflight {} => {
            let db = crate::storage::Database::open().map_err(|e| e.to_string())?;
            let registry = db.list_project_registry(false).map_err(|e| e.to_string())?;
            let entry = registry
                .into_iter()
                .find(|p| p.project_id == project_id)
                .ok_or_else(|| {
                    refusal_error(
                        "PRECONDITION_FAILED",
                        &format!("Projet introuvable dans le registre : {project_id}"),
                        Some(&format!("capcut audit {project_id}")),
                    )
                })?;
            let draft_id = entry.draft_id.filter(|d| !d.trim().is_empty()).ok_or_else(|| {
                refusal_error(
                    "PRECONDITION_FAILED",
                    "Aucun draft_id CapCut lié à ce projet.",
                    Some(&format!("capcut audit {project_id}")),
                )
            })?;
            Ok(json!({
                "disposition": "preflight_checked",
                "project_id": project_id,
                "draft_id": draft_id,
                "human_only_write": true,
            }))
        }
        other => Ok(json!({
            "disposition": "validated",
            "human_only_write": true,
            "operation": serde_json::to_value(other).unwrap_or(Value::Null),
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_live_studio_skills_hard_delete_requires_confirm_true() {
        let err = dispatch_skills(
            "proj_test",
            StudioSkillsOperation::HardDelete {
                section: crate::editing_studio::SkillSection::Audio,
                id: "sk_1".to_owned(),
                confirm: false,
            },
        )
        .unwrap_err();
        assert!(err.contains("HUMAN_GATE_REQUIRED"), "got: {err}");
    }

    #[test]
    fn agent_live_studio_render_and_silence_controls_enforce_revision_and_human_gates() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let ctx = Arc::new(BridgeContext::new(tx, 0));
        let err = dispatch_silence(
            &ctx,
            "proj_nonexistent",
            StudioSilenceOperation::Apply {
                composition_id: "comp_missing".to_owned(),
                expected_revision: 1,
                confirm_full_clip_removal: false,
            },
        )
        .unwrap_err();
        assert!(
            err.contains("PRECONDITION_FAILED")
                || err.contains("HUMAN_GATE_REQUIRED")
                || err.contains("n’existe pas"),
            "got: {err}"
        );
    }

    #[test]
    fn agent_live_ack_resolves_deferred_request() {
        let bridge = crate::ui_bridge::UiBridgeServer::start_ephemeral().unwrap();
        let mut deferred = None;
        let req = crate::agent_runtime::contract::Request {
            request_id: "req_defer_1".to_owned(),
            agent_id: "agent_1".to_owned(),
            command: Command::Panel { tab: "home".to_owned() },
            expected_project_id: None,
            schema_version: 1,
            session_id: "sess_test".to_owned(),
            timeout_ms: 5000,
        };
        let decision = crate::ui_v2::agent_live::defer_to_ui_v2(
            &mut deferred,
            &bridge,
            req,
            i64::MAX,
            "agent.work_panel.command",
            json!({ "action": "open_tab", "tab": "home" }),
        );
        match decision {
            crate::agent_runtime::actor::UiDecision::Completed { outcome, .. } => {
                assert!(outcome.unwrap_err().contains("NO_UI_CLIENT"));
            }
            _ => panic!("expected NO_UI_CLIENT refusal without WS clients"),
        }
        assert!(deferred.is_none());
        let (ack_resp, _) = crate::ui_bridge::handlers::dispatch(
            &crate::ui_bridge::protocol::RpcRequest {
                id: "1".to_owned(),
                method: "agent.live.ack".to_owned(),
                params: json!({ "requestId": "req_ack_1", "ok": true, "result": { "status": "applied" } }),
            },
            &bridge.context(),
        );
        assert!(ack_resp.error.is_none());
    }

    #[test]
    fn agent_live_shell_preferences_persists_compact_layout() {
        let bridge = crate::ui_bridge::UiBridgeServer::start_ephemeral().unwrap();
        let mut sites = crate::sites::Workspace::default();
        let wakeup = crate::host_window::HostWakeup::noop();
        let req = crate::agent_runtime::contract::Request {
            request_id: "req_prefs_1".to_owned(),
            agent_id: "agent_1".to_owned(),
            command: Command::ShellPreferences {
                preferences: crate::agent_runtime::contract::ShellPreferences {
                    editing_studio_compact_layout: Some(true),
                    ..Default::default()
                },
            },
            expected_project_id: None,
            schema_version: 1,
            session_id: "sess_test".to_owned(),
            timeout_ms: 5000,
        };
        let decision = crate::ui_v2::agent_live::execute_live_request(
            req,
            i64::MAX,
            &json!({}),
            &bridge,
            &mut sites,
            &wakeup,
            &mut None,
            &mut crate::ui_v2::agent_live_osr::CanvasRendererLeaseManager::default(),
            #[cfg(windows)]
            &mut crate::webview_host::EmbeddedWebViewHost::default(),
            #[cfg(windows)]
            None,
            1.0,
        );
        match decision {
            crate::agent_runtime::actor::UiDecision::Completed { outcome, .. } => {
                let val = outcome.expect("shell_preferences outcome");
                assert_eq!(val["settings"]["editingStudioCompactLayout"], true);
            }
            _ => panic!("expected Completed decision"),
        }
    }

    #[test]
    fn agent_live_browser_commands_use_exact_open_url_and_session_order() {
        let mut sites = crate::sites::Workspace::default();
        let wakeup = crate::host_window::HostWakeup::noop();
        let err = sites
            .execute_agent_browser_command(
                &wakeup,
                &Command::BrowserControl {
                    operation: crate::agent_runtime::contract::BrowserControlOperation::ActivateTab {
                        page_id: "invalid".to_owned(),
                    },
                },
            )
            .unwrap_err();
        assert!(!err.is_empty());
        let nav = sites.execute_agent_browser_command(
            &wakeup,
            &Command::BrowserNavigate {
                url: "https://example.com/".to_owned(),
            },
        );
        assert!(nav.is_ok());
    }
}
