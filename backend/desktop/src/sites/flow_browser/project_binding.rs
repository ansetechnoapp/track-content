//! Résolution asynchrone du contexte projet actif, liaison vers le contrôleur
//! d'import et historique de destination pour les téléchargements natifs CEF.

use super::{FlowBrowser, controller, media_import, native_downloads};
use crate::host_window::HostWakeup;
use std::time::{Duration, Instant};

pub(super) struct ProjectPollResult {
    pub(super) project_id: String,
    pub(super) generation: u64,
    pub(super) context: Result<media_import::ProjectContext, String>,
}

pub(super) fn project_poll_matches_request(
    result: &ProjectPollResult,
    project_id: &str,
    generation: u64,
) -> bool {
    result.project_id == project_id && result.generation == generation
}

fn project_context_now_us() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_micros().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

impl FlowBrowser {
    pub(super) fn has_current_project_context(&self) -> bool {
        let Some(project) = self.project.as_ref() else {
            return false;
        };
        self.project_poll_error.is_none()
            && project.project_id == self.active_project_id
            && self.target_project.as_ref().is_some_and(|target| {
                target.project_id == project.project_id && target.import_block_reason.is_none()
            })
    }

    pub(super) fn record_project_poll_error(&mut self, error: &str) {
        self.project_poll_error = Some(error.to_owned());
        if let Some(target) = self.target_project.as_mut() {
            target.import_block_reason = Some(format!(
                "Le contexte du projet actif n’a pas pu être vérifié : {error}"
            ));
        }

        let binding_frozen = self.controller.as_ref().is_some_and(|controller| {
            controller.state.phase.busy() || controller.state.pending_import.is_some()
        });
        if binding_frozen {
            return;
        }

        if self.project.is_some() {
            let clear_result = self
                .controller
                .as_mut()
                .map(|controller| controller.send(controller::Command::Project(None)))
                .unwrap_or(Ok(()));
            match clear_result {
                Ok(()) => self.project = None,
                Err(clear_error) => self.set_error_feedback(clear_error),
            }
        }
        self.refresh_download_project_context(&self.active_project_id.clone());
    }

