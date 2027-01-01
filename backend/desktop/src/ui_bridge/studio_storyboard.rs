//! Pont JSON-RPC `studio.storyboard.*` pour la vue Storyboard 3 distances & la supervision agent.

use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;

use crate::active_planner::store::ActivePlannerStore;
use crate::autopilot::store::AutopilotStore;
use crate::editing_studio::storyboard::{
    HOOK_WINDOW_US, SHORT_FORM_UNIFIED_MAX_US, STORYBOARD_SCHEMA_VERSION, StoryboardAnchor,
    StoryboardBoardState, StoryboardPlanMetaInput, StoryboardPlanView, StoryboardWordRange,
    check::{
        StoryboardCheckOptions, StoryboardGateMode, detect_montage_drift,
        evaluate_storyboard_with_options,
    },
    compute_voice_duration_us, count_open_blocking_comments, derive_plans_from_document,
    normalize_storyboard_pause_mode,
    sheet::{
        build_animatic_plan, default_storyboard_zip_filename, ensure_plan_composite_preview,
        export_storyboard_images_zip, preview_dimensions_for_aspect, render_storyboard_sheets,
        storyboard_cache_dir,
    },
    store::{NewStoryboardComment, StoryboardStore},
    storyboard_pause_mode_from_bool, summarize_acts,
};
use crate::editing_studio::{Composition, ScriptVisualDocument, StudioStore};
use crate::storage::Database;

