//! Pont JSON-RPC `studio.storyboard.*` pour la vue Storyboard 3 distances & la supervision agent.

use serde_json::{Value, json};
use std::collections::HashSet;

use crate::active_planner::store::ActivePlannerStore;
use crate::editing_studio::storyboard::{
    SHORT_FORM_UNIFIED_MAX_US, STORYBOARD_SCHEMA_VERSION, StoryboardAnchor, StoryboardBoardState,
    StoryboardPlanMetaInput, StoryboardWordRange,
    check::{detect_montage_drift, evaluate_storyboard},
    derive_plans_from_document,
    sheet::{
        build_animatic_plan, ensure_plan_composite_preview, render_storyboard_sheets,
        storyboard_cache_dir,
    },
    store::{NewStoryboardComment, StoryboardStore},
    summarize_acts,
};
use crate::editing_studio::{Composition, ScriptVisualDocument, StudioStore};
use crate::storage::Database;

type RpcResult = Result<Value, (&'static str, String)>;

fn pause_setting_key(project_id: &str) -> String {
    format!("storyboard.pause_after.{project_id}")
}

pub fn read_pause_after_storyboard(project_id: &str) -> bool {
    if let Ok(planner) = ActivePlannerStore::open()
        && let Ok(val) = planner.get_review_policy("project", Some(project_id), None)
        && let Some(flag) = val["effectivePolicy"]["pauseAfterStoryboard"].as_bool()
    {
        return flag;
    }
    Database::open()
        .ok()
        .and_then(|db| db.setting_value(&pause_setting_key(project_id)).ok().flatten())
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn write_pause_after_storyboard(project_id: &str, enabled: bool) -> Result<bool, String> {
    if let Ok(mut planner) = ActivePlannerStore::open()
        && let Ok(current) = planner.get_review_policy("project", Some(project_id), None)
    {
        let mut policy = current["effectivePolicy"].clone();
        if let Some(obj) = policy.as_object_mut() {
            obj.insert("pauseAfterStoryboard".to_owned(), json!(enabled));
            planner
                .set_review_policy("project", Some(project_id), None, &policy)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
        }
    }
    let mut db = Database::open()?;
    db.set_setting_value(&pause_setting_key(project_id), &json!(enabled))?;
    Ok(enabled)
}

fn opt_str(params: &Value, camel: &str, snake: &str) -> Option<String> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn required_str(params: &Value, camel: &str, snake: &str) -> Result<String, (&'static str, String)> {
    opt_str(params, camel, snake).ok_or((
        "invalid_params",
        format!("Paramètre requis manquant : {camel}."),
    ))
}

fn load_context(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<(ScriptVisualDocument, Option<Composition>, String), (&'static str, String)> {
    let store = StudioStore::open().map_err(|e| ("store_open_failed", e))?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|e| ("compositions_load_failed", e))?;
    let active_comp = composition_id
        .and_then(|cid| compositions.iter().find(|c| c.composition_id == cid))
        .or_else(|| compositions.first())
        .cloned();
    let effective_comp_id = active_comp
        .as_ref()
        .map(|c| c.composition_id.clone())
        .or_else(|| composition_id.map(str::to_owned))
        .unwrap_or_else(|| "main".to_owned());
    let doc = store
        .load_script_visual_document_for_composition(project_id, Some(&effective_comp_id))
        .map_err(|e| ("document_load_failed", e))?
        .unwrap_or_else(|| {
            ScriptVisualDocument::new_for_composition(project_id, Some(&effective_comp_id))
        });
    Ok((doc, active_comp, effective_comp_id))
}

fn aspect_ratio_of(comp: Option<&Composition>) -> String {
    let Some(c) = comp else {
        return "16:9".to_owned();
    };
    if c.height > c.width {
        "9:16".to_owned()
    } else if c.width == c.height {
        "1:1".to_owned()
    } else {
        "16:9".to_owned()
    }
}

pub fn build_board_state(
    project_id: &str,
    composition_id: Option<&str>,
    act_filter: Option<&str>,
) -> Result<StoryboardBoardState, (&'static str, String)> {
    let (doc, comp, comp_id) = load_context(project_id, composition_id)?;
    let sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
    let meta = sb
        .list_plan_meta(project_id, &comp_id)
        .map_err(|e| ("storyboard_load_failed", e))?;
    let verdicts = sb
        .list_verdicts(project_id, &comp_id)
        .map_err(|e| ("storyboard_load_failed", e))?;
    let comments = sb
        .list_comments(project_id, &comp_id)
        .map_err(|e| ("storyboard_load_failed", e))?;
    let opened = sb
        .list_opened_plan_ids(project_id, &comp_id)
        .map_err(|e| ("storyboard_load_failed", e))?;

    let mut plans = derive_plans_from_document(
        &doc,
        comp.as_ref(),
        &meta,
        &verdicts,
        &comments,
        &opened,
    );
    let cache_dir = storyboard_cache_dir(project_id);
    for plan in &mut plans {
        let is_video = plan.video_overlay.is_some()
            || matches!(plan.target_medium.as_str(), "video_clip" | "ai_video_clip");
        let missing_preview = plan
            .preview_image_path
            .as_deref()
            .is_none_or(|p| p.trim().is_empty());
        if (is_video || missing_preview)
            && let Ok(preview) = ensure_plan_composite_preview(&cache_dir, plan, 480, 270)
        {
            plan.preview_image_path = Some(preview.to_string_lossy().into_owned());
        }
    }
    let pause_after = read_pause_after_storyboard(project_id);
    let check = evaluate_storyboard(&mut plans, act_filter, pause_after, false);

    let total_duration_us = plans.iter().map(|p| p.end_us).max().unwrap_or(0);
    let unified_short_mode = total_duration_us > 0 && total_duration_us <= SHORT_FORM_UNIFIED_MAX_US;
    let acts = summarize_acts(&plans, unified_short_mode);

    let attention_plan_ids: Vec<String> = plans
        .iter()
        .filter(|p| {
            p.approval_status == "hesitant"
                || p.open_comment_count > 0
                || !p.warning_codes.is_empty()
        })
        .map(|p| p.plan_id.clone())
        .collect();

    let diffs = sb
        .diff_since_last_visit(project_id, &comp_id, &plans, &comments)
        .unwrap_or_default();
    let drift = detect_montage_drift(&plans, comp.as_ref());

    Ok(StoryboardBoardState {
        schema_version: STORYBOARD_SCHEMA_VERSION,
        project_id: project_id.to_owned(),
        composition_id: comp_id,
        aspect_ratio: aspect_ratio_of(comp.as_ref()),
        total_duration_us,
        unified_short_mode,
        pause_after_storyboard: pause_after,
        plans,
        acts,
        comments,
        attention_plan_ids,
        diff_since_visit_count: diffs.len(),
        drift_count: drift.len(),
        check,
    })
}

pub fn dispatch(method: &str, project_id: &str, params: &Value) -> RpcResult {
    let comp_id_opt = opt_str(params, "compositionId", "composition_id");
    match method {
        "studio.storyboard.state" => {
            let act_filter = opt_str(params, "actId", "act_id");
            let state = build_board_state(project_id, comp_id_opt.as_deref(), act_filter.as_deref())?;
            serde_json::to_value(state).map_err(|e| ("serialization_failed", e.to_string()))
        }
        "studio.storyboard.upsert_plans" => {
            let (_, _, comp_id) = load_context(project_id, comp_id_opt.as_deref())?;
            let raw_plans = params
                .get("plans")
                .cloned()
                .ok_or(("invalid_params", "Le champ `plans` est requis.".to_owned()))?;
            let plans: Vec<StoryboardPlanMetaInput> = serde_json::from_value(raw_plans)
                .map_err(|e| ("invalid_params", format!("Plans storyboard invalides : {e}")))?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let count = sb
                .upsert_plans(project_id, &comp_id, &plans)
                .map_err(|e| ("storyboard_upsert_failed", e))?;
            let state = build_board_state(project_id, Some(&comp_id), None)?;
            Ok(json!({ "ok": true, "upsertedCount": count, "state": state }))
        }
        "studio.storyboard.mark_opened" => {
            let (_, _, comp_id) = load_context(project_id, comp_id_opt.as_deref())?;
            let plan_id = required_str(params, "planId", "plan_id")?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            sb.mark_plan_opened(project_id, &comp_id, &plan_id)
                .map_err(|e| ("storyboard_open_failed", e))?;
            Ok(json!({ "ok": true, "planId": plan_id }))
        }
        "studio.storyboard.check" => {
            let act_filter = opt_str(params, "actId", "act_id");
            let for_transfer = params
                .get("forTransfer")
                .or_else(|| params.get("for_transfer"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut state =
                build_board_state(project_id, comp_id_opt.as_deref(), act_filter.as_deref())?;
            let report = evaluate_storyboard(
                &mut state.plans,
                act_filter.as_deref(),
                state.pause_after_storyboard,
                for_transfer,
            );
            serde_json::to_value(report).map_err(|e| ("serialization_failed", e.to_string()))
        }
        "studio.storyboard.add_comment" => {
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let scope_kind = required_str(params, "scopeKind", "scope_kind")?;
            let body = required_str(params, "body", "body")?;
            let kind = opt_str(params, "kind", "kind").unwrap_or_else(|| "correct".to_owned());
            let act_id = opt_str(params, "actId", "act_id");
            let plan_id = opt_str(params, "planId", "plan_id");
            let target_ids: Vec<String> = params
                .get("targetIds")
                .or_else(|| params.get("target_ids"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let anchor: Option<StoryboardAnchor> = params
                .get("anchor")
                .cloned()
                .filter(|v| !v.is_null())
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| ("invalid_params", format!("Ancrage invalide : {e}")))?;
            let word_range: Option<StoryboardWordRange> = params
                .get("wordRange")
                .or_else(|| params.get("word_range"))
                .cloned()
                .filter(|v| !v.is_null())
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| ("invalid_params", format!("Plage de mots invalide : {e}")))?;
            let before_fp = plan_id.as_deref().and_then(|pid| {
                state
                    .plans
                    .iter()
                    .find(|p| p.plan_id == pid)
                    .map(|p| p.fingerprint.clone())
            });
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let comment = sb
                .add_comment(&NewStoryboardComment {
                    project_id: project_id.to_owned(),
                    composition_id: state.composition_id.clone(),
                    scope_kind,
                    target_ids,
                    act_id,
                    plan_id,
                    kind,
                    body,
                    anchor,
                    word_range,
                    before_fingerprint: before_fp,
                })
                .map_err(|e| ("storyboard_comment_failed", e))?;
            let _ = sb.record_visit_snapshot(project_id, &state.composition_id, &state.plans);
            Ok(json!({ "ok": true, "comment": comment }))
        }
        "studio.storyboard.accept_correction" => {
            let comment_id = required_str(params, "commentId", "comment_id")?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let comment = sb
                .accept_correction(project_id, &comment_id)
                .map_err(|e| ("storyboard_accept_failed", e))?;
            Ok(json!({ "ok": true, "comment": comment }))
        }
        "studio.storyboard.request_rework" => {
            let comment_id = required_str(params, "commentId", "comment_id")?;
            let body = required_str(params, "body", "body")?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let comment = sb
                .request_rework(project_id, &comment_id, &body)
                .map_err(|e| ("storyboard_rework_failed", e))?;
            Ok(json!({ "ok": true, "comment": comment }))
        }
        "studio.storyboard.reopen_comment" => {
            let comment_id = required_str(params, "commentId", "comment_id")?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let comment = sb
                .reopen_comment(project_id, &comment_id)
                .map_err(|e| ("storyboard_reopen_failed", e))?;
            Ok(json!({ "ok": true, "comment": comment }))
        }
        "studio.storyboard.dismiss_comment" => {
            let comment_id = required_str(params, "commentId", "comment_id")?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let comment = sb
                .dismiss_comment(project_id, &comment_id)
                .map_err(|e| ("storyboard_dismiss_failed", e))?;
            Ok(json!({ "ok": true, "comment": comment }))
        }
        "studio.storyboard.set_verdict" => {
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let verdict = required_str(params, "verdict", "verdict")?;
            let note = opt_str(params, "note", "note").unwrap_or_default();
            let act_id = opt_str(params, "actId", "act_id");
            let explicit_ids: HashSet<String> = params
                .get("planIds")
                .or_else(|| params.get("plan_ids"))
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let mut recorded = 0usize;
            for plan in &state.plans {
                let targeted = if !explicit_ids.is_empty() {
                    explicit_ids.contains(&plan.plan_id)
                } else if let Some(aid) = act_id.as_deref() {
                    aid == "all" || plan.act_id == aid
                } else {
                    true
                };
                if targeted {
                    sb.record_verdict(
                        project_id,
                        &state.composition_id,
                        &plan.plan_id,
                        "human",
                        &verdict,
                        &plan.fingerprint,
                        &note,
                    )
                    .map_err(|e| ("storyboard_verdict_failed", e))?;
                    recorded += 1;
                }
            }
            let _ = sb.record_visit_snapshot(project_id, &state.composition_id, &state.plans);
            Ok(json!({ "ok": true, "recordedCount": recorded }))
        }
        "studio.storyboard.approve_act" => {
            let act_id = required_str(params, "actId", "act_id")?;
            let note = opt_str(params, "note", "note").unwrap_or_default();
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let mut recorded = 0usize;
            for plan in &state.plans {
                if act_id == "all" || plan.act_id == act_id {
                    sb.record_verdict(
                        project_id,
                        &state.composition_id,
                        &plan.plan_id,
                        "human",
                        "approved",
                        &plan.fingerprint,
                        &note,
                    )
                    .map_err(|e| ("storyboard_verdict_failed", e))?;
                    recorded += 1;
                }
            }
            let _ = sb.record_visit_snapshot(project_id, &state.composition_id, &state.plans);
            Ok(json!({ "ok": true, "actId": act_id, "recordedCount": recorded }))
        }
        "studio.storyboard.approve_all" => {
            let note = opt_str(params, "note", "note").unwrap_or_default();
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let mut recorded = 0usize;
            for plan in &state.plans {
                sb.record_verdict(
                    project_id,
                    &state.composition_id,
                    &plan.plan_id,
                    "human",
                    "approved",
                    &plan.fingerprint,
                    &note,
                )
                .map_err(|e| ("storyboard_verdict_failed", e))?;
                recorded += 1;
            }
            let _ = sb.record_visit_snapshot(project_id, &state.composition_id, &state.plans);
            Ok(json!({ "ok": true, "recordedCount": recorded }))
        }
        "studio.storyboard.present" => {
            let act_id = opt_str(params, "actId", "act_id");
            let state =
                build_board_state(project_id, comp_id_opt.as_deref(), act_id.as_deref())?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let seq = sb
                .emit_event(
                    project_id,
                    &state.composition_id,
                    "storyboard.presented",
                    "ui",
                    &json!({
                        "actId": act_id,
                        "planCount": state.plans.len(),
                        "pauseAfterStoryboard": state.pause_after_storyboard,
                        "attentionCount": state.attention_plan_ids.len(),
                    }),
                )
                .map_err(|e| ("storyboard_present_failed", e))?;
            Ok(json!({
                "ok": true,
                "eventSeq": seq,
                "projectId": project_id,
                "compositionId": state.composition_id,
                "pauseAfterStoryboard": state.pause_after_storyboard,
                "readyForProduction": state.check.ready_for_production,
            }))
        }
        "studio.storyboard.set_pause_policy" => {
            let enabled = params
                .get("pauseAfterStoryboard")
                .or_else(|| params.get("pause_after_storyboard"))
                .and_then(Value::as_bool)
                .ok_or((
                    "invalid_params",
                    "Le booléen `pauseAfterStoryboard` est requis.".to_owned(),
                ))?;
            let saved = write_pause_after_storyboard(project_id, enabled)
                .map_err(|e| ("storyboard_policy_failed", e))?;
            Ok(json!({ "ok": true, "pauseAfterStoryboard": saved }))
        }
        "studio.storyboard.render_sheet" => {
            let act_filter = opt_str(params, "actId", "act_id");
            let per_page = params
                .get("perPage")
                .or_else(|| params.get("per_page"))
                .and_then(Value::as_u64)
                .unwrap_or(12) as usize;
            let width = params
                .get("width")
                .and_then(Value::as_u64)
                .unwrap_or(1920) as u32;
            let state = build_board_state(project_id, comp_id_opt.as_deref(), act_filter.as_deref())?;
            let filtered: Vec<_> = state
                .plans
                .into_iter()
                .filter(|p| act_filter.as_deref().is_none_or(|a| a == "all" || p.act_id == a))
                .collect();
            let cache_dir = storyboard_cache_dir(project_id);
            let report = render_storyboard_sheets(
                &cache_dir,
                project_id,
                &state.composition_id,
                &filtered,
                per_page,
                width,
            )
            .map_err(|e| ("storyboard_sheet_failed", e))?;
            serde_json::to_value(report).map_err(|e| ("serialization_failed", e.to_string()))
        }
        "studio.storyboard.diff_since_visit" => {
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let diffs = sb
                .diff_since_last_visit(project_id, &state.composition_id, &state.plans, &state.comments)
                .map_err(|e| ("storyboard_diff_failed", e))?;
            Ok(json!({ "ok": true, "count": diffs.len(), "items": diffs }))
        }
        "studio.storyboard.mark_visit" => {
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let count = sb
                .record_visit_snapshot(project_id, &state.composition_id, &state.plans)
                .map_err(|e| ("storyboard_visit_failed", e))?;
            Ok(json!({ "ok": true, "snapshottedCount": count }))
        }
        "studio.storyboard.animatic_plan" => {
            let (doc, comp, comp_id) = load_context(project_id, comp_id_opt.as_deref())?;
            let state = build_board_state(project_id, Some(&comp_id), None)?;
            let cache_dir = storyboard_cache_dir(project_id);
            let animatic = build_animatic_plan(
                &cache_dir,
                project_id,
                &comp_id,
                &doc,
                comp.as_ref(),
                &state.plans,
            )
            .map_err(|e| ("storyboard_animatic_failed", e))?;
            serde_json::to_value(animatic).map_err(|e| ("serialization_failed", e.to_string()))
        }
        "studio.storyboard.drift" => {
            let (_, comp, comp_id) = load_context(project_id, comp_id_opt.as_deref())?;
            let state = build_board_state(project_id, Some(&comp_id), None)?;
            let items = detect_montage_drift(&state.plans, comp.as_ref());
            Ok(json!({ "ok": true, "count": items.len(), "items": items }))
        }
        _ => Err(("unknown_method", format!("Méthode storyboard inconnue : {method}"))),
    }
}
