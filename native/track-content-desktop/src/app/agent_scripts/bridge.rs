use super::state::{
    AgentScriptsOrigin, AgentScriptsRequestKind, AgentScriptsScope, AgentScriptsTab,
    agent_scripts_run_matches_scope,
};
use crate::app::{TrackContentApp, media_viewer_ui};
use eframe::egui;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

impl TrackContentApp {
    pub(in crate::app) fn ensure_agent_scripts_data(&mut self) {
        let history_project_id = if self.agent_scripts.scope == AgentScriptsScope::ProjetActif {
            self.current_agent_script_project_id().to_owned()
        } else if self.agent_scripts.scope == AgentScriptsScope::Bureau {
            "desktop-global".to_owned()
        } else {
            String::new()
        };
        if self.agent_scripts.history_scope != Some(self.agent_scripts.scope)
            || self.agent_scripts.history_project_id != history_project_id
        {
            self.agent_scripts.history_scope = Some(self.agent_scripts.scope);
            self.agent_scripts.history_project_id = history_project_id;
            self.agent_scripts.history_requested = false;
            self.agent_scripts.history_loading = false;
            self.agent_scripts.history.clear();
            self.agent_scripts.active_runs.clear();
        }
        if !self.agent_scripts.favorites_initialized {
            self.agent_scripts.favorites.extend([
                "video.preflight".to_owned(),
                "project.full-preflight".to_owned(),
                "video.tools-check".to_owned(),
                "scripts.resource-status".to_owned(),
                "project.registry-audit".to_owned(),
            ]);
            self.agent_scripts.favorites_initialized = true;
        }
        if !self.agent_scripts.console_preferences_initialized {
            self.agent_scripts.auto_scroll = true;
            self.agent_scripts.log_stream_filter = "all".to_owned();
            self.agent_scripts.console_preferences_initialized = true;
        }
        if !self.agent_scripts.catalog_requested {
            self.agent_scripts.catalog_requested = true;
            self.agent_scripts.catalog_loading = true;
            if !self.send_agent_scripts_request(AgentScriptsRequestKind::Catalogue, json!({})) {
                self.agent_scripts.catalog_requested = false;
            }
        }
        if !self.agent_scripts.history_requested {
            self.refresh_agent_scripts_history();
        }
        if self
            .agent_scripts
            .next_scheduler_refresh
            .is_none_or(|deadline| Instant::now() >= deadline)
            && !self.agent_scripts.scheduler_loading
        {
            self.agent_scripts.scheduler_loading = true;
            let sent =
                self.send_agent_scripts_request(AgentScriptsRequestKind::Scheduler, json!({}));
            self.agent_scripts.next_scheduler_refresh =
                Some(Instant::now() + Duration::from_secs(if sent { 3 } else { 5 }));
        }
    }

    pub(in crate::app) fn refresh_agent_scripts_history(&mut self) {
        self.agent_scripts.history_generation =
            self.agent_scripts.history_generation.wrapping_add(1).max(1);
        let project_id = if self.agent_scripts.scope == AgentScriptsScope::ProjetActif {
            self.current_agent_script_project_id().to_owned()
        } else if self.agent_scripts.scope == AgentScriptsScope::Bureau {
            "desktop-global".to_owned()
        } else {
            String::new()
        };
        let context_changed = self.agent_scripts.history_scope != Some(self.agent_scripts.scope)
            || self.agent_scripts.history_project_id != project_id;
        if context_changed {
            self.agent_scripts.history.clear();
            self.agent_scripts.active_runs.clear();
        }
        self.agent_scripts.history_scope = Some(self.agent_scripts.scope);
        self.agent_scripts.history_project_id = project_id;
        self.agent_scripts.history_requested = true;
        self.agent_scripts.history_loading = true;
        let (kind, payload) = if self.agent_scripts.scope == AgentScriptsScope::TousLesProjets {
            (AgentScriptsRequestKind::RunsAll, json!({ "limit": 500 }))
        } else {
            (
                AgentScriptsRequestKind::Runs,
                json!({ "project_id": self.agent_scripts.history_project_id }),
            )
        };
        let request = self.send_agent_scripts_request(kind, payload);
        if !request {
            self.agent_scripts.history_requested = false;
        }
    }

