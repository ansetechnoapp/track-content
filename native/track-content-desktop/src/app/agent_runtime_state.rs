//! Running-window state and command dispatch, separate from presentation.
use super::app_state::EditingStudioView;
use super::{BrowserSurface, RightPanelTab, Screen, TrackContentApp, WorkspaceTab, egui};
use crate::agent_runtime::{
    Session,
    contract::{Command, Request},
    store::now_ms,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub(super) fn screen_key(screen: Screen) -> &'static str {
    match screen {
        Screen::Home => "home",
        Screen::Settings => "settings",
        Screen::Tools => "tools",
        Screen::Browser => "browser",
        Screen::EditingStudio => "editing-studio",
        Screen::HyperframesStudio => "hyperframes-studio",
        Screen::Sites => "sites",
        Screen::Production => "production",
        Screen::History => "history",
        Screen::Projects => "projects",
        Screen::Module => "module",
        Screen::Reference => "reference",
        Screen::Import => "import",
    }
}

fn browser_surface_key(surface: BrowserSurface) -> &'static str {
    match surface {
        BrowserSurface::Navigator => "navigator",
        BrowserSurface::Tools => "tools",
        BrowserSurface::HyperframesStudio => "hyperframes-studio",
    }
}
fn destination(key: &str) -> Result<WorkspaceTab, String> {
    if let Some(id) = key.strip_prefix("module:") {
        if crate::tool_catalog::find_module(id).is_none() {
            return Err("Module natif inconnu.".into());
        }
        return Ok(WorkspaceTab::module(id));
    }
    if let Some(id) = key.strip_prefix("reference:") {
        if !crate::tool_catalog::search_reference_pages("")
            .iter()
            .any(|page| page.id == id)
        {
            return Err("Référence native inconnue.".into());
        }
        return Ok(WorkspaceTab::reference(id));
    }
    let screen = match key {
        "home" => Screen::Home,
        "settings" => Screen::Settings,
        "tools" => Screen::Tools,
        "browser" => Screen::Browser,
        "editing-studio" => Screen::EditingStudio,
        "hyperframes-studio" => Screen::HyperframesStudio,
        "sites" => Screen::Sites,
        "production" => Screen::Production,
        "history" => Screen::History,
        "projects" => Screen::Projects,
        "import" => Screen::Import,
        _ => return Err("Destination Desktop inconnue.".into()),
    };
    Ok(WorkspaceTab::for_screen(screen))
}
fn panel(key: &str) -> Result<RightPanelTab, String> {
    Ok(match key {
        "home" => RightPanelTab::Home,
        "agents" => RightPanelTab::Home,
        "terminal" => RightPanelTab::Terminal,
        "journal" => RightPanelTab::Journal,
        "ports" => RightPanelTab::Ports,
        "output" => RightPanelTab::Output,
        "browser" => RightPanelTab::Browser,
        "artifact-preview" => RightPanelTab::ArtifactPreview,
        "media-viewer" => RightPanelTab::MediaViewer,
        _ => return Err("Vue du panneau inconnue.".into()),
    })
}

fn panel_is_visible(screen: Screen, preference_visible: bool) -> bool {
    preference_visible && !matches!(screen, Screen::Tools | Screen::Browser)
}

fn timeline_share_selection_state(app: &TrackContentApp) -> Value {
    let selection = app
        .workspaces
        .editing_studio
        .composition
        .timeline_share_selection();
    json!({
        "enabled": selection.enabled(),
        "targets": selection.targets(),
        "snapshot": selection.snapshot(),
    })
}

