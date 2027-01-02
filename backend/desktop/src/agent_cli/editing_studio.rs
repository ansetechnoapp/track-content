use super::{MAX_REQUEST_BYTES, MAX_SUBMISSION_BYTES, print_json};
use crate::editing_studio::{
    CorrectionBatch, CorrectionResult, DesignPlanRequest, DesignPresentRequest, DesignStore,
    PresentRequest, SCHEMA_VERSION, StudioStore, hash_file, inspect_media, present_media,
};
use crate::editing_studio::targeted_edits::{TargetedEditOutcome, TargetedEditRequest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, io::Read, path::Path, time::Duration};

mod code_artefacts;
mod creative_proposals;
pub mod ai_video;
pub mod auto_beats;
pub mod motion_studio;
pub mod pipeline;
pub mod radio_cut;
pub mod sound_design;
pub mod audio_captions;
pub mod audio_ops;
pub mod catalog;
pub mod visual_fx;
pub mod subject_reframe;
pub mod supervision;
mod quiz;
mod recap;
mod script_visuals;
mod skills;
pub mod stage_director;
pub mod storyboard;
pub mod voice_image;
pub mod frame_studio;
pub mod vault;
pub mod visual_formats;
mod template;
mod text_audio;
mod timeline;
mod timeline_assets;
mod timeline_view;
pub use code_artefacts::{
    classify as code_artefacts_classify, purge as code_artefacts_purge, scan as code_artefacts_scan,
};
pub use motion_studio::{
    capabilities as motion_capabilities, preview_frames as motion_preview_frames,
    validate as motion_validate,
};
pub use creative_proposals::{
    apply as text_audio_apply_proposal, discard as text_audio_discard_proposal,
    propose as text_audio_propose, retain as text_audio_retain_proposal,
    show as text_audio_proposal_show,
};
pub use quiz::apply as quiz_apply;
pub use recap::{generate as recap_generate, plan as recap_plan};
pub use script_visuals::cancel_transfer as script_visuals_cancel_transfer;
pub use script_visuals::check as script_visuals_check;
pub use script_visuals::edit as script_visuals_edit;
pub use script_visuals::import as script_visuals_import;
pub use script_visuals::resume_transfer as script_visuals_resume_transfer;
pub use script_visuals::show as script_visuals_show;
pub use script_visuals::transfer as script_visuals_transfer;
pub use script_visuals::transfer_all as script_visuals_transfer_all;
pub use script_visuals::undo_transfer as script_visuals_undo_transfer;
pub use skills::{
    delete as skills_delete, edit as skills_edit, list as skills_list,
    render_prompt as skills_render_prompt, show as skills_show,
    sync_agent_standard as skills_sync_agent_standard,
};
pub use template::{
    apply as template_apply, index as template_index, list as template_list,
    save_custom as template_save_custom, search as template_search, show as template_show,
};
pub use text_audio::{
    capabilities as text_audio_capabilities, check as text_audio_check, edit as text_audio_edit,
    preview as text_audio_preview, review as text_audio_review, show as text_audio_show,
    show_paged as text_audio_show_paged,
};
pub use timeline::{
    create as timeline_create, cut_candidates as timeline_cut_candidates,
    delete_composition as timeline_delete_composition,
    duplicate_composition as timeline_duplicate_composition, edit as timeline_edit,
    insert_media as timeline_insert_media, list as timeline_list, preview as timeline_preview,
    rename_composition as timeline_rename_composition,
    reorder_compositions as timeline_reorder_compositions, sequence as timeline_sequence,
    show as timeline_show,
};
pub use timeline_assets::preview_capture;
pub use timeline_assets::{
    import_asset as timeline_import_asset,
    media_proxies,
    remove_asset as timeline_remove_asset,
    replace_asset as timeline_replace_asset,
    replace_missing_asset as timeline_replace_missing_asset,
    sync_assets as timeline_sync_assets,
    transfer_track as timeline_transfer_track,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreviewStartPollAction {
    Completed,
    Rejected,
    CancelOnce,
    Wait,
    Indeterminate,
}

fn preview_start_poll_action(
    result: &serde_json::Value,
    elapsed: Duration,
    cancel_attempted: bool,
    timeout: Duration,
) -> PreviewStartPollAction {
    match result["status"].as_str() {
        Some("completed") => return PreviewStartPollAction::Completed,
        Some("failed" | "cancelled") => return PreviewStartPollAction::Rejected,
        _ => {}
    }

    if result["effect_verification_required"] == true
        || result["result_state"] == "effect_indeterminate"
        || elapsed >= timeout.saturating_add(Duration::from_secs(10))
    {
        PreviewStartPollAction::Indeterminate
    } else if !cancel_attempted && elapsed >= timeout.saturating_sub(Duration::from_secs(5)) {
        PreviewStartPollAction::CancelOnce
    } else {
        PreviewStartPollAction::Wait
    }
}

fn preview_report_matches_request(
    report: &serde_json::Value,
    run_id: &str,
    project_id: &str,
    composition_id: &str,
    revision: u64,
    start_us: i64,
    end_us: i64,
) -> bool {
    report["status"] == "completed"
        && report["runId"].as_str() == Some(run_id)
        && report["projectId"].as_str() == Some(project_id)
        && report["compositionId"].as_str() == Some(composition_id)
        && report["compositionRevision"].as_u64() == Some(revision)
        && report["requestedRange"]["startUs"].as_i64() == Some(start_us)
        && report["requestedRange"]["endUs"].as_i64() == Some(end_us)
}

pub const COMMANDS: &[&str] = &[
    "editing-studio packaging audit [--project <id>] [--channel-id <id>] [--title \"<titre>\"] [--thumbnail-headline \"<texte>\"] [--badge \"<badge>\"] [--max-words <n>]",
    "editing-studio renders <project-id> <offset> <limit>",
    "editing-studio versions <project-id> <render-id> <offset> <limit>",
    "editing-studio frames <project-id> <version-id> <offset> <limit>",
    "editing-studio present <request.json>",
    "editing-studio comments <project-id> <version-id> <offset> <limit>",
    "editing-studio corrections list <project-id> <offset> <limit>",
    "editing-studio corrections show <project-id> <batch-id>",
    "editing-studio corrections next <project-id> --claim <agent-id>",
    "editing-studio corrections renew <project-id> <batch-id> <agent-id>",
    "editing-studio corrections release <project-id> <batch-id> <agent-id>",
    "editing-studio corrections submit <result.json>",
    "editing-studio corrections submit-targeted <request.json>",
    "editing-studio design board <project-id>",
    "editing-studio design require-approved <project-id>",
    "editing-studio design plan <request.json>",
    "editing-studio design present <request.json>",
    "editing-studio design sync-composition <request.json>",
    "editing-studio design comments <project-id> <revision-id> <offset> <limit>",
    "editing-studio design events <project-id> <after-event-id> [wait-ms]",
    "editing-studio design corrections next <project-id> --claim <agent-id>",
    "editing-studio design corrections acknowledge <project-id> <claim-id> <agent-id>",
    "editing-studio design corrections renew <project-id> <claim-id> <agent-id>",
    "editing-studio design corrections release <project-id> <claim-id> <agent-id>",
    "editing-studio timeline list <project-id>",
    "editing-studio timeline show <project-id> <composition-id> [--summary] [--window-sec <start:end>] [--track <track-id>] [--clip <clip-id>] [--include-recipes]",
    "editing-studio timeline cut-candidates <request.json>",
    "editing-studio timeline create <request.json>",
    "editing-studio timeline edit <request.json>",
    "editing-studio timeline sequence <request.json>",
    "editing-studio timeline insert-media <request.json>",
    "editing-studio timeline import-asset <request.json>",
    "editing-studio timeline replace-asset <request.json>",
    "editing-studio timeline sync-assets <project-id> <composition-id> [--expected-revision <n>] [--match-by-name] [--dry-run]",
    "editing-studio preview capture <project-id> <composition-id> [--timecode <sec> | --contact-sheet <N>] [--start-sec <sec>] [--end-sec <sec>] [--width <px>] [--out <path.png>]",
    "editing-studio timeline replace-missing-asset <request.json>",
    "editing-studio timeline remove-asset <request.json>",
    "editing-studio timeline transfer-track <request.json>",
    "editing-studio timeline rename <request.json>",
    "editing-studio timeline duplicate <request.json>",
    "editing-studio timeline delete <request.json>",
    "editing-studio timeline reorder <request.json>",
    "editing-studio timeline preview <request.json>",
    "editing-studio quiz apply <request.json>",
    "editing-studio recap plan <request.json>",
    "editing-studio recap generate <request.json>",
    "editing-studio template list",
    "editing-studio template search [query|request.json]",
    "editing-studio template index",
    "editing-studio template show <template-id>",
    "editing-studio template apply <request.json>",
    "editing-studio template save-custom <request.json>",
    "editing-studio text-audio capabilities",
    "editing-studio text-audio show <project-id> <composition-id> [offset limit [script-offset script-limit]]",
    "editing-studio text-audio edit <request.json>",
    "editing-studio text-audio check <project-id> <composition-id>",
    "editing-studio text-audio preview <request.json>",
    "editing-studio text-audio review <request.json>",
    "editing-studio text-audio propose <request.json>",
    "editing-studio stage show <project-id> <composition-id>",
    "editing-studio stage clip-meta <request.json>",
    "editing-studio stage action-upsert <request.json>",
    "editing-studio stage action-delete <request.json>",
    "editing-studio stage camera-set <request.json>",
    "editing-studio stage apply-patch <request.json>",
    "editing-studio stage world-list",
    "editing-studio stage world-apply <request.json>",
    "editing-studio stage light-upsert <request.json>",
    "editing-studio stage light-delete <request.json>",
    "editing-studio stage rig-set <request.json>",
    "editing-studio stage rig-auto-fit <request.json>",
    "editing-studio stage compose-shot <request.json> [--dry-run]",
    "editing-studio frame-review thumbnail-export <request.json> [--dry-run]",
    "editing-studio text-audio proposal show <set-id>",
    "editing-studio text-audio apply-proposal <set-id> <proposal-id>",
    "editing-studio text-audio retain-proposal <set-id> <proposal-id>",
    "editing-studio text-audio discard-proposal <set-id>",
    "editing-studio script-visuals show <project-id>",
    "editing-studio script-visuals import <request.json>",
    "editing-studio script-visuals check <project-id> [--composition-id <id>] [--act <act-id>] [--strict]",
    "editing-studio script-visuals transfer-all <project-id> --track-id <id> [--composition-id <id>] [--act <act-id>] [--confirm]",
    "editing-studio skills list [text_motion|video_montage|audio|visual_research|workflow_delivery]",
    "editing-studio skills show <section> <skill-id>",
    "editing-studio skills render-prompt <request.json>",
    "editing-studio skills edit <request.json>",
    "editing-studio skills delete <section> <skill-id> [--confirm]",
    "editing-studio skills sync-agent-standard [--dry-run] [--section <section>] [--out-dir <dir>]",
    "editing-studio code-artefacts scan <project-id>",
    "editing-studio code-artefacts classify <request.json>",
    "editing-studio code-artefacts purge <request.json> --confirm",
    "editing-studio pipeline capabilities",
    "editing-studio pipeline radio-cut <request.json> [--dry-run]",
    "editing-studio pipeline auto-beats <request.json> [--dry-run]",
    "editing-studio pipeline status <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio pipeline animate-stills <request.json> [--dry-run]",
    "editing-studio pipeline sound-design <request.json> [--dry-run]",
    "editing-studio pipeline pilot-review <project-id> <composition-id> [--act <act-id>] [--contact-sheet <N>] [--start-sec <sec>] [--end-sec <sec>] [--width <px>] [--out <path.png>]",
    "editing-studio pipeline delivery-gate <project-id> <composition-id> [--act <act-id>] [--strict] [--enforce]",
    "editing-studio motion capabilities",
    "editing-studio motion validate <spec-or-request.json>",
    "editing-studio motion preview-frames <request.json>",
    "editing-studio visual-formats list [--domain <d>] [--family <f>] [--intent <i>] [--maturity <m>]",
    "editing-studio visual-formats show <format-id>",
    "editing-studio visual-formats recommend --intent <i> [--domain <d>] [--aspect <16:9|9:16|1:1>] [--recent <id1,id2>] [--limit <n>] [--allow-ai]",
    "editing-studio visual-formats upsert <request.json>",
    "editing-studio visual-formats delete <format-id> --confirm",
    "editing-studio ai-video pool-status [--project-id <id>]",
    "editing-studio ai-video plan-batch <project-id> --doc <doc.json> [--aspect <16:9|9:16>]",
    "editing-studio ai-video export-shot-list <project-id> --doc <doc.json> [--domain <d>] [--aspect <16:9|9:16>]",
    "editing-studio ai-video record-usage --provider <id> [--model <m>] [--clips <n>]",
    "editing-studio ai-video set-beat-spec <project-id> <passage-id> <spec.json>",
    "editing-studio ai-video provenance-set <project-id> <sha256> <prov.json>",
    "editing-studio ai-video provenance-get <sha256>",
    "editing-studio ai-video ingest-receipts <project-id>",
    "editing-studio storyboard state <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard upsert-plans <request.json>",
    "editing-studio storyboard check <project-id> [--composition-id <id>] [--act <act-id>] [--for-transfer]",
    "editing-studio storyboard present <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard events <project-id> [--composition-id <id>] [--after <seq>] [--wait-ms <ms>]",
    "editing-studio storyboard claim-next <project-id> [--composition-id <id>] [--agent-id <id>]",
    "editing-studio storyboard submit <project-id> <comment-id> --explanation <text> [--agent-id <id>]",
    "editing-studio storyboard require-approved <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard audit-mark <project-id> [--composition-id <id>] [--act <act-id>] [--note <text>]",
    "editing-studio storyboard render-sheet <project-id> [--composition-id <id>] [--act <act-id>] [--per-page <n>] [--width <px>]",
    "editing-studio storyboard animatic <project-id> [--composition-id <id>]",
    "editing-studio storyboard drift <project-id> [--composition-id <id>]",
    "editing-studio storyboard policy <project-id> [--pause <true|false>]",
    "editing-studio voice-image check <project-id> [--composition-id <id>]",
    "editing-studio voice-image look <project-id> [--composition-id <id>]",
    "editing-studio voice-image capture <project-id> [--composition-id <id>]",
    "editing-studio voice-image observe <request.json>",
];

pub fn frame_review_thumbnail_export(
    request_path: &str,
    dry_run_flag: bool,
) -> Result<(), String> {
    let req: crate::editing_studio::thumbnail_composer::ThumbnailExportRequest =
        read_json(request_path, 24 * 1024 * 1024)?;
    let result = crate::editing_studio::thumbnail_composer::export_project_thumbnail(
        &req,
        dry_run_flag || req.dry_run,
    )?;
    print_json(&result)
}

pub fn script_visuals_capabilities() -> Result<(), String> {
    print_json(&script_visuals::capabilities())
}

pub fn catalog() -> Result<serde_json::Value, String> {
    Ok(json!({
        "id": "editing-studio",
        "title": "Studio de montage",
        "status": "available",
        "project_scope": "explicit_project_id_required",
        "review_policy": "Each design scene requires exactly 12 distinct images sequenced 1 through 12; revisions of one frame do not count. Agents may propose corrections; only the user can approve the board or resolve comments.",
        "required_design_frames_per_scene": 12,
        "design_frame_sequence": "1..=12",
        "claim_lease_minutes": 15,
        "timeline": {
            "time_unit": "microseconds",
            "source_mapping": "video: source_in_us + round((timeline_time_us - start_us) * playback_rate); audio: source_in_us + (timeline_time_us - start_us)",
            "video_playback_rate": {"minimum": 0.25, "maximum": 4.0, "default": 1.0, "changes_timeline_duration": true, "preserves_source_in_and_out": true, "embedded_audio_follows_video_rate": true, "separate_audio_clips_follow_video_rate": false},
            "video_overlap": "same_track_rejected_cross_track_allowed",
            "cut_candidates": {"command":"editing-studio timeline cut-candidates <request.json>","read_only":true,"scope":"one video clip from a native composition","signals":["FFmpeg visual scene-change candidates"],"candidate_limit":200,"requires_expected_revision":true,"example_clip_ids":"optional clips from the same video asset","does_not_infer_semantic_boundaries":true},
            "cut_candidates_request": {"project_id":"project-id","composition_id":"composition-id","expected_revision":1,"clip_id":"remaining-video-clip-id","example_clip_ids":["first-segment-id","second-segment-id"]},
            "preview_video_layers": "single_active_video_clip",
            "track_order": "array_order_top_to_bottom; larger_index_is_higher_z_order",
            "animation_frame_unit": "zero_based_frame_offset_from_clip_start",
            "animation_curve": "cubic_bezier_x1_y1_x2_y2",
            "animation_curve_handle_ranges": {"x": [0, 1], "y": [-8, 8]},
            "actions": [
                {"action":"split","fields":["clip_id","at_us"],"requires_expected_asset_hash_for_video":true},
                {"action":"trim","fields":["clip_id","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"set_bounds","fields":["clip_id","start_us","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"move","fields":["clip_id","start_us"]},
                {"action":"delete","fields":["clip_id","ripple"],"ripple_default":false},
                {"action":"delete_with_track_ripple","fields":["clip_id","track_id"],"ripple_scope":"designated_track_only"},
                {"action":"remove_ranges","fields":["clip_id","ranges"],"ranges_format":"[[start_us, end_us], ...]","ranges_must_ascend":true,"ripple_scope":"every_track","requires_expected_asset_hash_for_video":true},
                {"action":"keep_range","fields":["clip_id","source_in_us","duration_us"],"applies_to":["video","audio"]},
                {"action":"set_playback_rate","fields":["clip_id","playback_rate"],"applies_to":["video"],"range":[0.25,4.0],"preserves_source_in_and_out":true},
                {"action":"set_aspect_ratio","fields":["aspect_ratio"],"values":["16:9","9:16"],"changes":["composition_canvas","preview","final_render"],"preserves_timeline_and_clip_keyframes":true},
                {"action":"set_fit_mode","fields":["clip_id","fit_mode"],"values":["contain","cover"],"applies_to":["video"],"preserves_source_aspect_ratio":true},
                {"action":"set_framing_mode","fields":["clip_id","fit_mode","background_mode"],"values":{"fit_mode":["contain","cover"],"background_mode":["none","blur","solid_color"]},"applies_to":["video"]},
                {"action":"set_canvas_background_color","fields":["clip_id","color"],"color_format":"#RRGGBB","applies_to":["video"]},
                {"action":"move_image_sequencer_boundary","fields":["instance_id","left_slot_id","right_slot_id","boundary_us"],"slots_must_be_adjacent":true,"keeps_positive_durations":true},
                {"action":"add_image_sequencer","fields":["instance_id","track_id","start_us","asset_ids","layout","pacing_mode","cadence_us","motion_style","transition_style","effect_style","accent_color"],"asset_ids_must_be_imported_images":true,"track_must_exist_and_be_unlocked":true,"cadence_us_range":[250000,3000000],"render_support_is_validated":true},
                {"action":"update_image_sequencer","fields":["instance_id","layout","pacing_mode","cadence_us","motion_style","transition_style","effect_style","accent_color","is_collapsed"],"requires_at_least_one_field":true,"recalculates_timing_on_pacing_change":true},
                {"action":"edit_image_sequencer_slots","fields":["instance_id","operation"],"operations":["add_slot","remove_slot","reorder_slot","set_slot"],"indices_zero_based":true,"preserves_positive_slot_durations":true},
                {"action":"assemble_video_ab","fields":["clip_a_id","clip_b_id","pattern","duration_a_us","duration_b_us","audio_mode"],"patterns":["regular","asymmetric","crescendo"],"audio_modes":["mute","keep_audio_a","alternate"],"delegates_to":"Composition::assemble_video_ab_with_options"},
                {"action":"add_marker","fields":["marker_id","time_us","label"]},
                {"action":"delete_marker","fields":["marker_id"]},
                {"action":"add_clip_effect","fields":["clip_id","effect_id","kind","intensity"],"applies_to":["video","image","text","graphic","quiz"],"kind_values":["grayscale","sepia","gaussian_blur","drop_shadow","glow","color_adjust","vignette"]},
                {"action":"set_clip_effect_intensity","fields":["clip_id","effect_id","intensity"]},
                {"action":"set_clip_effect_enabled","fields":["clip_id","effect_id","enabled"]},
                {"action":"remove_clip_effect","fields":["clip_id","effect_id"]},
                {"action":"set_clip_blend_mode","fields":["clip_id","blend_mode"],"applies_to":["video","image","text","graphic","quiz"],"blend_modes":["normal","add","multiply","screen","darken","lighten"]},
                {"action":"set_clip_mask","fields":["clip_id","mask"],"applies_to":["video","image","text","graphic","quiz"],"shapes":["rectangle","rounded_rect","ellipse"],"null_removes_mask":true},
                {"action":"create_transform_group","fields":["group_id","name","member_clip_ids"],"keyframe_target":"group_id"},
                {"action":"delete_transform_group","fields":["group_id"],"removes_group_keyframes":true},
                {"action":"set_clip_variation","fields":["clip_ids","variation","enabled"],"variation_values":["flip_horizontal","reframe_crop","slow_zoom","subtle_look","mute_source_audio"]},
                {"action":"set_clips_enabled","fields":["clip_ids","enabled"]},
                {"action":"extract_video_audio","fields":["video_clip_id","audio_clip_id","target_track_id"],"silences_source":true},
                {"action":"replace_clip_asset","fields":["clip_id","new_asset_id"],"leaves_sibling_clips_untouched":true},
                {"action":"add_track","fields":["track_id","name"]},
                {"action":"rename_track","fields":["track_id","name"]},
                {"action":"move_track","fields":["track_id","index"],"index_base":0},
                {"action":"delete_track","fields":["track_id"],"empty_track_only":true},
                {"action":"set_track_state","fields":["track_id","locked","visible","muted"]},
                {"action":"set_clip_track","fields":["clip_id","track_id"]},
                {"action":"set_keyframe","fields":["clip_id","property","frame","value","interpolation"],"upsert_key":"clip_id+property+frame"},
                {"action":"remove_keyframe","fields":["clip_id","property","frame"]},
                {"action":"set_render_engine","fields":["render_engine"],"values":["native_unified"]},
                {"action":"set_frame_rate","fields":["fps_num","fps_den"],"maximum_fps":120,"rejects_zero_components":true},
                {"action":"set_dimensions","fields":["width","height"],"even_dimensions_range":[2,8192],"recomputes_aspect_ratio":true},
                {"action":"set_creative_cost_profile","fields":["cost_profile"],"values":["light","balanced","cinematic"]},
                {"action":"update_image_clip","fields":["clip_id","start_us","duration_us","design_frame_id","scene_id","auto_timing"],"requires_at_least_one_optional_field":true,"explicit_null_clears_design_frame_id_or_scene_id":true,"same_track_overlap_rejected":true},
                {"action":"trim_design_clip_ripple","fields":["clip_id","duration_us"],"minimum_duration_us":10000,"ripples_later_v1_clips":true,"requires_design_frame":true},
                {"action":"trim_design_clip_roll_start","fields":["clip_id","start_us"],"keeps_clip_end_fixed":true,"adjusts_contiguous_previous_v1_clip":true,"requires_design_frame":true},
                {"action":"remove_asset","fields":["asset_id","remove_referencing_clips"],"remove_referencing_clips_default":false,"clears_sequencer_slots":true},
                {"action":"duplicate_track","fields":["track_id","new_track_id","insert_after_track_id","paste_timing","playhead_us"],"paste_timing_values":["preserve_original_timecodes","at_playhead"],"returns_new_track_id":true},
                {"action":"copy_track_to_track","fields":["source_track_id","target_track_id","paste_timing","playhead_us"],"rejects_same_source_and_target":true,"paste_timing_values":["preserve_original_timecodes","at_playhead"]},
                {"action":"set_template_instance_collapsed","fields":["instance_id","collapsed"],"delegates_to":"Composition::set_template_instance_collapsed"},
                {"action":"isolate_template_component","fields":["instance_id","component_track"],"hides_other_instance_tracks":true,"refuses_locked_tracks":true},
                {"action":"remove_template_component","fields":["instance_id","component_track"],"removes_clips_and_empty_track":true,"refuses_locked_tracks":true},
                {"action":"extract_template_component","fields":["instance_id","component_track"],"keeps_layers_as_free_clips":true,"preserves_timecodes":true},
                {"action":"remove_template_instance","fields":["instance_id"],"removes_every_member_clip_and_empty_tracks":true},
                {"action":"add_text_clip","fields":["clip_id","track_id","start_us","duration_us","text","preset","font_size_px","color_hex","x_percent","y_percent","alignment","bold","box_style"],"preset_values":["default","main_title","subtitle","accent_badge","framed_callout","highlight_yellow"],"font_size_px_range":[8.0,512.0],"position_percent_range":[0.0,100.0]},
                {"action":"update_text_clip","fields":["clip_id","text","font_size_px","color_hex","x_percent","y_percent","alignment","bold","box_style"],"requires_at_least_one_field":true,"null_box_style_removes_the_card":true},
                {"action":"add_graphic_clip","fields":["clip_id","track_id","start_us","duration_us","label","color_hex","x_percent","y_percent","box_style"],"position_percent_range":[0.0,100.0],"text_content":false},
                {"action":"update_graphic_clip","fields":["clip_id","label","color_hex","x_percent","y_percent","box_style"],"requires_at_least_one_field":true,"text_content":false},
                {"action":"set_audio_clip","fields":["clip_id","kind","gain","fade_in_us","fade_out_us","narration_text"],"requires_at_least_one_field":true,"gain_range":[0.0,4.0],"fades_within_clip_duration":true},
                {"action":"duplicate_clip","fields":["clip_id","new_clip_id","start_us","track_id"],"applies_to":["video","image","text","graphic","quiz","audio"],"copies":["playback_rate","visual_fit_modes","canvas_background_modes","canvas_background_colors","clip_effects","clip_visual_variations","source_audio_muted_clip_ids","disabled_clip_ids","keyframes"],"default_start_us":"source_end"},
                {"action":"link_clip_group","fields":["clip_ids"]},
                {"action":"unlink_clip_group","fields":["clip_ids"],"detaches_template_instances":true}
            ],
            "sequence_actions": [
                {"action":"create","fields":["sequence_id","name"]},
                {"action":"add_clip","fields":["sequence_id","clip_id"],"rejects_clip_already_in_a_sequence":true},
                {"action":"reorder_clip","fields":["sequence_id","clip_id","index"],"index_base":0,"reflows_contiguous_timeline":true},
                {"action":"move_clip","fields":["sequence_id","clip_id","index","track_id","target_start_us"],"index_base":0,"target_start_us_translates_the_sequence":true}
            ],
            "sequence_request": {"project_id":"...","composition_id":"...","expected_revision":1,"sequence_operations":[{"action":"create","sequence_id":"seq-main","name":"Fil principal"}]},
            "quiz": {
                "command": "editing-studio quiz apply <request.json>",
                "actions": ["add", "update", "delete", "unpack"],
                "revision_checked": true,
                "portrait_only": true,
                "duration_seconds": {"minimum": crate::quiz_video::MIN_DURATION_SECONDS, "maximum": crate::quiz_video::MAX_DURATION_SECONDS, "out_of_range": "clamped"},
                "guide": "backend/desktop/docs/agent-first/quiz-studio-commands.md"
            },
            "animation_properties": {
                "visual": ["position_x","position_y","scale_x","scale_y","rotation_degrees","opacity"],
                "interpolation": ["hold","linear","cubic_bezier"]
            },
            "insert_media_request": {"project_id":"...","composition_id":"...","expected_revision":1,"expected_media_revision":1,"media_id":"desktop-asset:...","track_id":"track-1","start_us":0,"source_in_us":0,"duration_us":3000000,"playback_rate":1.0,"fit_mode":"cover","audio_kind":"effect","gain":0.8},
            "asset_commands": {
                "import": "editing-studio timeline import-asset <request.json>",
                "replace_missing": "editing-studio timeline replace-missing-asset <request.json>",
                "remove": "editing-studio timeline remove-asset <request.json>",
                "revision_checked": true,
                "optional_expected_sha256": "64 caractères hexadécimaux comparés sans sensibilité à la casse"
            },
            "transfer_track_command": "editing-studio timeline transfer-track <request.json>",
            "transfer_track_request": {"project_id":"...","source_composition_id":"...","expected_source_revision":1,"track_id":"...","mode":"copy|move","target_composition_id":"...","expected_target_revision":1,"create_new_chronology":false,"new_chronology_name":null,"paste_timing":"preserve_original_timecodes|at_playhead","playhead_us":0},
            "transfer_track_destination_rule": "target_composition_id et expected_target_revision ensemble, ou create_new_chronology=true ; la cible doit différer de la source",
            "create_request": {"project_id":"...","name":"Montage principal","source_path":"C:/media/source.mp4","aspect_ratio":"9:16","fit_mode":"cover"},
            "video_split_edit_request": {"project_id":"...","composition_id":"...","expected_revision":1,"expected_asset_hashes":{"video-asset-id":"sha256-from-timeline-show"},"operations":[{"action":"split","clip_id":"remaining-video-clip-id","at_us":5000000}]},
            "edit_request": {"project_id":"...","composition_id":"...","expected_revision":1,"operations":[{"action":"set_keyframe","clip_id":"...","property":"opacity","frame":0,"value":0,"interpolation":{"kind":"cubic_bezier","x1":0.25,"y1":0.1,"x2":0.25,"y2":1}}]},
            "image_sequencer_add_request": {"project_id":"...","composition_id":"...","expected_revision":1,"operations":[{"action":"add_image_sequencer","track_id":"track-1","start_us":0,"asset_ids":["image-1","image-2"],"layout":"full_bleed","pacing_mode":"fixed_cadence","cadence_us":500000}]},
            "image_sequencer_slot_edit_request": {"project_id":"...","composition_id":"...","expected_revision":1,"operations":[{"action":"edit_image_sequencer_slots","instance_id":"sequencer-1","operation":{"action":"add_slot","asset_id":"image-3","index":1,"duration_us":750000,"label":"Détail"}}]},
            "video_ab_request": {"project_id":"...","composition_id":"...","expected_revision":1,"operations":[{"action":"assemble_video_ab","clip_a_id":"clip-a","clip_b_id":"clip-b","pattern":"crescendo","duration_a_us":1500000,"duration_b_us":1000000,"audio_mode":"mute"}]}
        },
        "text_audio": {
            "schema_version": crate::editing_studio::TEXT_AUDIO_SCHEMA_VERSION,
            "timing_unit": "microseconds",
            "recipes": ["fade", "slide", "group_reveal", "word_reveal", "word_emphasis", "frame_reveal"],
            "review_states": ["to_prepare", "in_progress", "needs_review", "reviewed"],
            "commands": text_audio::COMMANDS,
            "operation_catalogue": text_audio::catalogue(),
            "creative_proposals": creative_proposals::capabilities()?,
        },
        "script_visuals": script_visuals::capabilities(),
        "skills": {
            "commands": skills::COMMANDS,
            "sections": ["text_motion", "video_montage", "audio"],
            "catalogue_source": "same profile-local catalogue as the Studio skill manager",
            "hard_delete": "requires --confirm (CLI) or confirm=true (live studio_skills_control)",
            "render_prompt": "shares build_skill_copy_prompt with the Studio skill cards",
            "request_schemas": [
                "schemas/skills-edit-request.v1.schema.json",
                "schemas/skills-render-prompt.v1.schema.json"
            ],
        },
        "code_artefacts": code_artefacts::capabilities(),
        "pipeline": pipeline::capabilities_value(),
        "library_routing": [
            {"library":"Catalogue médias du projet","use":"Choisir les vidéos, images et sons à placer dans Timeline.","commands":["media list <project-id>","media search <project-id> <query>","editing-studio timeline insert-media <request.json>"]},
            {"library":"Rendus","use":"Lire et comparer les versions déjà exportées; ce n’est pas le bac des médias à insérer.","commands":["editing-studio renders <project-id> <offset> <limit>","editing-studio versions <project-id> <render-id> <offset> <limit>"]},
            {"library":"Texte & audio","use":"Consulter les six recettes puis les appliquer ou les vérifier sur une composition via editing-studio text-audio.","commands":["editing-studio text-audio capabilities","editing-studio text-audio show <project-id> <composition-id>","editing-studio text-audio edit <request.json>","editing-studio text-audio check <project-id> <composition-id>"]},
            {"library":"Motion","use":"Utiliser `editing-studio motion capabilities` pour choisir le niveau créatif adapté (Natif, VectorRig, CodeMotion GSAP/Three, Externe), valider avec `validate` et inspecter les frames avec `preview-frames`.","commands":["editing-studio motion capabilities","editing-studio motion validate <spec.json>","editing-studio motion preview-frames <request.json>","motion catalog","motion templates catalog"]}
        ],
        "commands": COMMANDS,
        "json_schema_version": SCHEMA_VERSION,
    }))
}

pub fn renders(project_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "renders": store.list_renders(project_id, offset, limit)?,
    }))
}