    pub(in crate::app) fn refresh_agent_scripts_runtime_diagnostics(&mut self) {
        self.agent_scripts.diagnostics_loading = true;
        self.agent_scripts.request_error = None;
        if !self.send_agent_scripts_request(AgentScriptsRequestKind::Diagnostics, json!({})) {
            self.agent_scripts.diagnostics_loading = false;
        }
    }

    pub(in crate::app) fn refresh_agent_scripts_selected_run(&mut self) {
        let Some(run) = self.agent_scripts.run.as_ref() else {
            return;
        };
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or("desktop-global")
            .to_owned();
        if run_id.is_empty() {
            return;
        }
        if self.agent_scripts.status_pending_runs.contains(&run_id) {
            return;
        }
        self.send_agent_scripts_request(
            AgentScriptsRequestKind::Status,
            json!({ "run_id": run_id, "project_id": project_id }),
        );
        self.agent_scripts.next_status_poll = Some(Instant::now() + Duration::from_millis(800));
    }

    pub(in crate::app) fn send_agent_scripts_request(
        &mut self,
        kind: AgentScriptsRequestKind,
        mut payload: Value,
    ) -> bool {
        if !payload.is_object() {
            payload = json!({});
        }
        self.agent_scripts.request_sequence =
            self.agent_scripts.request_sequence.wrapping_add(1).max(1);
        let request_id = format!(
            "{}:{}",
            kind.id_prefix(),
            self.agent_scripts.request_sequence
        );
        let object = payload
            .as_object_mut()
            .expect("la charge utile est un objet JSON");
        object.insert("id".to_owned(), json!(request_id));
        object.insert("command".to_owned(), json!(kind.command()));
        let status_run_id = if matches!(
            kind,
            AgentScriptsRequestKind::Status | AgentScriptsRequestKind::Cancel
        ) {
            payload
                .get("run_id")
                .and_then(Value::as_str)
                .map(str::to_owned)
        } else {
            None
        };

        let result = self
            .scripts
            .bridge
            .as_ref()
            .ok_or_else(|| {
                "Le moteur des scripts agents n’est pas disponible dans cette installation."
                    .to_owned()
            })
            .and_then(|bridge| bridge.send(payload));
        match result {
            Ok(()) => {
                if matches!(
                    kind,
                    AgentScriptsRequestKind::Runs | AgentScriptsRequestKind::RunsAll
                ) {
                    self.agent_scripts.pending_history_contexts.insert(
                        request_id.clone(),
                        (
                            self.agent_scripts.history_generation,
                            self.agent_scripts.scope,
                            self.agent_scripts.history_project_id.clone(),
                        ),
                    );
                }
                if kind == AgentScriptsRequestKind::Plan {
                    self.agent_scripts.pending_plan_contexts.insert(
                        request_id.clone(),
                        (
                            self.agent_scripts.plan_generation,
                            self.agent_scripts.selected_script_id.clone(),
                            self.shell.project_id.clone(),
                            self.agent_scripts.current_inputs_value(),
                        ),
                    );
                }
                if let Some(run_id) = status_run_id {
                    self.agent_scripts
                        .pending_status_runs
                        .insert(request_id.clone(), run_id.clone());
                    self.agent_scripts.status_pending_runs.insert(run_id);
                }
                self.agent_scripts.pending_requests.insert(request_id, kind);
                true
            }
            Err(error) => {
                self.agent_scripts.request_error = Some(error);
                self.agent_scripts.catalog_loading = false;
                self.agent_scripts.history_loading = false;
                self.agent_scripts.scheduler_loading = false;
                self.agent_scripts.diagnostics_loading = false;
                self.agent_scripts.plan_pending = false;
                self.agent_scripts.approval_pending = false;
                self.agent_scripts.run_pending = false;
                false
            }
        }
    }

