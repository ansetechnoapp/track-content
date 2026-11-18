//! Running-window state and command dispatch, separate from presentation.
use super::app_state::{
    CanvasRendererLease, EditingStudioView, PendingCanvasRendererCommand,
    PendingBrollAssembly, PendingCanvasRendererCommandKind, PendingStudioPreview,
    ProposalPreviewRestore,
};
use super::{BrowserSurface, RightPanelTab, Screen, TrackContentApp, WorkspaceTab, egui};
use crate::agent_runtime::{
    RuntimeActor, RuntimeActorReply, RuntimeActorShutdownState, UiDecision,
    contract::{Command, Request},
    store::now_ms,
};
use crate::editing_studio::{
    BrollPacingStrategy, BrollPlanOptions, StudioStore,
    apply_proposal_to, detect_voice_pause_ends, discover_broll_sources,
    ensure_revision_current, prepare_broll_assembly,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const CANVAS_RENDERER_LEASE_TTL: Duration = Duration::from_secs(120);

fn next_agent_actor_generation(current: u64) -> u64 {
    current.wrapping_add(1).max(1)
}

fn is_current_agent_actor_generation(current: u64, reply: u64) -> bool {
    current == reply
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StudioRenderMode {
    ToolsIframe,
    CefOsr,
}

fn studio_render_mode(value: Option<&str>) -> StudioRenderMode {
    match value.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("tools_iframe" | "legacy") => StudioRenderMode::ToolsIframe,
        _ => StudioRenderMode::CefOsr,
    }
}

fn studio_render_mode_from_environment() -> StudioRenderMode {
    studio_render_mode(
        std::env::var("TRACK_CONTENT_CEF_RENDER_MODE")
            .ok()
            .as_deref(),
    )
}

fn canvas_renderer_needed(
    cef_osr_mode: bool,
    pending_preview: bool,
    pending_full_render: bool,
    render_running: bool,
) -> bool {
    cef_osr_mode && (pending_preview || pending_full_render || render_running)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LegacyRenderGate {
    NotNeeded,
    Ready,
    WaitForTransition,
    WaitForFrame,
    Abort,
}

fn agent_message_event(request: &Request) -> Option<(String, Value)> {
    let Command::Message {
        text,
        project_id,
        links,
        ..
    } = &request.command
    else {
        return None;
    };
    Some((
        "agent.message".to_owned(),
        json!({
            "message_id": request.request_id,
            "agent_id": request.agent_id,
            "text": text,
            "project_id": project_id,
            "links": links,
        }),
    ))
}

fn legacy_render_gate(
    cef_osr_mode: bool,
    render_requested: bool,
    wait_for_tools_frame: bool,
    tools_active: bool,
    tools_transition_pending: bool,
) -> LegacyRenderGate {
    if cef_osr_mode || !render_requested {
        return LegacyRenderGate::NotNeeded;
    }
    if wait_for_tools_frame {
        return if tools_active {
            LegacyRenderGate::WaitForFrame
        } else if tools_transition_pending {
            LegacyRenderGate::WaitForTransition
        } else {
            LegacyRenderGate::Abort
        };
    }
    if tools_active {
        LegacyRenderGate::Ready
    } else if tools_transition_pending {
        LegacyRenderGate::WaitForTransition
    } else {
        LegacyRenderGate::Abort
    }
}

fn take_expired_pending_studio_preview(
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

fn take_expired_canvas_renderer_lease(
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

fn acquire_canvas_renderer_lease(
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

fn release_canvas_renderer_lease(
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

fn authorize_canvas_renderer_lease(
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

fn should_prepare_legacy_tools(
    cef_osr_mode: bool,
    pending_full_render: bool,
    editing_studio_active: bool,
    tools_transition_pending: bool,
    tools_active: bool,
) -> bool {
    !cef_osr_mode
        && pending_full_render
        && editing_studio_active
        && !tools_transition_pending
        && !tools_active
}

fn legacy_render_should_return_to_studio(
    cef_osr_mode: bool,
    return_pending: bool,
    project_matches: bool,
    composition_matches: bool,
    tools_active: bool,
    render_running: bool,
    run_matches: bool,
) -> bool {
    !cef_osr_mode
        && return_pending
        && project_matches
        && composition_matches
        && tools_active
        && !render_running
        && run_matches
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
        let render_status = self
            .workspaces
            .editing_studio
            .composition_render
            .status
            .as_ref()
            .map(|render| {
                json!({
                    "run_id": render.run_id.as_str(),
                    "running": render.running,
                    "progress": render.progress,
                    "message": render.message.as_str(),
                    "error": render.error.as_deref(),
                })
            });
        let gemini_voiceover_runtime = gemini_voiceover_runtime_state(
            &self.workspaces.editing_studio_ui.gemini_voiceover,
        );
        #[cfg(windows)]
        let browser_workspaces = json!({
            "tools_target_id": self.workspaces.webview_host.cdp_target_id(crate::webview_host::Surface::Tools),
            "canvas_renderer_target_id": self.workspaces.webview_host.cdp_target_id(crate::webview_host::Surface::CanvasRenderer),
            "canvas_renderer_error": self.workspaces.canvas_renderer_prepare_error.as_deref().or_else(|| self.workspaces.webview_host.cef_failure(crate::webview_host::Surface::CanvasRenderer)),
            "canvas_renderer_prepared": self.workspaces.canvas_renderer_prepared,
            "canvas_renderer_busy": self.workspaces.canvas_renderer_lease.is_some(),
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
            "script_visuals":{"document_id":self.workspaces.editing_studio_ui.script_visuals.document.as_ref().map(|document| &document.document_id),"revision":self.workspaces.editing_studio_ui.script_visuals.document.as_ref().map(|document| document.revision),"dirty":self.workspaces.editing_studio_ui.script_visuals.dirty,"loading":self.workspaces.editing_studio_ui.script_visuals.loading,"placement_count":self.workspaces.editing_studio_ui.script_visuals.document.as_ref().map_or(0,|document|document.placements.len()),"transfer_receipt_count":self.workspaces.editing_studio_ui.script_visuals.transfer_receipts.len()},
            "timeline":{"composition_id":self.workspaces.editing_studio.composition.active.as_ref().map(|c| &c.composition_id),"revision":self.workspaces.editing_studio.composition.active.as_ref().map(|c| c.revision),"selected_clip_id":self.workspaces.editing_studio.composition.selected_clip_id,"playhead_us":self.workspaces.editing_studio.composition.playhead_us,"zoom":self.workspaces.editing_studio.timeline_zoom,"start_seconds":self.workspaces.editing_studio.timeline_start_seconds,"dirty":self.workspaces.editing_studio.composition.dirty,"saving":self.workspaces.editing_studio.composition.saving},"studio":{"project_id":self.workspaces.editing_studio.project_id,"view":if self.workspaces.editing_studio_ui.design_board_open {"design"} else {match self.workspaces.editing_studio_ui.view {EditingStudioView::MontageVideo=>"montage_video",EditingStudioView::FrameReview=>"frame",EditingStudioView::VideoReview=>"video",EditingStudioView::Timeline=>"timeline",EditingStudioView::TextAudioWorkshop=>"text_audio_workbench",EditingStudioView::AudioWorkshop=>"audio_workbench",EditingStudioView::ScriptVisuals=>"script_visuals"}},"main_view":match self.workspaces.editing_studio_ui.view {EditingStudioView::MontageVideo=>"montage_video",EditingStudioView::FrameReview=>"frame",EditingStudioView::VideoReview=>"video",EditingStudioView::Timeline=>"timeline",EditingStudioView::TextAudioWorkshop=>"text_audio_workbench",EditingStudioView::AudioWorkshop=>"audio_workbench",EditingStudioView::ScriptVisuals=>"script_visuals"},"design_board_open":self.workspaces.editing_studio_ui.design_board_open,"design_board_columns":self.workspaces.editing_studio_ui.design_board_columns.count(),"render_id":self.workspaces.editing_studio.render_id,"version_id":self.workspaces.editing_studio.version_id,"design_revision_id":self.workspaces.editing_studio.design.selected_revision_id,"board_revision":self.workspaces.editing_studio.design.board.as_ref().map(|board|board.revision),"approval_current":self.workspaces.editing_studio.design.board.as_ref().is_some_and(|board|board.approval_current),"gemini_voiceover":gemini_voiceover_runtime,"audio_tts_modal_open":self.workspaces.editing_studio_ui.audio_voice_generator.open && self.workspaces.editing_studio_ui.audio_voice_generator.provider == super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::EdgeTts,"audio_voice_generator_open":self.workspaces.editing_studio_ui.audio_voice_generator.open,"audio_voice_generator_provider":match self.workspaces.editing_studio_ui.audio_voice_generator.provider { super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::EdgeTts => "edge_tts", super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::Gemini => "gemini" },"audio_tts_status":match self.workspaces.editing_studio_ui.audio_tts_status {super::app_state::AudioTtsStatus::Idle => "idle",super::app_state::AudioTtsStatus::Preflight => "preflight",super::app_state::AudioTtsStatus::Generating => "generating",super::app_state::AudioTtsStatus::Ready => "ready",super::app_state::AudioTtsStatus::Error => "error"},"audio_tts_purpose":&self.workspaces.editing_studio_ui.audio_tts_purpose,"audio_tts_voice":&self.workspaces.editing_studio_ui.audio_tts_voice,"audio_tts_language":&self.workspaces.editing_studio_ui.audio_tts_language,"audio_tts_profile":&self.workspaces.editing_studio_ui.audio_tts_profile,"audio_tts_request_path":self.workspaces.editing_studio_ui.audio_tts_request_path.as_deref(),"audio_tts_request_id":self.workspaces.editing_studio_ui.audio_tts_request_id.as_deref(),"audio_tts_result_path":self.workspaces.editing_studio_ui.audio_tts_result_path.as_deref(),"audio_tts_result_request_id":self.workspaces.editing_studio_ui.audio_tts_result_request_id.as_deref(),"audio_tts_result_purpose":&self.workspaces.editing_studio_ui.audio_tts_result_purpose,"audio_tts_preview_completed":self.workspaces.editing_studio_ui.audio_tts_preview_completed,"audio_tts_result_approved":self.workspaces.editing_studio_ui.audio_tts_result_approved,"audio_tts_inserted_clip_id":self.workspaces.editing_studio_ui.audio_tts_inserted_clip_id.as_deref(),"audio_tts_notice":self.workspaces.editing_studio_ui.audio_tts_notice.as_deref(),"audio_tts_error":self.workspaces.editing_studio_ui.audio_tts_error.as_deref(),"render_status":render_status},
            "timeline_share_selection":timeline_share_selection_state(self)
        })
    }

    pub(super) fn poll_agent_runtime(&mut self, ctx: &egui::Context) {
        self.poll_pending_broll_assembly(ctx);
        let rect = ctx.content_rect();
        self.workspaces.panel.agents.viewport =
            [rect.width(), rect.height(), ctx.pixels_per_point()];
        ctx.request_repaint_after(Duration::from_millis(250));
        self.finish_agent_input();

        let now = Instant::now();
        let should_start = {
            let agents = &self.workspaces.panel.agents;
            agents.actor_shutdown_state == RuntimeActorShutdownState::Running
                && agents.actor.is_none()
                && agents.actor_retry_at.is_none_or(|retry_at| now >= retry_at)
        };
        if should_start {
            let agents = &mut self.workspaces.panel.agents;
            agents.actor_generation = next_agent_actor_generation(agents.actor_generation);
            match RuntimeActor::spawn(agents.actor_generation) {
                Ok(actor) => {
                    agents.actor = Some(actor);
                    agents.actor_retry_at = None;
                }
                Err(error) => {
                    agents.error = Some(error);
                    agents.actor_retry_at = Some(now + Duration::from_secs(1));
                }
            }
        }

        let shutdown_send = {
            let agents = &self.workspaces.panel.agents;
            if agents.actor_shutdown_state == RuntimeActorShutdownState::Requested
                && !agents.actor_shutdown_command_sent
            {
                agents.actor.as_ref().map(RuntimeActor::try_shutdown)
            } else {
                None
            }
        };
        match shutdown_send {
            Some(Ok(())) => {
                self.workspaces.panel.agents.actor_shutdown_command_sent = true;
            }
            Some(Err(std::sync::mpsc::TrySendError::Full(_))) => {
                ctx.request_repaint_after(Duration::from_millis(25));
            }
            Some(Err(std::sync::mpsc::TrySendError::Disconnected(_))) => {
                let agents = &mut self.workspaces.panel.agents;
                agents.actor_shutdown_state = RuntimeActorShutdownState::Failed(
                    "Le worker Agent s’est déconnecté avant de confirmer la fermeture SQLite. Consultez les journaux Desktop.".into(),
                );
                agents.actor = None;
                agents.actor_retry_at = None;
                ctx.request_repaint();
            }
            None => {}
        }

        let poll_due = self
            .workspaces
            .panel
            .agents
            .last_poll
            .is_none_or(|last| last.elapsed() >= Duration::from_millis(250));
        if poll_due
            && self.workspaces.panel.agents.actor_shutdown_state
                == RuntimeActorShutdownState::Running
        {
            let snapshot = self.agent_window_state();
            let agents = &mut self.workspaces.panel.agents;
            agents.last_poll = Some(now);
            if let Some(actor) = &agents.actor {
                let _ = actor.poll(
                    snapshot,
                    agents.blocks_agent_queue(),
                    agents.pending_completion.clone(),
                );
            }
        }

        if self.workspaces.panel.agents.actor_shutdown_state == RuntimeActorShutdownState::Running
            && let Some((generation, decision)) =
                self.workspaces.panel.agents.pending_actor_decision.take()
        {
            let agents = &mut self.workspaces.panel.agents;
            if is_current_agent_actor_generation(agents.actor_generation, generation) {
                if let Some(actor) = &agents.actor {
                    if let Err(decision) = actor.decide(decision) {
                        agents.pending_actor_decision = Some((generation, decision));
                    }
                }
            }
        }

        let mut replies = Vec::new();
        if let Some(actor) = &self.workspaces.panel.agents.actor {
            loop {
                match actor.try_recv() {
                    Ok(reply) => replies.push(reply),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                }
            }
        }
        let mut actor_disconnected = false;
        for reply in replies {
            match reply {
                RuntimeActorReply::Ready {
                    generation,
                    messages,
                    warning,
                } if is_current_agent_actor_generation(
                    self.workspaces.panel.agents.actor_generation,
                    generation,
                ) =>
                {
                    let agents = &mut self.workspaces.panel.agents;
                    agents.messages = messages;
                    agents.error = warning.or_else(|| agents.snapshot_warning.clone());
                }
                RuntimeActorReply::Request {
                    generation,
                    request,
                    expires_at_ms,
                } if is_current_agent_actor_generation(
                    self.workspaces.panel.agents.actor_generation,
                    generation,
                ) =>
                {
                    let event = agent_message_event(&request);
                    let remaining_timeout_ms = expires_at_ms.saturating_sub(now_ms());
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
                        self.handle_agent_command(&request, ctx, remaining_timeout_ms)
                    };
                    let decision = match outcome {
                        Ok(Some(value)) => UiDecision::Completed {
                            request_id: request.request_id.clone(),
                            outcome: Ok(value),
                            event,
                        },
                        Ok(None) => UiDecision::Deferred {
                            request_id: request.request_id.clone(),
                            blocks_queue: self.workspaces.panel.agents.blocks_agent_queue(),
                        },
                        Err(error) => UiDecision::Completed {
                            request_id: request.request_id.clone(),
                            outcome: Err(error),
                            event: None,
                        },
                    };
                    let agents = &mut self.workspaces.panel.agents;
                    if let Some(actor) = &agents.actor {
                        if let Err(decision) = actor.decide(decision) {
                            agents.pending_actor_decision = Some((generation, decision));
                        }
                    }
                    ctx.request_repaint();
                }
                RuntimeActorReply::Updated {
                    generation,
                    cursor,
                    messages,
                } if is_current_agent_actor_generation(
                    self.workspaces.panel.agents.actor_generation,
                    generation,
                ) =>
                {
                    let agents = &mut self.workspaces.panel.agents;
                    agents.cursor = agents.cursor.max(cursor);
                    if let Some(messages) = messages {
                        agents.messages = messages;
                    }
                    agents.error = agents.snapshot_warning.clone();
                }
                RuntimeActorReply::CompletionPersisted {
                    generation,
                    request_id,
                } if is_current_agent_actor_generation(
                    self.workspaces.panel.agents.actor_generation,
                    generation,
                ) =>
                {
                    self.workspaces
                        .panel
                        .agents
                        .acknowledge_completion(&request_id);
                }
                RuntimeActorReply::CompletionRetrying {
                    generation,
                    request_id,
                    error,
                } if generation == self.workspaces.panel.agents.actor_generation => {
                    self.workspaces.panel.agents.error = Some(format!(
                        "La commande {request_id} attend son enregistrement : {error}"
                    ));
                }
                RuntimeActorReply::Error { generation, error }
                    if is_current_agent_actor_generation(
                        self.workspaces.panel.agents.actor_generation,
                        generation,
                    ) =>
                {
                    self.workspaces.panel.agents.error = Some(error);
                }
                RuntimeActorReply::StartupFailed { generation, error }
                    if is_current_agent_actor_generation(
                        self.workspaces.panel.agents.actor_generation,
                        generation,
                    ) =>
                {
                    let agents = &mut self.workspaces.panel.agents;
                    if agents.actor_shutdown_state == RuntimeActorShutdownState::Requested {
                        agents.actor_shutdown_state =
                            RuntimeActorShutdownState::Failed(error.clone());
                        agents.actor_retry_at = None;
                    } else {
                        agents.error = Some(error);
                        agents.actor_retry_at = Some(Instant::now() + Duration::from_secs(1));
                    }
                    agents.actor = None;
                    actor_disconnected = true;
                }
                RuntimeActorReply::Stopped {
                    generation,
                    close_result,
                } if is_current_agent_actor_generation(
                    self.workspaces.panel.agents.actor_generation,
                    generation,
                ) =>
                {
                    let agents = &mut self.workspaces.panel.agents;
                    agents.actor = None;
                    agents.actor_retry_at = None;
                    agents.actor_shutdown_command_sent = false;
                    match close_result {
                        Ok(()) => {
                            agents.actor_shutdown_state = RuntimeActorShutdownState::Complete;
                            self.request_application_close(ctx, false);
                        }
                        Err(error) => {
                            agents.actor_shutdown_state =
                                RuntimeActorShutdownState::Failed(error.clone());
                            agents.error = Some(format!(
                                "La session SQLite Agent n’a pas été fermée : {error}"
                            ));
                            ctx.request_repaint();
                        }
                    }
                }
                _ => {}
            }
        }

        if actor_disconnected {
            return;
        }
        let agents = &mut self.workspaces.panel.agents;
        if agents.actor.as_ref().is_some_and(|actor| {
            actor
                .try_recv()
                .is_err_and(|error| error == std::sync::mpsc::TryRecvError::Disconnected)
        }) {
            agents.actor = None;
            if agents.actor_shutdown_state == RuntimeActorShutdownState::Requested {
                agents.actor_shutdown_state = RuntimeActorShutdownState::Failed(
                    "Le worker Agent s’est arrêté sans confirmer la fermeture SQLite.".into(),
                );
                agents.actor_retry_at = None;
                ctx.request_repaint();
            } else {
                agents.actor_retry_at = Some(Instant::now() + Duration::from_secs(1));
            }
        }
        self.show_agent_runtime_shutdown_error(ctx);
    }

    fn poll_pending_broll_assembly(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.workspaces.pending_broll_assembly.as_ref() else {
            return;
        };
        if Instant::now() >= pending.deadline {
            if let Some(pending) = self.workspaces.pending_broll_assembly.take() {
                self.workspaces.panel.agents.queue_completion(
                    pending.request,
                    Err("L’assemblage B-roll a dépassé son délai; aucun changement de Composition n’a été appliqué.".into()),
                );
            }
            ctx.request_repaint();
            return;
        }
        let received = match pending.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(
                "Le worker d’assemblage B-roll s’est arrêté sans résultat.".into(),
            )),
        };
        let Some(received) = received else {
            ctx.request_repaint_after(Duration::from_millis(120));
            return;
        };
        let Some(pending) = self.workspaces.pending_broll_assembly.take() else {
            return;
        };
        let outcome = received.and_then(|prepared| {
            let editor = &mut self.workspaces.editing_studio.composition;
            if self.shell.project_id != prepared.project_id
                || self.workspaces.editing_studio.project_id != prepared.project_id
                || editor
                    .active
                    .as_ref()
                    .is_none_or(|composition| {
                        composition.composition_id != prepared.composition_id
                            || composition.project_id != prepared.project_id
                    })
            {
                prepared.discard_uncommitted_copies();
                return Err("Le projet ou la Composition active a changé; l’assemblage B-roll est annulé.".into());
            }
            editor
                .apply_broll_assembly(prepared, pending.scaling_mode)
                .map(|receipt| json!(receipt))
        });
        self.workspaces
            .panel
            .agents
            .queue_completion(pending.request, outcome);
        ctx.request_repaint();
    }

    fn show_agent_runtime_shutdown_error(&mut self, ctx: &egui::Context) {
        let RuntimeActorShutdownState::Failed(error) =
            &self.workspaces.panel.agents.actor_shutdown_state
        else {
            return;
        };
        let error = error.clone();
        let mut keep_open = false;
        let mut close_anyway = false;
        egui::Window::new("Fermeture du runtime Agent")
            .id(egui::Id::new("agent-runtime-shutdown-error"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.heading("La session Agent n’a pas été fermée correctement");
                ui.label("La cause est conservée ci-dessous. Vous pouvez rester dans l’application ou poursuivre la fermeture.");
                ui.add_space(6.0);
                ui.label(error);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    keep_open = ui.button("Rester dans l’application").clicked();
                    close_anyway = ui.button("Fermer quand même").clicked();
                });
            });
        let agents = &mut self.workspaces.panel.agents;
        if keep_open {
            agents.actor_shutdown_state.stay_open();
            agents.actor_shutdown_command_sent = false;
            agents.actor_retry_at = None;
            ctx.request_repaint();
        } else if close_anyway {
            agents.actor_shutdown_state.close_anyway();
            self.request_application_close(ctx, false);
        }
    }

    fn handle_agent_command(
        &mut self,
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
                    "text" | "text_audio" | "text_audio_workbench" => {
                        EditingStudioView::TextAudioWorkshop
                    }
                    "audio" | "audio_workbench" | "audio_workshop" => {
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts" | "audio_tts_modal" => {
                        self.workspaces.editing_studio_ui.text_audio_compact_panel =
                            Some(super::app_state::TextAudioCompactPanel::Script);
                        super::editing_studio_audio_ui::open_tts_generation_modal(
                            ctx,
                            &mut self.workspaces.editing_studio_ui,
                        );
                        if self
                            .workspaces
                            .editing_studio_ui
                            .audio_tts_purpose
                            .is_empty()
                        {
                            self.workspaces.editing_studio_ui.audio_tts_purpose =
                                "audition".to_owned();
                        }
                        if self.workspaces.editing_studio_ui.audio_tts_voice.is_empty() {
                            self.workspaces.editing_studio_ui.audio_tts_voice = "female".to_owned();
                            self.workspaces.editing_studio_ui.audio_tts_language = "fr".to_owned();
                            self.workspaces.editing_studio_ui.audio_tts_profile =
                                "natural".to_owned();
                        }
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_generate" => {
                        self.workspaces.editing_studio_ui.text_audio_compact_panel =
                            Some(super::app_state::TextAudioCompactPanel::Script);
                        super::editing_studio_audio_ui::open_tts_generation_modal(
                            ctx,
                            &mut self.workspaces.editing_studio_ui,
                        );
                        if self
                            .workspaces
                            .editing_studio_ui
                            .audio_tts_purpose
                            .is_empty()
                        {
                            self.workspaces.editing_studio_ui.audio_tts_purpose =
                                "audition".to_owned();
                        }
                        if self.workspaces.editing_studio_ui.audio_tts_voice.is_empty() {
                            self.workspaces.editing_studio_ui.audio_tts_voice = "female".to_owned();
                            self.workspaces.editing_studio_ui.audio_tts_language = "fr".to_owned();
                            self.workspaces.editing_studio_ui.audio_tts_profile =
                                "natural".to_owned();
                        }
                        if self
                            .workspaces
                            .editing_studio_ui
                            .audio_tts_text
                            .trim()
                            .is_empty()
                        {
                            self.workspaces.editing_studio_ui.audio_tts_text =
                                "Bonjour, ceci est une audition. Elle sert à vérifier le timbre et la diction de la voix avant la narration complète.".to_owned();
                        }
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor.audio_tts_purpose = "audition".to_owned();
                        editor.audio_tts_project_id = project.project_id.clone();
                        editor.audio_tts_request_text = editor.resolved_audio_tts_test_excerpt();
                        editor.audio_tts_result_purpose = "audition".to_owned();
                        if let Err(error) = editor.audio_tts_preview_player.close() {
                            editor.audio_tts_preview_error = Some(error);
                        }
                        editor.audio_tts_preview_receiver = None;
                        editor.audio_tts_preview_loading = false;
                        editor.audio_tts_request_path = None;
                        editor.audio_tts_request_id = None;
                        editor.audio_tts_request_sha256.clear();
                        editor.audio_tts_status = super::app_state::AudioTtsStatus::Preflight;
                        editor.audio_tts_error = None;
                        editor.audio_tts_notice = None;
                        editor.audio_tts_result_path = None;
                        editor.audio_tts_result_duration_us = None;
                        editor.audio_tts_result_text = None;
                        editor.audio_tts_result_request_id = None;
                        editor.audio_tts_result_approved = false;
                        editor.audio_tts_inserted_clip_id = None;
                        editor.audio_tts_preview_source_path = None;
                        editor.audio_tts_preview_started = false;
                        // Un nouveau résultat n'a pas encore été écouté : le contrôle
                        // de validation ne doit pas apparaître armé.
                        editor.audio_tts_preview_completed = false;
                        editor.audio_tts_prepare_requested = true;
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_approve" => {
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor.audio_tts_approve_requested = true;
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_insert" => {
                        self.workspaces.editing_studio_ui.audio_tts_insert_requested = true;
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_close" => {
                        super::editing_studio_audio_ui::close_audio_voice_generator(
                            &mut self.workspaces.editing_studio_ui,
                        );
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_undo" => {
                        self.workspaces.editing_studio.composition.undo();
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_redo" => {
                        self.workspaces.editing_studio.composition.redo();
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_size_full" => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                            1920.0, 1028.0,
                        )));
                        EditingStudioView::AudioWorkshop
                    }
                    "audio_tts_size_compact" => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                            980.0, 780.0,
                        )));
                        EditingStudioView::AudioWorkshop
                    }
                    voice_view if voice_view.starts_with("audio_tts_voice:") => {
                        let voice_name = voice_view.strip_prefix("audio_tts_voice:").unwrap_or("");
                        if crate::editing_studio::is_forbidden_voice(voice_name, "") {
                            return Err("Cette voix est interdite dans Track Content.".into());
                        }
                        let editor = &mut self.workspaces.editing_studio_ui;
                        if editor.audio_tts_voice != voice_name {
                            if matches!(
                                editor.audio_tts_status,
                                super::app_state::AudioTtsStatus::Preflight
                                    | super::app_state::AudioTtsStatus::Generating
                            ) {
                                return Err(
                                    "Une demande TTS est en cours; attends sa fin avant de changer de voix.".into(),
                                );
                            }
                            let had_result = editor.audio_tts_status
                                == super::app_state::AudioTtsStatus::Ready
                                || editor.audio_tts_result_path.is_some();
                            editor.audio_tts_voice = voice_name.to_owned();
                            if had_result {
                                super::editing_studio_audio_ui::invalidate_tts_result(editor, true);
                            }
                        }
                        self.workspaces.editing_studio_ui.text_audio_compact_panel =
                            Some(super::app_state::TextAudioCompactPanel::Script);
                        super::editing_studio_audio_ui::open_tts_generation_modal(
                            ctx,
                            &mut self.workspaces.editing_studio_ui,
                        );
                        EditingStudioView::AudioWorkshop
                    }
                    "script_visuals" => EditingStudioView::ScriptVisuals,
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
            Command::CanvasRendererAcquire {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                #[cfg(not(windows))]
                return Err(
                    "CanvasRenderer natif est actuellement disponible uniquement sous Windows."
                        .into(),
                );
                #[cfg(windows)]
                {
                    if self.workspaces.pending_canvas_renderer_command.is_some() {
                        return Err(
                            "Une commande CanvasRenderer attend l’accusé du moteur CEF.".into()
                        );
                    }
                    if self.shell.project_id != *project_id {
                        return Err("La fenêtre Desktop n’affiche pas le projet demandé pour CanvasRenderer.".into());
                    }
                    let now = Instant::now();
                    if take_expired_canvas_renderer_lease(
                        &mut self.workspaces.canvas_renderer_lease,
                        now,
                    ) {
                        self.workspaces.canvas_renderer_prepared = false;
                        self.workspaces
                            .webview_host
                            .close_cef(crate::webview_host::Surface::CanvasRenderer);
                    }
                    let pending_studio_work = self.workspaces.pending_studio_preview.is_some()
                        || self
                            .workspaces
                            .editing_studio
                            .composition_render
                            .has_pending_full_render();
                    let active_studio_run_id = self
                        .workspaces
                        .editing_studio
                        .composition_render
                        .status_for_project(project_id)
                        .filter(|status| status.running)
                        .map(|status| status.run_id.as_str());
                    let studio_work_running =
                        self.workspaces.editing_studio.composition_render.running();
                    let owns_active_studio_run =
                        active_studio_run_id == Some(owner_run_id.as_str());
                    if (pending_studio_work || studio_work_running) && !owns_active_studio_run {
                        return Err(
                            "CanvasRenderer est occupé par un rendu Studio en attente ou en cours."
                                .into(),
                        );
                    }
                    if self
                        .workspaces
                        .canvas_renderer_quarantined_run_id
                        .as_deref()
                        == Some(owner_run_id.as_str())
                    {
                        return Err("Cette exécution Studio a mis CanvasRenderer en quarantaine; relance un nouveau rendu.".into());
                    }
                    acquire_canvas_renderer_lease(
                        &mut self.workspaces.canvas_renderer_lease,
                        project_id,
                        lease_id,
                        Some(owner_run_id.as_str()),
                        now,
                    )?;
                    self.workspaces.canvas_renderer_prepare_error = None;
                    "acquired"
                }
            }
            Command::CanvasRendererRelease {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                if self.workspaces.pending_canvas_renderer_command.is_some() {
                    return Err("Une commande CanvasRenderer attend l’accusé du moteur CEF.".into());
                }
                let lease_authorization = self
                    .workspaces
                    .canvas_renderer_lease
                    .as_ref()
                    .filter(|active| {
                        active.project_id == *project_id
                            && active.lease_id == *lease_id
                            && active.owner_run_id.as_deref() == Some(owner_run_id.as_str())
                    })
                    .and_then(|active| active.authorized_url.clone());
                if lease_authorization.is_some() {
                    #[cfg(not(windows))]
                    return Err(
                        "CanvasRenderer natif est actuellement disponible uniquement sous Windows."
                            .into(),
                    );
                    #[cfg(windows)]
                    {
                        self.workspaces
                            .webview_host
                            .set_offscreen_renderer_authorization(
                                crate::webview_host::Surface::CanvasRenderer,
                                &request.request_id,
                                lease_id,
                                owner_run_id,
                                None,
                            )?;
                        self.workspaces.pending_canvas_renderer_command =
                            Some(PendingCanvasRendererCommand {
                                request: request.clone(),
                                deadline: Instant::now()
                                    + Duration::from_millis(remaining_timeout_ms.max(1) as u64),
                                project_id: project_id.clone(),
                                lease_id: lease_id.clone(),
                                owner_run_id: owner_run_id.clone(),
                                kind: PendingCanvasRendererCommandKind::Release,
                            });
                        ctx.request_repaint_after(Duration::from_millis(50));
                        return Ok(None);
                    }
                }
                if release_canvas_renderer_lease(
                    &mut self.workspaces.canvas_renderer_lease,
                    project_id,
                    lease_id,
                    Some(owner_run_id.as_str()),
                )? {
                    "released"
                } else {
                    "already_released"
                }
            }
            Command::CanvasRendererAuthorize {
                project_id,
                lease_id,
                owner_run_id,
                url,
            } => {
                if self.shell.project_id != *project_id {
                    return Err(
                        "La fenêtre Desktop n’affiche pas le projet demandé pour CanvasRenderer."
                            .into(),
                    );
                }
                let claims = crate::offscreen_renderer_contract::
                    validate_offscreen_renderer_url_for_project(url, project_id)?;
                if claims.run_id != *owner_run_id {
                    return Err(
                        "L’URL CanvasRenderer ne correspond pas au run propriétaire du bail."
                            .into(),
                    );
                }
                let lease_matches =
                    self.workspaces
                        .canvas_renderer_lease
                        .as_ref()
                        .is_some_and(|active| {
                            active.project_id == *project_id
                                && active.lease_id == *lease_id
                                && active.owner_run_id.as_deref() == Some(owner_run_id.as_str())
                        });
                if !lease_matches {
                    return Err(
                        "Le bail CanvasRenderer ne correspond pas à cette autorisation.".into(),
                    );
                }
                if self.workspaces.pending_canvas_renderer_command.is_some() {
                    return Err("Une commande CanvasRenderer attend l’accusé du moteur CEF.".into());
                }
                match &claims.route {
                    crate::offscreen_renderer_contract::OffscreenRendererRoute::StudioPreview {
                        composition_id,
                        revision,
                    } => {
                        let active_studio_run = self
                            .workspaces
                            .editing_studio
                            .composition_render
                            .status_for_project(project_id)
                            .is_some_and(|status| status.running && status.run_id == *owner_run_id);
                        let active_composition = self
                            .workspaces
                            .editing_studio
                            .composition
                            .active
                            .as_ref()
                            .is_some_and(|composition| {
                                composition.project_id == *project_id
                                    && composition.composition_id == *composition_id
                                    && composition.revision == *revision
                            });
                        if !active_studio_run || !active_composition {
                            return Err("La route Studio de CanvasRenderer ne correspond pas au rendu actif.".into());
                        }
                    }
                    crate::offscreen_renderer_contract::OffscreenRendererRoute::CanvasRender {
                        ..
                    } => {
                        if self.workspaces.pending_studio_preview.is_some()
                            || self.workspaces.editing_studio.composition_render.running()
                        {
                            return Err(
                                "Le rendu Canvas externe est interdit pendant un rendu Studio."
                                    .into(),
                            );
                        }
                    }
                }
                #[cfg(not(windows))]
                return Err(
                    "CanvasRenderer natif est actuellement disponible uniquement sous Windows."
                        .into(),
                );
                #[cfg(windows)]
                {
                    self.workspaces
                        .webview_host
                        .set_offscreen_renderer_authorization(
                            crate::webview_host::Surface::CanvasRenderer,
                            &request.request_id,
                            lease_id,
                            owner_run_id,
                            Some(url.clone()),
                        )?;
                    self.workspaces.pending_canvas_renderer_command =
                        Some(PendingCanvasRendererCommand {
                            request: request.clone(),
                            deadline: Instant::now()
                                + Duration::from_millis(remaining_timeout_ms.max(1) as u64),
                            project_id: project_id.clone(),
                            lease_id: lease_id.clone(),
                            owner_run_id: owner_run_id.clone(),
                            kind: PendingCanvasRendererCommandKind::Authorize { url: url.clone() },
                        });
                    ctx.request_repaint_after(Duration::from_millis(50));
                    return Ok(None);
                }
            }
            Command::CanvasRendererQuarantine {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                #[cfg(not(windows))]
                return Err(
                    "CanvasRenderer natif est actuellement disponible uniquement sous Windows."
                        .into(),
                );
                #[cfg(windows)]
                {
                    if self.workspaces.pending_canvas_renderer_command.is_some() {
                        return Err(
                            "Une commande CanvasRenderer attend l’accusé du moteur CEF.".into()
                        );
                    }
                    let active_studio_run = self
                        .workspaces
                        .editing_studio
                        .composition_render
                        .status_for_project(project_id)
                        .filter(|status| status.running && status.run_id == *owner_run_id)
                        .map(|status| status.run_id.clone());
                    if !release_canvas_renderer_lease(
                        &mut self.workspaces.canvas_renderer_lease,
                        project_id,
                        lease_id,
                        Some(owner_run_id.as_str()),
                    )? {
                        return Err(
                            "Le bail CanvasRenderer a expiré avant la mise en quarantaine.".into(),
                        );
                    }
                    self.workspaces.canvas_renderer_prepared = false;
                    self.workspaces.canvas_renderer_prepare_error = Some(
                    "CanvasRenderer a été mis en quarantaine après un échec de remise au repos.".into(),
                );
                    self.workspaces
                        .webview_host
                        .close_cef(crate::webview_host::Surface::CanvasRenderer);
                    if let Some(run_id) = active_studio_run {
                        self.workspaces.canvas_renderer_quarantined_run_id = Some(run_id);
                        self.workspaces.editing_studio.cancel_composition_render();
                    }
                    "quarantined"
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
                if self.workspaces.canvas_renderer_lease.is_some() {
                    return Err(
                        "CanvasRenderer est réservé à un autre rendu; réessaie après sa fin."
                            .into(),
                    );
                }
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
                if self
                    .workspaces
                    .editing_studio_ui
                    .creative_proposal_preview
                    .take()
                    .is_some()
                {
                    workspace.composition.proposal_preview_read_only = false;
                    workspace.is_playing = false;
                }
                super::editing_studio_rush_ui::seek(workspace, *start_us as f64 / 1_000_000.0);
                self.workspaces.editing_studio_ui.view = EditingStudioView::TextAudioWorkshop;
                self.workspaces.editing_studio_ui.design_board_open = false;
                self.workspaces.editing_studio_ui.creative_proposal_load_rx = None;
                self.workspaces.editing_studio_ui.creative_proposal_loading = false;
                self.workspaces.editing_studio_ui.creative_proposal_loaded = false;
                self.workspaces
                    .editing_studio_ui
                    .creative_proposal_load_attempted = false;
                self.workspaces.editing_studio.set_design_board_mode(false);
                self.workspaces.editing_studio.set_design_center_mode(false);
                self.workspaces.pending_studio_preview = Some(PendingStudioPreview {
                    request: request.clone(),
                    deadline: Instant::now()
                        + Duration::from_millis(remaining_timeout_ms.max(0) as u64),
                });
                if studio_render_mode_from_environment() == StudioRenderMode::ToolsIframe {
                    self.workspaces.wait_for_tools_render_frame = true;
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Tools));
                }
                ctx.request_repaint();
                return Ok(None);
            }
            Command::StudioProposalPreview {
                project_id,
                composition_id,
                set_id,
                proposal_id,
                expected_revision,
                start_us,
                end_us: _,
                frame_times_us: _,
            } => {
                if self.workspaces.canvas_renderer_lease.is_some() {
                    return Err(
                        "CanvasRenderer est réservé à un autre rendu; réessaie après sa fin."
                            .into(),
                    );
                }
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
                let store = StudioStore::open()?;
                let Some(set) = store.active_proposal_set(project_id, composition_id)? else {
                    return Err("Aucun lot de propositions actif pour cette composition.".into());
                };
                if set.set_id != *set_id {
                    return Err("Ce lot n’est plus le lot actif de la composition.".into());
                }
                if set.proposal(proposal_id).is_none() {
                    return Err(format!(
                        "La proposition « {proposal_id} » n’existe pas dans ce lot."
                    ));
                }
                if self
                    .workspaces
                    .editing_studio_ui
                    .creative_proposal_preview
                    .take()
                    .is_some()
                {
                    workspace.composition.proposal_preview_read_only = false;
                    workspace.is_playing = false;
                }
                super::editing_studio_rush_ui::seek(workspace, *start_us as f64 / 1_000_000.0);
                self.workspaces.editing_studio_ui.view = EditingStudioView::TextAudioWorkshop;
                self.workspaces.editing_studio_ui.design_board_open = false;
                self.workspaces.editing_studio_ui.creative_proposal_load_rx = None;
                self.workspaces.editing_studio_ui.creative_proposal_loading = false;
                self.workspaces.editing_studio_ui.creative_proposal_loaded = false;
                self.workspaces
                    .editing_studio_ui
                    .creative_proposal_load_attempted = false;
                self.workspaces.editing_studio.set_design_board_mode(false);
                self.workspaces.editing_studio.set_design_center_mode(false);
                self.workspaces.pending_studio_preview = Some(PendingStudioPreview {
                    request: request.clone(),
                    deadline: Instant::now()
                        + Duration::from_millis(remaining_timeout_ms.max(0) as u64),
                });
                if studio_render_mode_from_environment() == StudioRenderMode::ToolsIframe {
                    self.workspaces.wait_for_tools_render_frame = true;
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Tools));
                }
                ctx.request_repaint();
                return Ok(None);
            }
            Command::StudioAssembleBroll {
                project_id,
                composition_id,
                target_track_id,
                source_media_paths,
                start_us,
                duration_us,
                strategy,
                scaling_mode,
                under_supply,
            } => {
                if self.workspaces.pending_broll_assembly.is_some() {
                    return Err("Un assemblage B-roll Agent est déjà en cours.".into());
                }
                if self.shell.project_id != *project_id
                    || self.workspaces.editing_studio.project_id != *project_id
                {
                    return Err("Ouvre d’abord le projet exact dans le Studio avant d’assembler ses B-rolls.".into());
                }
                let editor = &mut self.workspaces.editing_studio.composition;
                if editor
                    .active
                    .as_ref()
                    .is_none_or(|composition| composition.composition_id != *composition_id)
                    && !editor.select_composition(composition_id)
                {
                    return Err("Composition indisponible ou modifications locales en cours; attends son chargement puis réessaie.".into());
                }
                let composition = editor
                    .active
                    .as_ref()
                    .filter(|composition| {
                        composition.composition_id == *composition_id
                            && composition.project_id == *project_id
                    })
                    .cloned()
                    .ok_or("La Composition exacte n’est pas encore chargée.")?;
                let edit_revision = editor.edit_revision();
                let start_us = if *start_us < 0 {
                    editor.playhead_us
                } else {
                    *start_us
                };
                let fill_selection = editor.work_area.as_ref().and_then(|area| area.bounds());
                let options = BrollPlanOptions {
                    target_track_id: target_track_id.clone(),
                    start_us,
                    duration_us: *duration_us,
                    strategy: strategy.clone(),
                    under_supply: *under_supply,
                    fill_selection,
                };
                let source_paths = source_media_paths
                    .iter()
                    .map(std::path::PathBuf::from)
                    .collect::<Vec<_>>();
                let worker_project_id = project_id.clone();
                let worker_composition = composition.clone();
                let worker_options = options.clone();
                let (sender, receiver) = std::sync::mpsc::channel();
                let worker_ctx = ctx.clone();
                let worker = std::thread::Builder::new()
                    .name("studio-agent-broll-assembly".into())
                    .spawn(move || {
                        let result = (|| {
                            let (sources, mut warnings) = discover_broll_sources(
                                &worker_project_id,
                                &worker_composition,
                                &source_paths,
                            )?;
                            let range = if worker_options.strategy
                                == BrollPacingStrategy::FillSelection
                            {
                                worker_options.fill_selection
                            } else {
                                Some((
                                    worker_options.start_us,
                                    worker_options.start_us.saturating_add(worker_options.duration_us),
                                ))
                            };
                            let pause_ends = if matches!(
                                &worker_options.strategy,
                                BrollPacingStrategy::VoiceSync
                            ) {
                                if let Some((start, end)) = range {
                                    match detect_voice_pause_ends(&worker_composition, start, end) {
                                        Ok(pauses) => pauses,
                                        Err(error) => {
                                            warnings.push(format!("Analyse voix indisponible : {error}"));
                                            Vec::new()
                                        }
                                    }
                                } else {
                                    Vec::new()
                                }
                            } else {
                                Vec::new()
                            };
                            prepare_broll_assembly(
                                &worker_project_id,
                                &worker_composition,
                                edit_revision,
                                sources,
                                worker_options,
                                &pause_ends,
                                warnings,
                            )
                        })();
                        match sender.send(result) {
                            Ok(()) => {}
                            Err(std::sync::mpsc::SendError(Ok(prepared))) => {
                                prepared.discard_uncommitted_copies();
                            }
                            Err(std::sync::mpsc::SendError(Err(_))) => {}
                        }
                        worker_ctx.request_repaint();
                    })
                    .map_err(|error| format!("Impossible de démarrer l’assemblage B-roll : {error}"))?;
                let _ = worker;
                self.workspaces.pending_broll_assembly = Some(PendingBrollAssembly {
                    request: request.clone(),
                    deadline: Instant::now()
                        + Duration::from_millis(remaining_timeout_ms.max(0) as u64),
                    receiver,
                    scaling_mode: *scaling_mode,
                });
                ctx.request_repaint_after(Duration::from_millis(120));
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
                    if !c.clip_exists(id) {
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
                        *value
                            / workspace
                                .timeline_zoom
                                .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM),
                        duration,
                    );
                }
                if let Some(start) = start_seconds {
                    let span = duration
                        / workspace
                            .timeline_zoom
                            .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM)
                            as f64;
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
                self.workspaces.editing_studio_ui.creative_proposal_load_rx = None;
                self.workspaces.editing_studio_ui.creative_proposal_loading = false;
                self.workspaces.editing_studio_ui.creative_proposal_loaded = false;
                self.workspaces
                    .editing_studio_ui
                    .creative_proposal_load_attempted = false;
                if let Some(error) = &self.shell.error {
                    return Err(error.clone());
                }
                "deferred"
            }
            Command::Message {
                text, reveal: _, ..
            } => {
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

    #[cfg(windows)]
    pub(super) fn poll_canvas_renderer_command(&mut self, ctx: &egui::Context) {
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
                    PendingCanvasRendererCommandKind::Release => {
                        release_canvas_renderer_lease(
                            &mut self.workspaces.canvas_renderer_lease,
                            &pending.project_id,
                            &pending.lease_id,
                            Some(&pending.owner_run_id),
                        )
                        .map(|released| {
                            json!({"disposition":if released {"released"} else {"already_released"}})
                        })
                    }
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
        if expired {
            if let Some(pending) = self.workspaces.pending_canvas_renderer_command.take() {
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

    pub(super) fn advance_studio_render(&mut self, ctx: &egui::Context) {
        let mode = studio_render_mode_from_environment();
        let cef_osr_mode = mode == StudioRenderMode::CefOsr;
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

        let queued_full_render = self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render();
        let has_pending_preview = self.workspaces.pending_studio_preview.is_some();
        let render_requested = queued_full_render || has_pending_preview;

        match legacy_render_gate(
            cef_osr_mode,
            render_requested,
            self.workspaces.wait_for_tools_render_frame,
            self.tools_surface_active(),
            self.workspaces.pending_screen_after_tools.is_some(),
        ) {
            LegacyRenderGate::NotNeeded | LegacyRenderGate::Ready => {}
            LegacyRenderGate::WaitForTransition => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            LegacyRenderGate::WaitForFrame => {
                self.workspaces.wait_for_tools_render_frame = false;
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            LegacyRenderGate::Abort => {
                self.workspaces.wait_for_tools_render_frame = false;
                self.cancel_deferred_studio_render(
                    "La surface Outils web n’a pas pu être activée; le rendu est annulé.".into(),
                    ctx,
                );
                return;
            }
        }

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
        } else if queued_full_render {
            match self
                .workspaces
                .editing_studio
                .start_queued_composition_render()
            {
                Ok(true) if mode == StudioRenderMode::ToolsIframe => {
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
                            Some((self.shell.project_id.clone(), composition_id, run_id));
                    }
                }
                Ok(true) => {}
                Ok(false) => {}
                Err(_) => {
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
                }
            }
        }

        self.workspaces.editing_studio.poll_composition_render(ctx);

        let pending_return = self.workspaces.pending_studio_return_after_render.clone();
        let completed_return =
            pending_return
                .as_ref()
                .is_some_and(|(project_id, composition_id, run_id)| {
                    legacy_render_should_return_to_studio(
                        cef_osr_mode,
                        true,
                        self.shell.project_id == *project_id,
                        active_composition_id.as_deref() == Some(composition_id.as_str()),
                        self.tools_surface_active(),
                        self.workspaces.editing_studio.composition_render.running(),
                        self.workspaces
                            .editing_studio
                            .composition_render
                            .status
                            .as_ref()
                            .is_some_and(|status| status.run_id == *run_id),
                    )
                });
        if completed_return {
            self.workspaces.pending_studio_return_after_render = None;
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
        }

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

    pub(super) fn prepare_studio_render_surface(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) {
        let mode = studio_render_mode_from_environment();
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
        let studio_renderer_needed = mode == StudioRenderMode::CefOsr
            && (pending_preview || pending_full_render || render_running);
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

        if should_prepare_legacy_tools(
            mode == StudioRenderMode::CefOsr,
            pending_full_render,
            self.shell.screen == Screen::EditingStudio,
            self.workspaces.pending_screen_after_tools.is_some(),
            self.tools_surface_active(),
        ) {
            self.workspaces.wait_for_tools_render_frame = true;
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Tools));
            ctx.request_repaint();
        }
        let _ = frame;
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
                if studio_render_mode_from_environment() == StudioRenderMode::ToolsIframe {
                    self.workspaces.pending_studio_return_after_render =
                        Some((project_id.clone(), composition_id.clone(), run_id.clone()));
                }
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
                if studio_render_mode_from_environment() == StudioRenderMode::ToolsIframe {
                    self.workspaces.pending_studio_return_after_render =
                        Some((project_id.clone(), composition_id.clone(), run_id.clone()));
                }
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

    pub(super) fn cancel_deferred_studio_render(&mut self, error: String, ctx: &egui::Context) {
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
        self.workspaces.wait_for_tools_render_frame = false;
        self.workspaces.pending_studio_return_after_render = None;
        if studio_render_mode_from_environment() == StudioRenderMode::ToolsIframe
            && self.tools_surface_active()
        {
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
        }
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
            self.workspaces.wait_for_tools_render_frame = false;
            if studio_render_mode_from_environment() == StudioRenderMode::ToolsIframe
                && self.tools_surface_active()
            {
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            }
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
        ctx.request_repaint();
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

fn gemini_voiceover_runtime_state(
    state: &super::editing_studio_ui::gemini_voiceover_bridge::GeminiVoiceoverBridgeState,
) -> Value {
    use super::editing_studio_ui::gemini_voiceover_bridge::{
        GeminiVoiceoverBridgePhase, GeminiVoiceoverPurpose, GeminiVoiceoverStatus,
    };

    json!({
        "status": match state.status {
            GeminiVoiceoverStatus::Idle => "idle",
            GeminiVoiceoverStatus::Planning => "planning",
            GeminiVoiceoverStatus::DryRun => "dry_run",
            GeminiVoiceoverStatus::Generating => "generating",
            GeminiVoiceoverStatus::ReadyToInsert => "ready_to_insert",
            GeminiVoiceoverStatus::Importing => "importing",
            GeminiVoiceoverStatus::Completed => "completed",
            GeminiVoiceoverStatus::Error => "error",
        },
        "phase": match state.phase {
            GeminiVoiceoverBridgePhase::Idle => "idle",
            GeminiVoiceoverBridgePhase::PreparingInput => "preparing_input",
            GeminiVoiceoverBridgePhase::AwaitingDryRunPlan => "awaiting_dry_run_plan",
            GeminiVoiceoverBridgePhase::AwaitingDryRunRun => "awaiting_dry_run_run",
            GeminiVoiceoverBridgePhase::ShowingDryRun => "showing_dry_run",
            GeminiVoiceoverBridgePhase::AwaitingGenerationPlan => "awaiting_generation_plan",
            GeminiVoiceoverBridgePhase::AwaitingGenerationRun => "awaiting_generation_run",
            GeminiVoiceoverBridgePhase::VerifyingOutput => "verifying_output",
            GeminiVoiceoverBridgePhase::VerifyingInsert => "verifying_insert",
            GeminiVoiceoverBridgePhase::AwaitingImport => "awaiting_import",
        },
        "purpose": state.purpose.map(|purpose| match purpose {
            GeminiVoiceoverPurpose::Test => "test",
            GeminiVoiceoverPurpose::Narration => "narration",
        }),
        "result_purpose": state.result_purpose.map(|purpose| match purpose {
            GeminiVoiceoverPurpose::Test => "test",
            GeminiVoiceoverPurpose::Narration => "narration",
        }),
        "project_id": &state.project_id,
        "composition_id": &state.composition_id,
        "request_id": &state.request_id,
        "run_id": &state.run_id,
        "test_result_ready": state.test_result.is_some(),
        "narration_result_ready": state.narration_result.is_some(),
        "result_ready": state.result_path.is_some(),
        "result_approved": state.approved_result_purpose.is_some()
            && state.approved_result_purpose == state.result_purpose
            && state.approved_result_signature == state.result_signature,
        "notice": state.notice.as_deref(),
        "error": state.error.as_deref(),
    })
}

#[cfg(test)]
mod tests {
    use super::PendingStudioPreview;
    use super::{
        LegacyRenderGate, Screen, StudioRenderMode, acquire_canvas_renderer_lease,
        authorize_canvas_renderer_lease, canvas_renderer_needed, is_current_agent_actor_generation,
        gemini_voiceover_runtime_state, legacy_render_gate, legacy_render_should_return_to_studio,
        next_agent_actor_generation, panel_is_visible, release_canvas_renderer_lease,
        should_prepare_legacy_tools, studio_render_mode, take_expired_canvas_renderer_lease,
        take_expired_pending_studio_preview,
    };
    use crate::agent_runtime::contract::{Command, Request};
    use crate::app::editing_studio_ui::gemini_voiceover_bridge::{
        GeminiVoiceoverBridgePhase, GeminiVoiceoverBridgeState, GeminiVoiceoverPurpose,
        GeminiVoiceoverStatus,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn gemini_runtime_state_exposes_progress_without_serializing_narration() {
        let mut state = GeminiVoiceoverBridgeState::default();
        state.status = GeminiVoiceoverStatus::Generating;
        state.phase = GeminiVoiceoverBridgePhase::AwaitingGenerationRun;
        state.purpose = Some(GeminiVoiceoverPurpose::Narration);
        state.request_id = "request-123".to_owned();
        state.text = "private narration text".to_owned();

        let runtime = gemini_voiceover_runtime_state(&state);

        assert_eq!(runtime["status"], "generating");
        assert_eq!(runtime["phase"], "awaiting_generation_run");
        assert_eq!(runtime["purpose"], "narration");
        assert_eq!(runtime["request_id"], "request-123");
        assert!(runtime.get("text").is_none());
        assert!(!runtime.to_string().contains("private narration text"));
    }

    #[test]
    fn restarted_agent_actor_rejects_replies_from_the_stopped_generation() {
        let stopped_generation = 41;
        let restarted_generation = next_agent_actor_generation(stopped_generation);

        assert_eq!(restarted_generation, 42);
        assert!(is_current_agent_actor_generation(
            restarted_generation,
            restarted_generation
        ));
        assert!(!is_current_agent_actor_generation(
            restarted_generation,
            stopped_generation
        ));
    }

    #[test]
    fn agent_actor_generation_wraps_without_reusing_the_zero_sentinel() {
        assert_eq!(next_agent_actor_generation(u64::MAX), 1);
    }

    #[test]
    fn panel_visibility_matches_screens_that_render_the_shared_panel() {
        assert!(!panel_is_visible(Screen::Tools, true));
        assert!(!panel_is_visible(Screen::Browser, true));
        assert!(panel_is_visible(Screen::Home, true));
        assert!(!panel_is_visible(Screen::Home, false));
    }

    #[test]
    fn canvas_renderer_is_required_only_while_studio_render_is_pending() {
        assert!(!canvas_renderer_needed(false, true, false, false));
        assert!(!canvas_renderer_needed(false, false, true, false));
        assert!(canvas_renderer_needed(true, false, true, false));
        assert!(canvas_renderer_needed(true, true, false, false));
        assert!(canvas_renderer_needed(true, false, false, true));
        assert!(!canvas_renderer_needed(true, false, false, false));
    }

    #[test]
    fn canvas_renderer_lease_is_exclusive_idempotent_renewable_and_releasable() {
        let now = Instant::now();
        let mut lease = None;

        assert!(
            acquire_canvas_renderer_lease(&mut lease, "project-a", "lease-a", None, now).unwrap()
        );
        assert!(
            !acquire_canvas_renderer_lease(
                &mut lease,
                "project-a",
                "lease-a",
                None,
                now + Duration::from_secs(10),
            )
            .unwrap()
        );
        assert!(
            acquire_canvas_renderer_lease(
                &mut lease,
                "project-b",
                "lease-b",
                None,
                now + Duration::from_secs(20),
            )
            .is_err()
        );

        assert!(!take_expired_canvas_renderer_lease(
            &mut lease,
            now + Duration::from_secs(129),
        ));
        assert!(take_expired_canvas_renderer_lease(
            &mut lease,
            now + Duration::from_secs(130),
        ));
        assert!(!release_canvas_renderer_lease(&mut lease, "project-a", "lease-a", None).unwrap());

        acquire_canvas_renderer_lease(
            &mut lease,
            "project-a",
            "lease-a",
            None,
            now + Duration::from_secs(131),
        )
        .unwrap();
        assert!(release_canvas_renderer_lease(&mut lease, "project-a", "lease-a", None).unwrap());
        assert!(!release_canvas_renderer_lease(&mut lease, "project-a", "lease-a", None).unwrap());
    }

    #[test]
    fn canvas_renderer_lease_is_bound_to_its_owner_and_one_authorized_url() {
        let now = Instant::now();
        let mut lease = None;
        let url = "http://127.0.0.1:3000/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=project-a&runId=run-a&compositionId=composition-a&revision=1&renderMode=cef_osr&tcRenderer=1";

        acquire_canvas_renderer_lease(&mut lease, "project-a", "lease-a", Some("run-a"), now)
            .unwrap();
        assert!(
            acquire_canvas_renderer_lease(&mut lease, "project-a", "lease-a", Some("run-b"), now,)
                .is_err()
        );
        assert!(
            release_canvas_renderer_lease(&mut lease, "project-a", "lease-a", Some("run-b"),)
                .is_err()
        );
        assert!(
            authorize_canvas_renderer_lease(&mut lease, "project-a", "lease-a", "run-a", url,)
                .unwrap()
        );
        assert!(
            !authorize_canvas_renderer_lease(&mut lease, "project-a", "lease-a", "run-a", url,)
                .unwrap()
        );
        assert!(
            authorize_canvas_renderer_lease(
                &mut lease,
                "project-a",
                "lease-a",
                "run-a",
                "http://127.0.0.1:3001/?different",
            )
            .is_err()
        );
        assert!(
            release_canvas_renderer_lease(&mut lease, "project-a", "lease-a", Some("run-a"),)
                .unwrap()
        );
    }

    #[test]
    fn native_osr_is_default_and_tools_iframe_is_an_explicit_compatibility_override() {
        assert_eq!(studio_render_mode(None), StudioRenderMode::CefOsr);
        assert_eq!(
            studio_render_mode(Some("tools_iframe")),
            StudioRenderMode::ToolsIframe
        );
        assert_eq!(
            studio_render_mode(Some("legacy")),
            StudioRenderMode::ToolsIframe
        );
        assert_eq!(
            studio_render_mode(Some("CEF_OSR")),
            StudioRenderMode::CefOsr
        );
        assert_eq!(
            studio_render_mode(Some("unknown")),
            StudioRenderMode::CefOsr
        );

        assert!(should_prepare_legacy_tools(false, true, true, false, false));
        assert!(!should_prepare_legacy_tools(false, true, true, false, true));
        assert!(!should_prepare_legacy_tools(true, true, true, false, false));

        assert_eq!(
            legacy_render_gate(false, true, true, false, true),
            LegacyRenderGate::WaitForTransition,
        );
        assert_eq!(
            legacy_render_gate(false, true, true, true, false),
            LegacyRenderGate::WaitForFrame,
        );
        assert_eq!(
            legacy_render_gate(false, true, false, true, false),
            LegacyRenderGate::Ready,
        );
        assert_eq!(
            legacy_render_gate(false, true, false, false, false),
            LegacyRenderGate::Abort,
        );
        assert_eq!(
            legacy_render_gate(true, true, true, false, true),
            LegacyRenderGate::NotNeeded,
        );

        assert!(legacy_render_should_return_to_studio(
            false, true, true, true, true, false, true,
        ));
        assert!(!legacy_render_should_return_to_studio(
            true, true, true, true, true, false, true,
        ));
        assert!(!legacy_render_should_return_to_studio(
            false, true, true, true, true, true, true,
        ));
    }

    #[test]
    fn expired_pending_preview_is_removed_before_a_delayed_renderer_wake() {
        let now = Instant::now();
        let request = Request {
            schema_version: 1,
            request_id: "expired-preview".into(),
            session_id: "session".into(),
            agent_id: "test".into(),
            expected_project_id: None,
            timeout_ms: 1,
            command: Command::Refresh,
        };
        let mut pending = Some(PendingStudioPreview {
            request,
            deadline: now,
        });

        let expired = take_expired_pending_studio_preview(&mut pending, now);

        assert_eq!(
            expired.map(|request| request.request_id),
            Some("expired-preview".into())
        );
        assert!(pending.is_none());
    }

    #[test]
    fn pending_preview_remains_available_before_its_deadline() {
        let now = Instant::now();
        let request = Request {
            schema_version: 1,
            request_id: "live-preview".into(),
            session_id: "session".into(),
            agent_id: "test".into(),
            expected_project_id: None,
            timeout_ms: 1,
            command: Command::Refresh,
        };
        let mut pending = Some(PendingStudioPreview {
            request,
            deadline: now + Duration::from_secs(1),
        });

        assert!(take_expired_pending_studio_preview(&mut pending, now).is_none());
        assert!(pending.is_some());
    }
}
