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

    let browser_snap = sites.browser_snapshot();
    let flow = &browser_snap["flow"];
    let runtime_state = if flow["closing"] == true {
        "closing"
    } else if flow["has_session"] == true {
        "running"
    } else if flow["pending_open"] == true {
        "starting"
    } else {
        "stopped"
    };
    let browser_profiles = json!({
        "active_session_id": browser_snap["activeSessionId"],
        "sessions": browser_snap["sessions"],
        "runtime": {
            "state": runtime_state,
            "process_alive": flow["has_session"] == true,
            "ipc_connected": flow["has_session"] == true,
            "view_created": flow["nativeNavigationReady"] == true || flow["navigationReady"] == true || flow["has_session"] == true,
            "controlled": flow["controlled"] == true,
            "pending_open": flow["pending_open"] == true,
            "requested_url": flow["requested_url"],
            "error": flow["presentationError"],
            "closing_error": Value::Null,
            "presentation_error": flow["presentationError"],
        }
    });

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
        "browser": browser_snap,
        "browser_profiles": browser_profiles,
        "hyperframes": { "removed": true, "mode": "native_option_a" },
    })
}
