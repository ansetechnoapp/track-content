mod bridge;
mod catalog_ui;
mod console_ui;
mod header_ui;
mod history_ui;
mod inspector_ui;
mod screen;
mod state;

pub(super) use state::{AgentScriptsOrigin, AgentScriptsWorkspaceState};
#[cfg(feature = "gui-diagnostics")]
pub(super) use state::{AgentScriptsScope, AgentScriptsTab};

use crate::app::{Screen, TrackContentApp, WorkspaceTab};
use serde_json::Value;
use std::collections::BTreeMap;

impl TrackContentApp {
    pub(super) fn open_agent_scripts(&mut self) {
        self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::AgentScripts));
        self.ensure_agent_scripts_data();
    }

    pub(super) fn open_agent_scripts_for_action(
        &mut self,
        script_id: &str,
        inputs: BTreeMap<String, String>,
        origin: state::AgentScriptsOrigin,
    ) {
        let workspace = &mut self.agent_scripts;
        workspace.save_selected_inputs();
        workspace.selected_script_id = script_id.to_owned();
        workspace.inputs = inputs;
        workspace.save_selected_inputs();
        workspace.origin = origin;
        workspace.tab = state::AgentScriptsTab::Inspecteur;
        workspace.clear_plan();
        workspace.run_pending = false;
        workspace.notice = None;
        self.open_agent_scripts();
    }

    pub(super) fn open_agent_scripts_for_run(&mut self, run: Value) {
        let workspace = &mut self.agent_scripts;
        workspace.save_selected_inputs();
        workspace.selected_script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        workspace.selected_run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        workspace.selected_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        workspace.inputs = run
            .get("inputs")
            .and_then(Value::as_object)
            .map(|inputs| {
                inputs
                    .iter()
                    .map(|(key, value)| {
                        let value = value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string());
                        (key.clone(), value)
                    })
                    .collect()
            })
            .unwrap_or_default();
        workspace.save_selected_inputs();
        workspace.run = Some(run);
        workspace.origin = state::AgentScriptsOrigin::General;
        workspace.tab = state::AgentScriptsTab::Console;
        workspace.scope = state::AgentScriptsScope::TousLesProjets;
        self.open_agent_scripts();
        self.refresh_agent_scripts_history();
        self.refresh_agent_scripts_selected_run();
    }

    pub(super) fn open_agent_scripts_for_vectorize(&mut self) {
        let script_id = self.agent_scripts.selected_script_id.clone();
        let inputs = self.agent_scripts.inputs.clone();
        self.open_agent_scripts_for_action(
            &script_id,
            inputs,
            state::AgentScriptsOrigin::Vectorize,
        );
    }

    pub(super) fn current_agent_script_project_id(&self) -> &str {
        if self.shell.project_id.is_empty() {
            "desktop-global"
        } else {
            self.shell.project_id.as_str()
        }
    }
}