pub fn versions(
    project_id: &str,
    render_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "render_id": render_id,
        "versions": store.versions_for_project(project_id, render_id, offset, limit)?,
    }))
}

pub fn frames(project_id: &str, version_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    store.comments(project_id, version_id, 0, 1)?;
    let version = store.version(version_id)?;
    let media_path = Path::new(&version.storage_path);
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de cette version a changé; son index précis est refusé.".into());
    }
    let (info, index) = inspect_media(media_path)?;
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de cette version a changé pendant l’indexation exacte.".into());
    }
    if info.frame_count != version.frame_count
        || info.time_base_num != version.time_base_num
        || info.time_base_den != version.time_base_den
    {
        return Err("L’index du fichier ne correspond plus aux métadonnées de la version.".into());
    }
    let start =
        usize::try_from(offset).map_err(|_| "offset trop grand pour cet index d’images.")?;
    let end = start.saturating_add(limit as usize).min(index.points.len());
    let frames = index.points.get(start..end).unwrap_or_default();
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "version_id": version_id,
        "offset": offset,
        "limit": limit,
        "total": index.points.len(),
        "next_offset": (end < index.points.len()).then_some(end),
        "frames": frames,
    }))
}

pub fn present(request_path: &str) -> Result<(), String> {
    let request: PresentRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.origin != "agent" {
        return Err("editing-studio present exige origin: agent.".into());
    }
    let mut store = StudioStore::open()?;
    let version = present_media(&mut store, &request, "agent")?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "presented": true,
        "project_id": request.project_id,
        "render_id": version.render_id,
        "version": version,
    }))
}

