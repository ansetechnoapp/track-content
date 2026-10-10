use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Wry replaces its default browser arguments when this is set, so preserve its
/// default feature flags while enabling a per-WebView CDP port.
pub const WEBVIEW2_BROWSER_ARGUMENTS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port=0";

pub fn catalog() -> Value {
    json!({
        "enabled": true,
        "mode": "per_surface",
        "protocol": "Chrome DevTools Protocol (CDP)",
        "endpoint_discovery_command": "browser cdp",
        "port_assignment": "automatic_per_surface",
        "surfaces": ["tools", "chrome_sites"],
        "tools": {"mode":"always_on","engine":"WebView2"},
        "chrome_sites": {"mode":"explicit_media_mode","manual_sign_in":"cdp_disabled"}
    })
}

pub fn status() -> Result<Value, String> {
    let data_dir = crate::desktop_data::root()?;
    Ok(json!({
        "schema_version": 1,
        "protocol": "Chrome DevTools Protocol (CDP)",
        "enabled": true,
        "mode": "per_surface",
        "surfaces": [
            surface_status(&data_dir, "tools", "tools-profile"),
            crate::sites::chrome_browser_status()
        ]
    }))
}

fn surface_status(data_dir: &Path, id: &str, profile: &str) -> Value {
    let user_data_dir = data_dir.join(profile).join("EBWebView");
    let active_port_file = user_data_dir.join("DevToolsActivePort");
    let contents = fs::read_to_string(&active_port_file);
    let parsed = contents.ok().and_then(|contents| {
        let mut lines = contents.lines();
        let port = lines
            .next()?
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)?;
        Some((port, lines.next().map(str::to_owned)))
    });

    match parsed {
        Some((port, websocket_path)) => json!({
            "id": id,
            "cdp_access": "enabled",
            "connection_status": "available",
            "endpoint": format!("http://127.0.0.1:{port}"),
            "port": port,
            "websocket_path": websocket_path,
            "user_data_dir": user_data_dir,
            "endpoint_file": active_port_file
        }),
        None => json!({
            "id": id,
            "cdp_access": "enabled",
            "connection_status": "webview_not_started",
            "endpoint": Value::Null,
            "port": Value::Null,
            "websocket_path": Value::Null,
            "user_data_dir": user_data_dir,
            "endpoint_file": active_port_file
        }),
    }
}
