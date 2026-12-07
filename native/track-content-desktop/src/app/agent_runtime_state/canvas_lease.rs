//! CanvasRenderer CEF/OSR lease management, authorization polling, and surface preparation.

use crate::app::app_state::CanvasRendererLease;
#[cfg(windows)]
use crate::app::app_state::PendingCanvasRendererCommandKind;
use crate::app::{TrackContentApp, egui};
#[cfg(windows)]
use crate::agent_runtime::contract::Request;
#[cfg(windows)]
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const CANVAS_RENDERER_LEASE_TTL: Duration = Duration::from_secs(120);

pub(super) fn canvas_renderer_needed(
    cef_osr_mode: bool,
    pending_preview: bool,
    pending_full_render: bool,
    render_running: bool,
) -> bool {
    cef_osr_mode && (pending_preview || pending_full_render || render_running)
}

pub(super) fn take_expired_canvas_renderer_lease(
    lease: &mut Option<CanvasRendererLease>,
    now: Instant,
) -> bool {
    if lease.as_ref().is_some_and(|active| now >= active.deadline) {
        lease.take();
        true
    } else {
        false
    }
}

pub(super) fn acquire_canvas_renderer_lease(
    lease: &mut Option<CanvasRendererLease>,
    project_id: &str,
    lease_id: &str,
    owner_run_id: Option<&str>,
    now: Instant,
) -> Result<bool, String> {
    match lease.as_mut() {
        Some(active)
            if active.project_id == project_id
                && active.lease_id == lease_id
                && active.owner_run_id.as_deref() == owner_run_id =>
        {
            active.deadline = now + CANVAS_RENDERER_LEASE_TTL;
            Ok(false)
        }
        Some(_) => Err("CanvasRenderer est déjà réservé par un autre rendu.".into()),
        None => {
            *lease = Some(CanvasRendererLease {
                project_id: project_id.to_owned(),
                lease_id: lease_id.to_owned(),
                owner_run_id: owner_run_id.map(str::to_owned),
                authorized_url: None,
                deadline: now + CANVAS_RENDERER_LEASE_TTL,
            });
            Ok(true)
        }
    }
}

pub(super) fn release_canvas_renderer_lease(
    lease: &mut Option<CanvasRendererLease>,
    project_id: &str,
    lease_id: &str,
    owner_run_id: Option<&str>,
) -> Result<bool, String> {
    match lease.as_ref() {
        Some(active)
            if active.project_id == project_id
                && active.lease_id == lease_id
                && active.owner_run_id.as_deref() == owner_run_id =>
        {
            lease.take();
            Ok(true)
        }
        Some(_) => Err("Le bail CanvasRenderer ne correspond pas à cette demande.".into()),
        None => Ok(false),
    }
}

pub(super) fn authorize_canvas_renderer_lease(
    lease: &mut Option<CanvasRendererLease>,
    project_id: &str,
    lease_id: &str,
    owner_run_id: &str,
    url: &str,
) -> Result<bool, String> {
    let Some(active) = lease.as_mut().filter(|active| {
        active.project_id == project_id
            && active.lease_id == lease_id
            && active.owner_run_id.as_deref() == Some(owner_run_id)
    }) else {
        return Err("Le bail CanvasRenderer ne correspond pas à cette autorisation.".into());
    };
    match active.authorized_url.as_deref() {
        Some(authorized) if authorized == url => Ok(false),
        Some(_) => Err("Une autre URL est déjà autorisée pour ce bail CanvasRenderer.".into()),
        None => {
            active.authorized_url = Some(url.to_owned());
            Ok(true)
        }
    }
}