pub fn comments(
    project_id: &str,
    version_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "version_id": version_id,
        "comments": store.comments(project_id, version_id, offset, limit)?,
    }))
}

pub fn list_batches(project_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = StudioStore::open()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "correction_batches": store.list_batches(project_id, offset, limit)?,
        "targeted_edits": store.list_targeted_edits(project_id, offset, limit)?,
    }))
}

pub fn show_batch(project_id: &str, batch_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    if let Some(batch) = store.targeted_edit(project_id, batch_id)? {
        return print_correction_batch(&batch);
    }
    let batch = store.batch(batch_id)?;
    require_project(&batch, project_id)?;
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

pub fn claim_next(project_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    // Une retouche demandée depuis l'aperçu attend une réponse tout de suite : elle passe d'abord.
    if let Some(batch) = store.claim_next_targeted_edit(project_id, agent_id)? {
        notify_targeted_edits(&store, project_id);
        return print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "project_id": project_id,
            "claimed": true,
            "correction_batch": batch,
        }));
    }
    let correction_batch = store.claim_next(project_id, agent_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "claimed": correction_batch.is_some(),
        "correction_batch": correction_batch,
    }))
}

pub fn renew(project_id: &str, batch_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    if store.targeted_edit(project_id, batch_id)?.is_some() {
        return print_correction_batch(&store.renew_targeted_edit(project_id, batch_id, agent_id)?);
    }
    let batch = store.renew_claim(project_id, batch_id, agent_id)?;
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

pub fn release(project_id: &str, batch_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    if store.targeted_edit(project_id, batch_id)?.is_some() {
        let batch = store.release_targeted_edit(project_id, batch_id, agent_id)?;
        notify_targeted_edits(&store, project_id);
        return print_correction_batch(&batch);
    }
    let batch = store.release_claim(project_id, batch_id, agent_id)?;
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorrectionSubmission {
    schema_version: u32,
    project_id: String,
    batch_id: String,
    agent_id: String,
    version_id: String,
    results: Vec<CorrectionResult>,
}

fn print_correction_batch(batch: &impl Serialize) -> Result<(), String> {
    print_json(&json!({ "schema_version": SCHEMA_VERSION, "correction_batch": batch }))
}

/// Met à jour le compteur de retouches en attente dans l'application ouverte.
fn notify_targeted_edits(store: &StudioStore, project_id: &str) {
    if let Ok(pending_count) = store.pending_targeted_edits(project_id) {
        crate::events::cli_notify::notify_event(
            "studio.corrections.updated",
            json!({ "projectId": project_id, "pendingCount": pending_count }),
        );
    }
}

/// Dépose une retouche ciblée, comme le bouton « ✦ Retoucher » de l'aperçu.
pub fn submit_targeted(request_path: &str) -> Result<(), String> {
    let request: TargetedEditRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let receipt = StudioStore::open()?.submit_targeted_edit(&request)?;
    crate::events::cli_notify::notify_event(
        "studio.corrections.updated",
        json!({ "projectId": request.project_id, "pendingCount": receipt.pending_count }),
    );
    print_json(&json!(receipt))
}

pub fn submit(request_path: &str) -> Result<(), String> {
    let raw: Value = read_json(request_path, MAX_SUBMISSION_BYTES)?;
    // Une retouche ciblée porte sur la timeline : sa remise n'a pas de version de rendu.
    if raw.get("version_id").is_none() && raw.get("outcome").is_some() {
        let outcome: TargetedEditOutcome =
            serde_json::from_value(raw).map_err(|error| format!("Remise invalide : {error}"))?;
        if outcome.schema_version != SCHEMA_VERSION {
            return Err("schema_version doit être égal à 1.".into());
        }
        let mut store = StudioStore::open()?;
        let batch = store.complete_targeted_edit(&outcome)?;
        notify_targeted_edits(&store, &outcome.project_id);
        return print_json(
            &json!({ "schema_version": SCHEMA_VERSION, "submitted": true, "correction_batch": batch }),
        );
    }
    let submission: CorrectionSubmission =
        serde_json::from_value(raw).map_err(|error| format!("Remise invalide : {error}"))?;
    if submission.schema_version != SCHEMA_VERSION {
        return Err("schema_version doit être égal à 1.".into());
    }
    if submission.results.is_empty() {
        return Err("La remise doit contenir au moins un résultat de correction.".into());
    }
    let mut store = StudioStore::open()?;
    let version = store.version(&submission.version_id)?;
    let media_path = Path::new(&version.storage_path);
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de la nouvelle version a changé depuis sa présentation.".into());
    }
    let (info, verification_index) = inspect_media(media_path)?;
    if !hash_file(media_path)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le fichier de correction a changé pendant sa vérification.".into());
    }
    if info.frame_count != version.frame_count
        || info.width != version.width
        || info.height != version.height
        || info.time_base_num != version.time_base_num
        || info.time_base_den != version.time_base_den
    {
        return Err(
            "Les métadonnées du média ne correspondent plus à la version enregistrée.".into(),
        );
    }
    let batch = store.submit_correction(
        &submission.project_id,
        &submission.batch_id,
        &submission.agent_id,
        &submission.version_id,
        &submission.results,
        &verification_index,
    )?;
    print_json(
        &json!({ "schema_version": SCHEMA_VERSION, "submitted": true, "correction_batch": batch }),
    )
}

