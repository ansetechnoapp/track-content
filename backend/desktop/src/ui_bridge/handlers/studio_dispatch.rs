//! Dispatch des commandes RPC `studio.*` et `artifacts.*` du Studio de montage UI v2.

#[path = "../studio_motion_craft.rs"]
mod studio_motion_craft;
#[path = "../studio_storyboard_export.rs"]
mod studio_storyboard_export;

use super::{BridgeContext, shell_handlers};
use crate::ui_bridge::{
    motion,
    protocol::PushEvent,
    render_controller, studio_assets, studio_audio, studio_catalog, studio_comparison, studio_data,
    studio_frame_review, studio_frame_studio, studio_motion_ops, studio_rhythm, studio_stage_ops,
    studio_storyboard, studio_text_audio,
    studio_timeline_ops, studio_vault, studio_video_review, studio_visuals, studio_voice, studio_x4_ops,
    studio_x5_ops, studio_x6_ops, studio_x7_ops, workspace_data,
};
use serde_json::{Value, json};

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    if let Err((code, message)) =
        crate::workspace_leases::guard::assert_ui_rpc_writable(method, pid, params)
    {
        return Some(Err((code, message)));
    }
    let result = match method {
        m if m.starts_with("studio.motion.craft.") => {
            if let Some(res) = studio_motion_craft::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m == "studio.sfx.preview"
            || m.starts_with("studio.captions.")
            || m.starts_with("studio.copyright.")
            || m.starts_with("studio.transcript.") =>
        {
            if let Some(res) = studio_x4_ops::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.visual_fx_ir.")
            || m.starts_with("studio.transitions.")
            || m.starts_with("studio.grade.")
            || m.starts_with("studio.adjustment_layer.") =>
        {
            if let Some(res) = studio_x5_ops::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.subject_mask.")
            || m.starts_with("studio.subject_fx.")
            || m.starts_with("studio.auto_reframe.") =>
        {
            if let Some(res) = studio_x6_ops::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.timeline_diff.")
            || m.starts_with("studio.intellisearch.")
            || m.starts_with("studio.retention.")
            || m.starts_with("studio.packaging.") =>
        {
            if let Some(res) = studio_x7_ops::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.catalog.")
            || m.starts_with("studio.subprojects.")
            || m.starts_with("studio.visual_formats.") => {
            if let Some(res) = studio_catalog::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.vault.") => {
            if let Some(res) = studio_vault::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.frame_studio.") => {
            if let Some(res) = studio_frame_studio::dispatch(m, pid, params, events) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.stage.") => {
            if let Some(res) = studio_stage_ops::dispatch(m, pid, params) {
                res
            } else {
                return None;
            }
        }
        m if m.starts_with("studio.audio.voice.") => {
            if let Some(res) = studio_voice::dispatch(m, pid, params, context, events) {
                res
            } else {
                return None;
            }
        }
        "studio.sequencer.create" => studio_rhythm::handle_sequencer_create(pid, params, events),
        "studio.template.save_custom" => motion::handle_template_save_custom(pid, params, events),
        "studio.work_area.subrender" => {
            render_controller::handle_work_area_subrender(pid, params, context, events)
        }
        "studio.voiceover.toggle_mic" => {
            studio_audio::handle_voiceover_toggle_mic(pid, params, events)
        }
        "studio.views.set_override" => {
            shell_handlers::handle_studio_view_override(pid, params, events)
        }
        "studio.views.reset_overrides" => {
            shell_handlers::handle_studio_view_reset_overrides(pid, events)
        }
        "studio.composition.toggle_template_collapse" => {
            studio_motion_ops::handle_composition_toggle_template_collapse(pid, params)
        }
        "studio.composition.add_graphic" => {
            studio_motion_ops::handle_composition_add_graphic(pid, params)
        }
        "studio.composition.update_graphic" => {
            studio_motion_ops::handle_composition_update_graphic(pid, params)
        }
        "studio.composition.set_clip_mask" => {
            studio_motion_ops::handle_composition_set_clip_mask(pid, params)
        }
        "studio.composition.align_clips" => {
            studio_motion_ops::handle_composition_align_clips(pid, params)
        }
        "studio.composition.upsert_transform_group" => {
            studio_motion_ops::handle_composition_upsert_transform_group(pid, params)
        }
        "studio.composition.delete_transform_group" => {
            studio_motion_ops::handle_composition_delete_transform_group(pid, params)
        }
        "studio.composition.batch_update_keyframes" => {
            studio_motion_ops::handle_composition_batch_update_keyframes(pid, params)
        }
        "studio.composition.import_svg_graphic" => {
            studio_motion_ops::handle_composition_import_svg_graphic(pid, params)
        }
        "studio.composition.combine_graphics" => {
            studio_motion_ops::handle_composition_combine_graphics(pid, params)
        }
        "studio.composition.bake_audio_reactive" => {
            studio_motion_ops::handle_composition_bake_audio_reactive(pid, params)
        }
        "studio.composition.apply_camera_25d" => {
            studio_motion_ops::handle_composition_apply_camera_25d(pid, params)
        }
        "studio.composition.export_motion_scene_json" => {
            studio_motion_ops::handle_composition_export_motion_scene_json(pid, params)
        }
        "studio.composition.apply_motion_scene_json" => {
            studio_motion_ops::handle_composition_apply_motion_scene_json(pid, params)
        }
        "studio.composition.export" => {
            let cid = params
                .get("compositionId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            // Les LiveScenes modifiées sont cuites en tâche de fond par le contrôleur (Lot LS4-C).
            context.render_controller.start_render(pid, cid)
        }
        "studio.composition.export_cancel" => context.render_controller.cancel_render(),
        "studio.composition.export_status" => Ok(context.render_controller.status_snapshot(pid)),
        "studio.media.proxies.status"
        | "studio.media.proxies.toggle"
        | "studio.media.proxies.build"
        | "studio.media.proxies.cancel"
        | "studio.media.proxies.clear" => {
            return super::super::studio_proxies::handle_studio_proxies(method, params, context);
        }
        "studio.silence.analyze" => context.silence_jobs.analyze(pid, params),
        "studio.silence.status" => context.silence_jobs.status(pid, params),
        "studio.silence.cancel" => context.silence_jobs.cancel(pid, params),
        "studio.silence.apply" => context.silence_jobs.apply(pid, params),
        "studio.media.hub.list" => studio_data::handle_media_hub_list(pid),
        "studio.media.pick_replace_asset" => {
            studio_timeline_ops::handle_media_pick_replace_asset(pid, params)
        }
        "studio.media.pick_import" => {
            let res = studio_data::handle_media_pick_import(pid, params);
            if let Ok(ref value) = res
                && value.get("composition").is_some()
            {
                events.push(PushEvent::new(
                    "studio.composition.updated",
                    json!({ "projectId": pid, "composition": value["composition"] }),
                ));
            }
            res
        }
        "artifacts.scan" | "studio.code_artefacts.scan" => workspace_data::handle_artifacts_scan(pid),
        "artifacts.classify" | "studio.code_artefacts.classify" => {
            let result = workspace_data::handle_artifacts_classify(params);
            if let Ok(payload) = &result {
                events.push(PushEvent::new(
                    "studio.code_artefacts.classified",
                    payload.clone(),
                ));
            }
            result
        }
        "artifacts.preview" | "studio.code_artefacts.preview" => {
            workspace_data::handle_artifacts_preview(params)
        }
        "artifacts.reveal" | "studio.code_artefacts.reveal" => {
            workspace_data::handle_artifacts_reveal(params)
        }
        "artifacts.purge" | "studio.code_artefacts.purge" => {
            let state = &params["workspaceState"];
            let clean = ["dirty", "saving", "mediaImportPending", "renderRunning"]
                .iter()
                .all(|key| state.get(*key).and_then(Value::as_bool) == Some(false));
            if !clean {
                Err((
                    "purge_blocked",
                    "Enregistrez la timeline et attendez la fin des imports et rendus avant toute purge."
                        .to_owned(),
                ))
            } else {
                let render_running = context.render_controller.status_snapshot(pid)["running"]
                    .as_bool()
                    .unwrap_or(true);
                if render_running {
                    Err((
                        "purge_blocked",
                        "Un rendu est actif ou son état n’est pas vérifié.".to_owned(),
                    ))
                } else {
                    let result = workspace_data::handle_artifacts_purge(params);
                    if let Ok(payload) = &result {
                        events.push(PushEvent::new(
                            "studio.code_artefacts.purged",
                            payload.clone(),
                        ));
                    }
                    result
                }
            }
        }
        "studio.bootstrap" => studio_data::handle_studio_bootstrap(pid),
        "studio.comparison.catalog" => studio_comparison::handle_comparison_catalog(pid, params),
        "studio.comparison.pick_import" => {
            studio_comparison::handle_comparison_pick_import(pid, params)
        }
        "studio.comparison.share" => studio_comparison::handle_comparison_share(pid, params),
        "studio.design.board" => studio_frame_review::handle_design_board(pid),
        "studio.design.comments" => studio_frame_review::handle_design_comments(pid, params),
        "studio.design.save_draft" => studio_frame_review::handle_design_save_draft(pid, params),
        "studio.design.publish_comment" => {
            studio_frame_review::handle_design_publish_comment(pid, params)
        }
        "studio.design.resolve_comment" => {
            studio_frame_review::handle_design_resolve_comment(pid, params)
        }
        "studio.design.accept_correction" => {
            studio_frame_review::handle_design_accept_correction(pid, params)
        }
        "studio.design.request_rework" => {
            studio_frame_review::handle_design_request_rework(pid, params)
        }
        "studio.design.reopen_comment" => {
            studio_frame_review::handle_design_reopen_comment(pid, params)
        }
        "studio.design.dismiss_comment" => {
            studio_frame_review::handle_design_dismiss_comment(pid, params)
        }
        "studio.design.approve_board" => studio_frame_review::handle_design_approve_board(pid),
        "studio.storyboard.export_zip.pick_output" => {
            studio_storyboard_export::handle_export_zip_pick_output(pid, params)
        }
        "studio.storyboard.export_zip.start" => {
            studio_storyboard_export::handle_export_zip_start(pid, params, context)
        }
        "studio.storyboard.export_zip.cancel" => {
            studio_storyboard_export::handle_export_zip_cancel(pid, params)
        }
        "studio.storyboard.export_zip.status" => {
            studio_storyboard_export::handle_export_zip_status(pid, params)
        }
        m if m.starts_with("studio.storyboard.") => {
            let res = studio_storyboard::dispatch(m, pid, params);
            if let Ok(ref value) = res {
                if matches!(
                    m,
                    "studio.storyboard.upsert_plans"
                        | "studio.storyboard.mark_opened"
                        | "studio.storyboard.add_comment"
                        | "studio.storyboard.accept_correction"
                        | "studio.storyboard.request_rework"
                        | "studio.storyboard.reopen_comment"
                        | "studio.storyboard.dismiss_comment"
                        | "studio.storyboard.set_verdict"
                        | "studio.storyboard.approve_act"
                        | "studio.storyboard.approve_all"
                        | "studio.storyboard.set_pause_policy"
                        | "studio.storyboard.mark_visit"
                ) {
                    events.push(PushEvent::new(
                        "studio.storyboard.updated",
                        json!({ "projectId": pid, "method": m }),
                    ));
                    if m == "studio.storyboard.set_pause_policy" {
                        events.push(PushEvent::new(
                            "active_planner.updated",
                            json!({ "projectId": pid, "source": "storyboard.set_pause_policy" }),
                        ));
                    }
                }
                let governance_touched = (matches!(
                    m,
                    "studio.storyboard.approve_act" | "studio.storyboard.approve_all"
                ) && value
                    .get("resolvedDecisionId")
                    .and_then(Value::as_str)
                    .is_some_and(|id| !id.is_empty()))
                    || (m == "studio.storyboard.present"
                        && value
                            .get("decisionId")
                            .and_then(Value::as_str)
                            .is_some_and(|id| !id.is_empty()));
                if governance_touched {
                    if let Ok(ap) = crate::autopilot::store::AutopilotStore::open()
                        && let Ok(summary) = ap.status(None)
                        && let Ok(payload) = serde_json::to_value(summary)
                    {
                        events.push(PushEvent::new("autopilot.updated", payload));
                    }
                    if let Ok(planner) = crate::active_planner::store::ActivePlannerStore::open()
                        && let Ok(summary) = planner.status(None)
                        && let Ok(payload) = serde_json::to_value(summary)
                    {
                        events.push(PushEvent::new("active_planner.updated", payload));
                    }
                }
            }
            res
        }
        "studio.frame_review.timeline_images.list" => {
            studio_frame_review::handle_timeline_images_list(pid, params)
        }
        "studio.frame_review.captures.sources" => {
            studio_frame_review::handle_capture_sources(pid, params)
        }
        "studio.frame_review.captures.list" => {
            studio_frame_review::handle_capture_list(pid, params)
        }
        "studio.frame_review.captures.extract" => {
            studio_frame_review::handle_capture_extract(pid, params)
        }
        "studio.frame_review.captures.purge" => {
            studio_frame_review::handle_capture_purge(pid, params)
        }
        "studio.frame_review.thumbnail_export" => {
            studio_frame_review::handle_thumbnail_export(pid, params)
        }
        "studio.template.search" => studio_data::handle_template_search(params),
        "studio.template.apply" => studio_data::handle_template_apply(pid, params),
        "studio.template.apply_component" => {
            studio_assets::handle_template_apply_component(pid, params)
        }
        "studio.composition.create" => studio_data::handle_composition_create(pid, params),
        "studio.composition.delete" => studio_data::handle_composition_delete(pid, params),
        "studio.composition.update_meta" => {
            studio_data::handle_composition_update_meta(pid, params)
        }
        "studio.composition.set_framing" => {
            studio_assets::handle_composition_set_framing(pid, params)
        }
        "studio.composition.split_at_playhead" => {
            studio_assets::handle_composition_split_at_playhead(pid, params)
        }
        "studio.composition.restore" => studio_assets::handle_composition_restore(pid, params),
        "studio.composition.add_track" => studio_data::handle_composition_add_track(pid, params),
        "studio.composition.toggle_track" => {
            studio_data::handle_composition_toggle_track(pid, params)
        }
        "studio.composition.add_text" => studio_data::handle_composition_add_text(pid, params),
        "studio.composition.insert_media" => {
            studio_data::handle_composition_insert_media(pid, params)
        }
        "studio.composition.insert_media_batch" => {
            studio_timeline_ops::handle_composition_insert_media_batch(pid, params)
        }
        "studio.composition.update_clip" => {
            studio_data::handle_composition_update_clip(pid, params)
        }
        "studio.composition.move_clips" => {
            studio_timeline_ops::handle_composition_move_clips(pid, params)
        }
        "studio.composition.delete_clip" => {
            studio_data::handle_composition_delete_clip(pid, params)
        }
        "studio.composition.delete_clips" => {
            studio_timeline_ops::handle_composition_delete_clips(pid, params)
        }
        "studio.composition.add_marker" => studio_data::handle_composition_add_marker(pid, params),
        "studio.composition.delete_marker" => {
            studio_data::handle_composition_delete_marker(pid, params)
        }
        "studio.composition.delete_side" => {
            studio_timeline_ops::handle_composition_delete_side(pid, params)
        }
        "studio.composition.ripple_delete" => {
            studio_timeline_ops::handle_composition_ripple_delete(pid, params)
        }
        "studio.composition.duplicate_clip" => {
            studio_timeline_ops::handle_composition_duplicate_clip(pid, params)
        }
        "studio.composition.paste_clips" => {
            studio_timeline_ops::handle_composition_paste_clips(pid, params)
        }
        "studio.composition.paste_attributes" => {
            studio_timeline_ops::handle_composition_paste_attributes(pid, params)
        }
        "studio.composition.update_clip_extended" => {
            studio_timeline_ops::handle_composition_update_clip_extended(pid, params)
        }
        "studio.composition.toggle_link" => {
            studio_timeline_ops::handle_composition_toggle_link(pid, params)
        }
        "studio.composition.insert_track" => {
            studio_timeline_ops::handle_composition_insert_track(pid, params)
        }
        "studio.composition.duplicate_track" => {
            studio_timeline_ops::handle_composition_duplicate_track(pid, params)
        }
        "studio.composition.paste_track" => {
            studio_timeline_ops::handle_composition_paste_track(pid, params)
        }
        "studio.composition.extract_audio" => {
            studio_timeline_ops::handle_composition_extract_audio(pid, params)
        }
        "studio.composition.transfer_track" => {
            studio_timeline_ops::handle_composition_transfer_track(pid, params)
        }
        "studio.composition.rename_track" => {
            studio_timeline_ops::handle_composition_rename_track(pid, params)
        }
        "studio.composition.move_track" => {
            studio_timeline_ops::handle_composition_move_track(pid, params)
        }
        "studio.composition.delete_track" => {
            studio_timeline_ops::handle_composition_delete_track(pid, params)
        }
        "studio.composition.duplicate" => {
            studio_timeline_ops::handle_composition_duplicate(pid, params)
        }
        "studio.preview.capture" => studio_timeline_ops::handle_preview_capture(pid, params),
        "studio.composition.pin" => {
            let res = studio_timeline_ops::handle_composition_pin(pid, params);
            if let Ok(ref value) = res
                && value.get("compositionIds").is_some_and(|c| !c.is_null())
            {
                events.push(PushEvent::new(
                    "studio.compositions.reordered",
                    json!({ "projectId": pid, "compositionIds": value["compositionIds"] }),
                ));
            }
            res
        }
        "studio.composition.reorder" => {
            let res = studio_timeline_ops::handle_composition_reorder(pid, params);
            if let Ok(ref value) = res
                && value.get("compositionIds").is_some_and(|c| !c.is_null())
            {
                events.push(PushEvent::new(
                    "studio.compositions.reordered",
                    json!({ "projectId": pid, "compositionIds": value["compositionIds"] }),
                ));
            }
            res
        }
        "studio.composition.replace_asset" => {
            let res = studio_timeline_ops::handle_composition_replace_asset(pid, params);
            if let Ok(ref value) = res
                && value.get("composition").is_some_and(|c| !c.is_null())
            {
                events.push(PushEvent::new(
                    "studio.composition.updated",
                    json!({ "projectId": pid, "composition": value["composition"] }),
                ));
            }
            res
        }
        "studio.composition.sync_assets" => {
            let res = studio_timeline_ops::handle_composition_sync_assets(pid, params);
            if let Ok(ref value) = res
                && value.get("composition").is_some_and(|c| !c.is_null())
            {
                events.push(PushEvent::new(
                    "studio.composition.updated",
                    json!({ "projectId": pid, "composition": value["composition"] }),
                ));
            }
            res
        }
        "studio.composition.share_selection" => {
            studio_timeline_ops::handle_composition_share_selection(pid, params)
        }
        "studio.sequence.create" => studio_assets::handle_sequence_create(pid, params),
        "studio.sequence.add_clip" => studio_assets::handle_sequence_add_clip(pid, params),
        "studio.sequence.reorder_clip" => studio_assets::handle_sequence_reorder_clip(pid, params),
        "studio.sequence.remove_clip" => studio_assets::handle_sequence_remove_clip(pid, params),
        "studio.sequence.rename" => studio_assets::handle_sequence_rename(pid, params),
        "studio.sequence.delete" => studio_assets::handle_sequence_delete(pid, params),
        "studio.text_audio.state" => studio_text_audio::handle_text_audio_state(pid, params),
        "studio.text_audio.apply" => studio_text_audio::handle_text_audio_apply(pid, params),
        "studio.text_audio.split_passage" => {
            studio_text_audio::handle_text_audio_split_passage(pid, params)
        }
        "studio.text_audio.delete_passage" => {
            studio_text_audio::handle_text_audio_delete_passage(pid, params)
        }
        "studio.text_audio.apply_recipe" => {
            studio_text_audio::handle_text_audio_apply_recipe(pid, params)
        }
        "studio.creative.catalog" => studio_text_audio::handle_creative_catalog(),
        "studio.capcut.status" => studio_text_audio::handle_capcut_status(pid, params),
        "studio.visuals.state" => studio_visuals::handle_visuals_state(pid, params),
        "studio.visuals.apply" => studio_visuals::handle_visuals_apply(pid, params),
        "studio.visuals.check" => studio_visuals::handle_visuals_check(pid, params),
        "studio.visuals.transfer" => studio_visuals::handle_visuals_transfer(pid, params),
        "studio.visuals.batch_transfer" => {
            studio_visuals::handle_visuals_batch_transfer(pid, params)
        }
        "studio.visuals.transfer_reconcile" => {
            studio_visuals::handle_visuals_transfer_reconcile(params)
        }
        "studio.visuals.transfer_resume" => studio_visuals::handle_visuals_transfer_resume(params),
        "studio.visuals.transfer_cancel" => studio_visuals::handle_visuals_transfer_cancel(params),
        "studio.visuals.transfer_undo" => studio_visuals::handle_visuals_transfer_undo(pid, params),
        "studio.visuals.pick_local_media" => {
            studio_visuals::handle_visuals_pick_local_media(pid, params)
        }
        "studio.visuals.import_url" => studio_visuals::handle_visuals_import_url(pid, params),
        "studio.visuals.sync_from_script" => {
            studio_visuals::handle_visuals_sync_from_script(pid, params)
        }
        "studio.audio.state" => studio_audio::handle_audio_state(context, pid, params),
        "studio.audio.peaks" => studio_audio::handle_audio_peaks(params),
        "studio.audio.monitor" => studio_audio::handle_audio_monitor(context, pid, params),
        "studio.audio.duck_track" => studio_audio::handle_audio_duck_track(context, pid, params),
        "studio.audio.track_flags" => studio_audio::handle_audio_track_flags(context, pid, params),
        "studio.audio.clip_update" => studio_audio::handle_audio_clip_update(context, pid, params),
        "studio.audio.candidate_action" => {
            studio_audio::handle_audio_candidate_action(context, pid, params)
        }
        "studio.audio.project_results_refresh" => {
            studio_audio::handle_audio_project_results_refresh(pid)
        }
        "studio.audio.project_result_review" => {
            studio_audio::handle_audio_project_result_review(pid, params)
        }
        "studio.audio.meter" => studio_audio::handle_audio_meter(context, pid),
        "studio.audio.native_transport" => {
            studio_audio::handle_audio_native_transport(context, pid, params)
        }
        "studio.audio.audacity.status" => studio_audio::handle_audacity_status(context, pid),
        "studio.audio.audacity.validate" => studio_audio::handle_audacity_validate(pid, params),
        "studio.audio.audacity.plan" => studio_audio::handle_audacity_plan(context, pid, params),
        "studio.audio.audacity.run" => studio_audio::handle_audacity_run(context, pid, params),
        "studio.skills.list" => studio_assets::handle_skills_list(params),
        "studio.skills.create" => studio_assets::handle_skills_create(params),
        "studio.skills.update" => studio_assets::handle_skills_update(params),
        "studio.skills.soft_delete" => studio_assets::handle_skills_soft_delete(params),
        "studio.skills.restore_all" => studio_assets::handle_skills_restore_all(params),
        "studio.skills.hard_delete" => studio_assets::handle_skills_hard_delete(params),
        "studio.skills.copy_prompt" => studio_assets::handle_skills_copy_prompt(pid, params),
        "studio.skills.sync_agent_standard" => {
            studio_assets::handle_skills_sync_agent_standard(params)
        }
        "studio.sourcing.status" => studio_assets::handle_sourcing_status(),
        "studio.sourcing.search" => studio_assets::handle_sourcing_search(pid, params),
        "studio.sourcing.download" => studio_assets::handle_sourcing_download(pid, params),
        "studio.sourcing.poll" => studio_assets::handle_sourcing_poll(params),
        "studio.corrections.submit_targeted" => {
            studio_video_review::handle_submit_targeted(pid, params, events)
        }
        m if m.starts_with("studio.video_review.") => {
            match studio_video_review::dispatch(m, pid, params, context) {
                Some(result) => result,
                None => Err((
                    "unknown_method",
                    format!("Méthode Lecteur vidéo UI v2 inconnue : {m}"),
                )),
            }
        }
        m if m.starts_with("studio.rhythm.") => match studio_rhythm::dispatch(m, pid, params) {
            Some(result) => result,
            None => Err((
                "unknown_method",
                format!("Méthode Rythme UI v2 inconnue : {m}"),
            )),
        },
        _ => return None,
    };
    Some(result)
}