impl TrackContentApp {
    #[cfg(windows)]
    pub(in crate::app) fn poll_canvas_renderer_command(&mut self, ctx: &egui::Context) {
        let events = self
            .workspaces
            .webview_host
            .take_cef_events(crate::webview_host::Surface::CanvasRenderer);
        for event in events {
            let crate::sites::CefSurfaceEvent::OffscreenRendererAuthorizationResult {
                request_id,
                lease_id,
                owner_run_id,
                accepted,
                error,
            } = event
            else {
                continue;
            };
            let matches_pending = self
                .workspaces
                .pending_canvas_renderer_command
                .as_ref()
                .is_some_and(|pending| {
                    pending.request.request_id == request_id
                        && pending.lease_id == lease_id
                        && pending.owner_run_id == owner_run_id
                });
            if !matches_pending {
                continue;
            }
            let pending = self
                .workspaces
                .pending_canvas_renderer_command
                .take()
                .expect("pending command matched above");
            let outcome = if !accepted {
                Err(error.unwrap_or_else(|| {
                    "Le moteur CEF a refusé l’autorisation CanvasRenderer.".into()
                }))
            } else {
                match pending.kind {
                    PendingCanvasRendererCommandKind::Authorize { url } => {
                        authorize_canvas_renderer_lease(
                            &mut self.workspaces.canvas_renderer_lease,
                            &pending.project_id,
                            &pending.lease_id,
                            &pending.owner_run_id,
                            &url,
                        )
                        .map(|_| json!({"disposition":"authorized"}))
                    }
                    PendingCanvasRendererCommandKind::Release => release_canvas_renderer_lease(
                        &mut self.workspaces.canvas_renderer_lease,
                        &pending.project_id,
                        &pending.lease_id,
                        Some(&pending.owner_run_id),
                    )
                    .map(|released| {
                        json!({"disposition":if released {"released"} else {"already_released"}})
                    }),
                }
            };
            let failed = outcome.is_err();
            if failed {
                self.quarantine_canvas_renderer_owner(
                    &pending.project_id,
                    &pending.owner_run_id,
                    "L’autorisation CEF CanvasRenderer a échoué; le moteur est fermé.",
                );
            }
            self.complete_canvas_renderer_command(pending.request, outcome);
        }

        let expired = self
            .workspaces
            .pending_canvas_renderer_command
            .as_ref()
            .is_some_and(|pending| Instant::now() >= pending.deadline);
        if expired
            && let Some(pending) = self.workspaces.pending_canvas_renderer_command.take()
        {
            self.quarantine_canvas_renderer_owner(
                &pending.project_id,
                &pending.owner_run_id,
                "Aucun accusé CEF reçu; CanvasRenderer a été fermé par sécurité.",
            );
            self.complete_canvas_renderer_command(
                pending.request,
                Err(
                    "Le moteur CEF n’a pas confirmé la commande CanvasRenderer à temps.".into(),
                ),
            );
        }
        if self.workspaces.pending_canvas_renderer_command.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    #[cfg(windows)]
    fn complete_canvas_renderer_command(
        &mut self,
        request: Request,
        outcome: Result<Value, String>,
    ) {
        self.workspaces
            .panel
            .agents
            .queue_completion(request, outcome);
        if let Some(actor) = &self.workspaces.panel.agents.actor
            && let Some((request, outcome)) =
                self.workspaces.panel.agents.pending_completion.as_ref()
        {
            let state = self.agent_window_state();
            let _ = actor.poll(
                state,
                self.workspaces.panel.agents.blocks_agent_queue(),
                Some((request.clone(), outcome.clone())),
            );
        }
    }

    #[cfg(windows)]
    fn quarantine_canvas_renderer_owner(
        &mut self,
        project_id: &str,
        owner_run_id: &str,
        message: &str,
    ) {
        self.workspaces.canvas_renderer_lease = None;
        self.workspaces.canvas_renderer_prepared = false;
        self.workspaces.canvas_renderer_prepare_error = Some(message.to_owned());
        self.workspaces
            .webview_host
            .close_cef(crate::webview_host::Surface::CanvasRenderer);
        let active_studio_run = self
            .workspaces
            .editing_studio
            .composition_render
            .status_for_project(project_id)
            .is_some_and(|status| status.running && status.run_id == owner_run_id);
        if active_studio_run {
            self.workspaces.canvas_renderer_quarantined_run_id = Some(owner_run_id.to_owned());
            self.workspaces.editing_studio.cancel_composition_render();
        }
    }

    pub(in crate::app) fn prepare_studio_render_surface(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        let pending_preview = self.workspaces.pending_studio_preview.is_some();
        let pending_full_render = self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render();
        let render_running = self.workspaces.editing_studio.composition_render.running();
        let active_studio_run_id = self
            .workspaces
            .editing_studio
            .composition_render
            .status_for_project(&self.shell.project_id)
            .filter(|status| status.running)
            .map(|status| status.run_id.clone());
        if self
            .workspaces
            .canvas_renderer_quarantined_run_id
            .as_deref()
            .is_some_and(|run_id| active_studio_run_id.as_deref() != Some(run_id))
        {
            self.workspaces.canvas_renderer_quarantined_run_id = None;
        }
        let studio_renderer_needed = pending_preview || pending_full_render || render_running;
        let active_run_is_quarantined = active_studio_run_id.as_deref().is_some_and(|run_id| {
            self.workspaces
                .canvas_renderer_quarantined_run_id
                .as_deref()
                == Some(run_id)
        });
        if studio_renderer_needed && active_run_is_quarantined {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let renderer_needed =
            studio_renderer_needed || self.workspaces.canvas_renderer_lease.is_some();
        #[cfg(windows)]
        {
            let surface = crate::webview_host::Surface::CanvasRenderer;
            if renderer_needed {
                if let Some(error) = self
                    .workspaces
                    .webview_host
                    .cef_failure(surface)
                    .map(str::to_owned)
                {
                    self.workspaces.canvas_renderer_prepare_error = Some(error.clone());
                    self.workspaces.canvas_renderer_prepared = false;
                    self.workspaces.canvas_renderer_lease = None;
                    if studio_renderer_needed {
                        self.cancel_deferred_studio_render(
                            format!("Le moteur de rendu natif CEF a échoué : {error}"),
                            ctx,
                        );
                    }
                    return;
                }

                let renderer_ready = self.workspaces.webview_host.has_view(surface)
                    && self
                        .workspaces
                        .webview_host
                        .cdp_target_id(surface)
                        .is_some();
                if renderer_ready {
                    self.workspaces.canvas_renderer_prepared = true;
                    self.workspaces.canvas_renderer_prepare_error = None;
                } else {
                    let data_root = match crate::desktop_data::root() {
                        Ok(root) => root,
                        Err(error) => {
                            let error =
                                format!("Dossier du moteur de rendu natif indisponible : {error}");
                            self.workspaces.canvas_renderer_prepare_error = Some(error.clone());
                            self.workspaces.canvas_renderer_lease = None;
                            if studio_renderer_needed {
                                self.cancel_deferred_studio_render(error, ctx);
                            }
                            return;
                        }
                    };
                    if let Err(error) = self
                        .workspaces
                        .webview_host
                        .prepare_canvas_renderer(ctx, frame, &data_root)
                    {
                        let error = format!(
                            "Impossible de démarrer le moteur de rendu natif CEF : {error}"
                        );
                        self.workspaces.canvas_renderer_prepare_error = Some(error.clone());
                        self.workspaces.canvas_renderer_prepared = false;
                        self.workspaces.canvas_renderer_lease = None;
                        if studio_renderer_needed {
                            self.cancel_deferred_studio_render(error, ctx);
                        }
                        return;
                    }
                    if self.workspaces.webview_host.has_view(surface)
                        && self
                            .workspaces
                            .webview_host
                            .cdp_target_id(surface)
                            .is_some()
                    {
                        self.workspaces.canvas_renderer_prepared = true;
                        self.workspaces.canvas_renderer_prepare_error = None;
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                }
                let _ = frame;
                return;
            }

            if !self.workspaces.canvas_renderer_prepared
                && (self.workspaces.webview_host.has_view(surface)
                    || self.workspaces.webview_host.cef_failure(surface).is_some())
            {
                self.workspaces.webview_host.close_cef(surface);
                self.workspaces.canvas_renderer_prepared = false;
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }

        #[cfg(not(windows))]
        if renderer_needed {
            let error =
                "CanvasRenderer CEF/OSR est actuellement disponible uniquement sous Windows.";
            self.workspaces.canvas_renderer_prepare_error = Some(error.to_owned());
            self.workspaces.canvas_renderer_lease = None;
            self.workspaces.canvas_renderer_prepared = false;
            if studio_renderer_needed {
                self.cancel_deferred_studio_render(error.into(), ctx);
            }
            return;
        }

        let _ = frame;
    }
}
