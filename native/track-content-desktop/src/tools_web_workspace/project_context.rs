//! The native selector owns the project context of the embedded Tools document.
use super::{BrowserEvent, StatusSeverity, Workspace, tools_lifecycle_url};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub(super) struct ProjectContext {
    identity: (String, String, String),
    snapshot: Value,
    dirty: bool,
    resolved: bool,
    awaiting_since: Option<Instant>,
}

impl Default for ProjectContext {
    fn default() -> Self {
        Self {
            identity: Default::default(),
            snapshot: json!({
                "schema_version": 1,
                "session_id": uuid::Uuid::new_v4().to_string(),
                "request_id": uuid::Uuid::new_v4().to_string(),
                "revision": 0,
                "project": null
            }),
            dirty: true,
            resolved: false,
            awaiting_since: None,
        }
    }
}

impl ProjectContext {
    pub(super) fn is_resolved(&self) -> bool {
        self.resolved
    }
    pub(super) fn script(&self) -> String {
        let origin = crate::worktree_runtime::app_origin().unwrap_or_default();
        format!(
            "if (location.origin === '{}') {{ window.__TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__ = {}; window.dispatchEvent(new CustomEvent('track-content:desktop-project-context', {{detail: window.__TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__}})); }}",
            origin, self.snapshot
        )
    }

    pub(super) fn invalidate(&mut self) {
        self.dirty = true;
        self.resolved = false;
        self.awaiting_since = None;
    }
}

pub(super) fn parse_message(uri: &str, body: &str) -> Option<BrowserEvent> {
    if body.len() > 4096 || !tools_lifecycle_url(uri) {
        return None;
    }
    let value: Value = serde_json::from_str(body).ok()?;
    match value.get("type")?.as_str()? {
        "desktop-project-context-ready" | "desktop-project-context-result" => {
            Some(BrowserEvent::ProjectContext(value))
        }
        _ => None,
    }
}

impl Workspace {
    pub fn set_overlay_open(&mut self, open: bool) {
        self.overlay_open = open;
    }

    pub fn set_project_context(&mut self, project_id: &str, title: &str, draft_id: &str) {
        let identity = (project_id.to_owned(), title.to_owned(), draft_id.to_owned());
        if self.project_context.identity == identity {
            return;
        }
        self.project_context.identity = identity;
        let revision = self.project_context.snapshot["revision"]
            .as_u64()
            .unwrap_or(0)
            + 1;
        self.project_context.snapshot["revision"] = json!(revision);
        self.project_context.snapshot["request_id"] = json!(uuid::Uuid::new_v4().to_string());
        self.project_context.snapshot["project"] = if project_id.is_empty() {
            Value::Null
        } else {
            json!({"project_id": project_id, "title": title, "draft_id": draft_id})
        };
        self.project_context.invalidate();
    }

    pub(super) fn receive_project_context_message(&mut self, message: Value) {
        if message["type"] == "desktop-project-context-ready" {
            self.project_context.invalidate();
            return;
        }
        let snapshot = &self.project_context.snapshot;
        if message["schema_version"] != 1
            || message["session_id"] != snapshot["session_id"]
            || message["request_id"] != snapshot["request_id"]
            || message["revision"] != snapshot["revision"]
            || message["project_id"].as_str()
                != Some(snapshot["project"]["project_id"].as_str().unwrap_or(""))
        {
            return;
        }
        if message["status"] == "applied" {
            self.project_context.resolved = true;
            self.project_context.awaiting_since = None;
            self.set_status(
                StatusSeverity::Success,
                "Le projet global est confirmé dans les Outils web.",
            );
        } else if message["status"] == "rejected" {
            // The current web shell has masked project data and can display its diagnostic.
            self.project_context.resolved = true;
            self.project_context.awaiting_since = None;
            self.header_visible = true;
            self.set_status(StatusSeverity::Error,
                "Les Outils web n’ont pas pu appliquer le projet global. Le contexte précédent ne doit pas être utilisé.");
        }
    }

    pub(super) fn publish_project_context(
        &mut self,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        if self
            .project_context
            .awaiting_since
            .is_some_and(|started| started.elapsed() >= Duration::from_secs(25))
        {
            self.project_context.awaiting_since = None;
            self.project_context.resolved = false;
            self.header_visible = true;
            self.set_status(StatusSeverity::Error,
                "Les Outils web n’ont pas confirmé le projet global dans le délai prévu. Recharge /tools pour réessayer; l’ancien contexte reste masqué.");
        }
        if !self.project_context.dirty || !self.document_load_finished {
            return;
        }
        if !host
            .url(crate::webview_host::Surface::Tools)
            .is_some_and(|url| tools_lifecycle_url(&url))
        {
            return;
        }
        match host.evaluate_script(
            crate::webview_host::Surface::Tools,
            &self.project_context.script(),
        ) {
            Ok(()) => {
                self.project_context.dirty = false;
                self.project_context.awaiting_since = Some(Instant::now());
            }
            Err(error) => self.set_status(
                StatusSeverity::Error,
                format!("Transmission du projet global aux Outils web impossible : {error}"),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn applied(context: &ProjectContext) -> Value {
        let mut message = context.snapshot.clone();
        message["type"] = json!("desktop-project-context-result");
        message["project_id"] = context.snapshot["project"]["project_id"].clone();
        message["status"] = json!("applied");
        message
    }

    #[test]
    fn background_context_ignores_old_project_acknowledgements() {
        let mut workspace = Workspace::default();
        assert!(workspace.session_requested);
        workspace.set_project_context("project-a", "A", "draft-a");
        let acknowledgement_a = applied(&workspace.project_context);
        workspace.receive_project_context_message(acknowledgement_a.clone());
        assert!(workspace.project_context.is_resolved());

        workspace.set_project_context("project-b", "B", "draft-b");
        assert!(!workspace.project_context.is_resolved());
        workspace.receive_project_context_message(acknowledgement_a);
        assert!(!workspace.project_context.is_resolved());
        workspace.receive_project_context_message(applied(&workspace.project_context));
        assert!(workspace.project_context.is_resolved());
        assert_eq!(
            workspace.project_context.snapshot["project"]["project_id"],
            "project-b"
        );
    }
}
