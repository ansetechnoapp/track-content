use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::editing_studio::StudioStore;
use crate::host_window::HostRect;
use crate::ui_bridge::UiBridgeServer;

struct HeartbeatCache {
    last_project_id: String,
    last_refresh: Instant,
    cached_comp_id: Option<String>,
    cached_design_review: Value,
    cached_video_review: Value,
}

fn heartbeat_cache() -> &'static Mutex<HeartbeatCache> {
    static CACHE: OnceLock<Mutex<HeartbeatCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(HeartbeatCache {
            last_project_id: String::new(),
            last_refresh: Instant::now() - Duration::from_secs(10),
            cached_comp_id: None,
            cached_design_review: json!({ "exists": false }),
            cached_video_review: json!({ "renders_count": 0 }),
        })
    })
}

pub fn build_live_heartbeat_state(
    bridge: &UiBridgeServer,
    sites: &mut crate::sites::Workspace,
    hyperframes: &crate::hyperframes_studio::Workspace,
    host_rect: HostRect,
    pixels_per_point: f32,
) -> Value {
    let session = bridge.session_snapshot();
    let ui_live = bridge.ui_live_state_snapshot();
    let pid = session.active_project_id.clone();

    let (cached_comp_id, design_review, video_review) = {
        let mut cache = heartbeat_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if cache.last_project_id != pid || cache.last_refresh.elapsed() >= Duration::from_secs(1) {
            cache.last_project_id = pid.clone();
            cache.last_refresh = Instant::now();
            cache.cached_comp_id = if !pid.is_empty() {
                StudioStore::open()
                    .ok()
                    .and_then(|s| s.list_compositions(&pid).ok())
                    .and_then(|list| list.into_iter().next().map(|c| c.composition_id))
            } else {
                None
            };
            let rev = super::build_review_block(&pid);
            cache.cached_design_review =
                rev.get("design_review").cloned().unwrap_or_else(|| json!({}));
            cache.cached_video_review =
                rev.get("video_review").cloned().unwrap_or_else(|| json!({}));
        }
        (
            cache.cached_comp_id.clone(),
            cache.cached_design_review.clone(),
            cache.cached_video_review.clone(),
        )
    };

    let live_comp_id = ui_live
        .pointer("/timeline/composition_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or(cached_comp_id);

    let render_status = bridge.context_render_status(&pid);
    let subrender_status = bridge.context_subrender_status(&pid);
    let silence_summary = bridge.context_silence_summary(&pid);

    json!({
        "live_contract_revision": 1,
        "ui_host": "ui_v2_tao",
        "destination": crate::ui_v2::agent_live::map_screen_to_destination(&session.active_screen),
        "screen": session.active_screen,
        "studio_view": session.active_studio_view,
        "project_id": pid,
        "folder_id": session.active_folder_id,
        "project_title": session.active_project_title,
        "bridge_port": bridge.port(),
        "viewport": {
            "x": host_rect.left,
            "y": host_rect.top,
            "width": host_rect.width,
            "height": host_rect.height,
            "pixels_per_point": pixels_per_point,
        },
        "shell_preferences": ui_live.get("shell_preferences").cloned().unwrap_or_else(|| json!({})),
        "work_panel": ui_live.get("work_panel").cloned().unwrap_or_else(|| json!({})),
        "timeline": ui_live.get("timeline").cloned().unwrap_or_else(|| json!({})),
        "studio": {
            "composition_id": live_comp_id,
            "composition_render": render_status,
            "subrender_preview": subrender_status,
            "composition_silence": silence_summary,
            "comparison": ui_live.pointer("/studio/comparison").cloned().unwrap_or_else(|| json!({})),
            "design_review": design_review,
            "video_review": video_review,
            "capcut_caption": {
                "linked_draft_id": session.active_draft_id,
            },
        },
        "browser": sites.browser_snapshot(),
        "hyperframes": hyperframes.snapshot(),
    })
}

pub(crate) fn build_window_block(ui_live: &Value, synced: bool) -> Value {
    let mut prefs = ui_live
        .get("shell_preferences")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Ok(db) = crate::storage::Database::open() {
        for (k, db_key, def) in [
            ("appearance", "ui_appearance", json!("dark")),
            ("density", "ui_density", json!("standard")),
            ("browser_restore_tabs", "sites_browser_restore_tabs_v1", json!(true)),
            ("editing_studio_compact_layout", "editing_studio_compact_layout", json!(false)),
        ] {
            prefs.entry(k).or_insert_with(|| {
                db.setting_value(db_key).ok().flatten().unwrap_or(def)
            });
        }
    }
    json!({
        "shell_preferences": Value::Object(prefs),
        "work_panel": ui_live.get("work_panel").cloned().unwrap_or_else(|| json!({})),
        "ui_state_synced": synced,
    })
}

pub(crate) fn build_audio_block(project_id: &str, native_audio: Value) -> Value {
    let (audio_clips_count, buses_count) = if !project_id.trim().is_empty()
        && let Ok(store) = StudioStore::open()
        && let Ok(comps) = store.list_compositions(project_id)
        && let Some(comp) = comps.first()
    {
        (
            comp.audio_clips.len(),
            serde_json::to_value(comp.text_audio.buses)
                .ok()
                .and_then(|v| v.as_object().map(|m| m.len()))
                .unwrap_or(4),
        )
    } else {
        (0, 0)
    };
    let project_results_count = if !project_id.trim().is_empty() {
        crate::editing_studio::load_project_audio_results(project_id)
            .map(|v| v.len())
            .unwrap_or(0)
    } else {
        0
    };
    json!({
        "native_audio": native_audio,
        "buses_count": buses_count,
        "audio_clips_count": audio_clips_count,
        "project_results_count": project_results_count,
    })
}

pub(crate) fn build_scripts_block(script_bridge_started: bool, full: bool) -> Value {
    let mut out = json!({ "script_bridge_started": script_bridge_started });
    if full
        && let Ok(root) = crate::desktop_data::root()
        && let Ok(entries) = std::fs::read_dir(root.join("agent-script-runs"))
    {
        let count = entries
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
            .count();
        if let Some(obj) = out.as_object_mut() {
            obj.insert("recent_runs_count".to_owned(), json!(count));
        }
    }
    out
}

pub(crate) fn handle_settings_update_cli(args: &[String]) -> Result<serde_json::Value, String> {
    if args.is_empty() {
        return Err(
            "Usage: settings update [--appearance light|dark|auto] [--density standard|compact] [--browser-restore-tabs true|false] [--compact-layout true|false]"
                .to_owned(),
        );
    }
    let mut appearance: Option<String> = None;
    let mut density: Option<String> = None;
    let mut browser_restore_tabs: Option<bool> = None;
    let mut compact_layout: Option<bool> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--appearance" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --appearance")?;
                match v.as_str() {
                    "light" | "dark" | "auto" => appearance = Some(v.clone()),
                    _ => return Err(format!("Apparence invalide: {v} (attendu: light|dark|auto)")),
                }
                i += 2;
            }
            "--density" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --density")?;
                match v.as_str() {
                    "standard" | "compact" => density = Some(v.clone()),
                    _ => return Err(format!("Densité invalide: {v} (attendu: standard|compact)")),
                }
                i += 2;
            }
            "--browser-restore-tabs" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --browser-restore-tabs")?;
                let parsed = v.parse::<bool>().map_err(|_| format!("Booléen invalide: {v}"))?;
                browser_restore_tabs = Some(parsed);
                i += 2;
            }
            "--compact-layout" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --compact-layout")?;
                let parsed = v.parse::<bool>().map_err(|_| format!("Booléen invalide: {v}"))?;
                compact_layout = Some(parsed);
                i += 2;
            }
            other => return Err(format!("Option inconnue pour settings update: {other}")),
        }
    }

    let mut database = crate::ui_bridge::inspect::Database::open()?;
    if let Some(ref v) = appearance {
        database.set_setting_text("ui_appearance", v)?;
    }
    if let Some(ref v) = density {
        database.set_setting_text("ui_density", v)?;
    }
    if let Some(v) = browser_restore_tabs {
        database.set_setting_value("sites_browser_restore_tabs_v1", &serde_json::json!(v))?;
    }
    if let Some(v) = compact_layout {
        database.set_setting_value("editing_studio_compact_layout", &serde_json::json!(v))?;
    }

    let updated = crate::ui_bridge::inspect::handle_settings_show().map_err(|(_, m)| m)?;
    crate::ui_bridge::cli_notify::notify_event(
        "app.refresh_requested",
        serde_json::json!({ "source": "cli" }),
    );
    Ok(updated)
}