    pub fn poll(&mut self, ctx: &HostWakeup, project_id: &str) -> Result<(), String> {
        if self.active_project_id != project_id {
            if let Some(controller) = self.controller.as_ref() {
                // Do not let a download started while the new project is still
                // resolving inherit the previous project's destination.
                controller.set_download_project(None)?;
            }
            self.active_project_id = project_id.to_owned();
            self.project_generation = self.project_generation.wrapping_add(1);
            self.record_download_project_context(project_id, self.project_generation, false);
            if self.project_id_observed && !project_id.trim().is_empty() {
                self.native_downloads
                    .project_selection_started(project_id, self.project_generation);
                self.apply_native_download_effects();
            }
            self.project_id_observed = true;
            let binding_frozen = self.controller.as_ref().is_some_and(|controller| {
                controller.state.phase.busy() || controller.state.pending_import.is_some()
            });
            if !binding_frozen {
                self.project = None;
                self.target_project = None;
            }
            self.project_change_pending = true;
            self.last_project_poll = None;
            if let Some(error) = self.project_poll_error.take() {
                self.recovered_project_poll_error = Some(error);
            }
        } else if !self.project_id_observed {
            self.project_id_observed = true;
            self.record_download_project_context(project_id, self.project_generation, false);
        }
        self.native_downloads.poll(ctx);
        self.apply_native_download_effects();
        self.poll_controller();
        let capture_locked = self.capture_locked();
        if let Some(session) = self.session.as_mut() {
            session.component.sync_capture_lock(capture_locked);
            session.component.sync_appearance(self.appearance);
        }
        if self.controller.as_ref().is_some_and(|controller| {
            controller.state.phase.busy() || controller.state.pending_import.is_some()
        }) {
            return Ok(());
        }
        if self.project_change_pending {
            if let Some(controller) = &mut self.controller {
                controller.send(controller::Command::Project(None))?;
            }
            self.project_change_pending = false;
            self.project = None;
            self.target_project = None;
        }

        let completed_project_poll = self
            .project_poll_worker
            .as_mut()
            .map(super::super::jobs_poll::Task::try_take);
        if let Some(result) = completed_project_poll {
            match result {
                Ok(Some(Ok(result))) => {
                    self.project_poll_worker = None;
                    if project_poll_matches_request(
                        &result,
                        &self.active_project_id,
                        self.project_generation,
                    ) {
                        let context = match result.context {
                            Ok(context) => {
                                if let Some(error) = self.project_poll_error.take() {
                                    self.recovered_project_poll_error = Some(error);
                                }
                                context
                            }
                            Err(error) => {
                                self.record_project_poll_error(&error);
                                return Err(error);
                            }
                        };
                        let next_project = context.import_project;
                        let changed = self.project.as_ref().map(|project| {
                            (
                                &project.project_id,
                                &project.title,
                                project.revision,
                                &project.draft_id,
                            )
                        }) != next_project.as_ref().map(|project| {
                            (
                                &project.project_id,
                                &project.title,
                                project.revision,
                                &project.draft_id,
                            )
                        });
                        let explicit_destination = self.pending_download_destination.as_deref()
                            == Some(self.active_project_id.as_str());
                        if changed {
                            if let Some(controller) = &mut self.controller {
                                let command = if explicit_destination {
                                    match next_project.clone() {
                                        Some(project) => {
                                            controller::Command::ProjectDestination(project)
                                        }
                                        None => controller::Command::Project(None),
                                    }
                                } else {
                                    controller::Command::Project(next_project.clone())
                                };
                                controller.send(command)?;
                            }
                            self.project = next_project;
                            if explicit_destination {
                                self.pending_download_destination = None;
                            }
                        } else if explicit_destination
                            && let (Some(controller), Some(project)) =
                                (&mut self.controller, self.project.clone())
                        {
                            controller.send(controller::Command::ProjectDestination(project))?;
                            self.pending_download_destination = None;
                        }
                        self.native_downloads.project_context_available(
                            self.project.clone(),
                            &self.active_project_id,
                            self.project_generation,
                        );
                        self.apply_native_download_effects();
                        self.target_project = Some(context.target);
                        self.refresh_download_project_context(project_id);
                    }
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.project_poll_worker = None;
                    self.record_project_poll_error(&error);
                    return Err(error);
                }
                Ok(None) => {}
            }
        }

        if let Some((target_id, page, selection_ids)) = self.import_after_project_choice.as_ref() {
            let same_selection = self.controller.as_ref().is_some_and(|controller| {
                controller.selection_destination_is_current(target_id, page, selection_ids)
            });
            if !same_selection {
                self.import_after_project_choice = None;
                self.set_error_feedback("La sélection a changé ou a été réinitialisée. Vérifie les médias, puis relance l’import.");
            } else if self.has_current_project_context()
                && let (Some(controller), Some(project)) =
                    (self.controller.as_mut(), self.project.as_ref())
            {
                controller.send(controller::Command::ImportDeferred {
                    project: project.clone(),
                    expected_selection_ids: selection_ids.clone(),
                })?;
                self.import_after_project_choice = None;
            }
        }

        let due = self
            .last_project_poll
            .is_none_or(|last| last.elapsed() >= Duration::from_millis(800));
        if self.project_poll_worker.is_none() && due {
            self.last_project_poll = Some(Instant::now());
            if project_id.trim().is_empty() {
                self.project = None;
                self.target_project = None;
            } else {
                let worker_project_id = project_id.to_owned();
                let worker_generation = self.project_generation;
                let task = super::super::jobs_poll::Task::spawn(
                    "sites-flow-project-poll",
                    ctx.clone(),
                    move || {
                        let context = media_import::project_context(&worker_project_id);
                        Ok(ProjectPollResult {
                            project_id: worker_project_id,
                            generation: worker_generation,
                            context,
                        })
                    },
                );
                match task {
                    Ok(task) => self.project_poll_worker = Some(task),
                    Err(error) => {
                        self.record_project_poll_error(&error);
                        return Err(error);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn take_recovered_project_poll_error(&mut self) -> Option<String> {
        self.recovered_project_poll_error.take()
    }

    pub(super) fn apply_native_download_effects(&mut self) {
        let effects = self.native_downloads.take_effects();
        if effects.destination_needed {
            self.request_project_selector();
        }
        if let Some(project_id) = effects.imported_project {
            self.announce_imported_media(project_id);
        }
        if let Some(status) = effects.status {
            self.set_status(status);
        }
        if let Some(error) = effects.error {
            self.set_error_feedback(error);
        }
    }

    pub(super) fn record_download_project_context(
        &mut self,
        project_id: &str,
        generation: u64,
        explicit_selection: bool,
    ) {
        let project = self
            .project
            .as_ref()
            .filter(|project| project.project_id == project_id)
            .cloned();
        if !explicit_selection
            && let Some(last) = self.project_context_history.back_mut()
            && last.project_id == project_id
        {
            last.project = project;
            last.generation = last.generation.max(generation);
            return;
        }
        self.project_context_history
            .push_back(native_downloads::ProjectContextAtDownload {
                selected_at_us: project_context_now_us(),
                project_id: project_id.to_owned(),
                project,
                generation,
            });
        while self.project_context_history.len() > 128 {
            self.project_context_history.pop_front();
        }
    }

    pub(super) fn refresh_download_project_context(&mut self, project_id: &str) {
        let project = self
            .project
            .as_ref()
            .filter(|project| project.project_id == project_id)
            .cloned();
        if let Some(context) = self
            .project_context_history
            .iter_mut()
            .rev()
            .find(|context| context.project_id == project_id)
        {
            context.project = project;
            context.generation = context.generation.max(self.project_generation);
        }
    }
}