pub fn design_board(project_id: &str) -> Result<(), String> {
    let store = DesignStore::open()?;
    let board = store.board(project_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"board":board}))
}

pub fn design_require_approved(project_id: &str) -> Result<(), String> {
    let store = DesignStore::open()?;
    let approval = store.require_current_approval(project_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"approval":approval}))
}

pub fn design_plan(request_path: &str) -> Result<(), String> {
    let request: DesignPlanRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = DesignStore::open()?;
    let receipt = store.plan_scenes(&request)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"plan":receipt}))
}

pub fn design_present(request_path: &str) -> Result<(), String> {
    let request: DesignPresentRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.origin != "agent" {
        return Err("editing-studio design present exige origin: agent; les imports humains passent par le Studio.".into());
    }
    let mut store = DesignStore::open()?;
    let receipt = store.present(&request)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"receipt":receipt}))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DesignSyncCompositionRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    expected_revision: u64,
}

pub fn design_sync_composition(request_path: &str) -> Result<(), String> {
    let request: DesignSyncCompositionRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!("schema_version doit être {SCHEMA_VERSION}."));
    }
    let mut store = StudioStore::open()?;
    let (composition, synced) =
        crate::editing_studio::sync_composition_with_design_board(
            &mut store,
            &request.project_id,
            &request.composition_id,
            request.expected_revision,
        )?;
    let board = DesignStore::open()?.board(&request.project_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": composition.composition_id,
        "synced": synced,
        "board_revision": board.revision,
        "previous_revision": request.expected_revision,
        "saved_revision": composition.revision,
        "composition": composition,
    }))
}