impl TrackContentApp {
    pub(super) fn agent_destination(&self) -> String {
        match self.shell.screen {
            Screen::Module => format!("module:{}", self.shell.selected_tool_id),
            Screen::Reference => format!("reference:{}", self.shell.selected_reference_id),
            _ => screen_key(self.shell.screen).to_owned(),
        }
    }
    pub(super) fn agent_window_state(&self) -> Value {
        #[cfg(windows)]
        let browser_workspaces = json!({
            "tools_target_id": self.workspaces.webview_host.cdp_target_id(crate::webview_host::Surface::Tools),
            "hyperframes_target_id": self.workspaces.webview_host.cdp_target_id(crate::webview_host::Surface::HyperframesStudio),
            "tools": self.workspaces.tools_web_workspace.readiness(),
            "hyperframes_studio": self.workspaces.hyperframes_studio.readiness()
        });
        #[cfg(not(windows))]
        let browser_workspaces = Value::Null;
        let panel_visible = panel_is_visible(
            self.shell.screen,
            self.shell.layout_preferences.panel_visible,
        );
        json!({
            "browser_workspaces":browser_workspaces,
            "live_contract_revision":1,
            "destination":self.agent_destination(),
            "screen":screen_key(self.shell.screen),"browser_surface":if self.shell.screen==Screen::Browser {Some(browser_surface_key(self.shell.browser_surface))}else{None},"primary_section_popup_open":self.shell.primary_section_popup_open,"module_id":if self.shell.screen==Screen::Module {Some(&self.shell.selected_tool_id)}else{None},
            "reference_id":if self.shell.screen==Screen::Reference {Some(&self.shell.selected_reference_id)}else{None},
            "project_id":if self.shell.project_id.is_empty(){None}else{Some(&self.shell.project_id)},
            "draft_id":if self.shell.draft_id.is_empty(){None}else{Some(&self.shell.draft_id)},"project_title":self.shell.project_title,
            "panel":{"visible":panel_visible,"tab":format!("{:?}",self.workspaces.panel.active_tab).to_lowercase(),"dock":format!("{:?}",self.shell.layout_preferences.panel_dock).to_lowercase()},
            "tabs":self.shell.open_tabs.iter().map(|tab|json!({"screen":screen_key(tab.screen),"browser_surface":if tab.screen==Screen::Browser {Some(browser_surface_key(tab.browser_surface))}else{None},"module_id":tab.selected_tool_id,"reference_id":tab.selected_reference_id})).collect::<Vec<_>>(),
            "pending_destination":self.workspaces.pending_screen_after_tools.map(screen_key),
            "pending_browser_surface":self.workspaces.pending_browser_surface_after_tools.map(browser_surface_key),
            "worker_active":self.shell.worker_active,"media_import_busy":self.workspaces.sites_workspace.media_import_busy(),
            "error":self.shell.error,"notice":self.shell.notice,"business_catalog":"agent capabilities","browser_discovery":"browser cdp",
            "browser_profiles":self.workspaces.sites_workspace.agent_browser_session_catalog(),
            "viewport":{"width_points":self.workspaces.panel.agents.viewport[0],"height_points":self.workspaces.panel.agents.viewport[1],"pixels_per_point":self.workspaces.panel.agents.viewport[2]},
            "timeline":{"composition_id":self.workspaces.editing_studio.composition.active.as_ref().map(|c| &c.composition_id),"revision":self.workspaces.editing_studio.composition.active.as_ref().map(|c| c.revision),"selected_clip_id":self.workspaces.editing_studio.composition.selected_clip_id,"playhead_us":self.workspaces.editing_studio.composition.playhead_us,"zoom":self.workspaces.editing_studio.timeline_zoom,"start_seconds":self.workspaces.editing_studio.timeline_start_seconds,"dirty":self.workspaces.editing_studio.composition.dirty,"saving":self.workspaces.editing_studio.composition.saving},"studio":{"project_id":self.workspaces.editing_studio.project_id,"view":if self.workspaces.editing_studio_ui.design_board_open {"design"} else {match self.workspaces.editing_studio_ui.view {EditingStudioView::MontageVideo=>"montage_video",EditingStudioView::FrameReview=>"frame",EditingStudioView::VideoReview=>"video",EditingStudioView::Timeline=>"timeline",EditingStudioView::TextAudioWorkshop=>"text_audio_workbench"}},"main_view":match self.workspaces.editing_studio_ui.view {EditingStudioView::MontageVideo=>"montage_video",EditingStudioView::FrameReview=>"frame",EditingStudioView::VideoReview=>"video",EditingStudioView::Timeline=>"timeline",EditingStudioView::TextAudioWorkshop=>"text_audio_workbench"},"design_board_open":self.workspaces.editing_studio_ui.design_board_open,"design_board_columns":self.workspaces.editing_studio_ui.design_board_columns.count(),"render_id":self.workspaces.editing_studio.render_id,"version_id":self.workspaces.editing_studio.version_id,"design_revision_id":self.workspaces.editing_studio.design.selected_revision_id,"board_revision":self.workspaces.editing_studio.design.board.as_ref().map(|board|board.revision),"approval_current":self.workspaces.editing_studio.design.board.as_ref().is_some_and(|board|board.approval_current)},
            "timeline_share_selection":timeline_share_selection_state(self)
        })
    }