type RpcResult = Result<Value, (&'static str, String)>;

fn pause_setting_key(project_id: &str) -> String {
    format!("storyboard.pause_after.{project_id}")
}

fn pause_mode_setting_key(project_id: &str) -> String {
    format!("storyboard.pause_mode.{project_id}")
}

/// Sélectionne la composition effective de façon unifiée entre UI v2 et CLI agent :
/// 1) composition explicite trouvée dans le projet,
/// 2) première composition du projet (`compositions.first()`),
/// 3) identifiant explicite fourni,
/// 4) repli `"main"` uniquement si le projet n'a encore aucune composition.
pub fn pick_effective_composition(
    compositions: Vec<Composition>,
    composition_id: Option<&str>,
) -> (Option<Composition>, String) {
    let explicit = composition_id.map(str::trim).filter(|s| !s.is_empty());
    let active_comp = explicit
        .and_then(|cid| compositions.iter().find(|c| c.composition_id == cid))
        .or_else(|| compositions.first())
        .cloned();
    let effective_comp_id = active_comp
        .as_ref()
        .map(|c| c.composition_id.clone())
        .or_else(|| explicit.map(str::to_owned))
        .unwrap_or_else(|| "main".to_owned());
    (active_comp, effective_comp_id)
}

/// Construit le nom de fichier ZIP par défaut pour la boîte de dialogue d'export UI.
pub fn default_zip_filename_for_request(project_id: &str, params: &Value) -> String {
    let comp_id_opt = opt_str(params, "compositionId", "composition_id");
    let act_filter = opt_str(params, "actId", "act_id");
    let effective_comp_id = load_context(project_id, comp_id_opt.as_deref())
        .map(|(_, _, cid)| cid)
        .unwrap_or_else(|_| comp_id_opt.unwrap_or_else(|| "main".to_owned()));
    default_storyboard_zip_filename(project_id, &effective_comp_id, act_filter.as_deref())
}

pub fn read_storyboard_pause_mode(project_id: &str) -> String {
    if let Ok(planner) = ActivePlannerStore::open()
        && let Ok(val) = planner.get_review_policy("project", Some(project_id), None)
    {
        if let Some(raw) = val["effectivePolicy"]["storyboardPauseMode"].as_str()
            && let Some(norm) = normalize_storyboard_pause_mode(raw)
        {
            return norm.to_owned();
        }
        if let Some(flag) = val["effectivePolicy"]["pauseAfterStoryboard"].as_bool() {
            return storyboard_pause_mode_from_bool(flag).to_owned();
        }
    }
    if let Ok(db) = Database::open() {
        if let Ok(Some(val)) = db.setting_value(&pause_mode_setting_key(project_id))
            && let Some(raw) = val.as_str()
            && let Some(norm) = normalize_storyboard_pause_mode(raw)
        {
            return norm.to_owned();
        }
        if let Some(flag) = db
            .setting_value(&pause_setting_key(project_id))
            .ok()
            .flatten()
            .and_then(|v| v.as_bool())
        {
            return storyboard_pause_mode_from_bool(flag).to_owned();
        }
    }
    "off".to_owned()
}

pub fn write_storyboard_pause_mode(project_id: &str, mode_raw: &str) -> Result<String, String> {
    let mode = normalize_storyboard_pause_mode(mode_raw).ok_or_else(|| {
        format!(
            "Mode de pause storyboard invalide : {mode_raw} (attendu off | hook_only | full_board)."
        )
    })?;
    let enabled = mode != "off";
    if let Ok(mut planner) = ActivePlannerStore::open()
        && let Ok(current) = planner.get_review_policy("project", Some(project_id), None)
    {
        let mut policy = current["effectivePolicy"].clone();
        if let Some(obj) = policy.as_object_mut() {
            obj.insert("pauseAfterStoryboard".to_owned(), json!(enabled));
            obj.insert("storyboardPauseMode".to_owned(), json!(mode));
            planner
                .set_review_policy("project", Some(project_id), None, &policy)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
        }
    }
    let mut db = Database::open()?;
    db.set_setting_value(&pause_mode_setting_key(project_id), &json!(mode))?;
    db.set_setting_value(&pause_setting_key(project_id), &json!(enabled))?;
    Ok(mode.to_owned())
}

/// Vérifie qu'aucun plan ciblé par une validation humaine n'est une carte de travail
/// provisoire ni un média sans licence déclarée.
pub fn validate_plans_approvable(
    plans: &[&StoryboardPlanView],
) -> Result<(), (&'static str, String)> {
    let working_cards: Vec<u32> = plans
        .iter()
        .filter(|p| p.is_working_card)
        .map(|p| p.sequence)
        .collect();
    if !working_cards.is_empty() {
        return Err((
            "working_card_approval_blocked",
            format!(
                "Impossible de valider : carte(s) de travail provisoire(s) sur le(s) plan(s) {:?}.",
                working_cards
            ),
        ));
    }
    let missing_licenses: Vec<u32> = plans
        .iter()
        .filter(|p| p.media_path.is_some() && !p.rights_declared)
        .map(|p| p.sequence)
        .collect();
    if !missing_licenses.is_empty() {
        return Err((
            "missing_license_approval_blocked",
            format!(
                "Impossible de valider : provenance/licence manquante sur le(s) plan(s) {:?}.",
                missing_licenses
            ),
        ));
    }
    Ok(())
}

/// Garde stricte de correspondance pour la synchro Storyboard -> Décision `◆` (`HG-1`).
/// Ne matche QUE les cartes explicitement taguées `storyboard:*` et cohérentes avec `act_id`.
fn storyboard_decision_matches_act(expected_asset_kind: &str, act_id: Option<&str>) -> bool {
    if !expected_asset_kind.starts_with("storyboard:") {
        return false;
    }
    let Some(target_act) = act_id.map(str::trim).filter(|a| !a.is_empty() && *a != "all") else {
        return true;
    };
    let mut parts = expected_asset_kind.split(':');
    let _prefix = parts.next();
    let _mode = parts.next();
    parts.next() == Some(target_act)
}

fn resolve_matching_storyboard_decision_in_store(
    autopilot: &mut AutopilotStore,
    project_id: &str,
    act_id: Option<&str>,
    note: &str,
) -> Option<String> {
    let pending = autopilot.list_decisions(Some(project_id), Some("pending")).ok()?;
    let matched = pending.into_iter().find(|card| {
        card.stage == "visuals"
            && card.kind == "review_segment"
            && storyboard_decision_matches_act(&card.expected_asset_kind, act_id)
    })?;
    let response_text = if !note.trim().is_empty() {
        note.trim().to_owned()
    } else if let Some(aid) = act_id.map(str::trim).filter(|a| !a.is_empty() && *a != "all") {
        format!("Acte {aid} du Storyboard validé dans le Studio.")
    } else {
        "Storyboard validé dans le Studio.".to_owned()
    };
    autopilot
        .resolve_decision(
            &matched.decision_id,
            &json!({
                "outcome": "approved",
                "responseText": response_text,
            }),
        )
        .ok()?;
    Some(matched.decision_id)
}

fn resolve_matching_storyboard_decision(
    project_id: &str,
    act_id: Option<&str>,
    note: &str,
) -> Option<String> {
    let mut autopilot = AutopilotStore::open().ok()?;
    let resolved_id =
        resolve_matching_storyboard_decision_in_store(&mut autopilot, project_id, act_id, note)?;
    if let Ok(mut planner) = ActivePlannerStore::open() {
        let _ = planner.sync_decisions_if_unlocked(project_id);
    }
    Some(resolved_id)
}

/// Crée une carte de décision `review_segment` dans la Boîte de Décisions (`autopilot_decisions`)
/// pour ramener l'utilisateur directement sur le Storyboard / l'Animatique au bon timecode.
pub fn create_storyboard_review_decision(
    project_id: &str,
    state: &StoryboardBoardState,
    act_id: Option<&str>,
    requested_by: &str,
) -> Option<String> {
    let mut autopilot = AutopilotStore::open().ok()?;
    if let Ok(pending) = autopilot.list_decisions(Some(project_id), Some("pending"))
        && let Some(existing) = pending.into_iter().find(|card| {
            card.stage == "visuals"
                && card.kind == "review_segment"
                && card.expected_asset_kind.starts_with("storyboard:")
        })
    {
        return Some(existing.decision_id);
    }
    let target_act = act_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("all");
    let focus_plan = state
        .plans
        .iter()
        .find(|p| state.attention_plan_ids.iter().any(|id| id == &p.plan_id))
        .or_else(|| {
            state
                .plans
                .iter()
                .find(|p| target_act == "all" || p.act_id == target_act)
        })
        .or_else(|| state.plans.first());
    let target_sec = focus_plan
        .map(|p| (p.start_us.max(0) as f64) / 1_000_000.0)
        .unwrap_or(0.0);
    let mode_label = match state.storyboard_pause_mode.as_str() {
        "hook_only" => "Hook 0–30 s",
        "full_board" => "Storyboard complet",
        _ => "Storyboard",
    };
    let hook_count = state
        .plans
        .iter()
        .filter(|p| p.start_us < HOOK_WINDOW_US)
        .count();
    let title = format!("Relecture Storyboard ({mode_label})");
    let prompt = format!(
        "{} plan(s) prêts (dont {} dans le Hook 0–30 s, {} à vérifier). Ouvre l'Animatique pour valider ou poser tes remarques avant le montage 30 fps.",
        state.plans.len(),
        hook_count,
        state.attention_plan_ids.len()
    );
    let payload = json!({
        "stage": "visuals",
        "kind": "review_segment",
        "title": title,
        "prompt": prompt,
        "options": [],
        "targetScreen": "editing_studio",
        "targetStudioView": "script_visuals",
        "targetTimecodeSec": target_sec,
        "expectedAssetKind": format!("storyboard:animatic:{target_act}"),
        "blocking": state.check.pause_required,
        "requestedByAgent": requested_by
    });
    autopilot
        .request_decision(project_id, &payload)
        .ok()
        .map(|card| card.decision_id)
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

pub fn load_context(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<(ScriptVisualDocument, Option<Composition>, String), (&'static str, String)> {
    let store = StudioStore::open().map_err(|e| ("store_open_failed", e))?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|e| ("compositions_load_failed", e))?;
    let (active_comp, effective_comp_id) = pick_effective_composition(compositions, composition_id);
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
    build_board_state_inner(project_id, composition_id, act_filter, true)
}

/// Construit l'état complet du Storyboard SANS pré-rendre les vignettes 480 px (pour `export_zip`
/// et `render_sheet`, évitant double passe 480→960 et double overlay).
pub fn build_board_state_without_previews(
    project_id: &str,
    composition_id: Option<&str>,
    act_filter: Option<&str>,
) -> Result<StoryboardBoardState, (&'static str, String)> {
    build_board_state_inner(project_id, composition_id, act_filter, false)
}

fn build_board_state_inner(
    project_id: &str,
    composition_id: Option<&str>,
    act_filter: Option<&str>,
    hydrate_previews: bool,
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
    let aspect_ratio = aspect_ratio_of(comp.as_ref());
    if hydrate_previews {
        let cache_dir = storyboard_cache_dir(project_id);
        let (preview_w, preview_h) = preview_dimensions_for_aspect(480, &aspect_ratio);
        for plan in &mut plans {
            let is_video = plan.video_overlay.is_some()
                || matches!(plan.target_medium.as_str(), "video_clip" | "ai_video_clip");
            let missing_preview = plan
                .preview_image_path
                .as_deref()
                .is_none_or(|p| p.trim().is_empty());
            if (is_video || missing_preview)
                && let Ok(preview) =
                    ensure_plan_composite_preview(&cache_dir, plan, preview_w, preview_h)
            {
                plan.preview_image_path = Some(preview.to_string_lossy().into_owned());
            }
        }
    }
    let pause_mode = read_storyboard_pause_mode(project_id);
    let pause_after = pause_mode != "off";
    let open_blocking_comment_count = count_open_blocking_comments(&comments);
    let voice_duration_us = compute_voice_duration_us(comp.as_ref(), &doc);
    let check = evaluate_storyboard_with_options(
        &mut plans,
        &StoryboardCheckOptions {
            act_filter,
            pause_mode: &pause_mode,
            for_transfer_or_export: false,
            gate_mode: StoryboardGateMode::Standard,
            voice_duration_us,
            has_fresh_sheet: None,
            open_blocking_comment_count,
        },
    );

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
        aspect_ratio,
        total_duration_us,
        unified_short_mode,
        pause_after_storyboard: pause_after,
        storyboard_pause_mode: pause_mode,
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
            let (doc, comp, _) = load_context(project_id, Some(&state.composition_id))?;
            let voice_duration_us = compute_voice_duration_us(comp.as_ref(), &doc);
            let open_blocking_comment_count = count_open_blocking_comments(&state.comments);
            let report = evaluate_storyboard_with_options(
                &mut state.plans,
                &StoryboardCheckOptions {
                    act_filter: act_filter.as_deref(),
                    pause_mode: &state.storyboard_pause_mode,
                    for_transfer_or_export: for_transfer,
                    gate_mode: StoryboardGateMode::Standard,
                    voice_duration_us,
                    has_fresh_sheet: None,
                    open_blocking_comment_count,
                },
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
            let targeted_plans: Vec<&StoryboardPlanView> = state
                .plans
                .iter()
                .filter(|plan| {
                    if !explicit_ids.is_empty() {
                        explicit_ids.contains(&plan.plan_id)
                    } else if let Some(aid) = act_id.as_deref() {
                        aid == "all" || plan.act_id == aid
                    } else {
                        true
                    }
                })
                .collect();
            if verdict == "approved" {
                validate_plans_approvable(&targeted_plans)?;
            }
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let mut recorded = 0usize;
            for plan in targeted_plans {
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
            let _ = sb.record_visit_snapshot(project_id, &state.composition_id, &state.plans);
            Ok(json!({ "ok": true, "recordedCount": recorded }))
        }
        "studio.storyboard.approve_act" => {
            let act_id = required_str(params, "actId", "act_id")?;
            let note = opt_str(params, "note", "note").unwrap_or_default();
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let targeted_plans: Vec<&StoryboardPlanView> = state
                .plans
                .iter()
                .filter(|plan| act_id == "all" || plan.act_id == act_id)
                .collect();
            validate_plans_approvable(&targeted_plans)?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let mut recorded = 0usize;
            for plan in targeted_plans {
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
            let resolved_decision_id =
                resolve_matching_storyboard_decision(project_id, Some(&act_id), &note);
            Ok(json!({
                "ok": true,
                "actId": act_id,
                "recordedCount": recorded,
                "resolvedDecisionId": resolved_decision_id,
            }))
        }
        "studio.storyboard.approve_all" => {
            let note = opt_str(params, "note", "note").unwrap_or_default();
            let state = build_board_state(project_id, comp_id_opt.as_deref(), None)?;
            let all_plans: Vec<&StoryboardPlanView> = state.plans.iter().collect();
            validate_plans_approvable(&all_plans)?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let mut recorded = 0usize;
            for plan in all_plans {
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
            let resolved_decision_id = resolve_matching_storyboard_decision(project_id, None, &note);
            Ok(json!({
                "ok": true,
                "recordedCount": recorded,
                "resolvedDecisionId": resolved_decision_id,
            }))
        }
        "studio.storyboard.present" => {
            let act_id = opt_str(params, "actId", "act_id");
            let state =
                build_board_state(project_id, comp_id_opt.as_deref(), act_id.as_deref())?;
            let decision_id = if state.check.pause_required {
                create_storyboard_review_decision(project_id, &state, act_id.as_deref(), "ui")
            } else {
                None
            };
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
                        "storyboardPauseMode": state.storyboard_pause_mode,
                        "attentionCount": state.attention_plan_ids.len(),
                        "decisionId": decision_id,
                    }),
                )
                .map_err(|e| ("storyboard_present_failed", e))?;
            Ok(json!({
                "ok": true,
                "eventSeq": seq,
                "projectId": project_id,
                "compositionId": state.composition_id,
                "pauseAfterStoryboard": state.pause_after_storyboard,
                "storyboardPauseMode": state.storyboard_pause_mode,
                "readyForProduction": state.check.ready_for_production,
                "decisionId": decision_id,
            }))
        }
        "studio.storyboard.set_pause_policy" => {
            let mode_opt = opt_str(params, "storyboardPauseMode", "storyboard_pause_mode");
            let saved_mode = if let Some(raw_mode) = mode_opt {
                write_storyboard_pause_mode(project_id, &raw_mode)
                    .map_err(|e| ("storyboard_policy_failed", e))?
            } else {
                let enabled = params
                    .get("pauseAfterStoryboard")
                    .or_else(|| params.get("pause_after_storyboard"))
                    .and_then(Value::as_bool)
                    .ok_or((
                        "invalid_params",
                        "Le paramètre `storyboardPauseMode` ou `pauseAfterStoryboard` est requis."
                            .to_owned(),
                    ))?;
                write_storyboard_pause_mode(project_id, storyboard_pause_mode_from_bool(enabled))
                    .map_err(|e| ("storyboard_policy_failed", e))?
            };
            Ok(json!({
                "ok": true,
                "pauseAfterStoryboard": saved_mode != "off",
                "storyboardPauseMode": saved_mode,
            }))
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
            let state = build_board_state_without_previews(
                project_id,
                comp_id_opt.as_deref(),
                act_filter.as_deref(),
            )?;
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
                &state.aspect_ratio,
                &filtered,
                per_page,
                width,
            )
            .map_err(|e| ("storyboard_sheet_failed", e))?;
            let mut sb = StoryboardStore::open().map_err(|e| ("storyboard_store_failed", e))?;
            let act_scope = act_filter.as_deref().unwrap_or("all");
            sb.record_sheet_render(
                project_id,
                &state.composition_id,
                act_scope,
                &report.plan_fingerprints_hash,
                &report,
            )
            .map_err(|e| ("storyboard_sheet_record_failed", e))?;
            serde_json::to_value(report).map_err(|e| ("serialization_failed", e.to_string()))
        }
        "studio.storyboard.export_zip" => {
            let act_filter = opt_str(params, "actId", "act_id");
            let width = params
                .get("width")
                .and_then(Value::as_u64)
                .unwrap_or(960) as u32;
            let explicit_output = opt_str(params, "outputPath", "output_path");
            let state = build_board_state_without_previews(
                project_id,
                comp_id_opt.as_deref(),
                act_filter.as_deref(),
            )?;
            let filtered: Vec<_> = state
                .plans
                .into_iter()
                .filter(|p| act_filter.as_deref().is_none_or(|a| a == "all" || p.act_id == a))
                .collect();
            if filtered.is_empty() {
                return Err((
                    "storyboard_empty",
                    "Aucun plan disponible dans le storyboard à exporter.".to_owned(),
                ));
            }
            let cache_dir = storyboard_cache_dir(project_id);
            let raw_dest = if let Some(path_str) = explicit_output {
                PathBuf::from(path_str)
            } else {
                cache_dir.join(default_storyboard_zip_filename(
                    project_id,
                    &state.composition_id,
                    act_filter.as_deref(),
                ))
            };
            let dest_path = if raw_dest
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            {
                raw_dest
            } else {
                let mut os = raw_dest.into_os_string();
                os.push(".zip");
                PathBuf::from(os)
            };
            let report = export_storyboard_images_zip(
                &cache_dir,
                &dest_path,
                project_id,
                &state.composition_id,
                &state.aspect_ratio,
                &filtered,
                width,
            )
            .map_err(|e| ("storyboard_export_zip_failed", e))?;
            let mut out =
                serde_json::to_value(report).map_err(|e| ("serialization_failed", e.to_string()))?;
            if let Some(obj) = out.as_object_mut() {
                obj.insert("ok".to_owned(), json!(true));
                obj.insert("cancelled".to_owned(), json!(false));
            }
            Ok(out)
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
            let state = build_board_state_without_previews(project_id, Some(&comp_id), None)?;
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

#[cfg(test)]
mod approval_guard_tests {
    use super::{
        resolve_matching_storyboard_decision_in_store, storyboard_decision_matches_act,
        validate_plans_approvable,
    };
    use crate::autopilot::store::AutopilotStore;
    use crate::editing_studio::storyboard::StoryboardPlanView;
    use crate::storage::Database;
    use crate::workspace_hub::store::WorkspaceHubStore;
    use serde_json::json;

    fn dummy_plan(seq: u32, working: bool, media: Option<&str>, rights: bool) -> StoryboardPlanView {
        StoryboardPlanView {
            plan_id: format!("plan-{seq:03}"),
            sequence: seq,
            act_id: "act-1".to_owned(),
            act_label: "Acte 1".to_owned(),
            passage_ids: vec!["p-1".to_owned()],
            start_us: 0,
            end_us: 3_000_000,
            duration_us: 3_000_000,
            title: "Plan".to_owned(),
            narration_excerpt: "Texte".to_owned(),
            format_id: "broll".to_owned(),
            target_medium: "video_clip".to_owned(),
            intent: "Intention".to_owned(),
            focus: "Foyer".to_owned(),
            on_screen_text: String::new(),
            motion_note: String::new(),
            transition_out: String::new(),
            sound_cue: String::new(),
            hesitation_note: String::new(),
            is_working_card: working,
            candidate_id: None,
            media_path: media.map(str::to_owned),
            media_sha256: None,
            rights_declared: rights,
            preview_image_path: None,
            timing_cues: Vec::new(),
            keyframes: Vec::new(),
            video_overlay: None,
            fingerprint: "fp".to_owned(),
            approval_status: "unreviewed".to_owned(),
            human_approved: false,
            human_opened: false,
            open_comment_count: 0,
            warning_codes: Vec::new(),
        }
    }

    #[test]
    fn validate_plans_approvable_blocks_working_cards_and_missing_licenses() {
        let ok_plan = dummy_plan(1, false, Some("C:/ok.png"), true);
        assert!(validate_plans_approvable(&[&ok_plan]).is_ok());

        let wc_plan = dummy_plan(2, true, Some("C:/wc.png"), true);
        let (code, _) = validate_plans_approvable(&[&ok_plan, &wc_plan]).unwrap_err();
        assert_eq!(code, "working_card_approval_blocked");

        let lic_plan = dummy_plan(3, false, Some("C:/unlicensed.png"), false);
        let (code2, _) = validate_plans_approvable(&[&ok_plan, &lic_plan]).unwrap_err();
        assert_eq!(code2, "missing_license_approval_blocked");
    }

    #[test]
    fn storyboard_decision_sync_resolves_only_matching_storyboard_cards() {
        assert!(storyboard_decision_matches_act("storyboard:animatic:all", None));
        assert!(storyboard_decision_matches_act("storyboard:animatic:act-1", Some("act-1")));
        assert!(!storyboard_decision_matches_act("storyboard:animatic:act-2", Some("act-1")));
        assert!(!storyboard_decision_matches_act("storyboard:animatic:all", Some("act-1")));
        assert!(!storyboard_decision_matches_act("montage:review", None));

        let dir = std::env::temp_dir().join(format!(
            "tc_sb_dec_sync_{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let open = || Database::open_at(&dir).expect("db");
        let hub = WorkspaceHubStore::from_database(open()).expect("hub");
        let mut autopilot = AutopilotStore::build(open(), hub).expect("autopilot");

        let other = autopilot
            .request_decision(
                "proj_sb_sync",
                &json!({
                    "stage": "visuals",
                    "kind": "review_segment",
                    "title": "Autre carte visuelle",
                    "prompt": "Ne doit pas être fermée par approve_all.",
                    "expectedAssetKind": "custom_visual",
                    "blocking": true
                }),
            )
            .expect("other card");
        let sb_card = autopilot
            .request_decision(
                "proj_sb_sync",
                &json!({
                    "stage": "visuals",
                    "kind": "review_segment",
                    "title": "Relecture Storyboard",
                    "prompt": "Valider les plans.",
                    "expectedAssetKind": "storyboard:animatic:act-1",
                    "blocking": true
                }),
            )
            .expect("storyboard card");

        // Mauvais acte : rien n'est résolu.
        assert_eq!(
            resolve_matching_storyboard_decision_in_store(
                &mut autopilot,
                "proj_sb_sync",
                Some("act-2"),
                ""
            ),
            None
        );

        // approve_all (act_id = None) résout la carte storyboard:* et laisse la carte non-storyboard pending.
        let resolved = resolve_matching_storyboard_decision_in_store(
            &mut autopilot,
            "proj_sb_sync",
            None,
            "OK visuel",
        );
        assert_eq!(resolved.as_deref(), Some(sb_card.decision_id.as_str()));

        let remaining = autopilot
            .list_decisions(Some("proj_sb_sync"), Some("pending"))
            .expect("pending");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].decision_id, other.decision_id);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
