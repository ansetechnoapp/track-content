use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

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
        "surfaces": ["tools", "editing_studio", "hyperframes_studio", "chrome_sites"],
        "tools": {"mode":"always_on","engine":"WebView2"},
        "editing_studio": {"mode":"when_open","engine":"WebView2","profile":"dedicated"},
        "hyperframes_studio": {"mode":"when_open","engine":"WebView2","profile":"hyperframes-studio-profile","url":"http://localhost:3002/"},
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
            surface_status(&data_dir, "editing_studio", "editing-studio-profile"),
            surface_status(&data_dir, "hyperframes_studio", "hyperframes-studio-profile"),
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
        Some((port, websocket_path)) if cdp_endpoint_is_live(port, websocket_path.as_deref()) => {
            json!({
                "id": id,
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

fn cdp_endpoint_is_live(port: u16, websocket_path: Option<&str>) -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(200)) else {
        return false;
    };
    if stream
        .set_read_timeout(Some(Duration::from_millis(250)))
        .is_err()
        || stream
            .write_all(
                b"GET /json/version HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .is_err()
    {
        return false;
    }
    let mut response = Vec::new();
    if stream.take(8192).read_to_end(&mut response).is_err() {
        return false;
    }
    let response = String::from_utf8_lossy(&response);
    let Some((headers, body)) = response.split_once("\r\n\r\n") else {
        return false;
    };
    let endpoint_is_live = headers.lines().next().is_some_and(|status| {
        status.starts_with("HTTP/1.1 200") || status.starts_with("HTTP/1.0 200")
    });
    endpoint_is_live && websocket_path.is_none_or(|path| !path.is_empty() && body.contains(path))
}