pub fn design_comments(
    project_id: &str,
    revision_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    let (offset, limit) = page(offset, limit)?;
    let store = DesignStore::open()?;
    let comments = store.comments(project_id, revision_id, offset, limit)?;
    print_json(
        &json!({"schema_version":SCHEMA_VERSION,"project_id":project_id,"revision_id":revision_id,"comments":comments}),
    )
}

pub fn design_events(project_id: &str, cursor: &str, wait_ms: &str) -> Result<(), String> {
    let cursor = cursor
        .parse::<i64>()
        .map_err(|_| "after_event_id doit être un entier positif.".to_owned())?;
    let wait_ms = wait_ms
        .parse::<u32>()
        .map_err(|_| "wait_ms doit être compris entre 0 et 30000.".to_owned())?;
    let store = DesignStore::open()?;
    let page = store.events(project_id, cursor, wait_ms)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"events":page}))
}

pub fn design_claim_next(project_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.claim_next(project_id, agent_id)?;
    print_json(
        &json!({"schema_version":SCHEMA_VERSION,"project_id":project_id,"claimed":claim.is_some(),"correction":claim}),
    )
}

pub fn design_acknowledge(project_id: &str, claim_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.acknowledge_claim(project_id, claim_id, agent_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"correction":claim}))
}

