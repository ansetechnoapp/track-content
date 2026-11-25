//! CapCut caption preflight, conversion, review, and native timeline import.

use std::{collections::BTreeMap, path::PathBuf, sync::mpsc::Receiver};

use crate::app::egui;
use serde_json::{Value, json};

use super::editing_studio_theme::{
    ACCENT, PANEL, PANEL_RAISED, SEPARATOR, TEXT, TEXT_DISABLED, bold_font,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct DefaultTextDragPayload;

#[derive(Default)]
pub(super) struct CapcutCaptionUiState {
    pub(super) active_project_id: String,
    pub(super) active_project_title: String,
    pub(super) linked_capcut_title: Option<String>,
    pub(super) linked_draft_id: Option<String>,
    pub(super) script_run: Option<Value>,
    pub(super) script_plan: Option<Value>,
    pub(super) script_plan_pending: bool,
    pub(super) script_run_pending: bool,
    pub(super) script_plan_project_id: String,
    pub(super) script_inputs: BTreeMap<String, String>,
    pub(super) script_write_confirmed: bool,
    pub(super) script_approval_pending: bool,
    pub(super) preflight_result: Option<Value>,
    pub(super) preflight_project_id: String,
    pub(super) preflight_draft_id: String,
    pub(super) conversion_result: Option<Value>,
    pub(super) result_error: Option<String>,
    pub(super) report_path: Option<PathBuf>,
    pub(super) backup_path: Option<PathBuf>,
    pub(super) loading: bool,
    pub(super) worker_rx:
        Option<Receiver<super::editing_studio_capcut_conversion::CaptionConversionWorkerMessage>>,
    pub(super) loaded_run_id: String,
    pub(super) generation: u64,
    pub(super) context_run_id: String,
    pub(super) context_run_project_id: String,
    pub(super) context_script_id: String,
    pub(super) context_draft_id: String,
    pub(super) retry_context:
        Option<super::editing_studio_capcut_conversion::CaptionConversionWorkerContext>,
    pub(super) flow: CapcutCaptionFlow,
    pub(super) pending_action: Option<CapcutCaptionAction>,
    pub(super) notice: Option<String>,
    pub(super) transition_workspace_open: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CapcutCaptionFlow {
    #[default]
    Idle,
    AwaitingPreflightPlan { combined: bool },
    AwaitingPreflightRun { combined: bool },
    AwaitingApplyPlan { combined: bool },
    AwaitingApplyRun { combined: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CapcutCaptionAction {
    PlanPreflight { combined: bool },
    RunPreflight { combined: bool },
    PlanApply { combined: bool },
    RunApply { combined: bool },
    SetWriteConfirmed(bool),
    Import,
    Retry,
    BeginCombined,
    RevealReport,
    RevealBackup,
}

fn current_preflight(state: &CapcutCaptionUiState) -> Option<&Value> {
    let draft_id = state.linked_draft_id.as_deref()?;
    if state.preflight_project_id == state.active_project_id
        && state.preflight_draft_id == draft_id
    {
        state.preflight_result.as_ref()
    } else {
        None
    }
}

fn caption_segments(receipt: &Value) -> Vec<(String, f64, f64)> {
    receipt
        .pointer("/result/captionSegments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|segment| {
            Some((
                segment.get("text")?.as_str()?.to_owned(),
                segment.get("start_seconds")?.as_f64()?,
                segment.get("duration_seconds")?.as_f64()?,
            ))
        })
        .collect()
}

fn preflight_ready(receipt: &Value) -> bool {
    receipt.pointer("/result/ready").and_then(Value::as_bool) == Some(true)
        && receipt
            .pointer("/result/captionSegments")
            .and_then(Value::as_array)
            .is_some_and(|segments| !segments.is_empty())
        && receipt.pointer("/result/capcut/detectable").and_then(Value::as_bool) == Some(true)
        && receipt.pointer("/result/capcut/open").and_then(Value::as_bool) == Some(false)
}

fn plan_matches(state: &CapcutCaptionUiState, script_id: &str) -> bool {
    let inputs = serde_json::to_value(&state.script_inputs).unwrap_or(Value::Null);
    state.script_plan_project_id == state.active_project_id
        && state.script_plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id)
                && plan.get("resolved_inputs") == Some(&inputs)
        })
}

fn active_caption_run(state: &CapcutCaptionUiState) -> bool {
    state.loading
        || state.script_plan_pending
        || state.script_run_pending
        || state.script_approval_pending
        || state.script_run.as_ref().is_some_and(|run| {
            matches!(run.get("status").and_then(Value::as_str), Some("queued" | "running"))
                && matches!(run.get("scriptId").and_then(Value::as_str), Some(
                    "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
                ))
        })
}