    pub(in crate::app) fn handle_agent_scripts_bridge_response(
        &mut self,
        response: &Value,
    ) -> bool {
        let response_id = response
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !response_id.starts_with("hub.") {
            return false;
        }
        let Some(kind) = self.agent_scripts.pending_requests.remove(response_id) else {
            return true;
        };
        let history_context = if matches!(
            kind,
            AgentScriptsRequestKind::Runs | AgentScriptsRequestKind::RunsAll
        ) {
            self.agent_scripts
                .pending_history_contexts
                .remove(response_id)
        } else {
            None
        };
        let plan_context = if kind == AgentScriptsRequestKind::Plan {
            self.agent_scripts.pending_plan_contexts.remove(response_id)
        } else {
            None
        };
        let status_run_id = if matches!(
            kind,
            AgentScriptsRequestKind::Status | AgentScriptsRequestKind::Cancel
        ) {
            self.agent_scripts.pending_status_runs.remove(response_id)
        } else {
            None
        };
        if let Some(run_id) = &status_run_id {
            self.agent_scripts.status_pending_runs.remove(run_id);
        }
        if matches!(
            kind,
            AgentScriptsRequestKind::Runs | AgentScriptsRequestKind::RunsAll
        ) && !history_context
            .as_ref()
            .is_some_and(|context| self.agent_scripts_history_context_is_current(context))
        {
            return true;
        }
        if kind == AgentScriptsRequestKind::Plan {
            let Some(context) = plan_context.as_ref() else {
                return true;
            };
            if !self.agent_scripts_plan_context_is_current(context) {
                if context.0 == self.agent_scripts.plan_generation {
                    self.agent_scripts.clear_plan();
                    self.agent_scripts.notice = Some(
                        "Le projet, l’action ou les paramètres ont changé pendant le précontrôle; recommence-le.".to_owned(),
                    );
                }
                return true;
            }
        }
        if let Some(error) = response.get("error").and_then(Value::as_str) {
            self.handle_agent_scripts_request_error(kind, error);
            return true;
        }
        let Some(result) = response.get("result") else {
            self.handle_agent_scripts_request_error(kind, "Réponse du moteur sans résultat.");
            return true;
        };
        self.agent_scripts.request_error = None;
        match kind {
            AgentScriptsRequestKind::Catalogue => {
                self.agent_scripts.catalog_loading = false;
                self.agent_scripts.catalog_requested = true;
                self.agent_scripts.catalog = result
                    .get("scripts")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let selection_exists = self.agent_scripts.catalog.iter().any(|script| {
                    script.get("id").and_then(Value::as_str)
                        == Some(self.agent_scripts.selected_script_id.as_str())
                });
                if self.agent_scripts.selected_script_id.is_empty() || !selection_exists {
                    self.agent_scripts.save_selected_inputs();
                    self.agent_scripts.selected_script_id = self
                        .agent_scripts
                        .catalog
                        .first()
                        .and_then(|script| script.get("id"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    self.agent_scripts.inputs = self
                        .agent_scripts
                        .inputs_by_script
                        .get(&self.agent_scripts.selected_script_id)
                        .cloned()
                        .unwrap_or_default();
                }
            }
            AgentScriptsRequestKind::Runs | AgentScriptsRequestKind::RunsAll => {
                self.agent_scripts.history_loading = false;
                self.agent_scripts.history_requested = true;
                let received_runs = result
                    .get("runs")
                    .and_then(Value::as_array)
                    .or_else(|| result.as_array())
                    .cloned()
                    .unwrap_or_default();
                for run in &received_runs {
                    self.upsert_agent_scripts_history(run);
                }
                self.agent_scripts.active_runs = self
                    .agent_scripts
                    .history
                    .iter()
                    .filter(|run| run_is_active(run) && self.agent_scripts_run_matches_scope(run))
                    .filter_map(|run| {
                        run.get("runId")
                            .and_then(Value::as_str)
                            .map(|run_id| (run_id.to_owned(), run.clone()))
                    })
                    .collect();
                self.agent_scripts
                    .status_pending_runs
                    .retain(|run_id| self.agent_scripts.active_runs.contains_key(run_id));
                if !self.agent_scripts.selected_run_id.is_empty()
                    && let Some(run) = self.agent_scripts.history.iter().find(|run| {
                        run.get("runId").and_then(Value::as_str)
                            == Some(self.agent_scripts.selected_run_id.as_str())
                    })
                {
                    self.agent_scripts.run = Some(run.clone());
                }
            }
            AgentScriptsRequestKind::Scheduler => {
                self.agent_scripts.scheduler_loading = false;
                self.agent_scripts.scheduler = Some(result.clone());
                self.agent_scripts.next_scheduler_refresh =
                    Some(Instant::now() + Duration::from_secs(3));
            }
            AgentScriptsRequestKind::Diagnostics => {
                self.agent_scripts.diagnostics_loading = false;
                self.agent_scripts.diagnostics = Some(result.clone());
            }
            AgentScriptsRequestKind::Plan => {
                self.agent_scripts.plan_pending = false;
                self.agent_scripts.plan = Some(result.clone());
                self.agent_scripts.plan_project_id = plan_context
                    .as_ref()
                    .map(|context| context.2.clone())
                    .unwrap_or_default();
                if result.pointer("/script/id").and_then(Value::as_str)
                    != Some(self.agent_scripts.selected_script_id.as_str())
                    || result.get("resolved_inputs")
                        != plan_context.as_ref().map(|context| &context.3)
                {
                    self.agent_scripts.clear_plan();
                    self.agent_scripts.notice = Some("Le plan reçu ne correspond pas à l’action ou aux paramètres affichés; recommence le précontrôle.".to_owned());
                    return true;
                }
                self.agent_scripts.approval_id = None;
                self.agent_scripts.write_confirmed = false;
                self.agent_scripts.notice = Some(
                    "Précontrôle reçu du registre; aucune commande n’a été lancée.".to_owned(),
                );
                self.agent_scripts.tab = AgentScriptsTab::Inspecteur;
            }
            AgentScriptsRequestKind::Approbation => {
                self.agent_scripts.approval_pending = false;
                let approval_id = result
                    .get("approval_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let context_matches = self.agent_scripts.approval_script_id
                    == self.agent_scripts.selected_script_id
                    && self.agent_scripts.approval_project_id
                        == self.current_agent_script_project_id()
                    && self.agent_scripts.plan_project_id == self.shell.project_id
                    && self.agent_scripts.approval_inputs.as_ref()
                        == Some(&self.agent_scripts.current_inputs_value())
                    && self.agent_scripts.plan.as_ref().is_some_and(|plan| {
                        plan.pointer("/script/id").and_then(Value::as_str)
                            == Some(self.agent_scripts.selected_script_id.as_str())
                            && plan.get("resolved_inputs")
                                == Some(&self.agent_scripts.current_inputs_value())
                    });
                if approval_id.is_empty() || !context_matches {
                    self.agent_scripts.approval_id = None;
                    self.agent_scripts.write_confirmed = false;
                    self.agent_scripts.notice = Some(
                        "Le contexte a changé; aucun run n’a été démarré. Refais le précontrôle."
                            .to_owned(),
                    );
                } else {
                    self.agent_scripts.approval_id = Some(approval_id.to_owned());
                    let mut payload = json!({
                        "script_id": self.agent_scripts.selected_script_id,
                        "project_id": self.current_agent_script_project_id(),
                        "inputs": self.agent_scripts.current_inputs_value(),
                        "approval_id": approval_id,
                        "dry_run": false,
                    });
                    self.agent_scripts.run = None;
                    self.agent_scripts.run_pending = true;
                    self.agent_scripts.tab = AgentScriptsTab::Console;
                    self.agent_scripts.notice = Some(
                        "Approbation ponctuelle obtenue; démarrage transmis au registre."
                            .to_owned(),
                    );
                    let _ = self.send_agent_scripts_request(
                        AgentScriptsRequestKind::Run,
                        std::mem::take(&mut payload),
                    );
                }
            }
            AgentScriptsRequestKind::Run => {
                self.agent_scripts.run_pending = false;
                self.agent_scripts.run = Some(result.clone());
                self.agent_scripts.selected_run_id = result
                    .get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.agent_scripts.selected_project_id = result
                    .get("projectId")
                    .and_then(Value::as_str)
                    .unwrap_or("desktop-global")
                    .to_owned();
                self.agent_scripts.tab = AgentScriptsTab::Console;
                self.agent_scripts.next_status_poll = Some(Instant::now());
                self.upsert_agent_scripts_history(result);
                self.process_agent_scripts_run_for_origin(result);
                self.refresh_agent_scripts_history_if_active();
            }
            AgentScriptsRequestKind::Status | AgentScriptsRequestKind::Cancel => {
                if !result.is_null() {
                    self.upsert_agent_scripts_history(result);
                    self.process_agent_scripts_run_for_origin(result);
                    let run_id = result
                        .get("runId")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let canonical = self
                        .agent_scripts
                        .history
                        .iter()
                        .find(|run| run.get("runId").and_then(Value::as_str) == Some(run_id))
                        .cloned()
                        .unwrap_or_else(|| result.clone());
                    let status = canonical
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if self.agent_scripts.selected_run_id == run_id {
                        self.agent_scripts.run = Some(canonical.clone());
                    }
                    if matches!(status, "queued" | "running")
                        && self.agent_scripts_run_matches_scope(&canonical)
                    {
                        self.agent_scripts
                            .active_runs
                            .insert(run_id.to_owned(), canonical);
                    } else {
                        self.agent_scripts.active_runs.remove(run_id);
                        self.agent_scripts.next_scheduler_refresh = Some(Instant::now());
                        self.refresh_agent_scripts_history_if_active();
                    }
                    self.agent_scripts.next_status_poll =
                        Some(Instant::now() + Duration::from_millis(800));
                }
            }
        }
        true
    }

    fn agent_scripts_history_context_is_current(
        &self,
        context: &(u64, AgentScriptsScope, String),
    ) -> bool {
        let (generation, scope, project_id) = context;
        *generation == self.agent_scripts.history_generation
            && *scope == self.agent_scripts.scope
            && project_id == &self.agent_scripts.history_project_id
            && (*scope != AgentScriptsScope::ProjetActif
                || project_id == self.current_agent_script_project_id())
    }

    fn agent_scripts_run_matches_scope(&self, run: &Value) -> bool {
        agent_scripts_run_matches_scope(
            run,
            self.agent_scripts.scope,
            self.current_agent_script_project_id(),
        )
    }

    fn agent_scripts_plan_context_is_current(
        &self,
        context: &(u64, String, String, Value),
    ) -> bool {
        context.0 == self.agent_scripts.plan_generation
            && context.1 == self.agent_scripts.selected_script_id
            && context.2 == self.shell.project_id
            && context.3 == self.agent_scripts.current_inputs_value()
    }

    fn handle_agent_scripts_request_error(&mut self, kind: AgentScriptsRequestKind, error: &str) {
        self.agent_scripts.request_error = Some(error.to_owned());
        match kind {
            AgentScriptsRequestKind::Catalogue => {
                self.agent_scripts.catalog_loading = false;
                self.agent_scripts.catalog_requested = false;
            }
            AgentScriptsRequestKind::Runs | AgentScriptsRequestKind::RunsAll => {
                self.agent_scripts.history_loading = false;
                self.agent_scripts.history_requested = false;
            }
            AgentScriptsRequestKind::Scheduler => self.agent_scripts.scheduler_loading = false,
            AgentScriptsRequestKind::Diagnostics => self.agent_scripts.diagnostics_loading = false,
            AgentScriptsRequestKind::Plan => self.agent_scripts.plan_pending = false,
            AgentScriptsRequestKind::Approbation => self.agent_scripts.approval_pending = false,
            AgentScriptsRequestKind::Run => self.agent_scripts.run_pending = false,
            AgentScriptsRequestKind::Status | AgentScriptsRequestKind::Cancel => {
                self.agent_scripts.next_status_poll = Some(Instant::now() + Duration::from_secs(3));
            }
        }
    }

    pub(super) fn upsert_agent_scripts_history(&mut self, run: &Value) {
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() {
            return;
        }
        if let Some(existing) = self
            .agent_scripts
            .history
            .iter_mut()
            .find(|candidate| candidate.get("runId").and_then(Value::as_str) == Some(run_id))
        {
            if run_updated_at(run) >= run_updated_at(existing) {
                *existing = run.clone();
            }
        } else {
            self.agent_scripts.history.push(run.clone());
        }
        self.agent_scripts.history.sort_by(|left, right| {
            let left = left
                .get("createdAt")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let right = right
                .get("createdAt")
                .and_then(Value::as_str)
                .unwrap_or_default();
            right.cmp(left)
        });
        if let Some(current) = self
            .agent_scripts
            .history
            .iter()
            .find(|candidate| candidate.get("runId").and_then(Value::as_str) == Some(run_id))
        {
            if run_is_active(current) && self.agent_scripts_run_matches_scope(current) {
                self.agent_scripts
                    .active_runs
                    .insert(run_id.to_owned(), current.clone());
            } else {
                self.agent_scripts.active_runs.remove(run_id);
            }
        }
    }

    fn refresh_agent_scripts_history_if_active(&mut self) {
        self.agent_scripts.history_requested = false;
        if self.shell.screen == crate::app::Screen::AgentScripts {
            self.refresh_agent_scripts_history();
        }
    }

    pub(in crate::app) fn record_external_agent_script_run(&mut self, run: &Value) {
        self.upsert_agent_scripts_history(run);
    }

    fn process_agent_scripts_run_for_origin(&mut self, run: &Value) {
        if self.agent_scripts.origin == AgentScriptsOrigin::Vectorize {
            self.process_vectorize_script_result(run);
        }
    }

    pub(in crate::app) fn poll_agent_scripts_run(&mut self, ctx: &egui::Context) {
        if self.agent_scripts.active_runs.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(800));
        if self
            .agent_scripts
            .next_status_poll
            .is_some_and(|deadline| Instant::now() < deadline)
        {
            return;
        }
        let active_runs = self
            .agent_scripts
            .active_runs
            .iter()
            .filter(|(run_id, run)| {
                run_is_active(run) && !self.agent_scripts.status_pending_runs.contains(*run_id)
            })
            .filter_map(|(run_id, run)| {
                let project_id = run.get("projectId").and_then(Value::as_str)?;
                Some((run_id.clone(), project_id.to_owned()))
            })
            .collect::<Vec<_>>();
        for (run_id, project_id) in active_runs {
            self.send_agent_scripts_request(
                AgentScriptsRequestKind::Status,
                json!({ "run_id": run_id, "project_id": project_id }),
            );
        }
        self.agent_scripts.next_status_poll = Some(Instant::now() + Duration::from_millis(800));
    }

    pub(in crate::app) fn start_agent_scripts_plan(&mut self) {
        let selected_id = self.agent_scripts.selected_script_id.clone();
        if selected_id.is_empty() || self.agent_scripts.plan_pending {
            return;
        }
        self.agent_scripts.clear_plan();
        self.agent_scripts.plan_pending = true;
        self.agent_scripts.plan_project_id = self.shell.project_id.clone();
        self.agent_scripts.request_error = None;
        let inputs = self.agent_scripts.current_inputs_value();
        let request = self.send_agent_scripts_request(
            AgentScriptsRequestKind::Plan,
            json!({ "script_id": selected_id, "inputs": inputs }),
        );
        if !request {
            self.agent_scripts.plan_pending = false;
        }
    }

    pub(in crate::app) fn start_agent_scripts_run(&mut self, dry_run: bool) {
        if self.agent_scripts.run_pending || !self.agent_scripts_plan_matches_selection() {
            return;
        }
        let requires_approval = self
            .agent_scripts
            .plan
            .as_ref()
            .and_then(|plan| plan.get("requires_human_approval"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !dry_run && requires_approval {
            if !self.agent_scripts.write_confirmed || self.agent_scripts.approval_pending {
                return;
            }
            let inputs = self.agent_scripts.current_inputs_value();
            self.agent_scripts.approval_script_id = self.agent_scripts.selected_script_id.clone();
            self.agent_scripts.approval_project_id =
                self.current_agent_script_project_id().to_owned();
            self.agent_scripts.approval_inputs = Some(inputs.clone());
            self.agent_scripts.approval_pending = true;
            let sent = self.send_agent_scripts_request(
                AgentScriptsRequestKind::Approbation,
                json!({
                    "script_id": self.agent_scripts.selected_script_id,
                    "project_id": self.agent_scripts.approval_project_id,
                    "inputs": inputs,
                }),
            );
            if !sent {
                self.agent_scripts.approval_pending = false;
            }
            return;
        }

        self.agent_scripts.run = None;
        self.agent_scripts.run_pending = true;
        self.agent_scripts.notice = Some(if dry_run {
            "Simulation envoyée; aucune commande de script ne sera lancée.".to_owned()
        } else {
            "Exécution transmise au registre.".to_owned()
        });
        self.agent_scripts.tab = AgentScriptsTab::Console;
        let sent = self.send_agent_scripts_request(
            AgentScriptsRequestKind::Run,
            json!({
                "script_id": self.agent_scripts.selected_script_id,
                "project_id": self.current_agent_script_project_id(),
                "inputs": self.agent_scripts.current_inputs_value(),
                "dry_run": dry_run,
            }),
        );
        if !sent {
            self.agent_scripts.run_pending = false;
        }
    }

    pub(in crate::app) fn cancel_agent_scripts_run(&mut self) {
        let Some(run) = self.agent_scripts.run.as_ref() else {
            return;
        };
        let Some(run_id) = run.get("runId").and_then(Value::as_str).map(str::to_owned) else {
            return;
        };
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or("desktop-global")
            .to_owned();
        self.send_agent_scripts_request(
            AgentScriptsRequestKind::Cancel,
            json!({ "run_id": run_id, "project_id": project_id }),
        );
    }

    pub(in crate::app) fn agent_scripts_plan_matches_selection(&self) -> bool {
        let workspace = &self.agent_scripts;
        let Some(plan) = workspace.plan.as_ref() else {
            return false;
        };
        workspace.plan_project_id == self.shell.project_id
            && plan.pointer("/script/id").and_then(Value::as_str)
                == Some(workspace.selected_script_id.as_str())
            && plan.get("resolved_inputs") == Some(&workspace.current_inputs_value())
    }

    pub(in crate::app) fn begin_agent_scripts_file_picker(
        &mut self,
        input_id: String,
        directory: bool,
        ctx: &egui::Context,
    ) {
        if self.agent_scripts.file_picker_rx.is_some() {
            return;
        }
        let picker = rfd::AsyncFileDialog::new().set_title(if directory {
            "Choisir un dossier"
        } else {
            "Choisir un fichier"
        });
        let future = async move {
            if directory {
                picker
                    .pick_folder()
                    .await
                    .map(|file| file.path().to_path_buf())
            } else {
                picker
                    .pick_file()
                    .await
                    .map(|file| file.path().to_path_buf())
            }
        };
        match media_viewer_ui::spawn_ui_future(ctx.clone(), "agent-scripts-file-picker", future) {
            Ok(receiver) => {
                self.agent_scripts.file_picker_rx = Some((input_id, directory, receiver));
                self.agent_scripts.notice = Some("Sélecteur natif ouvert…".to_owned());
            }
            Err(error) => self.agent_scripts.request_error = Some(error),
        }
    }

    pub(in crate::app) fn poll_agent_scripts_file_picker(&mut self, ctx: &egui::Context) {
        let Some((input_id, _directory, receiver)) = self.agent_scripts.file_picker_rx.as_ref()
        else {
            return;
        };
        match receiver.try_recv() {
            Ok(selected) => {
                let input_id = input_id.clone();
                self.agent_scripts.file_picker_rx = None;
                if let Some(path) = selected {
                    self.agent_scripts
                        .inputs
                        .insert(input_id, path.display().to_string());
                    self.agent_scripts.save_selected_inputs();
                    self.agent_scripts.clear_plan();
                    self.agent_scripts.notice =
                        Some("Chemin sélectionné. Le précontrôle doit être refait.".to_owned());
                } else {
                    self.agent_scripts.notice = Some("Sélection de fichier annulée.".to_owned());
                }
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100))
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.agent_scripts.file_picker_rx = None;
                self.agent_scripts.request_error =
                    Some("Le sélecteur de fichier s’est fermé sans réponse.".to_owned());
            }
        }
    }
}

fn run_is_active(run: &Value) -> bool {
    run.get("status")
        .and_then(Value::as_str)
        .is_some_and(|status| matches!(status, "queued" | "running"))
}

fn run_updated_at(run: &Value) -> &str {
    run.get("updatedAt")
        .or_else(|| run.get("completedAt"))
        .or_else(|| run.get("createdAt"))
        .and_then(Value::as_str)
        .unwrap_or_default()
}