pub fn design_renew(project_id: &str, claim_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.renew_claim(project_id, claim_id, agent_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"correction":claim}))
}

pub fn design_release(project_id: &str, claim_id: &str, agent_id: &str) -> Result<(), String> {
    let mut store = DesignStore::open()?;
    let claim = store.release_claim(project_id, claim_id, agent_id)?;
    print_json(&json!({"schema_version":SCHEMA_VERSION,"correction":claim}))
}

fn require_project(batch: &CorrectionBatch, project_id: &str) -> Result<(), String> {
    if batch.project_id == project_id {
        Ok(())
    } else {
        Err("La demande de correction n’appartient pas au projet déclaré.".into())
    }
}

fn page(offset: &str, limit: &str) -> Result<(u32, u32), String> {
    let offset = offset
        .parse::<u32>()
        .map_err(|_| "offset doit être un entier compris entre 0 et 2³²−1.".to_owned())?;
    let limit = limit
        .parse::<u32>()
        .map_err(|_| "limit doit être un entier compris entre 1 et 100.".to_owned())?;
    if limit == 0 {
        return Err("limit doit être supérieur à zéro.".into());
    }
    Ok((offset, limit.min(100)))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &str, max_bytes: u64) -> Result<T, String> {
    let path = Path::new(path);
    let mut input = fs::File::open(path)
        .map_err(|error| format!("Impossible de lire la requête {} : {error}", path.display()))?;
    let metadata = input.metadata().map_err(|error| {
        format!("Impossible de lire les métadonnées de la requête JSON : {error}")
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "Le fichier JSON dépasse la limite de {max_bytes} octets."
        ));
    }
    let bytes = read_bounded(&mut input, max_bytes)
        .map_err(|error| format!("Impossible de lire la requête JSON : {error}"))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("La requête JSON est invalide : {error}"))
}

fn read_bounded(reader: &mut impl Read, max_bytes: u64) -> Result<Vec<u8>, String> {
    let capacity = usize::try_from(max_bytes.min(1024 * 1024)).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(capacity);
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Échec de lecture : {error}"))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(format!("Le flux dépasse la limite de {max_bytes} octets."));
    }
    Ok(bytes)
}

#[cfg(test)]
mod script_visual_bounded_json_tests {
    use super::read_bounded;
    use std::io::Cursor;

    #[test]
    fn bounded_reader_rejects_growth_past_configured_limit() {
        let mut reader = Cursor::new(b"12345678");
        let error = read_bounded(&mut reader, 7).unwrap_err();

        assert!(error.contains("dépasse la limite de 7 octets"));
        assert_eq!(reader.position(), 8);
    }

    #[test]
    fn bounded_reader_accepts_exact_limit() {
        let mut reader = Cursor::new(b"1234567");

        assert_eq!(read_bounded(&mut reader, 7).unwrap(), b"1234567");
    }
}

#[cfg(test)]
mod timeline_catalog_tests {
    use super::COMMANDS;
    use super::catalog;
    use crate::editing_studio::{ImageSequencerSlotEdit, SequenceEdit, TimelineEdit};
    use serde_json::json;
    use std::collections::BTreeSet;