impl super::TrackContentApp {
    pub(super) fn sync_capcut_caption_panel(&mut self) {
        let project_id = self.shell.project_id.clone();
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .cloned();
        let project_title = project
            .as_ref()
            .map(|project| project.title.clone())
            .unwrap_or_else(|| self.shell.project_title.clone());
        let capcut_title = project.as_ref().and_then(|project| project.capcut_title.clone());
        let draft_id = project.as_ref().and_then(|project| project.draft_id.clone());
        let source_changed = {
            let state = &self.workspaces.editing_studio_ui.capcut_caption;
            state.active_project_id != project_id || state.linked_draft_id != draft_id
        };
        if source_changed {
            let pending_caption_approval = self.scripts.pending_approval.as_ref().is_some_and(|payload| {
                matches!(
                    payload.get("script_id").and_then(Value::as_str),
                    Some("capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply")
                )
            });
            let plan_is_caption = self.scripts.plan.as_ref().is_some_and(|plan| {
                matches!(
                    plan.pointer("/script/id").and_then(Value::as_str),
                    Some("capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply")
                )
            });
            if pending_caption_approval {
                self.clear_pending_script_approval();
            }
            if plan_is_caption {
                self.scripts.plan = None;
                self.scripts.plan_pending = false;
                self.scripts.plan_project_id.clear();
            }
        }

        let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
        if source_changed {
            state.generation = state.generation.wrapping_add(1);
            state.preflight_result = None;
            state.preflight_project_id.clear();
            state.preflight_draft_id.clear();
            state.conversion_result = None;
            state.report_path = None;
            state.backup_path = None;
            state.worker_rx = None;
            state.loading = false;
            state.loaded_run_id.clear();
            state.context_run_id.clear();
            state.context_run_project_id.clear();
            state.context_script_id.clear();
            state.context_draft_id.clear();
            state.retry_context = None;
            state.result_error = None;
            state.flow = CapcutCaptionFlow::Idle;
            state.script_write_confirmed = false;
            state.script_run_pending = false;
        }
        state.active_project_id = project_id.clone();
        state.active_project_title = project_title;
        state.linked_capcut_title = capcut_title;
        state.linked_draft_id = draft_id.clone();
        state.script_inputs.clear();
        if let Some(draft_id) = draft_id {
            state.script_inputs.insert("draftId".to_owned(), draft_id);
        }
        state.script_plan = self.scripts.plan.clone().filter(|plan| {
            matches!(
                plan.pointer("/script/id").and_then(Value::as_str),
                Some("capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply")
            )
        });
        state.script_plan_project_id = self.scripts.plan_project_id.clone();
        state.script_plan_pending = self.scripts.plan_pending
            && matches!(
                self.shell.module_action_id.as_str(),
                "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
            );
        state.script_run = self.scripts.run.clone().filter(|run| {
            matches!(
                run.get("scriptId").and_then(Value::as_str),
                Some("capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply")
            )
        });
        if state.script_run.is_some() {
            state.script_run_pending = false;
        }
        state.script_write_confirmed = self.scripts.write_confirmed;
        state.script_approval_pending = self.scripts.pending_approval_request_id.is_some()
            && self.scripts.pending_approval.as_ref().is_some_and(|payload| {
                payload.pointer("/script_id").and_then(Value::as_str)
                    == Some("capcut.caption-conversion-apply")
            });
    }

