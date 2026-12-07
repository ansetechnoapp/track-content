//! Deferred Studio preview & proposal preview lifecycle, restoration, and cancellation.

use super::canvas_lease::{canvas_renderer_needed, take_expired_canvas_renderer_lease};
use crate::agent_runtime::contract::{Command, Request};
use crate::app::app_state::{PendingStudioPreview, ProposalPreviewRestore};
use crate::app::{Screen, TrackContentApp, WorkspaceTab, egui};
use crate::editing_studio::{StudioStore, apply_proposal_to, ensure_revision_current};
use serde_json::json;
use std::time::{Duration, Instant};

pub(super) fn take_expired_pending_studio_preview(
    pending: &mut Option<PendingStudioPreview>,
    now: Instant,
) -> Option<Request> {
    if pending
        .as_ref()
        .is_some_and(|preview| now >= preview.deadline)
    {
        pending.take().map(|preview| preview.request)
    } else {
        None
    }
}

impl TrackContentApp {
    pub(in crate::app) fn advance_studio_render(&mut self, ctx: &egui::Context) {
        let cef_osr_mode = true;
        if take_expired_canvas_renderer_lease(
            &mut self.workspaces.canvas_renderer_lease,
            Instant::now(),
        ) {
            self.workspaces.canvas_renderer_prepared = false;
            self.workspaces.canvas_renderer_prepare_error = None;
            #[cfg(windows)]
            self.workspaces
                .webview_host
                .close_cef(crate::webview_host::Surface::CanvasRenderer);
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(request) = take_expired_pending_studio_preview(
            &mut self.workspaces.pending_studio_preview,
            Instant::now(),
        ) {
            self.fail_expired_deferred_studio_preview(request, ctx);
        }

        let queued_full_render = self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render();
        let has_pending_preview = self.workspaces.pending_studio_preview.is_some();
        #[cfg(not(windows))]
        let render_requested = queued_full_render || has_pending_preview;

        let renderer_surface = crate::webview_host::Surface::CanvasRenderer;
        if self.workspaces.canvas_renderer_lease.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        #[cfg(windows)]
        if canvas_renderer_needed(cef_osr_mode, has_pending_preview, queued_full_render, false) {
            if let Some(error) = self
                .workspaces
                .webview_host
                .cef_failure(renderer_surface)
                .map(str::to_owned)
            {
                self.cancel_deferred_studio_render(
                    format!("Le moteur de rendu natif CEF a échoué : {error}"),
                    ctx,
                );
                return;
            }
            let renderer_ready = self.workspaces.webview_host.has_view(renderer_surface)
                && self
                    .workspaces
                    .webview_host
                    .cdp_target_id(renderer_surface)
                    .is_some();
            if !renderer_ready {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
        }
        #[cfg(not(windows))]
        if cef_osr_mode && render_requested {
            self.cancel_deferred_studio_render(
                "Le rendu PixiJS natif nécessite actuellement le runtime CEF de Windows.".into(),
                ctx,
            );
            return;
        }

        if has_pending_preview {
            if let Some(preview) = self.workspaces.pending_studio_preview.as_ref()
                && matches!(
                    preview.request.command,
                    Command::StudioProposalPreview { .. }
                )
            {
                self.start_deferred_studio_proposal_preview(ctx);
            } else {
                self.start_deferred_studio_preview(ctx);
            }
        } else if queued_full_render
            && self
                .workspaces
                .editing_studio
                .start_queued_composition_render()
                .is_err()
        {
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
        }

        self.workspaces.editing_studio.poll_composition_render(ctx);

        // Restaure la composition d'origine quand la prévisualisation d'une
        // variante se termine, échoue ou est annulée.
        if let Some(record) = self.workspaces.proposal_preview_restore.as_ref() {
            let render_running = self.workspaces.editing_studio.composition_render.running();
            let finished_run = self
                .workspaces
                .editing_studio
                .composition_render
                .status
                .as_ref()
                .is_none_or(|status| status.run_id == record.run_id);
            if !render_running && finished_run {
                let record = self.workspaces.proposal_preview_restore.take().unwrap();
                self.restore_proposal_preview(record);
            }
        }
    }

    fn start_deferred_studio_preview(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.workspaces.pending_studio_preview.take() else {
            return;
        };
        let PendingStudioPreview { request, deadline } = pending;
        if Instant::now() >= deadline {
            self.fail_expired_deferred_studio_preview(request, ctx);
            return;
        }
        let Command::StudioPreview {
            project_id,
            composition_id,
            expected_revision,
            start_us,
            end_us,
            frame_times_us,
        } = request.command.clone()
        else {
            self.workspaces.panel.agents.queue_completion(
                request,
                Err("La demande différée n’est pas un preview Studio.".into()),
            );
            return;
        };
        let workspace = &mut self.workspaces.editing_studio;
        let current = workspace.composition.active.as_ref();
        if self.shell.project_id != project_id
            || workspace.project_id != project_id
            || current.is_none_or(|composition| {
                composition.composition_id != composition_id
                    || composition.project_id != project_id
                    || composition.revision != expected_revision
            })
            || workspace.composition.dirty
            || workspace.composition.saving
            || workspace.composition.loading
        {
            self.workspaces.panel.agents.queue_completion(
                request,
                Err("Le projet ou la révision a changé avant le preview; relis la composition puis réessaie.".into()),
            );
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            return;
        }
        if Instant::now() >= deadline {
            self.fail_expired_deferred_studio_preview(request, ctx);
            return;
        }
        let result = workspace.start_composition_preview(
            &request.session_id,
            start_us,
            end_us,
            frame_times_us,
        );
        match result {
            Ok((run_id, report_path)) => {
                let completion = Ok(json!({
                    "disposition":"preview_started",
                    "run_id":run_id,
                    "project_id":project_id,
                    "composition_id":composition_id,
                    "revision":expected_revision,
                    "report_path":report_path,
                    "state":self.agent_window_state()
                }));
                self.workspaces
                    .panel
                    .agents
                    .queue_completion(request, completion);
            }
            Err(error) => {
                self.workspaces
                    .panel
                    .agents
                    .queue_completion(request, Err(error));
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            }
        }
        ctx.request_repaint();
    }

    /// Lance la prévisualisation d'une variante de proposition : la
    /// variante est appliquée sur un clone en mémoire, rendue à la place
    /// du montage actif, puis la composition d'origine est restaurée.
    fn start_deferred_studio_proposal_preview(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.workspaces.pending_studio_preview.take() else {
            return;
        };
        let PendingStudioPreview { request, deadline } = pending;
        if Instant::now() >= deadline {
            self.fail_expired_deferred_studio_preview(request, ctx);
            return;
        }
        let Command::StudioProposalPreview {
            project_id,
            composition_id,
            set_id,
            proposal_id,
            expected_revision,
            start_us,
            end_us,
            frame_times_us,
        } = request.command.clone()
        else {
            self.workspaces.panel.agents.queue_completion(
                request,
                Err("La demande différée n’est pas un preview de proposition.".into()),
            );
            return;
        };
        let workspace = &mut self.workspaces.editing_studio;
        let current = workspace.composition.active.as_ref();
        if self.shell.project_id != project_id
            || workspace.project_id != project_id
            || current.is_none_or(|composition| {
                composition.composition_id != composition_id
                    || composition.project_id != project_id
                    || composition.revision != expected_revision
            })
            || workspace.composition.dirty
            || workspace.composition.saving
            || workspace.composition.loading
            || workspace.composition.media_import_pending()
        {
            self.workspaces.panel.agents.queue_completion(
                request,
                Err("Le projet ou la révision a changé avant le preview; relis la composition puis réessaie.".into()),
            );
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            ctx.request_repaint();
            return;
        }
        let prepared = (|| -> Result<crate::editing_studio::Composition, String> {
            let store = StudioStore::open()?;
            let Some(set) = store.active_proposal_set(&project_id, &composition_id)? else {
                return Err("Aucun lot de propositions actif pour cette composition.".into());
            };
            if set.set_id != set_id {
                return Err("Ce lot n’est plus le lot actif de la composition.".into());
            }
            let proposal = set
                .proposal(&proposal_id)
                .ok_or_else(|| {
                    format!("La proposition « {proposal_id} » n’existe pas dans ce lot.")
                })?
                .clone();
            let composition = workspace
                .composition
                .active
                .as_ref()
                .ok_or("Montage absent.")?;
            ensure_revision_current(composition, &proposal)?;
            let mut variant = composition.clone();
            apply_proposal_to(&mut variant, &proposal)?;
            Ok(variant)
        })();
        let variant = match prepared {
            Ok(variant) => variant,
            Err(error) => {
                self.workspaces
                    .panel
                    .agents
                    .queue_completion(request, Err(error));
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
                ctx.request_repaint();
                return;
            }
        };
        let engine_label = variant.render_engine.label().to_owned();
        if Instant::now() >= deadline {
            self.fail_expired_deferred_studio_preview(request, ctx);
            return;
        }
        workspace.composition.proposal_preview_read_only = true;
        let Some(original) = workspace.composition.active.replace(variant) else {
            workspace.composition.proposal_preview_read_only = false;
            self.workspaces.panel.agents.queue_completion(
                request,
                Err("Montage absent avant le preview de la variante.".into()),
            );
            ctx.request_repaint();
            return;
        };
        if Instant::now() >= deadline {
            workspace.composition.active = Some(original);
            workspace.composition.proposal_preview_read_only = false;
            self.workspaces.panel.agents.queue_completion(
                request,
                Err(
                    "La demande de preview a expiré avant le démarrage; aucun rendu n’a été lancé."
                        .into(),
                ),
            );
            ctx.request_repaint();
            return;
        }
        let result = workspace.start_composition_preview(
            &request.session_id,
            start_us,
            end_us,
            frame_times_us,
        );
        match result {
            Ok((run_id, report_path)) => {
                self.workspaces.proposal_preview_restore = Some(ProposalPreviewRestore {
                    run_id: run_id.clone(),
                    original,
                });
                let completion = Ok(json!({
                    "disposition": "preview_started",
                    "run_id": run_id,
                    "project_id": project_id,
                    "composition_id": composition_id,
                    "revision": expected_revision,
                    "set_id": set_id,
                    "proposal_id": proposal_id,
                    "engine": engine_label,
                    "report_path": report_path,
                    "state": self.agent_window_state()
                }));
                self.workspaces
                    .panel
                    .agents
                    .queue_completion(request, completion);
            }
            Err(error) => {
                workspace.composition.active = Some(original);
                workspace.composition.proposal_preview_read_only = false;
                self.workspaces
                    .panel
                    .agents
                    .queue_completion(request, Err(error));
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            }
        }
        ctx.request_repaint();
    }

    fn restore_proposal_preview(&mut self, record: ProposalPreviewRestore) {
        let project_id = record.original.project_id.clone();
        let composition_id = record.original.composition_id.clone();
        let editor = &mut self.workspaces.editing_studio.composition;
        let still_previewing_same_composition = editor.proposal_preview_read_only
            && self.shell.project_id == project_id
            && self.workspaces.editing_studio.project_id == project_id
            && editor.active.as_ref().is_some_and(|composition| {
                composition.project_id == project_id && composition.composition_id == composition_id
            });
        if still_previewing_same_composition {
            let latest_saved = StudioStore::open()
                .and_then(|store| store.list_compositions(&project_id))
                .ok()
                .and_then(|compositions| {
                    compositions
                        .into_iter()
                        .find(|composition| composition.composition_id == composition_id)
                })
                .filter(|composition| composition.revision > record.original.revision);
            let restored = latest_saved.unwrap_or(record.original);
            editor.active = Some(restored.clone());
            if let Some(stored) = editor
                .compositions
                .iter_mut()
                .find(|composition| composition.composition_id == composition_id)
            {
                *stored = restored;
            }
            self.workspaces.editing_studio_ui.creative_proposal_load_rx = None;
            self.workspaces.editing_studio_ui.creative_proposal_loading = false;
            self.workspaces.editing_studio_ui.creative_proposal_loaded = false;
            self.workspaces
                .editing_studio_ui
                .creative_proposal_load_attempted = false;
        }
        editor.proposal_preview_read_only = false;
        if editor
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("Le preview d’une variante est en cours"))
        {
            editor.error = None;
        }
    }

    pub(in crate::app) fn cancel_deferred_studio_render(
        &mut self,
        error: String,
        ctx: &egui::Context,
    ) {
        if let Some(pending) = self.workspaces.pending_studio_preview.take() {
            self.workspaces
                .panel
                .agents
                .queue_completion(pending.request, Err(error.clone()));
        }
        if let Some(record) = self.workspaces.proposal_preview_restore.take() {
            self.restore_proposal_preview(record);
        }
        if self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render()
        {
            let render_project_id = {
                let workspace = &self.workspaces.editing_studio;
                workspace
                    .composition_render
                    .status_project_id()
                    .unwrap_or(workspace.project_id.as_str())
                    .to_owned()
            };
            self.workspaces.editing_studio.cancel_composition_render();
            self.workspaces
                .editing_studio
                .composition_render
                .set_start_error(error, &render_project_id);
        }
        self.workspaces.pending_studio_return_after_render = None;
        ctx.request_repaint();
    }

    fn fail_expired_deferred_studio_preview(&mut self, request: Request, ctx: &egui::Context) {
        self.workspaces.panel.agents.queue_completion(
            request,
            Err(
                "La demande de preview a expiré avant le démarrage; aucun rendu n’a été lancé."
                    .into(),
            ),
        );
        let another_render_pending = self.workspaces.editing_studio.composition_render.running()
            || self
                .workspaces
                .editing_studio
                .composition_render
                .has_pending_full_render();
        if !another_render_pending {
            self.workspaces.pending_studio_return_after_render = None;
        }
        ctx.request_repaint();
    }
}
