use serde_json::{Value, json};

use crate::agent_registry::RuntimeContext;
use crate::agent_registry::search::compute_action_availability;
use crate::ui_bridge::handlers::BridgeContext;

pub use tc_agent_cli::ui_bridge::inspect::*;

pub fn runtime_context_from_bridge(
    context: &BridgeContext,
    project_override: Option<&str>,
) -> RuntimeContext {
    let (active_screen, active_studio_view, session_project_id, session_draft_id) = {
        let session = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            (!session.active_screen.trim().is_empty())
                .then(|| session.active_screen.clone()),
            (!session.active_studio_view.trim().is_empty())
                .then(|| session.active_studio_view.clone()),
            (!session.active_project_id.trim().is_empty())
                .then(|| session.active_project_id.clone()),
            !session.active_draft_id.trim().is_empty(),
        )
    };
    let live_composition_id = context
        .ui_live_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pointer("/timeline/composition_id")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned);
    let active_project_id = project_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .or(session_project_id);
    let mut runtime = RuntimeContext {
        desktop_live: true,
        active_screen,
        active_studio_view,
        active_project_id,
        active_composition_id: live_composition_id,
        linked_capcut_draft: project_override.is_none() && session_draft_id,
        ..RuntimeContext::default()
    };
    let browser_snapshot = context
        .browser_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot
        .clone();
    crate::agent_registry::enrich_context_with_composition(&mut runtime);
    crate::agent_registry::enrich_context_with_project_and_services(
        &mut runtime,
        Some(&browser_snapshot),
    );
    runtime
}

pub fn handle_ui_state_sync(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    if !params.is_object() {
        return Err((
            "invalid_params",
            "desktop.ui_state.sync attend un objet JSON.".to_owned(),
        ));
    }
    let serialized_len = serde_json::to_vec(params).map(|v| v.len()).unwrap_or(usize::MAX);
    if serialized_len > 64 * 1024 {
        return Err((
            "invalid_params",
            "Payload desktop.ui_state.sync supérieur à 64 Ko.".to_owned(),
        ));
    }
    *context
        .ui_live_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = params.clone();
    Ok(json!({ "ok": true }))
}

pub fn handle_desktop_inspect(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let depth_arg = params.get("depth").and_then(Value::as_str);
    let domains_arg: Option<Vec<String>> = params
        .get("domains")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        });
    let options = parse_inspect_options(depth_arg, domains_arg.as_deref())
        .map_err(|err| ("invalid_params", err))?;

    let session = context
        .session
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let ui_live = context
        .ui_live_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let agent_runtime = context
        .agent_live_status
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let native_audio = context
        .native_audio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .status_snapshot();
    let mut browser = context
        .browser_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot
        .clone();
    if let Some(browser_obj) = browser.as_object_mut() {
        let cef_lifecycle = context
            .cef_lifecycle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        browser_obj.insert("cefLifecycle".to_owned(), cef_lifecycle);
    }
    let hyperframes = serde_json::json!({ "removed": true, "mode": "native_option_a" });

    let render_status = context
        .render_controller
        .cached_status_snapshot(&session.active_project_id);
    let subrender_status = context
        .render_controller
        .subrender_snapshot(&session.active_project_id);
    let silence_summary = context
        .silence_jobs
        .latest_summary_for_project(&session.active_project_id);

    let (active_composition, timeline_block, studio_block, _) = build_timeline_and_studio_blocks(
        &session.active_project_id,
        &ui_live,
        render_status,
        subrender_status,
        silence_summary,
        &session.active_studio_view,
    );

    let script_bridge_started = context
        .script_bridge
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some();

    let runtime_ctx = runtime_context_from_bridge(context, None);
    let human_gates = build_human_gates(&runtime_ctx, Some(&browser));
    let max_actions = if options.is_full() { 100 } else { 25 };
    let (available_actions, blocked_actions) = compute_action_availability(&runtime_ctx, max_actions);

    let mut payload = json!({
        "schema_version": 1,
        "protocol": "track-content-desktop-inspect.v1",
        "running": true,
        "depth": options.depth.as_str(),
        "domains": options.domains,
        "ui_host": "ui_v2_tao",
        "pid": std::process::id(),
        "bridge_port": context.bridge_port,
        "active_screen": session.active_screen,
        "active_studio_view": session.active_studio_view,
        "active_project": {
            "project_id": session.active_project_id,
            "folder_id": session.active_folder_id,
            "title": session.active_project_title,
            "draft_id": session.active_draft_id,
        },
        "active_composition": active_composition,
        "agent_runtime": agent_runtime,
        "native_audio": native_audio,
        "browser": browser,
        "hyperframes": hyperframes,
        "human_gates": human_gates,
        "runtime_context": runtime_ctx,
        "available_actions": available_actions,
        "blocked_actions": blocked_actions,
    });

    let obj = payload.as_object_mut().expect("object");
    if options.has_domain("window") {
        let synced = ui_live.as_object().is_some_and(|m| !m.is_empty());
        obj.insert("window".to_owned(), build_window_block(&ui_live, synced));
    }
    if options.has_domain("timeline") {
        obj.insert("timeline".to_owned(), timeline_block);
    }
    if options.has_domain("studio") {
        obj.insert("studio".to_owned(), studio_block);
    }
    if options.has_domain("audio") {
        let na = obj["native_audio"].clone();
        obj.insert(
            "audio".to_owned(),
            build_audio_block(&session.active_project_id, na),
        );
    }
    if options.has_domain("review") {
        obj.insert("review".to_owned(), build_review_block(&session.active_project_id));
    }
    if options.has_domain("drive") {
        obj.insert(
            "drive".to_owned(),
            build_drive_block(&session.active_folder_id, options.is_full()),
        );
    }
    if options.has_domain("scripts") {
        obj.insert(
            "scripts".to_owned(),
            build_scripts_block(script_bridge_started, options.is_full()),
        );
    }
    if options.has_domain("dossiers") && options.is_full() {
        obj.insert("dossiers".to_owned(), build_dossiers_block(&session.active_folder_id));
    }
    if options.has_domain("settings") {
        obj.insert(
            "settings".to_owned(),
            handle_settings_show().unwrap_or_else(|_| json!({})),
        );
    }

    Ok(payload)
}

#[path = "inspect_heartbeat.rs"]
mod inspect_heartbeat;
pub use inspect_heartbeat::build_live_heartbeat_state;

#[cfg(test)]
#[path = "inspect_tests.rs"]
mod tests;
