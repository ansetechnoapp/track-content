use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Ce que l'interface doit montrer après une écriture agent.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChangeFocus<'a> {
    pub timecode_us: Option<i64>,
    pub summary: Option<&'a str>,
    pub agent_label: Option<&'a str>,
    pub affected_clip_ids: &'a [String],
}

pub fn notify_composition_changed(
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
        &ChangeFocus::default(),
    );
}

pub fn notify_composition_changed_with_focus(
    project_id: &str,
    composition_id: &str,
    revision: u64,
    deleted: bool,
    focus: &ChangeFocus<'_>,
) {
    if project_id.trim().is_empty() || composition_id.trim().is_empty() {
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

    let mut payload = serde_json::json!({
        "event": "studio.composition.updated",
        "projectId": project_id,
        "compositionId": composition_id,
        "revision": revision,
        "deleted": deleted,
        "source": "cli",
    });
    if let Some(object) = payload.as_object_mut() {
        if let Some(timecode) = focus.timecode_us {
            object.insert("focusTimecodeUs".to_owned(), serde_json::json!(timecode));
        }
        if let Some(summary) = focus.summary.filter(|value| !value.trim().is_empty()) {
            object.insert("summary".to_owned(), serde_json::json!(summary));
        }
        if let Some(label) = focus.agent_label.filter(|value| !value.trim().is_empty()) {
            object.insert("agentLabel".to_owned(), serde_json::json!(label));
        }
        if !focus.affected_clip_ids.is_empty() {
            object.insert(
                "affectedClipIds".to_owned(),
                serde_json::json!(focus.affected_clip_ids),
            );
        }
    }
    if let Ok(port_u16) = u16::try_from(port) {
        send_event(port_u16, token, payload);
    }
}

pub fn notify_event(event: &str, payload: serde_json::Value) {
    #[cfg(test)]
    let _ = (event, payload);

    #[cfg(not(test))]
    {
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
            value => {
                let mut object = serde_json::Map::new();
                object.insert("payload".to_owned(), value);
                object
            }
        };
        message.insert("event".to_owned(), serde_json::Value::String(event.to_owned()));
        message.insert("source".to_owned(), serde_json::Value::String("cli".to_owned()));
        let body = serde_json::Value::Object(message);
        if body.to_string().len() > 64 * 1024 {
            return;
        }
        send_event(port, token, body);
    }
}

fn send_event(port: u16, token: &str, payload: serde_json::Value) {
    let body = payload.to_string();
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
