//! Gestion de la coque applicative UI v2 : bootstrap, fenêtre, navigation,
//! disposition, préférences, panneau partagé et surcharges des vues du Studio.

use super::{BridgeContext, projects_handlers};
use crate::google_drive;
use crate::layout::{DockPosition, LAYOUT_SETTING_KEY, LayoutPreferences};
use crate::storage::Database;
use crate::ui_bridge::protocol::{PushEvent, WindowCommand};
use serde_json::{Map, Value, json};

const STUDIO_VIEW_OVERRIDES_SETTING_KEY: &str = "ui_v2_studio_view_visibility_v1";

fn load_layout_preferences(database: &Database) -> LayoutPreferences {
    database
        .setting_value(LAYOUT_SETTING_KEY)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_value::<LayoutPreferences>(value).ok())
        .map(LayoutPreferences::normalized)
        .unwrap_or_default()
}

fn read_setting_str(database: &Database, key: &str, default_value: &str) -> String {
    database
        .setting_value(key)
        .ok()
        .flatten()
        .and_then(|value| value.as_str().map(str::to_owned))
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default_value.to_owned())
}

fn read_setting_bool(database: &Database, key: &str, default_value: bool) -> bool {
    database
        .setting_value(key)
        .ok()
        .flatten()
        .and_then(|value| value.as_bool())
        .unwrap_or(default_value)
}

fn load_studio_view_overrides(database: &Database) -> Value {
    database
        .setting_value(STUDIO_VIEW_OVERRIDES_SETTING_KEY)
        .ok()
        .flatten()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

pub(super) fn build_bootstrap_payload(
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let (active_projects, archived_projects) = projects_handlers::load_project_lists(&database)
        .map_err(|error| ("projects_load_failed", error))?;

    let (
        active_screen,
        active_studio_view,
        mut active_project_id,
        mut active_folder_id,
        mut active_project_title,
        mut active_draft_id,
    ) = {
        let state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            state.active_screen.clone(),
            state.active_studio_view.clone(),
            state.active_project_id.clone(),
            state.active_folder_id.clone(),
            state.active_project_title.clone(),
            state.active_draft_id.clone(),
        )
    };

    if active_project_id.is_empty()
        && let Some(first) = active_projects.first()
    {
        active_project_id = first.project_id.clone();
        active_folder_id = first.folder_id.clone();
        active_project_title = first.title.clone();
        active_draft_id = first.draft_id.clone().unwrap_or_default();
        let mut state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_project_id = active_project_id.clone();
        state.active_folder_id = active_folder_id.clone();
        state.active_project_title = active_project_title.clone();
        state.active_draft_id = active_draft_id.clone();
    } else if !active_project_id.is_empty()
        && let Some(found) = active_projects
            .iter()
            .chain(archived_projects.iter())
            .find(|project| project.project_id == active_project_id)
    {
        active_folder_id = found.folder_id.clone();
        active_project_title = found.title.clone();
        active_draft_id = found.draft_id.clone().unwrap_or_default();
        let mut state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_folder_id = active_folder_id.clone();
    }

    let appearance = read_setting_str(&database, "ui_appearance", "dark");
    let density = read_setting_str(&database, "ui_density", "standard");
    let browser_restore_tabs =
        read_setting_bool(&database, "sites_browser_restore_tabs_v1", true);
    let layout = load_layout_preferences(&database);

    let drive_config = google_drive::load_config(&database)
        .map_err(|error| ("drive_config_failed", error))?;
    let drive_detection = google_drive::detect_environment(&drive_config);
    let drive_project_state = if active_folder_id.is_empty() {
        None
    } else {
        google_drive::load_project_state(&database, &active_folder_id)
            .ok()
            .flatten()
    };

    let data_dir = crate::desktop_data::root()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let studio_view_overrides = load_studio_view_overrides(&database);
    let render_status = context.render_controller.status_snapshot(&active_project_id);

    Ok(json!({
        "app": {
            "name": "Track Content Desktop",
            "version": env!("CARGO_PKG_VERSION"),
            "uiMode": "v2",
            "backupBranch": "backup/pre-ui-v2-egui-2026-12-03",
            "backupCommit": "5872253b",
            "dataDir": data_dir,
            "bridgePort": context.bridge_port,
        },
        "navigation": {
            "activeScreen": active_screen,
            "activeStudioView": active_studio_view,
        },
        "layout": {
            "panelVisible": layout.panel_visible,
            "panelDock": match layout.panel_dock {
                DockPosition::Right => "right",
                DockPosition::Bottom => "bottom",
            },
            "panelExpanded": layout.panel_expanded,
            "panelWidth": layout.panel_width,
            "panelHeight": layout.panel_height,
        },
        "studioViewOverrides": studio_view_overrides,
        "renderStatus": render_status,
        "activeProject": {
            "projectId": active_project_id,
            "folderId": active_folder_id,
            "title": active_project_title,
            "draftId": active_draft_id,
        },
        "projects": {
            "active": active_projects,
            "archived": archived_projects,
        },
        "settings": {
            "appearance": appearance,
            "density": density,
            "browserRestoreTabs": browser_restore_tabs,
        },
        "drive": {
            "config": drive_config,
            "detection": drive_detection,
            "projectState": drive_project_state,
        }
    }))
}