    pub(super) fn poll_agent_runtime(&mut self, ctx: &egui::Context) {
        let rect = ctx.content_rect();
        self.workspaces.panel.agents.viewport =
            [rect.width(), rect.height(), ctx.pixels_per_point()];
        ctx.request_repaint_after(Duration::from_millis(250));
        let agents = &mut self.workspaces.panel.agents;
        if agents
            .last_poll
            .is_some_and(|last| last.elapsed() < Duration::from_millis(250))
        {
            return;
        }
        agents.last_poll = Some(Instant::now());
        if agents.session.is_none() {
            match Session::open() {
                Ok(session) => {
                    match session.store.recent_messages() {
                        Ok(messages) => agents.messages = messages,
                        Err(error) => agents.error = Some(error),
                    }
                    agents.session = Some(session);
                }
                Err(error) => {
                    agents.error = Some(error);
                    return;
                }
            }
        }
        let Some(mut session) = self.workspaces.panel.agents.session.take() else {
            return;
        };
        let result = (|| -> Result<(), String> {
            self.finish_agent_input(&mut session)?;
            if let Some((request, outcome)) = self.workspaces.panel.agents.pending_completion.take()
            {
                if let Err(error) = session.store.complete(&request, outcome.clone()) {
                    self.workspaces.panel.agents.pending_completion = Some((request, outcome));
                    return Err(error);
                }
            }
            for _ in 0..8 {
                if self.workspaces.panel.agents.blocks_agent_queue() {
                    break;
                }
                let Some((request, expires)) = session.store.take_next(&session.id)? else {
                    break;
                };
                let remaining_timeout_ms = expires.saturating_sub(now_ms());
                let outcome = if remaining_timeout_ms <= 0 {
                    Err("Commande expirée avant traitement; aucune action effectuée.".into())
                } else if request
                    .expected_project_id
                    .as_ref()
                    .is_some_and(|id| id != &self.shell.project_id)
                {
                    Err(
                        "Le contexte projet a changé depuis la demande; aucune action effectuée."
                            .into(),
                    )
                } else {
                    self.handle_agent_command(&session, &request, ctx, remaining_timeout_ms)
                };
                let outcome = match outcome {
                    Ok(None) => continue,
                    Ok(Some(value)) => Ok(value),
                    Err(error) => Err(error),
                };
                if let Err(error) = session.store.complete(&request, outcome.clone()) {
                    self.workspaces.panel.agents.pending_completion = Some((request, outcome));
                    return Err(error);
                }
            }
            let state = self.agent_window_state();
            if state != self.workspaces.panel.agents.last_state {
                session.store.event(&session.id, "state.changed", &state)?;
                self.workspaces.panel.agents.last_state = state.clone();
            }
            session.store.heartbeat(&session.id, &state)?;
            let page = session
                .store
                .events(&session.id, self.workspaces.panel.agents.cursor)?;
            if let Some(events) = page["events"].as_array() {
                if events.iter().any(|event| {
                    matches!(
                        event["kind"].as_str(),
                        Some("user.message" | "agent.message")
                    )
                }) {
                    self.workspaces.panel.agents.messages = session.store.recent_messages()?;
                }
            }
            self.workspaces.panel.agents.cursor = page["next_event_id"]
                .as_i64()
                .unwrap_or(self.workspaces.panel.agents.cursor);
            Ok(())
        })();
        let agents = &mut self.workspaces.panel.agents;
        let runtime_error = result.err();
        agents.error = runtime_error.or_else(|| agents.snapshot_warning.clone());
        self.workspaces.panel.agents.session = Some(session);
    }