    /// Exhaustive mapping: adding a `TimelineEdit` variant breaks this test
    /// until the catalogue and its sample payload are updated too.
    fn timeline_action(edit: &TimelineEdit) -> &'static str {
        match edit {
            TimelineEdit::Split { .. } => "split",
            TimelineEdit::Trim { .. } => "trim",
            TimelineEdit::SetBounds { .. } => "set_bounds",
            TimelineEdit::Move { .. } => "move",
            TimelineEdit::MoveImageSequencerBoundary { .. } => "move_image_sequencer_boundary",
            TimelineEdit::AddImageSequencer { .. } => "add_image_sequencer",
            TimelineEdit::UpdateImageSequencer { .. } => "update_image_sequencer",
            TimelineEdit::EditImageSequencerSlots { .. } => "edit_image_sequencer_slots",
            TimelineEdit::AssembleVideoAb { .. } => "assemble_video_ab",
            TimelineEdit::Delete { .. } => "delete",
            TimelineEdit::DeleteWithTrackRipple { .. } => "delete_with_track_ripple",
            TimelineEdit::AddMarker { .. } => "add_marker",
            TimelineEdit::DeleteMarker { .. } => "delete_marker",
            TimelineEdit::RemoveRanges { .. } => "remove_ranges",
            TimelineEdit::KeepRange { .. } => "keep_range",
            TimelineEdit::SetPlaybackRate { .. } => "set_playback_rate",
            TimelineEdit::SetAspectRatio { .. } => "set_aspect_ratio",
            TimelineEdit::SetFitMode { .. } => "set_fit_mode",
            TimelineEdit::SetFramingMode { .. } => "set_framing_mode",
            TimelineEdit::SetCanvasBackgroundColor { .. } => "set_canvas_background_color",
            TimelineEdit::AddClipEffect { .. } => "add_clip_effect",
            TimelineEdit::SetClipEffectIntensity { .. } => "set_clip_effect_intensity",
            TimelineEdit::SetClipEffectEnabled { .. } => "set_clip_effect_enabled",
            TimelineEdit::SetClipVariation { .. } => "set_clip_variation",
            TimelineEdit::RemoveClipEffect { .. } => "remove_clip_effect",
            TimelineEdit::SetClipBlendMode { .. } => "set_clip_blend_mode",
            TimelineEdit::SetClipMask { .. } => "set_clip_mask",
            TimelineEdit::CreateTransformGroup { .. } => "create_transform_group",
            TimelineEdit::DeleteTransformGroup { .. } => "delete_transform_group",
            TimelineEdit::SetClipsEnabled { .. } => "set_clips_enabled",
            TimelineEdit::ExtractVideoAudio { .. } => "extract_video_audio",
            TimelineEdit::ReplaceClipAsset { .. } => "replace_clip_asset",
            TimelineEdit::AddTrack { .. } => "add_track",
            TimelineEdit::RenameTrack { .. } => "rename_track",
            TimelineEdit::MoveTrack { .. } => "move_track",
            TimelineEdit::DeleteTrack { .. } => "delete_track",
            TimelineEdit::SetTrackState { .. } => "set_track_state",
            TimelineEdit::SetClipTrack { .. } => "set_clip_track",
            TimelineEdit::SetKeyframe { .. } => "set_keyframe",
            TimelineEdit::RemoveKeyframe { .. } => "remove_keyframe",
            TimelineEdit::SetRenderEngine { .. } => "set_render_engine",
            TimelineEdit::AddTextClip { .. } => "add_text_clip",
            TimelineEdit::UpdateTextClip { .. } => "update_text_clip",
            TimelineEdit::AddGraphicClip { .. } => "add_graphic_clip",
            TimelineEdit::UpdateGraphicClip { .. } => "update_graphic_clip",
            TimelineEdit::SetAudioClip { .. } => "set_audio_clip",
            TimelineEdit::DuplicateClip { .. } => "duplicate_clip",
            TimelineEdit::LinkClipGroup { .. } => "link_clip_group",
            TimelineEdit::UnlinkClipGroup { .. } => "unlink_clip_group",
            TimelineEdit::SetFrameRate { .. } => "set_frame_rate",
            TimelineEdit::SetDimensions { .. } => "set_dimensions",
            TimelineEdit::SetCreativeCostProfile { .. } => "set_creative_cost_profile",
            TimelineEdit::UpdateImageClip { .. } => "update_image_clip",
            TimelineEdit::TrimDesignClipRipple { .. } => "trim_design_clip_ripple",
            TimelineEdit::TrimDesignClipRollStart { .. } => "trim_design_clip_roll_start",
            TimelineEdit::RemoveAsset { .. } => "remove_asset",
            TimelineEdit::DuplicateTrack { .. } => "duplicate_track",
            TimelineEdit::CopyTrackToTrack { .. } => "copy_track_to_track",
            TimelineEdit::SetTemplateInstanceCollapsed { .. } => "set_template_instance_collapsed",
            TimelineEdit::IsolateTemplateComponent { .. } => "isolate_template_component",
            TimelineEdit::RemoveTemplateComponent { .. } => "remove_template_component",
            TimelineEdit::ExtractTemplateComponent { .. } => "extract_template_component",
            TimelineEdit::RemoveTemplateInstance { .. } => "remove_template_instance",
        }
    }

    fn sequence_action(edit: &SequenceEdit) -> &'static str {
        match edit {
            SequenceEdit::Create { .. } => "create",
            SequenceEdit::AddClip { .. } => "add_clip",
            SequenceEdit::ReorderClip { .. } => "reorder_clip",
            SequenceEdit::MoveClip { .. } => "move_clip",
        }
    }

    fn slot_action(edit: &ImageSequencerSlotEdit) -> &'static str {
        match edit {
            ImageSequencerSlotEdit::AddSlot { .. } => "add_slot",
            ImageSequencerSlotEdit::RemoveSlot { .. } => "remove_slot",
            ImageSequencerSlotEdit::ReorderSlot { .. } => "reorder_slot",
            ImageSequencerSlotEdit::SetSlot { .. } => "set_slot",
        }
    }

    const TIMELINE_SAMPLES: &[&str] = &[
        r#"{"action":"split","clip_id":"c1","at_us":1}"#,
        r#"{"action":"trim","clip_id":"c1","source_in_us":0,"duration_us":1}"#,
        r#"{"action":"set_bounds","clip_id":"c1","start_us":0,"source_in_us":0,"duration_us":1}"#,
        r#"{"action":"move","clip_id":"c1","start_us":0}"#,
        r#"{"action":"move_image_sequencer_boundary","instance_id":"s1","left_slot_id":"a","right_slot_id":"b","boundary_us":1}"#,
        r#"{"action":"add_image_sequencer","track_id":"t1","start_us":0,"asset_ids":["image-1"]}"#,
        r#"{"action":"update_image_sequencer","instance_id":"s1","cadence_us":750000}"#,
        r#"{"action":"edit_image_sequencer_slots","instance_id":"s1","operation":{"action":"add_slot","asset_id":"image-1"}}"#,
        r#"{"action":"assemble_video_ab","clip_a_id":"a","clip_b_id":"b","pattern":"asymmetric","duration_a_us":1000000,"duration_b_us":750000,"audio_mode":"alternate"}"#,
        r#"{"action":"delete","clip_id":"c1","ripple":false}"#,
        r#"{"action":"delete_with_track_ripple","clip_id":"c1","track_id":"t1"}"#,
        r#"{"action":"add_marker","marker_id":"m1","time_us":0,"label":"Repère"}"#,
        r#"{"action":"delete_marker","marker_id":"m1"}"#,
        r#"{"action":"remove_ranges","clip_id":"c1","ranges":[[0,1]]}"#,
        r#"{"action":"keep_range","clip_id":"c1","source_in_us":0,"duration_us":1}"#,
        r#"{"action":"set_playback_rate","clip_id":"c1","playback_rate":1.5}"#,
        r#"{"action":"set_aspect_ratio","aspect_ratio":"9:16"}"#,
        r#"{"action":"set_fit_mode","clip_id":"c1","fit_mode":"cover"}"#,
        r#"{"action":"set_framing_mode","clip_id":"c1","fit_mode":"cover","background_mode":"blur"}"#,
        r##"{"action":"set_canvas_background_color","clip_id":"c1","color":"#112233"}"##,
        r#"{"action":"add_clip_effect","clip_id":"c1","effect_id":"e1","kind":"grayscale","intensity":0.5}"#,
        r#"{"action":"set_clip_effect_intensity","clip_id":"c1","effect_id":"e1","intensity":0.4}"#,
        r#"{"action":"set_clip_effect_enabled","clip_id":"c1","effect_id":"e1","enabled":true}"#,
        r#"{"action":"set_clip_variation","clip_ids":["c1"],"variation":"flip_horizontal","enabled":true}"#,
        r#"{"action":"remove_clip_effect","clip_id":"c1","effect_id":"e1"}"#,
        r#"{"action":"set_clip_blend_mode","clip_id":"c1","blend_mode":"screen"}"#,
        r#"{"action":"set_clip_mask","clip_id":"c1","mask":{"shape":"ellipse"}}"#,
        r#"{"action":"create_transform_group","group_id":"grp-1","name":"Groupe","member_clip_ids":["c1"]}"#,
        r#"{"action":"delete_transform_group","group_id":"grp-1"}"#,
        r#"{"action":"set_clips_enabled","clip_ids":["c1"],"enabled":false}"#,
        r#"{"action":"extract_video_audio","video_clip_id":"v1","audio_clip_id":"a1","target_track_id":"t1"}"#,
        r#"{"action":"replace_clip_asset","clip_id":"c1","new_asset_id":"asset-2"}"#,
        r#"{"action":"add_track","track_id":"t1","name":"Piste"}"#,
        r#"{"action":"rename_track","track_id":"t1","name":"Piste"}"#,
        r#"{"action":"move_track","track_id":"t1","index":0}"#,
        r#"{"action":"delete_track","track_id":"t1"}"#,
        r#"{"action":"set_track_state","track_id":"t1","locked":false,"visible":true,"muted":false}"#,
        r#"{"action":"set_clip_track","clip_id":"c1","track_id":"t1"}"#,
        r#"{"action":"set_keyframe","clip_id":"c1","property":"opacity","frame":0,"value":1.0}"#,
        r#"{"action":"remove_keyframe","clip_id":"c1","property":"opacity","frame":0}"#,
        r#"{"action":"set_render_engine","render_engine":"native_unified"}"#,
        r#"{"action":"add_text_clip","track_id":"t1","start_us":0,"duration_us":1000000,"text":"Titre"}"#,
        r#"{"action":"update_text_clip","clip_id":"c1","text":"Titre"}"#,
        r##"{"action":"add_graphic_clip","track_id":"v1","start_us":0,"duration_us":1000000,"label":"Cadre","color_hex":"#ffffff","x_percent":50.0,"y_percent":50.0,"box_style":{}}"##,
        r#"{"action":"update_graphic_clip","clip_id":"g1","x_percent":48.0}"#,
        r#"{"action":"set_audio_clip","clip_id":"c1","gain":0.5}"#,
        r#"{"action":"duplicate_clip","clip_id":"c1","start_us":0}"#,
        r#"{"action":"link_clip_group","clip_ids":["c1","c2"]}"#,
        r#"{"action":"unlink_clip_group","clip_ids":["c1"]}"#,
        r#"{"action":"set_frame_rate","fps_num":30,"fps_den":1}"#,
        r#"{"action":"set_dimensions","width":1080,"height":1920}"#,
        r#"{"action":"set_creative_cost_profile","cost_profile":"balanced"}"#,
        r#"{"action":"update_image_clip","clip_id":"c1","design_frame_id":null}"#,
        r#"{"action":"trim_design_clip_ripple","clip_id":"c1","duration_us":1000000}"#,
        r#"{"action":"trim_design_clip_roll_start","clip_id":"c1","start_us":1000000}"#,
        r#"{"action":"remove_asset","asset_id":"asset-1","remove_referencing_clips":true}"#,
        r#"{"action":"duplicate_track","track_id":"t1","new_track_id":"t2"}"#,
        r#"{"action":"copy_track_to_track","source_track_id":"t1","target_track_id":"t2"}"#,
        r#"{"action":"set_template_instance_collapsed","instance_id":"i1","collapsed":true}"#,
        r#"{"action":"isolate_template_component","instance_id":"i1","component_track":"V_Titre"}"#,
        r#"{"action":"remove_template_component","instance_id":"i1","component_track":"V_Titre"}"#,
        r#"{"action":"extract_template_component","instance_id":"i1","component_track":"V_Titre"}"#,
        r#"{"action":"remove_template_instance","instance_id":"i1"}"#,
    ];

    const SEQUENCE_SAMPLES: &[&str] = &[
        r#"{"action":"create","sequence_id":"s1","name":"Fil"}"#,
        r#"{"action":"add_clip","sequence_id":"s1","clip_id":"c1"}"#,
        r#"{"action":"reorder_clip","sequence_id":"s1","clip_id":"c1","index":1}"#,
        r#"{"action":"move_clip","sequence_id":"s1","clip_id":"c1","index":0,"track_id":"t1","target_start_us":0}"#,
    ];

    const SLOT_SAMPLES: &[&str] = &[
        r#"{"action":"add_slot","asset_id":"image-1"}"#,
        r#"{"action":"remove_slot","slot_id":"slot-1"}"#,
        r#"{"action":"reorder_slot","slot_id":"slot-1","index":0}"#,
        r#"{"action":"set_slot","slot_id":"slot-1","crop_mode":"contain"}"#,
    ];

    fn catalog_action_names(value: &serde_json::Value, key: &str) -> BTreeSet<String> {
        value[key]
            .as_array()
            .expect("catalogue array")
            .iter()
            .map(|entry| {
                entry["action"]
                    .as_str()
                    .expect("action name")
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn catalog_lists_every_timeline_and_sequence_action() {
        let catalog = catalog().expect("editing-studio catalogue");

        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../schemas/agent-capabilities.v1.schema.json"
        ))
        .expect("agent capabilities schema parses");
        let editing_schema = jsonschema::validator_for(&schema["$defs"]["editingStudio"])
            .expect("editing-studio capabilities schema compiles");
        let errs: Vec<String> = editing_schema.iter_errors(&catalog).map(|e| e.to_string()).collect();
        assert!(
            errs.is_empty() && editing_schema.is_valid(&catalog),
            "editing-studio catalogue does not satisfy agent capabilities schema ({}): {catalog}",
            errs.join("; ")
        );

        let parsed_timeline = TIMELINE_SAMPLES
            .iter()
            .map(|sample| {
                let value: serde_json::Value =
                    serde_json::from_str(sample).expect("sample JSON");
                let edit: TimelineEdit =
                    serde_json::from_value(value).unwrap_or_else(|error| panic!("{sample}: {error}"));
                timeline_action(&edit).to_owned()
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            parsed_timeline.len(),
            TIMELINE_SAMPLES.len(),
            "timeline samples must not repeat an action"
        );
        assert_eq!(
            catalog_action_names(&catalog["timeline"], "actions"),
            parsed_timeline
        );

        let parsed_sequence = SEQUENCE_SAMPLES
            .iter()
            .map(|sample| {
                let value: serde_json::Value =
                    serde_json::from_str(sample).expect("sample JSON");
                let edit: SequenceEdit =
                    serde_json::from_value(value).unwrap_or_else(|error| panic!("{sample}: {error}"));
                sequence_action(&edit).to_owned()
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(parsed_sequence.len(), SEQUENCE_SAMPLES.len());
        assert_eq!(
            catalog_action_names(&catalog["timeline"], "sequence_actions"),
            parsed_sequence
        );

        let parsed_slots = SLOT_SAMPLES
            .iter()
            .map(|sample| {
                let value: serde_json::Value =
                    serde_json::from_str(sample).expect("slot sample JSON");
                let edit: ImageSequencerSlotEdit = serde_json::from_value(value)
                    .unwrap_or_else(|error| panic!("{sample}: {error}"));
                slot_action(&edit).to_owned()
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(parsed_slots.len(), SLOT_SAMPLES.len());
        assert_eq!(
            parsed_slots,
            catalog["timeline"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|action| action["action"] == "edit_image_sequencer_slots")
                .unwrap()["operations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|operation| operation.as_str().unwrap().to_owned())
                .collect::<BTreeSet<_>>()
        );

        let catalog_commands = catalog["commands"].as_array().unwrap();
        for command in [
            "editing-studio recap plan <request.json>",
            "editing-studio recap generate <request.json>",
            "editing-studio template show <template-id>",
            "editing-studio script-visuals show <project-id>",
            "editing-studio code-artefacts scan <project-id>",
            "editing-studio code-artefacts classify <request.json>",
            "editing-studio code-artefacts purge <request.json> --confirm",
        ] {
            assert!(COMMANDS.contains(&command), "COMMANDS misses {command}");
            assert!(
                catalog_commands
                    .iter()
                    .any(|entry| entry.as_str() == Some(command)),
                "catalogue misses {command}"
            );
        }
        assert_eq!(catalog["script_visuals"]["show"]["read_only"], true);
        assert_eq!(catalog["code_artefacts"]["scan"]["read_only"], true);
        assert_eq!(
            catalog["code_artefacts"]["purge"]["requires_literal_confirmation_flag"],
            "--confirm"
        );
        assert_eq!(
            catalog["code_artefacts"]["purge"]["fails_closed_on_unverifiable_state"],
            true
        );
        assert_eq!(
            catalog["code_artefacts"]["purge"]["rechecks_fingerprint_immediately_before_delete"],
            true
        );
        assert_eq!(
            catalog["code_artefacts"]["classify"]["creative_role_values"],
            json!([
                "a_roll",
                "b_roll",
                "typography",
                "audio_narration",
                "tooling_utility",
                "template_reusable",
                "discarded_draft"
            ])
        );
    }
}