pub(super) fn handle_bootstrap(context: &BridgeContext) -> Result<Value, (&'static str, String)> {
    build_bootstrap_payload(context)
}

pub(super) fn handle_window_command(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let action = params
        .get("action")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Paramètre action requis.".to_owned()))?;
    let command = WindowCommand::parse(action).map_err(|error| ("invalid_action", error))?;
    context.window_tx.send(command).map_err(|error| {
        (
            "window_channel_closed",
            format!("Canal fenêtre indisponible : {error}"),
        )
    })?;
    Ok(json!({ "dispatched": action }))
}

pub(super) fn handle_work_panel_terminal_exec(
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let command = params
        .get("command")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "Paramètre command requis.".to_owned()))?;
    let output = if cfg!(target_os = "windows") {
        crate::system_command::background_command("cmd")
            .args(["/C", command])
            .output()
    } else {
        crate::system_command::background_command("sh")
            .args(["-c", command])
            .output()
    }
    .map_err(|e| ("terminal_exec_failed", format!("Erreur exécution : {e}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    Ok(json!({
        "output": stdout,
        "error": if stderr.is_empty() { Value::Null } else { json!(stderr) },
        "exitCode": output.status.code(),
    }))
}

pub(super) fn handle_set_screen(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let screen = params
        .get("screen")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(("invalid_params", "Paramètre screen requis.".to_owned()))?;
    let studio_view = {
        let mut state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_screen = screen.to_owned();
        state.active_studio_view.clone()
    };
    let payload = json!({
        "activeScreen": screen,
        "activeStudioView": studio_view,
    });
    events.push(PushEvent::new("navigation.changed", payload.clone()));
    Ok(payload)
}

pub(super) fn handle_set_studio_view(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let view = params
        .get("view")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(("invalid_params", "Paramètre view requis.".to_owned()))?;
    {
        let mut state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_screen = "editing_studio".to_owned();
        state.active_studio_view = view.to_owned();
    }
    let payload = json!({
        "activeScreen": "editing_studio",
        "activeStudioView": view,
    });
    events.push(PushEvent::new("navigation.changed", payload.clone()));
    Ok(payload)
}

pub(super) fn handle_layout_update(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let mut layout = load_layout_preferences(&database);

    if params
        .get("reset")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        layout = LayoutPreferences::default();
    } else {
        if let Some(visible) = params.get("panelVisible").and_then(Value::as_bool) {
            layout.panel_visible = visible;
            if !visible {
                layout.panel_expanded = false;
            }
        }
        if let Some(dock) = params.get("panelDock").and_then(Value::as_str) {
            layout.panel_dock = match dock.trim() {
                "right" => DockPosition::Right,
                _ => DockPosition::Bottom,
            };
        }
        if let Some(expanded) = params.get("panelExpanded").and_then(Value::as_bool) {
            layout.panel_expanded = expanded && layout.panel_visible;
        }
        if let Some(width) = params.get("panelWidth").and_then(Value::as_f64) {
            layout.set_panel_width(width as f32);
        }
        if let Some(height) = params.get("panelHeight").and_then(Value::as_f64) {
            layout.set_panel_height(height as f32);
        }
    }

    layout = layout.normalized();
    let serialized = serde_json::to_value(&layout).map_err(|error| {
        (
            "layout_serialize_failed",
            format!("Sérialisation de disposition impossible : {error}"),
        )
    })?;
    database
        .set_setting_value(LAYOUT_SETTING_KEY, &serialized)
        .map_err(|error| ("db_write_failed", error))?;

    let payload = json!({
        "panelVisible": layout.panel_visible,
        "panelDock": match layout.panel_dock {
            DockPosition::Right => "right",
            DockPosition::Bottom => "bottom",
        },
        "panelExpanded": layout.panel_expanded,
        "panelWidth": layout.panel_width,
        "panelHeight": layout.panel_height,
    });
    events.push(PushEvent::new("layout.changed", payload.clone()));
    Ok(payload)
}

