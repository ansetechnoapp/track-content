use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

pub(super) fn agent_scripts_run_matches_scope(
    run: &Value,
    scope: AgentScriptsScope,
    active_project_id: &str,
) -> bool {
    let project_id = run.get("projectId").and_then(Value::as_str);
    match scope {
        AgentScriptsScope::TousLesProjets => true,
        AgentScriptsScope::Bureau => project_id == Some("desktop-global"),
        AgentScriptsScope::ProjetActif => project_id == Some(active_project_id),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum AgentScriptsTab {
    Catalogue,
    Actifs,
    #[default]
    Inspecteur,
    Console,
    Historique,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum AgentScriptsScope {
    ProjetActif,
    Bureau,
    #[default]
    TousLesProjets,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum AgentScriptsOrigin {
    #[default]
    General,
    OpenToonz,
    Vectorize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum AgentScriptsRequestKind {
    Catalogue,
    Plan,
    Approbation,
    Run,
    Runs,
    RunsAll,
    Status,
    Cancel,
    Scheduler,
    Diagnostics,
}

impl AgentScriptsRequestKind {
    pub(in crate::app) fn id_prefix(self) -> &'static str {
        match self {
            Self::Catalogue => "hub.catalog",
            Self::Plan => "hub.plan",
            Self::Approbation => "hub.approve",
            Self::Run => "hub.run",
            Self::Runs => "hub.runs",
            Self::RunsAll => "hub.runs.all",
            Self::Status => "hub.status",
            Self::Cancel => "hub.cancel",
            Self::Scheduler => "hub.scheduler.status",
            Self::Diagnostics => "hub.diagnostics",
        }
    }

    pub(in crate::app) fn command(self) -> &'static str {
        match self {
            Self::Catalogue => "catalog",
            Self::Plan => "plan",
            Self::Approbation => "approve",
            Self::Run => "run",
            Self::Runs => "runs",
            Self::RunsAll => "runs_all",
            Self::Status => "status",
            Self::Cancel => "cancel",
            Self::Scheduler => "scheduler.status",
            Self::Diagnostics => "diagnostics",
        }
    }
}

#[derive(Default)]
pub(in crate::app) struct AgentScriptsWorkspaceState {
    pub(in crate::app) catalog: Vec<Value>,
    pub(in crate::app) history: Vec<Value>,
    pub(in crate::app) scheduler: Option<Value>,
    pub(in crate::app) diagnostics: Option<Value>,
    pub(in crate::app) selected_script_id: String,
    pub(in crate::app) selected_run_id: String,
    pub(in crate::app) selected_project_id: String,
    pub(in crate::app) inputs_by_script: BTreeMap<String, BTreeMap<String, String>>,
    pub(in crate::app) search: String,
    pub(in crate::app) history_search: String,
    pub(in crate::app) history_status_filter: String,
    pub(in crate::app) log_search: String,
    pub(in crate::app) log_stream_filter: String,
    pub(in crate::app) auto_scroll: bool,
    pub(in crate::app) console_preferences_initialized: bool,
    pub(in crate::app) history_project_id: String,
    pub(in crate::app) history_scope: Option<AgentScriptsScope>,
    pub(in crate::app) history_generation: u64,
    pub(in crate::app) family_filter: String,
    pub(in crate::app) type_filter: String,
    pub(in crate::app) risk_filter: String,
    pub(in crate::app) favorites: BTreeSet<String>,
    pub(in crate::app) favorites_initialized: bool,
    pub(in crate::app) inputs: BTreeMap<String, String>,
    pub(in crate::app) plan: Option<Value>,
    pub(in crate::app) plan_project_id: String,
    pub(in crate::app) plan_generation: u64,
    pub(in crate::app) run: Option<Value>,
    pub(in crate::app) active_runs: BTreeMap<String, Value>,
    pub(in crate::app) approval_id: Option<String>,
    pub(in crate::app) approval_project_id: String,
    pub(in crate::app) approval_script_id: String,
    pub(in crate::app) approval_inputs: Option<Value>,
    pub(in crate::app) tab: AgentScriptsTab,
    pub(in crate::app) scope: AgentScriptsScope,
    pub(in crate::app) origin: AgentScriptsOrigin,
    pub(in crate::app) request_sequence: u64,
    pub(in crate::app) pending_requests: BTreeMap<String, AgentScriptsRequestKind>,
    pub(in crate::app) pending_history_contexts: BTreeMap<String, (u64, AgentScriptsScope, String)>,
    pub(in crate::app) pending_plan_contexts: BTreeMap<String, (u64, String, String, Value)>,
    pub(in crate::app) pending_status_runs: BTreeMap<String, String>,
    pub(in crate::app) status_pending_runs: BTreeSet<String>,
    pub(in crate::app) catalog_requested: bool,
    pub(in crate::app) history_requested: bool,
    pub(in crate::app) catalog_loading: bool,
    pub(in crate::app) history_loading: bool,
    pub(in crate::app) scheduler_loading: bool,
    pub(in crate::app) diagnostics_loading: bool,
    pub(in crate::app) plan_pending: bool,
    pub(in crate::app) approval_pending: bool,
    pub(in crate::app) run_pending: bool,
    pub(in crate::app) write_confirmed: bool,
    pub(in crate::app) request_error: Option<String>,
    pub(in crate::app) notice: Option<String>,
    pub(in crate::app) next_scheduler_refresh: Option<Instant>,
    pub(in crate::app) next_status_poll: Option<Instant>,
    pub(in crate::app) file_picker_rx: Option<(String, bool, Receiver<Option<PathBuf>>)>,
    pub(in crate::app) artifact_open_rx: Option<Receiver<Result<(), String>>>,
    pub(in crate::app) artifact_open_status: Option<String>,
}

impl AgentScriptsWorkspaceState {
    pub(in crate::app) fn clear_plan(&mut self) {
        self.plan_generation = self.plan_generation.wrapping_add(1).max(1);
        self.plan = None;
        self.plan_project_id.clear();
        self.plan_pending = false;
        self.approval_id = None;
        self.approval_project_id.clear();
        self.approval_script_id.clear();
        self.approval_inputs = None;
        self.approval_pending = false;
        self.write_confirmed = false;
    }

    pub(in crate::app) fn current_inputs_value(&self) -> Value {
        serde_json::to_value(&self.inputs).unwrap_or_else(|_| Value::Object(Default::default()))
    }

    pub(in crate::app) fn save_selected_inputs(&mut self) {
        if !self.selected_script_id.is_empty() {
            self.inputs_by_script
                .insert(self.selected_script_id.clone(), self.inputs.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentScriptsScope, agent_scripts_run_matches_scope};
    use serde_json::json;

    #[test]
    fn active_runs_respect_the_selected_history_scope() {
        let project_run = json!({"projectId":"project-a"});
        let desktop_run = json!({"projectId":"desktop-global"});

        assert!(agent_scripts_run_matches_scope(
            &project_run,
            AgentScriptsScope::ProjetActif,
            "project-a"
        ));
        assert!(!agent_scripts_run_matches_scope(
            &project_run,
            AgentScriptsScope::ProjetActif,
            "project-b"
        ));
        assert!(!agent_scripts_run_matches_scope(
            &project_run,
            AgentScriptsScope::Bureau,
            "project-a"
        ));
        assert!(agent_scripts_run_matches_scope(
            &desktop_run,
            AgentScriptsScope::Bureau,
            "project-a"
        ));
        assert!(agent_scripts_run_matches_scope(
            &project_run,
            AgentScriptsScope::TousLesProjets,
            "project-b"
        ));
    }
}
