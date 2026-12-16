//! Notification temps réel best-effort depuis les commandes CLI vers le `UiBridgeServer` ouvert.

#[cfg(not(test))]
pub(crate) fn notify_composition_changed(
    project_id: &str,
    composition_id: &str,
    revision: u64,
    deleted: bool,
) {
    notify_composition_changed_with_focus(
        project_id,
        composition_id,
        revision,
        deleted,
        None,
        None,
        None,
    );
}

#[cfg(not(test))]
pub(crate) fn notify_composition_changed_with_focus(
    project_id: &str,
    composition_id: &str,
    revision: u64,
    deleted: bool,
    focus_timecode_us: Option<i64>,
    summary: Option<&str>,
    agent_label: Option<&str>,
) {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    if project_id.trim().is_empty() || composition_id.trim().is_empty() {
        return;
    }
    let Ok(root) = crate::desktop_data::root() else {
        return;
    };
    let session_path = root.join("ui-v2-session.json");
    let Ok(raw) = std::fs::read_to_string(&session_path) else {
        return;
    };
    let Ok(session) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let Some(port) = session.get("port").and_then(serde_json::Value::as_u64) else {
        return;
    };
    let Some(token) = session.get("token").and_then(serde_json::Value::as_str) else {
        return;
    };
    if session
        .get("pid")
        .and_then(serde_json::Value::as_u64)
        .is_some_and(|pid| pid == u64::from(std::process::id()))
    {
        return;
    }

    let mut payload_json = serde_json::json!({
        "event": "studio.composition.updated",
        "projectId": project_id,
        "compositionId": composition_id,
        "revision": revision,
        "deleted": deleted,
        "source": "cli",
    });
    if let Some(obj) = payload_json.as_object_mut() {
        if let Some(tc) = focus_timecode_us {
            obj.insert("focusTimecodeUs".to_owned(), serde_json::json!(tc));
        }
        if let Some(s) = summary.filter(|v| !v.trim().is_empty()) {
            obj.insert("summary".to_owned(), serde_json::json!(s));
        }
        if let Some(a) = agent_label.filter(|v| !v.trim().is_empty()) {
            obj.insert("agentLabel".to_owned(), serde_json::json!(a));
        }
    }
    let body = payload_json.to_string();

    let addr = SocketAddr::from(([127, 0, 0, 1], port as u16));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(100)) else {
        return;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(150)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(150)));
    let request = format!(
        "POST /api/internal/notify HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Ui-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(request.as_bytes()).is_ok() {
        let _ = stream.flush();
        let mut sink = [0_u8; 256];
        let _ = stream.read(&mut sink);
    }
}

#[cfg(test)]
pub(crate) fn notify_composition_changed(
    _project_id: &str,
    _composition_id: &str,
    _revision: u64,
    _deleted: bool,
) {
}

#[cfg(test)]
pub(crate) fn notify_composition_changed_with_focus(
    _project_id: &str,
    _composition_id: &str,
    _revision: u64,
    _deleted: bool,
    _focus_timecode_us: Option<i64>,
    _summary: Option<&str>,
    _agent_label: Option<&str>,
) {
}

pub(crate) fn notify_event(event: &str, payload: serde_json::Value) {
    #[cfg(test)]
    let _ = (event, payload);

    #[cfg(not(test))]
    {
        use std::io::{Read, Write};
        use std::net::{SocketAddr, TcpStream};
        use std::time::Duration;

        if event.trim().is_empty() {
            return;
        }
        let Ok(root) = crate::desktop_data::root() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(root.join("ui-v2-session.json")) else {
            return;
        };
        let Ok(session) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return;
        };
        let Some(port) = session
            .get("port")
            .and_then(serde_json::Value::as_u64)
            .and_then(|port| u16::try_from(port).ok())
        else {
            return;
        };
        let Some(token) = session.get("token").and_then(serde_json::Value::as_str) else {
            return;
        };
        if session
            .get("pid")
            .and_then(serde_json::Value::as_u64)
            .is_some_and(|pid| pid == u64::from(std::process::id()))
        {
            return;
        }
        let mut message = match payload {
            serde_json::Value::Object(object) => object,
            _ => {
                let mut object = serde_json::Map::new();
                object.insert("payload".to_owned(), payload);
                object
            }
        };
        message.insert("event".to_owned(), serde_json::Value::String(event.to_owned()));
        message.insert("source".to_owned(), serde_json::Value::String("cli".to_owned()));
        let body = serde_json::Value::Object(message).to_string();
        if body.len() > 64 * 1024 {
            return;
        }

        let address = SocketAddr::from(([127, 0, 0, 1], port));
        let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(100)) else {
            return;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(150)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(150)));
        let request = format!(
            "POST /api/internal/notify HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Ui-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        if stream.write_all(request.as_bytes()).is_ok() {
            let _ = stream.flush();
            let mut sink = [0_u8; 256];
            let _ = stream.read(&mut sink);
        }
    }
}