pub(super) fn handle_settings_update(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    if let Some(appearance) = params.get("appearance").and_then(Value::as_str) {
        let normalized = match appearance.trim() {
            "light" => "light",
            "auto" => "auto",
            _ => "dark",
        };
        database
            .set_setting_text("ui_appearance", normalized)
            .map_err(|error| ("db_write_failed", error))?;
    }
    if let Some(density) = params.get("density").and_then(Value::as_str) {
        let normalized = match density.trim() {
            "compact" => "compact",
            _ => "standard",
        };
        database
            .set_setting_text("ui_density", normalized)
            .map_err(|error| ("db_write_failed", error))?;
    }
    if let Some(restore) = params.get("browserRestoreTabs").and_then(Value::as_bool) {
        database
            .set_setting_value("sites_browser_restore_tabs_v1", &json!(restore))
            .map_err(|error| ("db_write_failed", error))?;
    }

    let settings = json!({
        "appearance": read_setting_str(&database, "ui_appearance", "dark"),
        "density": read_setting_str(&database, "ui_density", "standard"),
        "browserRestoreTabs": read_setting_bool(&database, "sites_browser_restore_tabs_v1", true),
    });
    events.push(PushEvent::new("settings.changed", settings.clone()));
    Ok(settings)
}

pub(super) fn handle_open_data_dir() -> Result<Value, (&'static str, String)> {
    let root = crate::desktop_data::root().map_err(|error| ("data_dir_unavailable", error))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&root)
            .spawn()
            .map_err(|error| {
                (
                    "explorer_spawn_failed",
                    format!("Impossible d’ouvrir l’Explorateur Windows : {error}"),
                )
            })?;
    }
    Ok(json!({ "opened": root.display().to_string() }))
}

pub(super) fn handle_studio_view_override(
    project_id: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let view_id = params
        .get("viewId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or(("invalid_params", "Paramètre viewId requis.".to_owned()))?;
    let visible = params
        .get("visible")
        .and_then(Value::as_bool)
        .ok_or(("invalid_params", "Paramètre visible requis.".to_owned()))?;
    let key = if project_id.trim().is_empty() {
        "_global"
    } else {
        project_id.trim()
    };

    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let mut root = load_studio_view_overrides(&database)
        .as_object()
        .cloned()
        .unwrap_or_default();
    let entry = root
        .entry(key.to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    if let Some(map) = entry.as_object_mut() {
        map.insert(view_id.to_owned(), Value::Bool(visible));
    }
    let updated = Value::Object(root);
    database
        .set_setting_value(STUDIO_VIEW_OVERRIDES_SETTING_KEY, &updated)
        .map_err(|error| ("db_write_failed", error))?;

    events.push(PushEvent::new("studio.views.changed", updated.clone()));
    Ok(updated)
}

pub(super) fn handle_studio_view_reset_overrides(
    project_id: &str,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let key = if project_id.trim().is_empty() {
        "_global"
    } else {
        project_id.trim()
    };
    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let mut root = load_studio_view_overrides(&database)
        .as_object()
        .cloned()
        .unwrap_or_default();
    root.remove(key);
    let updated = Value::Object(root);
    database
        .set_setting_value(STUDIO_VIEW_OVERRIDES_SETTING_KEY, &updated)
        .map_err(|error| ("db_write_failed", error))?;

    events.push(PushEvent::new("studio.views.changed", updated.clone()));
    Ok(updated)
}

pub(super) fn handle_work_panel_open_media_file(
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let path = params
        .get("path")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "Champ 'path' requis".to_owned()))?;
    let path_ref = std::path::Path::new(path);
    if !path_ref.exists() {
        return Err(("not_found", format!("Fichier introuvable : {path}")));
    }
    #[cfg(target_os = "windows")]
    {
        crate::system_command::background_command("explorer")
            .arg(path_ref)
            .spawn()
            .map_err(|e| ("spawn_failed", e.to_string()))?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        crate::system_command::background_command("xdg-open")
            .arg(path_ref)
            .spawn()
            .map_err(|e| ("spawn_failed", e.to_string()))?;
    }
    Ok(json!({ "ok": true, "path": path }))
}

pub(super) fn handle_search_clear_all(
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    events.push(PushEvent::new("search.cleared", json!({ "cleared": true })));
    Ok(json!({ "cleared": true, "ok": true }))
}