    pub(super) fn advance_capcut_caption_flow(&mut self, ctx: &egui::Context) {
        let flow = self.workspaces.editing_studio_ui.capcut_caption.flow;
        let state = &self.workspaces.editing_studio_ui.capcut_caption;
        let run = state.script_run.as_ref();
        let run_status = run.and_then(|run| run.get("status")).and_then(Value::as_str);
        if state.loading {
            return;
        }
        if matches!(run_status, Some("failed" | "cancelled")) {
            if matches!(
                flow,
                CapcutCaptionFlow::AwaitingPreflightRun { .. }
                    | CapcutCaptionFlow::AwaitingApplyRun { .. }
            ) {
                self.workspaces.editing_studio_ui.capcut_caption.flow = CapcutCaptionFlow::Idle;
            }
            return;
        }
        let run_completed = run.is_some_and(|run| {
            run.get("status").and_then(Value::as_str) == Some("completed")
        });
        if !run_completed {
            return;
        }
        match flow {
            CapcutCaptionFlow::AwaitingPreflightRun { combined } => {
                if state.result_error.is_some() {
                    self.workspaces.editing_studio_ui.capcut_caption.flow = CapcutCaptionFlow::Idle;
                    return;
                }
                let Some(receipt) = current_preflight(state) else {
                    return;
                };
                if !preflight_ready(receipt) {
                    let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
                    state.flow = CapcutCaptionFlow::Idle;
                    if combined {
                        state.notice = Some(
                            "Le précontrôle a trouvé des conditions à corriger; aucune conversion ni import n’a été lancé.".to_owned(),
                        );
                    }
                    return;
                }
                let already_converted = receipt
                    .get("alreadyConverted")
                    .and_then(Value::as_bool)
                    == Some(true);
                if combined && already_converted {
                    if !self.capcut_caption_composition_ready() {
                        return;
                    }
                    self.import_capcut_caption_receipt(ctx);
                } else if combined {
                    self.request_capcut_caption_plan(true, true);
                } else {
                    self.workspaces.editing_studio_ui.capcut_caption.flow =
                        CapcutCaptionFlow::Idle;
                }
            }
            CapcutCaptionFlow::AwaitingApplyRun { combined } => {
                if state.result_error.is_some() {
                    self.workspaces.editing_studio_ui.capcut_caption.flow = CapcutCaptionFlow::Idle;
                    return;
                }
                let has_successful_receipt = state.conversion_result.as_ref().is_some_and(|result| {
                    matches!(
                        result.get("status").and_then(Value::as_str),
                        Some("completed" | "already_applied")
                    )
                });
                if combined && has_successful_receipt {
                    if !self.capcut_caption_composition_ready() {
                        return;
                    }
                    self.import_capcut_caption_receipt(ctx);
                } else if !combined {
                    self.workspaces.editing_studio_ui.capcut_caption.flow =
                        CapcutCaptionFlow::Idle;
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_capcut_caption_action(
        &mut self,
        ctx: &egui::Context,
        action: CapcutCaptionAction,
    ) {
        match action {
            CapcutCaptionAction::PlanPreflight { combined } => {
                self.request_capcut_caption_plan(false, combined);
            }
            CapcutCaptionAction::PlanApply { combined } => {
                self.request_capcut_caption_plan(true, combined);
            }
            CapcutCaptionAction::BeginCombined => {
                self.request_capcut_caption_plan(false, true);
            }
            CapcutCaptionAction::RunPreflight { combined } => {
                self.run_capcut_caption_preflight(combined);
            }
            CapcutCaptionAction::RunApply { combined } => {
                self.run_capcut_caption_apply(combined);
            }
            CapcutCaptionAction::SetWriteConfirmed(confirmed) => {
                self.scripts.write_confirmed = confirmed;
                self.workspaces
                    .editing_studio_ui
                    .capcut_caption
                    .script_write_confirmed = confirmed;
                if !confirmed
                    && self.scripts.pending_approval.as_ref().is_some_and(|payload| {
                        payload.pointer("/script_id").and_then(Value::as_str)
                            == Some("capcut.caption-conversion-apply")
                    })
                {
                    self.clear_pending_script_approval();
                }
            }
            CapcutCaptionAction::Import => self.import_capcut_caption_receipt(ctx),
            CapcutCaptionAction::Retry => self.retry_caption_conversion_result(ctx),
            CapcutCaptionAction::RevealReport => {
                if let Some(path) = self
                    .workspaces
                    .editing_studio_ui
                    .capcut_caption
                    .report_path
                    .clone()
                {
                    self.reveal_desktop_path(ctx, &path, true);
                }
            }
            CapcutCaptionAction::RevealBackup => {
                if let Some(path) = self
                    .workspaces
                    .editing_studio_ui
                    .capcut_caption
                    .backup_path
                    .clone()
                {
                    self.reveal_desktop_path(ctx, &path, false);
                }
            }
        }
    }

    fn request_capcut_caption_plan(&mut self, apply: bool, combined: bool) {
        let state = &self.workspaces.editing_studio_ui.capcut_caption;
        let script_id = if apply {
            "capcut.caption-conversion-apply"
        } else {
            "capcut.caption-conversion-preflight"
        };
        let linked = state.linked_draft_id.as_deref().is_some_and(|draft_id| {
            !draft_id.trim().is_empty()
                && state.active_project_id == self.shell.project_id
                && state.linked_capcut_title.as_deref() == Some(state.active_project_title.as_str())
                && self.workspaces.editing_studio.composition.project_id == state.active_project_id
        });
        let preflight_is_ready = current_preflight(state).is_some_and(preflight_ready);
        let already_converted = current_preflight(state)
            .and_then(|receipt| receipt.get("alreadyConverted"))
            .and_then(Value::as_bool)
            == Some(true);
        if !linked
            || (apply && (!preflight_is_ready || already_converted || !state_is_capcut_closed(state)))
        {
            let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
            state.flow = CapcutCaptionFlow::Idle;
            state.result_error = Some(if !linked {
                "Action bloquée : relie d’abord le brouillon CapCut exact au projet actif et garde les titres identiques.".to_owned()
            } else {
                "La conversion attend un précontrôle prêt, CapCut fermé et une piste standard encore absente.".to_owned()
            });
            return;
        }
        let draft_id = self
            .workspaces
            .editing_studio_ui
            .capcut_caption
            .linked_draft_id
            .clone()
            .unwrap_or_default();
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts.inputs.insert("draftId".to_owned(), draft_id);
        self.scripts.plan = None;
        self.scripts.plan_pending = true;
        self.scripts.plan_project_id = self.shell.project_id.clone();
        self.scripts.write_confirmed = false;
        self.clear_pending_script_approval();
        self.scripts.stage = 1;
        let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
        state.script_write_confirmed = false;
        state.script_approval_pending = false;
        state.script_plan_pending = true;
        state.script_plan = None;
        state.script_plan_project_id = self.shell.project_id.clone();
        state.result_error = None;
        state.notice = None;
        state.flow = if apply {
            CapcutCaptionFlow::AwaitingApplyPlan { combined }
        } else {
            CapcutCaptionFlow::AwaitingPreflightPlan { combined }
        };
        let sent = self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": { "draftId": self.scripts.inputs["draftId"] } }),
        );
        if !sent {
            let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
            state.script_plan_pending = false;
            state.flow = CapcutCaptionFlow::Idle;
            state.result_error = Some(self.shell.error.clone().unwrap_or_else(|| {
                "Le précontrôle CapCut n’a pas pu démarrer.".to_owned()
            }));
        }
    }

    fn run_capcut_caption_preflight(&mut self, combined: bool) {
        let state = &self.workspaces.editing_studio_ui.capcut_caption;
        if !plan_matches(state, "capcut.caption-conversion-preflight")
            || state.linked_draft_id.as_deref().is_none_or(str::is_empty)
            || active_caption_run(state)
        {
            self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(
                "Le précontrôle ne correspond plus au projet et au draftId actifs.".to_owned(),
            );
            return;
        }
        let draft_id = self.workspaces.editing_studio_ui.capcut_caption.linked_draft_id.clone().unwrap_or_default();
        self.scripts.run = None;
        self.scripts.plan = None;
        self.scripts.plan_pending = false;
        self.scripts.plan_project_id.clear();
        self.scripts.write_confirmed = false;
        self.clear_pending_script_approval();
        let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
        state.preflight_result = None;
        state.preflight_project_id.clear();
        state.preflight_draft_id.clear();
        state.conversion_result = None;
        state.report_path = None;
        state.backup_path = None;
        state.result_error = None;
        state.script_plan_pending = false;
        state.flow = CapcutCaptionFlow::AwaitingPreflightRun { combined };
        state.script_run_pending = true;
        let sent = self.send_script_request(
            "module-action.run",
            "run",
            json!({
                "script_id": "capcut.caption-conversion-preflight",
                "project_id": self.shell.project_id,
                "inputs": { "draftId": draft_id },
            }),
        );
        if !sent {
            let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
            state.flow = CapcutCaptionFlow::Idle;
            state.script_run_pending = false;
            state.result_error = Some(self.shell.error.clone().unwrap_or_else(|| {
                "Le précontrôle CapCut n’a pas pu démarrer.".to_owned()
            }));
        }
    }

    fn run_capcut_caption_apply(&mut self, combined: bool) {
        let state = &self.workspaces.editing_studio_ui.capcut_caption;
        if !plan_matches(state, "capcut.caption-conversion-apply")
            || !state.script_write_confirmed
            || state.linked_draft_id.as_deref().is_none_or(str::is_empty)
            || !current_preflight(state).is_some_and(preflight_ready)
            || state_is_already_converted(state)
            || !state_is_capcut_closed(state)
            || active_caption_run(state)
        {
            self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(
                "La conversion exige le plan exact, la confirmation explicite, CapCut fermé et un précontrôle prêt encore valide.".to_owned(),
            );
            return;
        }
        let draft_id = self.workspaces.editing_studio_ui.capcut_caption.linked_draft_id.clone().unwrap_or_default();
        self.scripts.run = None;
        self.scripts.plan = None;
        self.scripts.plan_pending = false;
        self.scripts.plan_project_id.clear();
        self.scripts.write_confirmed = true;
        let payload = json!({
            "script_id": "capcut.caption-conversion-apply",
            "project_id": self.shell.project_id,
            "inputs": { "draftId": draft_id },
        });
        self.scripts.pending_approval = Some(payload.clone());
        let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
        state.conversion_result = None;
        state.report_path = None;
        state.backup_path = None;
        state.result_error = None;
        state.script_plan_pending = false;
        state.script_write_confirmed = true;
        state.flow = CapcutCaptionFlow::AwaitingApplyRun { combined };
        state.script_run_pending = true;
        if !self.send_script_request("module-action.approve", "approve", payload) {
            let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
            state.flow = CapcutCaptionFlow::Idle;
            state.script_run_pending = false;
            state.result_error = Some(self.shell.error.clone().unwrap_or_else(|| {
                "La confirmation Desktop de la conversion CapCut n’a pas pu démarrer.".to_owned()
            }));
        } else {
            self.workspaces
                .editing_studio_ui
                .capcut_caption
                .script_approval_pending = true;
        }
    }

    fn import_capcut_caption_receipt(&mut self, _ctx: &egui::Context) {
        let state = &self.workspaces.editing_studio_ui.capcut_caption;
        let receipt = current_preflight(state).cloned();
        let valid_context = state.active_project_id == self.shell.project_id
            && state.active_project_id == self.workspaces.editing_studio.composition.project_id
            && state.linked_capcut_title.as_deref() == Some(state.active_project_title.as_str());
        let Some(receipt) = receipt.filter(|receipt| preflight_ready(receipt)) else {
            self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(
                "Import bloqué : relance un précontrôle prêt pour le brouillon CapCut lié.".to_owned(),
            );
            return;
        };
        if !valid_context {
            self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(
                "Import bloqué : le projet actif, le montage et la liaison CapCut ne correspondent plus.".to_owned(),
            );
            return;
        }
        let captions = caption_segments(&receipt);
        match self
            .workspaces
            .editing_studio
            .composition
            .import_capcut_captions(&captions)
        {
            Ok(track_id) => {
                let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
                state.flow = CapcutCaptionFlow::Idle;
                state.notice = Some(format!(
                    "{} légende(s) importée(s) sur la piste « Légendes CapCut » ({track_id}); l’opération est annulable avec Ctrl+Z.",
                    captions.len()
                ));
                state.result_error = None;
            }
            Err(error) => {
                let state = &mut self.workspaces.editing_studio_ui.capcut_caption;
                state.flow = CapcutCaptionFlow::Idle;
                state.result_error = Some(error);
            }
        }
    }

    fn capcut_caption_composition_ready(&self) -> bool {
        let composition = &self.workspaces.editing_studio.composition;
        !composition.loading
            && !composition.saving
            && !composition.media_import_pending()
            && !composition.read_only()
            && composition.active.is_some()
    }
}

fn state_is_capcut_closed(state: &CapcutCaptionUiState) -> bool {
    current_preflight(state)
        .and_then(|receipt| receipt.pointer("/result/capcut/open"))
        .and_then(Value::as_bool)
        != Some(true)
}

fn state_is_already_converted(state: &CapcutCaptionUiState) -> bool {
    current_preflight(state)
        .and_then(|receipt| receipt.get("alreadyConverted"))
        .and_then(Value::as_bool)
        == Some(true)
}

pub(super) fn panel_contents(
    ui: &mut eframe::egui::Ui,
    state: &mut CapcutCaptionUiState,
    composition: &mut crate::editing_studio::CompositionEditorState,
) {
    use eframe::egui;

    ui.heading(egui::RichText::new("Sous-titres & Légendes (CapCut)").color(TEXT()));
    ui.label("Précontrôle, conversion sécurisée et import direct comme clips de texte éditables.");
    if ui.button("Templates et transitions CapCut…").clicked() {
        state.transition_workspace_open = true;
    }
    ui.add_space(8.0);

    ui.label(egui::RichText::new("Ajouter du texte").strong().color(TEXT()));
    let has_active_composition = composition.active.is_some();
    let can_add_text = has_active_composition && composition.can_add_text_clip();
    let disabled_text_tooltip = if !has_active_composition {
        "Aucun montage actif."
    } else if composition.read_only() {
        "Le montage actif est en lecture seule."
    } else if composition.media_import_pending() {
        "Attends la fin de l’opération média en cours."
    } else {
        "Aucune piste texte n’est disponible et une piste ne peut pas être créée."
    };
    let tile_size = egui::vec2(96.0, 96.0);
    let (tile_rect, tile_response) =
        ui.allocate_exact_size(tile_size, egui::Sense::click_and_drag());
    let tile_fill = if tile_response.hovered() && can_add_text {
        PANEL_RAISED()
    } else {
        PANEL()
    };
    ui.painter()
        .rect_filled(tile_rect, egui::CornerRadius::same(8), tile_fill);
    ui.painter().rect_stroke(
        tile_rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(
            1.0,
            if tile_response.hovered() && can_add_text {
                ACCENT()
            } else {
                SEPARATOR()
            },
        ),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        tile_rect.center() - egui::vec2(0.0, 5.0),
        egui::Align2::CENTER_CENTER,
        "Texte par\ndéfaut",
        bold_font(ui.ctx(), 14.0),
        if can_add_text { TEXT() } else { TEXT_DISABLED() },
    );
    let plus_rect = egui::Rect::from_center_size(
        tile_rect.right_bottom() - egui::vec2(16.0, 16.0),
        egui::vec2(22.0, 22.0),
    );
    let plus_response = ui.interact(
        plus_rect,
        ui.id().with("studio-default-text-add"),
        if can_add_text {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    ui.painter().circle_filled(plus_rect.center(), 11.0, ACCENT());
    ui.painter().line_segment(
        [
            plus_rect.center() - egui::vec2(4.0, 0.0),
            plus_rect.center() + egui::vec2(4.0, 0.0),
        ],
        egui::Stroke::new(2.0, PANEL_RAISED()),
    );
    ui.painter().line_segment(
        [
            plus_rect.center() - egui::vec2(0.0, 4.0),
            plus_rect.center() + egui::vec2(0.0, 4.0),
        ],
        egui::Stroke::new(2.0, PANEL_RAISED()),
    );
    let tile_response = tile_response
        .on_hover_cursor(if can_add_text {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::NotAllowed
        })
        .on_hover_text(if can_add_text {
            "Clique pour ajouter · glisse la tuile sur une piste"
        } else {
            disabled_text_tooltip
        });
    let plus_response = plus_response.on_hover_text(if can_add_text {
            "Ajouter le texte à la tête de lecture"
        } else {
            disabled_text_tooltip
        });
    plus_response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            can_add_text,
            "Ajouter le texte par défaut",
        )
    });
    if tile_response.drag_started() && can_add_text {
        egui::DragAndDrop::set_payload(ui.ctx(), DefaultTextDragPayload);
    }
    if can_add_text && (tile_response.clicked() || plus_response.clicked()) {
        let _ = composition.add_text_clip();
    }
    if let Some(active) = composition.active.as_ref() {
        ui.small(format!(
            "{} clip(s) de texte dans le montage actif.",
            active.text_clips.len()
        ));
    } else {
        ui.small("Aucun montage actif.");
    }
    ui.small("Édite les styles, couleurs et animations d'un texte sélectionné dans l'Inspecteur.");

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new("Sous-titres & Légendes (CapCut)")
            .strong()
            .color(TEXT()),
    );
    ui.label("Précontrôle, conversion sécurisée et import direct comme clips de texte éditables.");
    ui.add_space(6.0);

    let linked = state.linked_draft_id.as_deref().is_some_and(|draft_id| {
        !state.active_project_id.is_empty()
            && state.linked_capcut_title.as_deref() == Some(state.active_project_title.as_str())
            && !draft_id.trim().is_empty()
            && composition.project_id == state.active_project_id
    });
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Projet CapCut lié").strong().color(TEXT()));
            ui.small(format!("projectId : {}", empty_as_dash(&state.active_project_id)));
            ui.small(format!("draftId : {}", empty_as_dash(state.linked_draft_id.as_deref().unwrap_or_default())));
            ui.small(format!("Titre Studio : {}", empty_as_dash(&state.active_project_title)));
            ui.small(format!("Titre CapCut : {}", empty_as_dash(state.linked_capcut_title.as_deref().unwrap_or_default())));
            if !linked {
                ui.colored_label(crate::ui_theme::warning(ui), "La liaison CapCut exacte et le titre identique sont requis.");
            }
        });

    let receipt = current_preflight(state).cloned();
    let ready = receipt.as_ref().is_some_and(preflight_ready);
    let already_converted = receipt.as_ref().and_then(|value| value.get("alreadyConverted"))
        .and_then(Value::as_bool) == Some(true);
    let capcut_open = receipt.as_ref().and_then(|value| value.pointer("/result/capcut/open"))
        .and_then(Value::as_bool) == Some(true);
    let capcut_status_unknown = receipt.as_ref().is_some_and(|value| {
        value.pointer("/result/capcut/detectable").and_then(Value::as_bool) != Some(true)
    });
    let capcut_detection_error = receipt.as_ref()
        .and_then(|value| value.pointer("/result/capcut/detectionError"))
        .and_then(Value::as_str)
        .filter(|error| !error.trim().is_empty())
        .unwrap_or("aucun résultat fiable du contrôle de processus");
    let captions = receipt.as_ref().map(caption_segments).unwrap_or_default();
    let active = active_caption_run(state);

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(linked && !active, egui::Button::new("Actualiser le précontrôle")).clicked() {
            state.pending_action = Some(CapcutCaptionAction::PlanPreflight { combined: false });
        }
        if ui.add_enabled(linked && !active, egui::Button::new("Migration complète"))
            .on_hover_text("Précontrôle, conversion sécurisée, puis import dans une piste texte dédiée.")
            .clicked()
        {
            state.pending_action = Some(CapcutCaptionAction::BeginCombined);
        }
    });

    if let Some(error) = &state.result_error {
        ui.colored_label(crate::ui_theme::error(ui), error);
        if state.retry_context.is_some()
            && !state.loading
            && ui.button("Réessayer la lecture du résultat").clicked()
        {
            state.pending_action = Some(CapcutCaptionAction::Retry);
        }
    }
    if let Some(notice) = &state.notice {
        ui.colored_label(ACCENT(), notice);
    }
    if active {
        ui.horizontal(|ui| { ui.spinner(); ui.label("Action CapCut en cours…"); });
    }
    if capcut_open {
        ui.colored_label(crate::ui_theme::warning(ui), "CapCut est ouvert. Ferme-le avant toute conversion; relance ensuite le précontrôle.");
    }
    if capcut_status_unknown {
        ui.colored_label(
            crate::ui_theme::warning(ui),
            format!("L’état de CapCut est indéterminé ({capcut_detection_error}). Aucune conversion ni import ne sera lancée."),
        );
    }

    if let Some(receipt) = &receipt {
        let covered_seconds = captions.iter().map(|(_, start, duration)| start + duration)
            .fold(0.0_f64, f64::max);
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!(
            "{} légende(s) · durée couverte {:.2} s · {}",
            captions.len(), covered_seconds, if ready { "précontrôle prêt" } else { "précontrôle à corriger" }
        )).strong());
        if already_converted {
            ui.small("La conversion standard est déjà appliquée (idempotence confirmée). L’import Studio reste disponible.");
        }
        if captions.is_empty() {
            ui.small("Aucun segment admissible n’est disponible dans le reçu.");
        } else {
            egui::ScrollArea::vertical().id_salt("capcut-caption-preview").max_height(210.0).show(ui, |ui| {
                for (index, (text, start, duration)) in captions.iter().enumerate() {
                    egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.small(format!("{:02} · {} · {:.2} s", index + 1, format_time(*start), duration));
                            ui.label(text);
                        });
                    });
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            let can_import = linked && ready && !captions.is_empty() && !active && !composition.read_only();
            if ui.add_enabled(can_import, egui::Button::new("Importer dans la timeline")).clicked() {
                state.pending_action = Some(CapcutCaptionAction::Import);
            }
            if ui.add_enabled(linked && ready && !already_converted && !active, egui::Button::new("Convertir dans CapCut")).clicked() {
                state.pending_action = Some(CapcutCaptionAction::PlanApply { combined: false });
            }
        });
        if !ready {
            ui.colored_label(crate::ui_theme::warning(ui), "Vérifie le statut CapCut, la piste standard et les avertissements avant de convertir ou d’importer.");
        }
        egui::CollapsingHeader::new("Reçu du précontrôle JSON").id_salt("capcut-caption-preflight-json").show(ui, |ui| {
            let mut text = serde_json::to_string_pretty(receipt).unwrap_or_default();
            ui.add(egui::TextEdit::multiline(&mut text).interactive(false).code_editor().desired_width(f32::INFINITY));
            if ui.button("Copier le reçu").clicked() { ui.ctx().copy_text(text); }
        });
    } else {
        ui.label("Lance le précontrôle pour détecter les légendes Pro, leurs timecodes et la présence éventuelle d’une piste convertie.");
    }

    match state.flow {
        CapcutCaptionFlow::AwaitingPreflightPlan { combined } => {
            if state.script_plan_pending {
                ui.small("Préparation du précontrôle…");
            } else if plan_matches(state, "capcut.caption-conversion-preflight") {
                if combined {
                    state.pending_action = Some(CapcutCaptionAction::RunPreflight { combined: true });
                    ui.small("Le précontrôle lecture seule démarre pour la migration complète.");
                } else if ui.button("Lancer le précontrôle CapCut").clicked() {
                    state.pending_action = Some(CapcutCaptionAction::RunPreflight { combined: false });
                }
            } else if state.script_plan.is_some() {
                ui.colored_label(crate::ui_theme::warning(ui), "Le plan ne correspond plus au projet et au draftId actifs.");
            }
        }
        CapcutCaptionFlow::AwaitingApplyPlan { combined } => {
            if state.script_plan_pending {
                ui.small("Vérification des conditions de conversion…");
            } else if plan_matches(state, "capcut.caption-conversion-apply") {
                ui.separator();
                ui.label(if combined { "Confirme l’écriture CapCut pour poursuivre avec l’import Studio." } else { "Confirme l’écriture dans le brouillon lié." });
                if ui.checkbox(&mut state.script_write_confirmed, "Confirmer la conversion CapCut").changed() {
                    state.pending_action = Some(CapcutCaptionAction::SetWriteConfirmed(state.script_write_confirmed));
                }
                if ui.add_enabled(state.script_write_confirmed && !active, egui::Button::new("Confirmer et convertir")).clicked() {
                    state.pending_action = Some(CapcutCaptionAction::RunApply { combined });
                }
            } else if state.script_plan.is_some() {
                ui.colored_label(crate::ui_theme::warning(ui), "Le plan ne correspond plus au projet et au draftId actifs.");
            }
        }
        CapcutCaptionFlow::AwaitingPreflightRun { combined } => {
            if active { ui.small("Lecture des légendes CapCut en cours…"); }
            else if !combined { ui.small("Précontrôle terminé. Vérifie les segments avant toute autre action."); }
        }
        CapcutCaptionFlow::AwaitingApplyRun { .. } => {
            if active { ui.small("Conversion CapCut sécurisée en cours…"); }
        }
        CapcutCaptionFlow::Idle => {}
    }

    if let Some(result) = &state.conversion_result {
        ui.separator();
        ui.label(egui::RichText::new("Rapport de conversion").strong());
        ui.small(format!("{} · brouillon {}", result.get("status").and_then(Value::as_str).unwrap_or("résultat"), result.pointer("/target/draftId").and_then(Value::as_str).unwrap_or("—")));
        ui.horizontal_wrapped(|ui| {
            if state.report_path.is_some() && ui.button("Ouvrir le rapport JSON").clicked() {
                state.pending_action = Some(CapcutCaptionAction::RevealReport);
            }
            if state.backup_path.is_some() && ui.button("Ouvrir la sauvegarde CapCut").clicked() {
                state.pending_action = Some(CapcutCaptionAction::RevealBackup);
            }
        });
    }
}

fn empty_as_dash(value: &str) -> &str {
    if value.trim().is_empty() { "—" } else { value }
}

fn format_time(seconds: f64) -> String {
    let centiseconds = (seconds.max(0.0) * 100.0).round() as u64;
    format!("{:02}:{:02}.{:02}", centiseconds / 6000, (centiseconds % 6000) / 100, centiseconds % 100)
}

#[cfg(test)]
mod tests {
    use super::preflight_ready;
    use serde_json::json;

    #[test]
    fn preflight_requires_capcut_to_be_detectable_and_confirmed_closed() {
        let mut receipt = json!({
            "result": {
                "ready": true,
                "captionSegments": [{
                    "text": "Bonjour",
                    "start_seconds": 0.0,
                    "duration_seconds": 1.0
                }],
                "capcut": { "detectable": true, "open": false }
            }
        });
        assert!(preflight_ready(&receipt));

        receipt["result"]["capcut"]["detectable"] = json!(false);
        assert!(!preflight_ready(&receipt));

        receipt["result"]["capcut"]["detectable"] = json!(true);
        receipt["result"]["capcut"]["open"] = json!(true);
        assert!(!preflight_ready(&receipt));
    }
}
