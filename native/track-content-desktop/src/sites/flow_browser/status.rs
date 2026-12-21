//! Discovery verifies process/window ownership, separately from live UI and login.
use super::{
    cdp, embed, profile, read_record,
    windows::{self, BrowserProcess},
};
use serde_json::{Value, json};

pub(super) fn status() -> Value {
    let result = (|| {
        let profile = profile()?;
        let mut value = json!({"id":"chrome_sites","engine":"CEF Chrome style",
            "user_data_dir":profile,"google_sign_in_verified":false,
            "browser_extensions":"chrome_runtime_support_unverified",
            "embedding":{"mode":"cef_native_chrome_viewport","verified":false,"input_live_verified":false},
            "bookmarks":super::super::bookmarks::diagnostic_status(),
            "runtime_identity":Value::Null,
            "endpoint":Value::Null,"websocket_endpoint":Value::Null});
        let record_path = profile.join("session.json");
        let Some(record) = read_record(&record_path)? else {
            value["connection_status"] = json!("browser_not_started");
            return Ok(value);
        };
        // The GUI verifies every runtime hash before spawning CEF and records
        // that proof with the process identity. `browser cdp` runs as a fresh
        // short-lived CLI process; re-hashing libcef.dll here would add tens of
        // seconds to a read-only status check.
        let protocol_mismatch = record
            .runtime_identity
            .as_ref()
            .is_some_and(|runtime| runtime.protocol_version != embed::protocol::PROTOCOL_VERSION);
        let executable = if let Some(runtime) = &record.runtime_identity {
            value["runtime_identity"] = json!({
                "root": runtime.root,
                "cef": runtime.cef,
                "chromium": runtime.chromium,
                "protocol_version": runtime.protocol_version,
                "files": runtime.hashes
            });
            runtime
                .root
                .join("track-content-browser.exe")
                .canonicalize()
                .unwrap_or_else(|_| runtime.root.join("track-content-browser.exe"))
        } else {
            record.executable.clone()
        };
        let process = BrowserProcess::open(record.process_id, &executable)?;
        let process_alive = record.executable == executable
            && process
                .as_ref()
                .is_some_and(|p| p.created_at == record.process_created_at);
        if !process_alive {
            if protocol_mismatch {
                // Purge stale session.json left by an older runtime protocol so
                // status/UI stops reporting runtime_protocol_mismatch forever.
                let _ = std::fs::remove_file(&record_path);
                value["runtime_identity"] = Value::Null;
                value["connection_status"] = json!("browser_not_started");
            } else {
                value["connection_status"] = json!("browser_not_running");
            }
            return Ok(value);
        }
        if protocol_mismatch {
            value["connection_status"] = json!("runtime_protocol_mismatch");
            return Ok(value);
        }
        if let Some(window) = record.window {
            let parent = record.parent_window as _;
            let child = window as _;
            value["embedding"]["mode"] = json!(if windows::native_chrome_viewport(child) {
                "cef_native_chrome_viewport"
            } else {
                "cef_set_as_child"
            });
            value["embedding"]["verified"] =
                json!(embed::embedded(child, parent, record.process_id));
            match windows::child_placement(parent, child) {
                Ok(actual) => {
                    value["embedding"]["actual_bounds_parent_px"] = json!({
                        "x": actual.x,
                        "y": actual.y,
                        "width": actual.width,
                        "height": actual.height
                    });
                    value["embedding"]["parent_client_size_px"] = json!({
                        "width": actual.parent_width,
                        "height": actual.parent_height
                    });
                    value["embedding"]["visible"] = json!(actual.visible);
                    if let Some(requested) = record.requested_bounds {
                        let scale = actual.dpi as f64 / 96.0;
                        let expected =
                            [requested.x, requested.y, requested.width, requested.height]
                                .map(|value| (value as f64 * scale).round() as i32);
                        value["embedding"]["requested_bounds_dip"] = json!({
                            "x": requested.x,
                            "y": requested.y,
                            "width": requested.width,
                            "height": requested.height
                        });
                        value["embedding"]["placement_verified"] = json!(
                            (actual.x - expected[0]).abs() <= 2
                                && (actual.y - expected[1]).abs() <= 2
                                && (actual.width - expected[2]).abs() <= 2
                                && (actual.height - expected[3]).abs() <= 2
                        );
                    } else {
                        value["embedding"]["placement_verified"] = Value::Null;
                    }
                }
                Err(message) => value["embedding"]["placement_error"] = json!(message),
            }
        }
        if !record.controlled {
            value["cdp_access"] = json!("disabled_during_manual_sign_in");
            value["connection_status"] = json!("manual_browser");
            return Ok(value);
        }
        value["cdp_access"] = json!("enabled_in_media_mode");
        match cdp::endpoint(&profile) {
            Ok(endpoint) => {
                let url = url::Url::parse(&endpoint).map_err(|e| e.to_string())?;
                value["endpoint"] = json!(format!(
                    "http://127.0.0.1:{}",
                    url.port().ok_or("Port Chromium absent.")?
                ));
                value["websocket_endpoint"] = json!(endpoint);
                value["connection_status"] = json!("recorded_endpoint_process_verified");
            }
            Err(e) => {
                value["connection_status"] = json!("endpoint_unavailable");
                value["message"] = json!(e);
            }
        }
        Ok::<_, String>(value)
    })();
    result.unwrap_or_else(|error| json!({"id":"chrome_sites","engine":"CEF Chrome style","connection_status":"unavailable","endpoint":Value::Null,"message":error}))
}