    fn handle_agent_command(
        &mut self,
        session: &Session,
        request: &Request,
        ctx: &egui::Context,
        remaining_timeout_ms: i64,
    ) -> Result<Option<Value>, String> {
        request.validate()?;
        let disposition = match &request.command {
            Command::Snapshot => {
                if self.workspaces.panel.agents.snapshot_in_flight() {
                    return Err("Une capture native est déjà en cours.".into());
                }
                let deadline =
                    Instant::now() + std::time::Duration::from_millis(remaining_timeout_ms as u64);
                self.workspaces.panel.agents.pending_snapshot = Some((request.clone(), deadline));
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                    request.request_id.clone(),
                )));
                return Ok(None);
            }
            Command::Input {
                expected_destination,
                event,
            } => {
                self.queue_agent_input(request, expected_destination, event, ctx)?;
                return Ok(None);
            }
            Command::Navigate { destination: key } => {
                if self.workspaces.pending_screen_after_tools.is_some() {
                    return Err("Une transition de fenêtre est déjà en cours.".into());
                }
                let target = destination(key)?;
                self.open_or_focus_tab(target);
                // A navigation may arrive from the CLI while eframe is idle.
                // Repaint so the embedded CEF viewport receives the new
                // workspace visibility in this transition, even during startup.
                ctx.request_repaint();
                if self.workspaces.pending_screen_after_tools.is_some() {
                    "deferred"
                } else {
                    "applied"
                }
            }
            Command::SelectProject { project_id } => {
                let Some(project) = self
                    .project_catalog
                    .registry_projects
                    .iter()
                    .find(|project| &project.project_id == project_id && !project.archived)
                    .cloned()
                else {
                    self.refresh_projects();
                    return Err("Projet actif absent du dernier registre chargé; relecture asynchrone demandée, réessaie après actualisation de la liste.".into());
                };
                if self.workspaces.sites_workspace.media_import_busy() {
                    return Err(
                        "Import média en cours; attendre avant de changer de projet.".into(),
                    );
                }
                self.activate_project_identity(
                    &project.project_id,
                    &project.title,
                    project.draft_id.as_deref().unwrap_or_default(),
                );
                if &self.shell.project_id != project_id || self.shell.error.is_some() {
                    return Err(self
                        .shell
                        .error
                        .clone()
                        .unwrap_or("Activation du projet refusée.".into()));
                }
                "applied"
            }
            Command::StudioReveal { project_id, view } => {
                let Some(project) = self
                    .project_catalog
                    .registry_projects
                    .iter()
                    .find(|project| &project.project_id == project_id && !project.archived)
                    .cloned()
                else {
                    self.refresh_projects();
                    return Err("Projet actif absent du dernier registre chargé; relecture asynchrone demandée, réessaie après actualisation de la liste Studio.".into());
                };
                let studio_view = match view.as_str() {
                    "design" | "frame" => EditingStudioView::FrameReview,
                    "video" => EditingStudioView::VideoReview,
                    "timeline" => EditingStudioView::Timeline,
                    "montage_video" => EditingStudioView::MontageVideo,
                    "text_audio" | "text_audio_workbench" => EditingStudioView::TextAudioWorkshop,
                    _ => return Err("Vue Studio inconnue.".into()),
                };
                if self.workspaces.sites_workspace.media_import_busy() {
                    return Err(
                        "Import média en cours; attendre avant de changer de projet.".into(),
                    );
                }
                if let Err(error) = self.try_activate_project_identity(
                    &project.project_id,
                    &project.title,
                    project.draft_id.as_deref().unwrap_or_default(),
                ) {
                    self.shell.error = Some(error.clone());
                    return Err(error);
                }
                let design_board_open = view == "design";
                self.workspaces.editing_studio_ui.view = studio_view;
                self.workspaces.editing_studio_ui.design_board_open = design_board_open;
                let show_design_preview = design_board_open
                    || self.workspaces.editing_studio_ui.view == EditingStudioView::FrameReview;
                self.workspaces
                    .editing_studio
                    .set_design_board_mode(design_board_open);
                self.workspaces
                    .editing_studio
                    .set_design_center_mode(show_design_preview);
                self.workspaces.editing_studio.refresh(true);
                self.workspaces.editing_studio.refresh_design(true);
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
                if self.workspaces.pending_screen_after_tools.is_some() {
                    "deferred"
                } else {
                    "applied"
                }
            }
            Command::StudioPreview {
                project_id,
                composition_id,
                expected_revision,
                start_us,
                end_us: _,
                frame_times_us: _,
            } => {
                if self.shell.project_id != *project_id
                    || self.workspaces.editing_studio.project_id != *project_id
                {
                    return Err(
                        "Ouvre d’abord le projet exact dans le Studio avant de lancer son preview."
                            .into(),
                    );
                }
                let workspace = &mut self.workspaces.editing_studio;
                if workspace
                    .composition
                    .active
                    .as_ref()
                    .is_none_or(|composition| composition.composition_id != *composition_id)
                    && !workspace.composition.select_composition(composition_id)
                {
                    return Err("Montage indisponible ou modifications locales en cours; attends son chargement puis réessaie le preview.".into());
                }
                let composition = workspace
                    .composition
                    .active
                    .as_ref()
                    .ok_or("Montage absent après sélection.")?;
                if composition.composition_id != *composition_id {
                    return Err("Le montage exact est en cours de chargement; réessaie le preview après son ouverture.".into());
                }
                if composition.revision != *expected_revision {
                    return Err(format!(
                        "Révision périmée : attendue {expected_revision}, actuelle {}.",
                        composition.revision
                    ));
                }
                if workspace.composition.dirty || workspace.composition.saving {
                    return Err("Enregistre le montage et attends sa confirmation avant de lancer le preview.".into());
                }
                if self.workspaces.pending_studio_preview.is_some()
                    || workspace.composition_render.running()
                {
                    return Err("Un rendu du Studio est déjà en attente ou en cours.".into());
                }
                super::editing_studio_rush_ui::seek(workspace, *start_us as f64 / 1_000_000.0);
                self.workspaces.editing_studio_ui.view = EditingStudioView::TextAudioWorkshop;
                self.workspaces.editing_studio_ui.design_board_open = false;
                self.workspaces.editing_studio.set_design_board_mode(false);
                self.workspaces.editing_studio.set_design_center_mode(false);
                self.workspaces.pending_studio_preview = Some(request.clone());
                self.workspaces.wait_for_tools_render_frame = true;
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Tools));
                ctx.request_repaint();
                return Ok(None);
            }
            Command::StudioTimeline {
                project_id,
                composition_id,
                clip_id,
                playhead_us,
                zoom,
                start_seconds,
            } => {
                let workspace = &mut self.workspaces.editing_studio;
                if workspace.project_id != *project_id || self.shell.project_id != *project_id {
                    return Err(
                        "Ouvre d’abord la timeline du projet exact avec studio_reveal.".into(),
                    );
                }
                if workspace
                    .composition
                    .active
                    .as_ref()
                    .is_none_or(|c| c.composition_id != *composition_id)
                    && !workspace.composition.select_composition(composition_id)
                {
                    return Err("Montage indisponible ou modifications locales en cours; attends sa sauvegarde et son chargement.".into());
                }
                if let Some(id) = clip_id {
                    let c = workspace
                        .composition
                        .active
                        .as_ref()
                        .ok_or("Montage absent.")?;
                    if !c.video_clips.iter().any(|v| v.clip_id == *id)
                        && !c.audio_clips.iter().any(|v| v.clip_id == *id)
                        && !c.text_clips.iter().any(|v| v.clip_id == *id)
                    {
                        return Err("Clip absent du montage demandé.".into());
                    }
                    workspace.composition.select_clip(Some(id.clone()));
                }
                if let Some(time) = playhead_us {
                    super::editing_studio_rush_ui::seek(workspace, *time as f64 / 1_000_000.0);
                }
                let duration = workspace
                    .composition
                    .active
                    .as_ref()
                    .map_or(10.0, |c| (c.duration_us() as f64 / 1_000_000.0).max(10.0));
                if let Some(value) = zoom {
                    super::editing_studio_rush_ui::zoom_at_playhead(
                        workspace,
                        *value / workspace.timeline_zoom.max(1.0),
                        duration,
                    );
                }
                if let Some(start) = start_seconds {
                    let span = duration / workspace.timeline_zoom.max(1.0) as f64;
                    workspace.timeline_start_seconds = start.clamp(0.0, (duration - span).max(0.0));
                }
                self.workspaces.editing_studio_ui.view = EditingStudioView::Timeline;
                self.workspaces.editing_studio_ui.design_board_open = false;
                "applied"
            }
            Command::Panel { tab } => {
                let tab = panel(tab)?;
                self.choose_right_panel_tab(tab, ctx);
                if self.workspaces.panel.active_tab != tab
                    && self.workspaces.panel.pending_tab != Some(tab)
                {
                    return Err("Cette vue ne dispose pas encore du résultat requis.".into());
                }
                if self.workspaces.panel.pending_tab.is_some() {
                    "deferred"
                } else {
                    "applied"
                }
            }
            Command::BrowserNavigate { url } => {
                self.agent_browser_navigate(url, ctx)?;
                "deferred"
            }
            Command::BrowserNavigateInSession {
                url,
                browser_session_id,
            } => {
                self.agent_browser_navigate_in_session(url, browser_session_id)?;
                "deferred"
            }
            Command::BrowserMode { controlled } => {
                self.workspaces
                    .sites_workspace
                    .agent_browser_mode(*controlled)?;
                "deferred"
            }
            Command::Refresh => {
                self.refresh_projects();
                self.refresh_operations();
                if let Some(error) = &self.shell.error {
                    return Err(error.clone());
                }
                "deferred"
            }
            Command::Message {
                text,
                project_id,
                links,
                reveal: _,
            } => {
                session.store.event(&session.id,"agent.message",&json!({"message_id":request.request_id,"agent_id":request.agent_id,"text":text,"project_id":project_id,"links":links}))?;
                self.shell.notice = Some(format!(
                    "{} : {}",
                    request.agent_id,
                    text.chars().take(160).collect::<String>()
                ));
                "applied"
            }
        };
        ctx.request_repaint();
        Ok(Some(
            json!({"disposition":disposition,"state":self.agent_window_state()}),
        ))
    }

    pub(super) fn advance_studio_render(&mut self, ctx: &egui::Context) {
        let active_composition_id = self
            .workspaces
            .editing_studio
            .composition
            .active
            .as_ref()
            .map(|composition| composition.composition_id.clone());
        if self
            .workspaces
            .pending_studio_return_after_render
            .as_ref()
            .is_some_and(|(project_id, composition_id, _)| {
                self.shell.project_id != *project_id
                    || active_composition_id.as_deref() != Some(composition_id.as_str())
                    || (!self.tools_surface_active()
                        && self.workspaces.pending_screen_after_tools.is_none())
            })
        {
            self.workspaces.pending_studio_return_after_render = None;
        }

        if self.workspaces.wait_for_tools_render_frame {
            if self.tools_surface_active() {
                self.workspaces.wait_for_tools_render_frame = false;
                ctx.request_repaint_after(Duration::from_millis(50));
            } else if self.workspaces.pending_screen_after_tools.is_some() {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            } else {
                self.workspaces.wait_for_tools_render_frame = false;
                self.cancel_deferred_studio_render(
                    "La surface Outils web n’a pas pu être activée; le rendu est annulé.".into(),
                    ctx,
                );
                return;
            }
            return;
        }

        let queued_full_render = self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render();
        let has_pending_preview = self.workspaces.pending_studio_preview.is_some();
        if queued_full_render || has_pending_preview {
            if !self.tools_surface_active() {
                if self.workspaces.pending_screen_after_tools.is_some() {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                self.cancel_deferred_studio_render(
                    "Le rendu a été annulé avant l’activation de la surface Outils web.".into(),
                    ctx,
                );
                return;
            }
        }

        if has_pending_preview {
            self.start_deferred_studio_preview(ctx);
        } else if queued_full_render {
            let project_id = self.shell.project_id.clone();
            match self
                .workspaces
                .editing_studio
                .start_queued_composition_render()
            {
                Ok(true) => {
                    let run_id = self
                        .workspaces
                        .editing_studio
                        .composition_render
                        .status
                        .as_ref()
                        .map(|status| status.run_id.clone())
                        .unwrap_or_default();
                    if let Some(composition_id) = self
                        .workspaces
                        .editing_studio
                        .composition
                        .active
                        .as_ref()
                        .map(|composition| composition.composition_id.clone())
                    {
                        self.workspaces.pending_studio_return_after_render =
                            Some((project_id, composition_id, run_id));
                    }
                }
                Ok(false) => {}
                Err(_) => {
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
                }
            }
        }

        self.workspaces.editing_studio.poll_composition_render(ctx);

        let completed_return = self
            .workspaces
            .pending_studio_return_after_render
            .clone()
            .filter(|(project_id, composition_id, run_id)| {
                self.shell.project_id == *project_id
                    && active_composition_id.as_deref() == Some(composition_id.as_str())
                    && self.tools_surface_active()
                    && !self.workspaces.editing_studio.composition_render.running()
                    && self
                        .workspaces
                        .editing_studio
                        .composition_render
                        .status
                        .as_ref()
                        .is_some_and(|status| status.run_id == *run_id)
            });
        if completed_return.is_some() {
            self.workspaces.pending_studio_return_after_render = None;
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
        }
    }

    pub(super) fn prepare_studio_render_surface(&mut self, ctx: &egui::Context) {
        if self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render()
            && self.shell.screen == Screen::EditingStudio
            && self.workspaces.pending_screen_after_tools.is_none()
            && !self.tools_surface_active()
        {
            self.workspaces.wait_for_tools_render_frame = true;
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Tools));
            ctx.request_repaint();
        }
    }

    fn start_deferred_studio_preview(&mut self, ctx: &egui::Context) {
        let Some(request) = self.workspaces.pending_studio_preview.take() else {
            return;
        };
        let Command::StudioPreview {
            project_id,
            composition_id,
            expected_revision,
            start_us,
            end_us,
            frame_times_us,
        } = request.command.clone()
        else {
            self.workspaces.panel.agents.pending_completion = Some((
                request,
                Err("La demande différée n’est pas un preview Studio.".into()),
            ));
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
            self.workspaces.panel.agents.pending_completion = Some((
                request,
                Err("Le projet ou la révision a changé avant le preview; relis la composition puis réessaie.".into()),
            ));
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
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
                self.workspaces.pending_studio_return_after_render =
                    Some((project_id.clone(), composition_id.clone(), run_id.clone()));
                self.workspaces.panel.agents.pending_completion = Some((
                    request,
                    Ok(json!({
                        "disposition":"preview_started",
                        "run_id":run_id,
                        "project_id":project_id,
                        "composition_id":composition_id,
                        "revision":expected_revision,
                        "report_path":report_path,
                        "state":self.agent_window_state()
                    })),
                ));
            }
            Err(error) => {
                self.workspaces.panel.agents.pending_completion = Some((request, Err(error)));
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn cancel_deferred_studio_render(&mut self, error: String, ctx: &egui::Context) {
        if let Some(request) = self.workspaces.pending_studio_preview.take() {
            self.workspaces.panel.agents.pending_completion = Some((request, Err(error.clone())));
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
        self.workspaces.wait_for_tools_render_frame = false;
        self.workspaces.pending_studio_return_after_render = None;
        if self.tools_surface_active() {
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
        }
        ctx.request_repaint();
    }

    pub(super) fn agent_browser_navigate(
        &mut self,
        url: &str,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        crate::agent_runtime::contract::validate_url(url)?;
        self.workspaces
            .sites_workspace
            .agent_browser_navigate(url)?;
        if self.shell.screen == Screen::HyperframesStudio {
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Home));
        }
        self.choose_right_panel_tab(RightPanelTab::Browser, ctx);
        Ok(())
    }

    pub(super) fn send_agent_user_message(&mut self) -> Result<(), String> {
        let agents = &self.workspaces.panel.agents;
        crate::agent_runtime::contract::validate_text(&agents.draft)?;
        let session = agents
            .session
            .as_ref()
            .ok_or("Le canal agents n’est pas prêt.")?;
        let input_agent = if agents.injected_this_frame {
            agents
                .pending_input
                .as_ref()
                .map(|(request, _)| request.agent_id.as_str())
        } else {
            None
        };
        session.store.event(&session.id,"user.message",&json!({"message_id":uuid::Uuid::new_v4().to_string(),"agent_id":input_agent.unwrap_or("user"),"origin":if input_agent.is_some(){"agent_input"}else{"human"},"text":agents.draft,"project_id":if self.shell.project_id.is_empty(){None}else{Some(&self.shell.project_id)},"state":self.agent_window_state()}))?;
        self.workspaces.panel.agents.messages = session.store.recent_messages()?;
        self.workspaces.panel.agents.draft.clear();
        Ok(())
    }

    pub(super) fn agent_browser_navigate_in_session(
        &mut self,
        url: &str,
        browser_session_id: &str,
    ) -> Result<(), String> {
        crate::agent_runtime::contract::validate_url(url)?;
        crate::agent_runtime::contract::validate_id(browser_session_id, "browser_session_id")?;
        self.workspaces
            .sites_workspace
            .agent_browser_navigate_in_session(url, browser_session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::{Screen, panel_is_visible};

    #[test]
    fn panel_visibility_matches_screens_that_render_the_shared_panel() {
        assert!(!panel_is_visible(Screen::Tools, true));
        assert!(!panel_is_visible(Screen::Browser, true));
        assert!(panel_is_visible(Screen::Home, true));
        assert!(!panel_is_visible(Screen::Home, false));
    }
}
