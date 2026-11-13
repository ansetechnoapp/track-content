use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// The editing-studio media player is the remaining WebView2 surface.
pub const WEBVIEW2_BROWSER_ARGUMENTS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port=0";

pub fn catalog() -> Value {
    json!({
        "enabled": true,
        "mode": "per_surface",
        "protocol": "Chrome DevTools Protocol (CDP)",
        "endpoint_discovery_command": "browser cdp",
        "port_assignment": "automatic_per_surface",
        "surfaces": ["tools", "canvas_renderer", "editing_studio", "hyperframes_studio", "chrome_sites"],
        "tools": {"mode":"always_on","engine":"CEF Chrome style","profile":"tools-cef-profile","route":"/tools"},
        "canvas_renderer": {"mode":"lazy_render_worker","engine":"CEF windowless/WebCodecs","profile":"canvas-renderer-cef-profile","route":"local render server only"},
        "editing_studio": {"mode":"when_open","engine":"WebView2","profile":"dedicated"},
        "hyperframes_studio": {"mode":"active_project_background","engine":"CEF Chrome style","profile":"hyperframes-studio-cef-profile","url_assignment":"canonical_folder_port_plus_worktree_offset","port_base":13002,"worktree_offset":crate::worktree_runtime::hyperframes_port_offset().unwrap_or(0),"identity_probe":"/__hyperframes_config"},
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
            surface_status(&data_dir, "tools", "tools-cef-profile", "CEF Chrome style", true),
            surface_status(
                &data_dir,
                "canvas_renderer",
                "canvas-renderer-cef-profile",
                "CEF windowless/WebCodecs",
                true,
            ),
            surface_status(&data_dir, "editing_studio", "editing-studio-profile", "WebView2", false),
            surface_status(
                &data_dir,
                "hyperframes_studio",
                "hyperframes-studio-cef-profile",
                "CEF Chrome style",
                true,
            ),
            crate::sites::chrome_browser_status()
        ]
    }))
}

fn surface_status(
    data_dir: &Path,
    id: &str,
    profile: &str,
    engine: &str,
    cef_profile: bool,
) -> Value {
    let profile_dir = data_dir.join(profile);
    let user_data_dir = if cef_profile {
        profile_dir
    } else {
        profile_dir.join("EBWebView")
    };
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
        Some((port, websocket_path)) if cdp_endpoint_is_live(port, websocket_path.as_deref()) => {
            json!({
                "id": id,
                "engine": engine,
                "cdp_access": "enabled",
                "connection_status": "available",
                "endpoint": format!("http://127.0.0.1:{port}"),
                "port": port,
                "websocket_path": websocket_path,
                "user_data_dir": user_data_dir,
                "endpoint_file": active_port_file
            })
        }
        _ => json!({
            "id": id,
            "engine": engine,
            "cdp_access": "enabled",
            "connection_status": "browser_not_started",
            "endpoint": Value::Null,
            "port": Value::Null,
            "websocket_path": Value::Null,
            "user_data_dir": user_data_dir,
            "endpoint_file": active_port_file
        }),
    }
}

fn cdp_endpoint_is_live(port: u16, websocket_path: Option<&str>) -> bool {
    let Some(expected_path) = websocket_path.filter(|path| path.starts_with("/devtools/browser/"))
    else {
        return false;
    };
    let Ok(client) = reqwest::blocking::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_millis(200))
        .timeout(Duration::from_millis(700))
        .build()
    else {
        return false;
    };
    let Ok(response) = client
        .get(format!("http://127.0.0.1:{port}/json/version"))
        .send()
    else {
        return false;
    };
    if !response.status().is_success() {
        return false;
    }
    let mut bytes = Vec::new();
    if response.take(8193).read_to_end(&mut bytes).is_err() || bytes.len() > 8192 {
        return false;
    }
    let Ok(document) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    let Some(address) = document["webSocketDebuggerUrl"].as_str() else {
        return false;
    };
    let Ok(address) = url::Url::parse(address) else {
        return false;
    };
    address.scheme() == "ws"
        && address.host_str() == Some("127.0.0.1")
        && address.port() == Some(port)
        && address.path() == expected_path
}
