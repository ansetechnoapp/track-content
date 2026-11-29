use std::time::{Duration, Instant};

use super::editing_studio_render_ui::{StudioAction, apply_studio_action};
use super::editing_studio_theme::{
    ACCENT, ACCENT_HOVER, APP_BG, ERROR, ON_ACCENT, PANEL, PANEL_RAISED, SEPARATOR,
    STATUS_ERROR_BG, TEXT, TEXT_DISABLED, install_fonts,
};
use super::{Screen, TrackContentApp, egui};
use crate::editing_studio::Workspace as StudioWorkspace;

#[path = "editing_studio_ui/gemini_voiceover_bridge.rs"]
pub(in crate::app) mod gemini_voiceover_bridge;

const COMPACT_HEADER_WIDTH: f32 = 1000.0;
const STACKED_HEADER_WIDTH: f32 = 520.0;
const TTS_PREFLIGHT_RECEIPT_WAIT_TIMEOUT: Duration = Duration::from_secs(60);
const TTS_GENERATION_RECEIPT_WAIT_TIMEOUT: Duration = Duration::from_secs(120);
#[cfg(not(windows))]
const COMPACT_HEADER_SUBTITLE_WIDTH: f32 = 780.0;
const INLINE_HEADER_MIN_WIDTH: f32 = 1400.0;
const INLINE_HEADER_HEIGHT: f32 = 30.0;
#[allow(dead_code)]
#[cfg(windows)]
// Reserve room for the capped 420 pt project title, Timeline's extra panel
// controls, the shared action group and their spacing before using one row.
pub(super) const MERGED_TOOLBAR_SINGLE_ROW_MIN_WIDTH: f32 = 1800.0;
#[allow(dead_code)]
#[cfg(windows)]
// The Montage vidéo toolbar has fewer local controls than Timeline, so it can
// match the reference composition at a narrower useful viewport.
// The Montage vidéo toolbar uses the unified studio band. It handles both wide
// (single fluid row) and compact (balanced two-row layout) within its own band,
// avoiding disconnected shell headers at any viewport width.
pub(super) const MONTAGE_VIDEO_SINGLE_ROW_MIN_WIDTH: f32 = 0.0;

fn validated_audio_tts_receipt<'a>(
    run: &serde_json::Value,
    operations: &'a [crate::storage::OperationRecord],
    project_id: &str,
    request_path: &str,
    request_sha256: &str,
    request_id: &str,
    purpose: &str,
) -> Result<Option<&'a serde_json::Value>, String> {
    let run_id = run
        .get("runId")
        .and_then(serde_json::Value::as_str)
        .filter(|run_id| !run_id.trim().is_empty())
        .ok_or_else(|| "L’identifiant de la commande TTS est absent.".to_owned())?;
    let operation_id = format!("voice-agent-{run_id}");
    let Some(operation) = operations
        .iter()
        .find(|operation| operation.operation_id == operation_id)
    else {
        return Ok(None);
    };

    if operation.status != "completed" {
        return Err(operation
            .error
            .clone()
            .unwrap_or_else(|| "Desktop a refusé l’inscription de la génération TTS.".to_owned()));
    }
    if operation.tool_id != "voice"
        || operation.project_id != project_id
        || operation
            .settings
            .get("scriptId")
            .and_then(serde_json::Value::as_str)
            != Some("audio.tts-generate")
        || operation
            .settings
            .get("purpose")
            .and_then(serde_json::Value::as_str)
            != Some(purpose)
        || operation
            .settings
            .get("receiptValidated")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
        || operation
            .inputs
            .get("requestPath")
            .and_then(serde_json::Value::as_str)
            != Some(request_path)
        || operation
            .inputs
            .get("requestSha256")
            .and_then(serde_json::Value::as_str)
            != Some(request_sha256)
        || operation
            .settings
            .get("requestSha256")
            .and_then(serde_json::Value::as_str)
            != Some(request_sha256)
    {
        return Err(
            "Le reçu TTS n’a pas été validé et inscrit pour cette demande exacte.".to_owned(),
        );
    }

    let receipt = &operation.outputs;
    let format = receipt.get("format").and_then(serde_json::Value::as_str);
    let receipt_id_matches = match format {
        Some("track-content-voice-tts-batch-result-v1") => {
            purpose == "audition"
                && receipt.get("batchId").and_then(serde_json::Value::as_str) == Some(request_id)
                && receipt.get("status").and_then(serde_json::Value::as_str) == Some("completed")
        }
        Some("track-content-voice-tts-result-v1") => {
            receipt.get("requestId").and_then(serde_json::Value::as_str) == Some(request_id)
        }
        _ => false,
    };
    if !receipt_id_matches
        || receipt.get("projectId").and_then(serde_json::Value::as_str) != Some(project_id)
        || receipt.get("purpose").and_then(serde_json::Value::as_str) != Some(purpose)
        || !receipt
            .get("requestSha256")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|hash| hash.eq_ignore_ascii_case(request_sha256))
    {
        return Err("Le reçu TTS inscrit ne correspond pas à la demande courante.".to_owned());
    }

    Ok(Some(receipt))
}

fn parse_audio_tts_audition_variants(
    receipt: &serde_json::Value,
    project_id: &str,
    request_sha256: &str,
) -> Result<Vec<super::app_state::AudioTtsVariant>, String> {
    const PROFILES: [&str; 4] = ["natural", "warm", "clear", "dynamic"];
    if receipt.get("format").and_then(serde_json::Value::as_str)
        != Some("track-content-voice-tts-batch-result-v1")
        || receipt.get("status").and_then(serde_json::Value::as_str) != Some("completed")
        || receipt.get("purpose").and_then(serde_json::Value::as_str) != Some("audition")
        || receipt.get("projectId").and_then(serde_json::Value::as_str) != Some(project_id)
        || !receipt
            .get("requestSha256")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|hash| hash.eq_ignore_ascii_case(request_sha256))
    {
        return Err("Le reçu groupé ne correspond pas aux quatre auditions demandées.".to_owned());
    }

    let results = receipt
        .get("results")
        .and_then(serde_json::Value::as_array)
        .filter(|results| results.len() == PROFILES.len())
        .ok_or_else(|| "Le reçu groupé ne contient pas quatre auditions.".to_owned())?;
    let mut request_ids = std::collections::BTreeSet::new();
    let mut output_dirs = std::collections::BTreeSet::new();
    let mut variants = Vec::with_capacity(PROFILES.len());

    for (profile, result) in PROFILES.into_iter().zip(results) {
        let child_is_valid = result.get("format").and_then(serde_json::Value::as_str)
            == Some("track-content-voice-tts-result-v1")
            && result.get("status").and_then(serde_json::Value::as_str) == Some("completed")
            && result.get("projectId").and_then(serde_json::Value::as_str) == Some(project_id)
            && result.get("purpose").and_then(serde_json::Value::as_str) == Some("audition")
            && result.get("profile").and_then(serde_json::Value::as_str) == Some(profile)
            && result
                .get("requestSha256")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|hash| hash.eq_ignore_ascii_case(request_sha256));
        if !child_is_valid {
            return Err(
                "Une audition du lot ne correspond pas à son profil ou à sa demande.".to_owned(),
            );
        }

        let request_id = result
            .get("requestId")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Une audition du lot n’a pas d’identifiant de demande.".to_owned())?;
        let output_dir = result
            .get("outputDir")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Une audition du lot n’a pas de dossier de sortie.".to_owned())?;
        let settings = result
            .get("settings")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| "Une audition du lot n’a pas ses réglages vocaux.".to_owned())?;
        if !request_ids.insert(request_id.to_owned()) || !output_dirs.insert(output_dir.to_owned())
        {
            return Err(
                "Le lot contient des identifiants ou dossiers de sortie dupliqués.".to_owned(),
            );
        }

        let settings = settings
            .iter()
            .map(|(key, value)| {
                let number = value.as_i64().ok_or_else(|| {
                    "Une audition contient un réglage vocal non entier.".to_owned()
                })?;
                let number = i32::try_from(number).map_err(|_| {
                    "Une audition contient un réglage vocal hors limites.".to_owned()
                })?;
                Ok((key.clone(), number))
            })
            .collect::<Result<std::collections::BTreeMap<_, _>, String>>()?;
        variants.push(super::app_state::AudioTtsVariant {
            profile: profile.to_owned(),
            request_id: request_id.to_owned(),
            path: std::path::Path::new(output_dir)
                .join("narration.mp3")
                .to_string_lossy()
                .into_owned(),
            duration_us: result
                .get("durationSeconds")
                .and_then(serde_json::Value::as_f64)
                .map(|seconds| (seconds * 1_000_000.0) as i64),
            receipt: result.clone(),
            settings,
            listened: false,
        });
    }
    Ok(variants)
}

#[cfg(windows)]
pub(super) fn studio_project_heading(ui: &mut egui::Ui, project_title: &str) {
    let title = project_title.trim();
    let title = if title.is_empty() {
        "Aucun projet actif"
    } else {
        title
    };
    let width = ui.available_width().max(1.0).min(420.0);
    ui.add_sized(
        egui::vec2(width, INLINE_HEADER_HEIGHT),
        egui::Label::new(egui::RichText::new(title).heading().strong()).truncate(),
    )
    .on_hover_text(title);
}

#[cfg(windows)]
pub(super) fn studio_project_heading_inline(ui: &mut egui::Ui, project_title: &str) {
    let title = project_title.trim();
    let title = if title.is_empty() {
        "Aucun projet actif"
    } else {
        title
    };
    let text_width = ui
        .painter()
        .layout_no_wrap(title.to_owned(), egui::FontId::proportional(14.0), TEXT())
        .size()
        .x;
    let width = (text_width + 8.0)
        .min(320.0)
        .min(ui.available_width())
        .max(1.0);
    ui.add_sized(
        egui::vec2(width, INLINE_HEADER_HEIGHT),
        egui::Label::new(egui::RichText::new(title).size(14.0).strong()).truncate(),
    )
    .on_hover_text(title);
}

pub(super) fn studio_navigation_is_inline(
    _ui: &egui::Ui,
    _workspace: &StudioWorkspace,
    _editor_ui: &super::app_state::EditingStudioUiState,
) -> bool {
    #[cfg(windows)]
    {
        // Navigation déportée dans la sidebar : aucune rangée de navigation à réserver.
        true
    }
    #[cfg(not(windows))]
    {
        let _ = (_ui, _workspace, _editor_ui);
        false
    }
}

impl TrackContentApp {
    pub(super) fn editing_studio_screen(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
    ) -> (Option<egui::Rect>, bool) {
        super::editing_studio_code_artefacts_ui::poll_operations(
            &mut self.workspaces.editing_studio_ui.code_artefacts,
            &mut self.workspaces.editing_studio,
        );
        if let Some(requested_script_id) =
            std::mem::take(&mut self.workspaces.editing_studio_ui.opentoonz_action_requested)
        {
            if self.opentoonz_script_action_busy() {
                self.workspaces.editing_studio.notice = Some(
                    "Une action Scripts agents est en attente ou en cours; termine-la avant d’ouvrir OpenToonz."
                        .to_owned(),
                );
            } else {
                let mut prepared =
                    self.prepare_opentoonz_script_action_from_studio(&requested_script_id);
                if !prepared && requested_script_id == "opentoonz.render" {
                    self.workspaces.editing_studio.notice = Some(
                        "Exécute d’abord le précontrôle OpenToonz du même manifeste; son empreinte autorise ensuite le rendu."
                            .to_owned(),
                    );
                    prepared =
                        self.prepare_opentoonz_script_action_from_studio("opentoonz.preflight");
                }
                if !prepared {
                    self.workspaces.editing_studio.notice = Some(
                        "L’action OpenToonz demandée n’est pas disponible dans ce Studio."
                            .to_owned(),
                    );
                    return (None, false);
                }
                self.open_agent_scripts();
                return (None, false);
            }
        }
        if let Some(vectorize_action) = std::mem::take(
            &mut self.workspaces.editing_studio_ui.vectorize_action_requested,
        ) && self.request_vectorize_from_studio(vectorize_action)
        {
            return (None, false);
        }
        self.process_audio_tts_requests(ctx);
        self.process_gemini_voiceover_requests(ctx);
        self.sync_capcut_caption_panel();
        self.ensure_caption_conversion_result_loaded(ctx);
        self.sync_capcut_caption_panel();
        self.advance_capcut_caption_flow(ctx);
        self.sync_capcut_caption_panel();
        let studio_content_rect = ui.max_rect();
        install_fonts(ctx);
        let central_panel_rect =
            egui::Frame::central_panel(&ui.style()).outer_rect(studio_content_rect);
        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, APP_BG());
        super::editing_studio_editor_ui::apply_studio_theme(ui);
        #[cfg(windows)]
        {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 0.0);
        }
        #[cfg(not(windows))]
        {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
        }
        self.handle_studio_shortcuts(ctx);
        #[cfg(all(not(windows), feature = "gui-diagnostics"))]
        let mut force_open_project_picker =
            std::mem::take(&mut self.diagnostic_open_project_picker);
        #[cfg(all(not(windows), not(feature = "gui-diagnostics")))]
        let mut force_open_project_picker = false;
        let projects = self.project_catalog.registry_projects.clone();
        let active_project_title = self.shell.project_title.clone();
        let audacity_state = &mut self.audacity;
        let script_state = &mut self.scripts;
        let workspaces = &mut self.workspaces;
        let workspace = &mut workspaces.editing_studio;
        let editor_ui = &mut workspaces.editing_studio_ui;
        // Sous Windows, la navigation des vues est portée par la sidebar :
        // aucune rangée de navigation de vue ne doit s'afficher dans l'espace de travail.
        editor_ui.studio_views_in_sidebar = cfg!(windows);
        editor_ui.context_share.poll(ctx);
        let composition_preview_active = !editor_ui.design_board_open
            && matches!(
                editor_ui.view,
                super::app_state::EditingStudioView::MontageVideo
                    | super::app_state::EditingStudioView::ReferenceComparison
                    | super::app_state::EditingStudioView::Timeline
                    | super::app_state::EditingStudioView::TextAudioWorkshop
                    | super::app_state::EditingStudioView::AudioWorkshop
                    | super::app_state::EditingStudioView::FrameReview
                    | super::app_state::EditingStudioView::ScriptVisuals
                    | super::app_state::EditingStudioView::Rhythm
                    | super::app_state::EditingStudioView::CodeArtefacts
            );
        if workspace.composition_preview_active != composition_preview_active {
            workspace.player_error = None;
        }
        workspace.composition_preview_active = composition_preview_active;
        if composition_preview_active {
            workspace
                .composition
                .ensure_loaded(&workspace.project_id, ctx);
        }
        let design_timeline_visible = !editor_ui.design_board_open
            && matches!(
                editor_ui.view,
                super::app_state::EditingStudioView::FrameReview
                    | super::app_state::EditingStudioView::ScriptVisuals
            );
        if !design_timeline_visible {
            editor_ui.design_timeline.trim_drag = None;
        }
        let design_timeline_trim_active =
            design_timeline_visible && editor_ui.design_timeline.trim_drag.is_some();
        workspace.poll_workers(ctx, design_timeline_trim_active);
        workspace.poll_review_reads(ctx);
        workspace.refresh(false);
        if workspace.project_id.is_empty()
            && !self.shell.project_id.is_empty()
            && projects
                .iter()
                .any(|project| project.project_id == self.shell.project_id && !project.archived)
        {
            if workspace.use_project(&self.shell.project_id) {
                workspace.refresh(true);
            }
        }
        workspace.ensure_design_board_loaded_for_availability();
        #[cfg(not(windows))]
        let mut selected_project = workspace.project_id.clone();
        #[cfg(not(windows))]
        let mut project_picker_open = false;
        #[cfg(windows)]
        let project_picker_open = self.shell.active_project_selector_popup_open;
        let page_width = ui.available_width().max(1.0);
        // Sous Windows, la barre de titre native porte le titre du projet, l'état
        // d'enregistrement, le menu de disposition et l'export : aucun bandeau de page.
        let merge_header_into_view = cfg!(windows)
            || super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(
                workspace, editor_ui,
            );
        #[cfg(not(windows))]
        let header_item_spacing_y = ui.spacing().item_spacing.y;
        if page_width >= INLINE_HEADER_MIN_WIDTH && !merge_header_into_view {
            ui.spacing_mut().item_spacing.y = 0.0;
        }
        let compact = page_width < COMPACT_HEADER_WIDTH;
        let editing_view_active = matches!(
            editor_ui.view,
            super::app_state::EditingStudioView::MontageVideo
                | super::app_state::EditingStudioView::ReferenceComparison
                | super::app_state::EditingStudioView::Timeline
                | super::app_state::EditingStudioView::TextAudioWorkshop
                | super::app_state::EditingStudioView::AudioWorkshop
                | super::app_state::EditingStudioView::Rhythm
                | super::app_state::EditingStudioView::CodeArtefacts
                | super::app_state::EditingStudioView::FrameReview
        );
        #[cfg(not(windows))]
        let subtitle = match editor_ui.view {
            super::app_state::EditingStudioView::MontageVideo => {
                "Montage vidéo · séquences et raccords"
            }
            super::app_state::EditingStudioView::ReferenceComparison => {
                "Comparaison · montage et vidéos exemples"
            }
            super::app_state::EditingStudioView::Timeline => "Montage vidéo · timeline",
            super::app_state::EditingStudioView::TextAudioWorkshop => {
                "Texte · atelier de narration et mouvement"
            }
            super::app_state::EditingStudioView::AudioWorkshop => {
                "Audio · sources · mixage · ancres · pauses"
            }
            super::app_state::EditingStudioView::Rhythm => {
                "Rythme · habillage B-roll · teaser · séquenceur d’images"
            }
            super::app_state::EditingStudioView::CodeArtefacts => {
                "Code & Artefacts · fabrication et hygiène disque"
            }
            _ if workspace.current_version().is_some() => "Espace de travail · rendu sélectionné",
            _ => "Espace de travail · aucun rendu sélectionné",
        };
        if !merge_header_into_view && compact {
            if page_width < STACKED_HEADER_WIDTH {
                ui.vertical(|ui| {
                    #[cfg(windows)]
                    studio_project_heading(ui, &active_project_title);
                    #[cfg(not(windows))]
                    {
                        ui.heading("Studio de montage");
                        if page_width >= COMPACT_HEADER_SUBTITLE_WIDTH {
                            ui.label(egui::RichText::new(subtitle).weak());
                        }
                    }
                });
                #[cfg(not(windows))]
                ui.vertical(|ui| {
                    ui.small("PROJET ACTIF");
                    let project_picker_width = ui.available_width().max(1.0);
                    project_picker_open = editing_studio_project_picker(
                        ui,
                        &projects,
                        &mut selected_project,
                        ctx,
                        &mut force_open_project_picker,
                        project_picker_width,
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        #[cfg(windows)]
                        studio_project_heading(ui, &active_project_title);
                        #[cfg(not(windows))]
                        {
                            ui.heading("Studio de montage");
                            if page_width >= COMPACT_HEADER_SUBTITLE_WIDTH {
                                ui.label(egui::RichText::new(subtitle).weak());
                            }
                        }
                    });
                    #[cfg(not(windows))]
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center)
                            .with_main_align(egui::Align::Max),
                        |ui| {
                            ui.vertical(|ui| {
                                ui.small("PROJET ACTIF");
                                project_picker_open = editing_studio_project_picker(
                                    ui,
                                    &projects,
                                    &mut selected_project,
                                    ctx,
                                    &mut force_open_project_picker,
                                    (page_width * 0.28).clamp(180.0, 260.0),
                                );
                            });
                        },
                    );
                });
            }
            if page_width < STACKED_HEADER_WIDTH {
                ui.vertical(|ui| {
                    studio_editor_label(ui);
                    studio_action_bar(ui, workspace, editor_ui, ctx, editing_view_active, true);
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    studio_editor_label(ui);
                    studio_action_bar(ui, workspace, editor_ui, ctx, editing_view_active, true);
                });
            }
        } else if !merge_header_into_view && page_width >= INLINE_HEADER_MIN_WIDTH {
            ui.allocate_ui_with_layout(
                egui::vec2(page_width, INLINE_HEADER_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add_space(14.0);
                    #[cfg(windows)]
                    studio_project_heading(ui, &active_project_title);
                    #[cfg(not(windows))]
                    {
                        ui.heading("Studio de montage");
                        ui.label(egui::RichText::new(subtitle).weak().small());
                    }
                    #[cfg(not(windows))]
                    {
                        ui.add_space(24.0);
                        ui.vertical(|ui| {
                            ui.small("PROJET ACTIF");
                            project_picker_open = editing_studio_project_picker(
                                ui,
                                &projects,
                                &mut selected_project,
                                ctx,
                                &mut force_open_project_picker,
                                (page_width * 0.24).clamp(185.0, 380.0),
                            );
                        });
                    }
                    studio_action_bar(ui, workspace, editor_ui, ctx, editing_view_active, false);
                },
            );
        } else if !merge_header_into_view {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    #[cfg(windows)]
                    studio_project_heading(ui, &active_project_title);
                    #[cfg(not(windows))]
                    {
                        ui.heading("Studio de montage");
                        ui.label(egui::RichText::new(subtitle).weak());
                    }
                });
                #[cfg(not(windows))]
                {
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        ui.small("PROJET ACTIF");
                        project_picker_open = editing_studio_project_picker(
                            ui,
                            &projects,
                            &mut selected_project,
                            ctx,
                            &mut force_open_project_picker,
                            (page_width * 0.24).clamp(185.0, 380.0),
                        );
                    });
                }
                studio_action_bar(ui, workspace, editor_ui, ctx, editing_view_active, true);
            });
        }
        if !merge_header_into_view {
            if page_width >= INLINE_HEADER_MIN_WIDTH {
                ui.separator();
            } else {
                ui.add_space(8.0);
                ui.separator();
            }
        }
        #[cfg(not(windows))]
        {
            ui.spacing_mut().item_spacing.y = header_item_spacing_y;
        }

        if !super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(workspace, editor_ui)
            && editor_ui.view != super::app_state::EditingStudioView::ScriptVisuals
        {
            composition_render_status_ui(ui, workspace);
        }
        super::editing_studio_speech_ui::running_status_ui(ui, workspace);

        #[cfg(not(windows))]
        if selected_project != workspace.project_id {
            editor_ui.library_drawer_open = false;
            if workspace.use_project(&selected_project) {
                workspace.refresh(true);
            }
        }
        let review_error = workspace.visible_review_error().map(str::to_owned);
        if review_status_ui(
            ui,
            review_error.as_deref(),
            workspace.review_reads_pending(),
        ) {
            workspace.retry_review_reads();
        }
        if let Some(notice) = workspace.notice.clone() {
            ui.horizontal(|ui| {
                ui.label(notice);
                if workspace.import_file_request_failed()
                    && ui.small_button("Réessayer le sélecteur").clicked()
                {
                    workspace.retry_import_file_request(ctx);
                }
                if ui.small_button("Fermer").clicked() {
                    workspace.notice = None;
                    workspace.dismiss_import_file_request_error();
                }
            });
        }
        if workspace.project_id.is_empty() {
            editor_ui.library_drawer_open = false;
            egui::Frame::group(ui.style())
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(
                    super::editing_studio_theme::RADIUS_PANEL,
                ))
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.heading(egui::RichText::new("Choisissez un projet existant").color(TEXT()));
                    ui.label("Le Studio reprend les projets du registre canonique.");
                    if ui.button("Ouvrir les projets").clicked() {
                        self.navigate_to_primary(Screen::Projects);
                    }
                });
            return (None, project_picker_open);
        }

        let (reader_rect, choose_file) = super::editing_studio_editor_ui::render_editor_workspace(
            ui,
            ctx,
            workspace,
            editor_ui,
            &mut workspaces.sites_workspace,
            central_panel_rect,
            &active_project_title,
            audacity_state,
            script_state,
        );
        let capcut_action = editor_ui.capcut_caption.pending_action.take();
        let transition_workspace_open = editor_ui.capcut_caption.transition_workspace_open;
        if choose_file {
            workspace.request_import_file(ctx);
        }
        super::editing_studio_render_ui::batch_confirmation_window(ctx, workspace);
        super::editing_studio_render_ui::import_confirmation_window(ctx, workspace);
        super::editing_studio_render_ui::info_window(ctx, workspace);
        super::editing_studio_render_ui::edit_history_window(ctx, workspace);
        #[cfg(feature = "gui-diagnostics")]
        if std::env::var("TRACK_GUI_BROLL_TIMELINE_FIXTURE").as_deref() == Ok("1") {
            super::editing_studio_editor_ui::select_studio_view(
                editor_ui,
                super::app_state::EditingStudioView::Rhythm,
            );
            editor_ui.rhythm_tool = super::app_state::RhythmToolChoice::Broll;
            super::editing_studio_broll_ui::open_diagnostic_broll_assembly(
                &mut editor_ui.broll_assembly,
                &workspace.composition,
            );
        }
        super::editing_studio_broll_ui::update_broll_mode(
            ctx,
            &mut workspace.composition,
            workspace.is_playing,
            &mut editor_ui.broll_assembly,
        );
        super::editing_studio_recap_ui::show_recap_modal(
            ctx,
            &mut workspace.composition,
            &mut editor_ui.recap,
        );
        workspace.refresh(false);
        workspace.poll_review_reads(ctx);
        let popup_open = project_picker_open
            || editor_ui.library_drawer_open
            || editor_ui.design_board_open
            || editor_ui.text_motion_skill_guide_open.is_some()
            || editor_ui.video_montage_skill_guide_open.is_some()
            || editor_ui.audio_skill_guide_open.is_some()
            || editor_ui.audio_voice_generator.open
            || editor_ui.recap.open
            || workspace.batch_dialog_open
            || workspace.import_dialog_open
            || workspace.info_dialog_version.is_some()
            || workspace.history_comment_id.is_some()
            || self.shell.primary_section_popup_open
            || self.shell.active_project_selector_popup_open;
        if self.shell.layout_preferences.panel_visible {
            let right_margin = egui::Rect::from_min_max(
                egui::pos2(studio_content_rect.right(), central_panel_rect.top()),
                central_panel_rect.right_bottom(),
            );
            if right_margin.is_positive() {
                ui.painter()
                    .rect_filled(right_margin, egui::CornerRadius::ZERO, APP_BG());
            }
        }
        self.flush_studio_draft();
        if transition_workspace_open {
            self.capcut_transition_workspace_window(ctx);
        }
        if let Some(action) = capcut_action {
            self.handle_capcut_caption_action(ctx, action);
            ctx.request_repaint();
        }
        self.service_audacity_sources(ctx);
        (reader_rect, popup_open)
    }

    fn flush_studio_draft(&mut self) {
        let workspace = &mut self.workspaces.editing_studio;
        if workspace.draft_dirty
            && workspace.draft_save_rx.is_none()
            && workspace.draft_save_at.is_none()
        {
            workspace.draft_save_at = Some(Instant::now() + Duration::from_millis(450));
        }
    }

    fn handle_studio_shortcuts(&mut self, ctx: &egui::Context) {
        if self.workspaces.panel.terminal.has_focus()
            || ctx.memory(|memory| memory.focused().is_some())
        {
            return;
        }
        let candidate_id = self
            .workspaces
            .editing_studio
            .composition
            .selected_clip_id
            .as_deref()
            .and_then(|selected_id| {
                self.workspaces
                    .editing_studio
                    .composition
                    .active
                    .as_ref()?
                    .audio_clips
                    .iter()
                    .find(|clip| {
                        clip.clip_id == selected_id
                            && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                                metadata.status
                                    == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                            })
                    })
                    .map(|clip| clip.clip_id.clone())
            });
        if let Some(candidate_id) = candidate_id {
            let action = ctx.input_mut(|input| {
                if input.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                    Some(true)
                } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
                {
                    Some(false)
                } else {
                    None
                }
            });
            match action {
                Some(true) => {
                    self.workspaces
                        .editing_studio
                        .composition
                        .validate_voiceover_candidate(&candidate_id);
                    ctx.request_repaint();
                    return;
                }
                Some(false) => {
                    let composition = &mut self.workspaces.editing_studio.composition;
                    composition.select_clip(Some(candidate_id));
                    composition.remove_selected();
                    ctx.request_repaint();
                    return;
                }
                None => {}
            }
        }
        let mut action = None;
        ctx.input_mut(|input| {
            let shifted = input.modifiers.shift;
            let arrow_modifiers = if shifted {
                egui::Modifiers::SHIFT
            } else {
                egui::Modifiers::NONE
            };
            if input.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
                action = Some(StudioAction::PlayPause)
            } else if input.consume_key(arrow_modifiers, egui::Key::ArrowLeft) {
                action = Some(if shifted {
                    StudioAction::Second(-1.0)
                } else {
                    StudioAction::Step(-1)
                })
            } else if input.consume_key(arrow_modifiers, egui::Key::ArrowRight) {
                action = Some(if shifted {
                    StudioAction::Second(1.0)
                } else {
                    StudioAction::Step(1)
                })
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Home) {
                action = Some(StudioAction::First)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::End) {
                action = Some(StudioAction::Last)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::C) {
                action = Some(StudioAction::Comment)
            }
        });
        if let Some(action) = action {
            let composition_preview_active = {
                let editor = &self.workspaces.editing_studio_ui;
                !editor.design_board_open && editor.view.uses_composition_player()
            };
            if composition_preview_active && matches!(action, StudioAction::PlayPause) {
                let workspace = &mut self.workspaces.editing_studio;
                workspace.is_playing = !workspace.is_playing;
            } else {
                apply_studio_action(&mut self.workspaces.editing_studio, action);
            }
            ctx.request_repaint();
        }
    }

    fn process_audio_tts_requests(&mut self, ctx: &egui::Context) {
        use super::app_state::AudioTtsStatus;

        self.poll_voice_io(ctx);
        self.poll_voice_result_io(ctx);

        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", serde_json::json!({}));
        }

        if std::mem::take(
            &mut self
                .workspaces
                .editing_studio_ui
                .audio_tts_duo
                .start_requested,
        ) {
            self.start_audio_tts_duo_generation();
        }

        if std::mem::take(
            &mut self
                .workspaces
                .editing_studio_ui
                .audio_tts_prepare_requested,
        ) {
            if super::editing_studio_audio_ui::gemini_voiceover_is_busy(
                &self.workspaces.editing_studio_ui,
            ) {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Error;
                editor.audio_tts_error = Some(
                    "Une génération Google Gemini est en cours. Termine-la avant de lancer Edge TTS."
                        .to_owned(),
                );
                return;
            }
            let project_id = self.shell.project_id.clone();
            let (
                request_project_id,
                purpose,
                text,
                language,
                voice,
                profile,
                settings,
                candidate_mode,
            ) = {
                let editor = &self.workspaces.editing_studio_ui;
                let candidate_mode =
                    editor.audio_tts_candidate_mode && editor.audio_tts_project_result.is_none();
                (
                    editor.audio_tts_project_id.clone(),
                    editor.audio_tts_purpose.clone(),
                    editor.audio_tts_request_text.clone(),
                    editor.audio_tts_language.clone(),
                    editor.audio_tts_voice.clone(),
                    editor.audio_tts_profile.clone(),
                    super::editing_studio_audio_ui::effective_tts_settings(editor),
                    candidate_mode,
                )
            };
            if project_id != request_project_id {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_prepare_requested = true;
                editor.audio_tts_notice = Some(
                    "Reviens au projet qui a lancé cette demande pour poursuivre la génération."
                        .to_owned(),
                );
                return;
            }
            match self.ensure_voice_tts_loaded() {
                Ok(true) => {}
                Ok(false) => {
                    let editor = &mut self.workspaces.editing_studio_ui;
                    editor.audio_tts_prepare_requested = true;
                    editor.audio_tts_status = AudioTtsStatus::Preflight;
                    editor.audio_tts_notice = Some(
                        "Chargement de l’historique et des validations vocales du projet…"
                            .to_owned(),
                    );
                    return;
                }
                Err(error) => {
                    let editor = &mut self.workspaces.editing_studio_ui;
                    editor.audio_tts_status = AudioTtsStatus::Error;
                    editor.audio_tts_error = Some(error);
                    return;
                }
            }

            let approved_voice = self
                .workspaces
                .editing_studio_ui
                .audio_tts_approved_voice
                .as_ref();
            if purpose == "narration"
                && !candidate_mode
                && !approved_voice.is_some_and(|approval| {
                    approval.matches(&project_id, &voice, &language, &profile, &settings)
                        && self.voice.tts_approved_audition_request_id.as_deref()
                            == Some(approval.audition_request_id.as_str())
                        && self.voice.tts_approved_signature.is_some()
                })
            {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Error;
                editor.audio_tts_error = Some(
                    "La narration complète exige une audition écoutée et validée avec cette voix, cette langue, ce profil et ces réglages.".to_owned(),
                );
                return;
            }

            {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_error = None;
                editor.audio_tts_notice = None;
                editor.audio_tts_request_path = None;
                editor.audio_tts_request_id = None;
                editor.audio_tts_run = None;
                editor.audio_tts_request_sha256.clear();
                editor.audio_tts_result_path = None;
                editor.audio_tts_result_duration_us = None;
                editor.audio_tts_result_text = None;
                editor.audio_tts_result_request_id = None;
                // Keep the active request purpose through preflight/generation: the
                // completion handler uses it to reject results from stale requests.
                editor.audio_tts_result_purpose = purpose.clone();
                editor.audio_tts_result_receipt = None;
                editor.audio_tts_result_approved = false;
                editor.audio_tts_inserted_clip_id = None;
                editor.audio_tts_project_result = None;
                editor.audio_tts_composition_id.clear();
                editor.audio_tts_preview_source_path = None;
                editor.audio_tts_workflow = Default::default();
            }
            self.voice.tts_text = text;
            self.voice.tts_language = language;
            self.voice.tts_voice = voice;
            self.voice.tts_profile = profile;
            self.voice.tts_purpose = purpose.clone();
            self.voice.tts_settings = settings;
            self.voice.tts_request_path = None;
            self.voice.tts_request_id.clear();
            self.voice.tts_request_sha256.clear();
            self.voice.tts_request_stale = true;
            self.voice.tts_preflight = None;
            self.voice.tts_error = None;
            if purpose == "audition" {
                self.voice.tts_approved_signature = None;
                self.voice.tts_approved_audition_request_id = None;
                self.workspaces.editing_studio_ui.audio_tts_approved_voice = None;
            }
            self.prepare_voice_tts_request(candidate_mode && purpose == "narration");
            if let Some(err) = self.voice.tts_error.clone() {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Error;
                editor.audio_tts_error = Some(err);
            } else {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Preflight;
                editor.audio_tts_error = None;
            }
        }

        if std::mem::take(
            &mut self
                .workspaces
                .editing_studio_ui
                .audio_tts_approve_requested,
        ) {
            let (project_id, request_id, purpose, voice, language, profile, settings, text) = {
                let editor = &self.workspaces.editing_studio_ui;
                (
                    editor.audio_tts_project_id.clone(),
                    editor.audio_tts_result_request_id.clone(),
                    editor.audio_tts_result_purpose.clone(),
                    editor.audio_tts_voice.clone(),
                    editor.audio_tts_language.clone(),
                    editor.audio_tts_profile.clone(),
                    editor
                        .selected_audio_tts_variant()
                        .map(|variant| variant.settings.clone())
                        .unwrap_or_else(|| self.voice.tts_settings.clone()),
                    editor.audio_tts_result_text.clone().unwrap_or_default(),
                )
            };
            if self.workspaces.editing_studio_ui.audio_tts_status != AudioTtsStatus::Ready
                || self.shell.project_id != project_id
                || !self
                    .workspaces
                    .editing_studio_ui
                    .audio_tts_result_matches_request()
                || !self
                    .workspaces
                    .editing_studio_ui
                    .audio_tts_can_be_approved()
            {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_error = Some(
                    "La validation exige la lecture complète du résultat dans son projet d’origine.".to_owned(),
                );
            } else if let Some(mut project_result) = self
                .workspaces
                .editing_studio_ui
                .audio_tts_project_result
                .clone()
            {
                let composition_id = self
                    .workspaces
                    .editing_studio
                    .composition
                    .active
                    .as_ref()
                    .filter(|composition| composition.project_id == project_id)
                    .map(|composition| composition.composition_id.clone());
                if composition_id.as_deref()
                    != Some(
                        self.workspaces
                            .editing_studio_ui
                            .audio_tts_composition_id
                            .as_str(),
                    )
                {
                    self.workspaces.editing_studio_ui.audio_tts_error = Some(
                        "Le montage actif a changé depuis l’ouverture du rendu. Rouvre-le depuis Sources avant de valider.".to_owned(),
                    );
                } else if let Some(composition_id) = composition_id {
                    match crate::editing_studio::record_project_audio_approval(
                        &project_result,
                        &project_id,
                        &composition_id,
                    ) {
                        Ok(decision) => {
                            project_result.review_status = Some(decision.decision);
                            project_result.review_composition_id = Some(composition_id);
                            let editor = &mut self.workspaces.editing_studio_ui;
                            editor.audio_tts_project_result = Some(project_result);
                            editor.audio_tts_result_approved = true;
                            editor.audio_tts_error = None;
                            editor.audio_tts_notice = Some(
                                "Rendu écouté et validé pour ce montage. L’insertion reste manuelle.".to_owned(),
                            );
                            super::editing_studio_audio_ui::refresh_project_audio_results(
                                ctx,
                                editor,
                                &project_id,
                            );
                        }
                        Err(error) => {
                            self.workspaces.editing_studio_ui.audio_tts_error = Some(format!(
                                "Impossible d’enregistrer cette validation Studio : {error}"
                            ));
                        }
                    }
                }
            } else if purpose == "audition" {
                let audition = request_id.as_deref().and_then(|request_id| {
                    self.voice
                        .tts_audition_history
                        .iter()
                        .find(|audition| {
                            audition
                                .get("requestId")
                                .and_then(serde_json::Value::as_str)
                                == Some(request_id)
                        })
                        .cloned()
                        .or_else(|| {
                            self.workspaces
                                .editing_studio_ui
                                .audio_tts_result_receipt
                                .as_ref()
                                .filter(|r| {
                                    r.get("requestId").and_then(serde_json::Value::as_str)
                                        == Some(request_id)
                                })
                                .cloned()
                        })
                });
                if let Some(audition) = audition {
                    self.approve_voice_tts_audition(&audition);
                    if self.voice.tts_approved_audition_request_id.as_deref()
                        == request_id.as_deref()
                        && let Some(request_id) = request_id
                    {
                        let resolved_language = audition
                            .get("language")
                            .and_then(serde_json::Value::as_str)
                            .filter(|language| {
                                matches!(*language, "fr" | "en" | "es" | "it" | "de" | "pt")
                            })
                            .unwrap_or(language.as_str())
                            .to_owned();
                        let editor = &mut self.workspaces.editing_studio_ui;
                        if editor.audio_tts_language == "auto" {
                            editor.audio_tts_language = resolved_language.clone();
                        }
                        editor.audio_tts_approved_voice =
                            Some(super::app_state::AudioTtsVoiceApproval {
                                project_id,
                                voice,
                                language: if language == "auto" {
                                    resolved_language
                                } else {
                                    language
                                },
                                profile,
                                settings: settings.clone(),
                                audition_request_id: request_id,
                            });
                        editor.audio_tts_result_approved = true;
                        editor.audio_tts_error = None;
                        editor.audio_tts_notice = Some(
                            "Audition écoutée et validée. La narration complète est maintenant disponible.".to_owned(),
                        );
                    }
                } else {
                    let editor = &mut self.workspaces.editing_studio_ui;
                    editor.audio_tts_error = Some(
                        "L’audition n’est pas encore enregistrée et validée dans l’historique du projet. Réessaie dans un instant.".to_owned(),
                    );
                }
            } else {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_result_approved = true;
                editor.audio_tts_error = None;
                editor.audio_tts_notice = Some(format!(
                    "Narration vérifiée et validée pour insertion · {} caractères.",
                    text.chars().count()
                ));
            }
        }

        if std::mem::take(&mut self.workspaces.editing_studio_ui.audio_tts_insert_requested) {
            self.insert_audio_tts_into_timeline(ctx);
        }

        let editor_status = self.workspaces.editing_studio_ui.audio_tts_status.clone();
        let workflow = self.workspaces.editing_studio_ui.audio_tts_workflow.clone();

        if self.workspaces.editing_studio_ui.audio_tts_duo.active {
            self.advance_audio_tts_duo_generation(ctx);
        } else {
            match editor_status {
                AudioTtsStatus::Preflight => {
                    if self
                        .workspaces
                        .editing_studio_ui
                        .audio_tts_request_path
                        .is_none()
                        && let Some(path) = self.voice.tts_request_path.as_ref()
                    {
                        if !self.voice.tts_request_stale
                            && !self.voice.tts_request_id.is_empty()
                            && self.voice.tts_request_sha256.len() == 64
                        {
                            let editor = &mut self.workspaces.editing_studio_ui;
                            editor.audio_tts_request_path = Some(path.display().to_string());
                            editor.audio_tts_request_id = Some(self.voice.tts_request_id.clone());
                            editor.audio_tts_request_sha256 = self.voice.tts_request_sha256.clone();
                        } else if self.voice.tts_error.is_some() {
                            let editor = &mut self.workspaces.editing_studio_ui;
                            editor.audio_tts_status = AudioTtsStatus::Error;
                            editor.audio_tts_error = self.voice.tts_error.clone();
                        }
                    }
                    if !workflow.preflight_plan_sent
                        && self
                            .workspaces
                            .editing_studio_ui
                            .audio_tts_request_path
                            .is_some()
                        && self.voice.tts_preflight.is_none()
                    {
                        self.launch_audio_tts_preflight_plan();
                    } else if workflow.preflight_plan_sent
                        && !workflow.preflight_run_sent
                        && self.audio_tts_preflight_plan_ready()
                    {
                        self.launch_audio_tts_preflight_run();
                    } else if workflow.preflight_run_sent {
                        self.consume_audio_tts_preflight_result();
                    }
                }
                AudioTtsStatus::Generating => {
                    if !workflow.generate_plan_sent {
                        self.launch_audio_tts_generate_plan();
                    } else if workflow.generate_plan_sent
                        && !workflow.generate_approval_sent
                        && !workflow.generate_run_sent
                        && self.audio_tts_generate_plan_ready()
                    {
                        if self.script_requires_approval() {
                            self.launch_audio_tts_generate_approval();
                        } else {
                            self.launch_audio_tts_generate_run();
                        }
                    } else if workflow.generate_approval_sent
                        && !workflow.generate_run_sent
                        && self.audio_tts_generate_approval_ready()
                    {
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor.audio_tts_workflow.generate_run_sent = true;
                        editor.audio_tts_workflow.generate_approval_sent = false;
                    } else if workflow.generate_run_sent {
                        self.consume_audio_tts_generate_result();
                    }
                }
                _ => {}
            }
        }

        let workflow = self.workspaces.editing_studio_ui.audio_tts_workflow.clone();
        if workflow.generate_approval_sent
            && !workflow.generate_run_sent
            && self.scripts.pending_approval.is_none()
            && !self.audio_tts_generate_approval_ready()
        {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "La confirmation Desktop a été annulée.".to_owned()),
            );
        }

        if matches!(
            self.workspaces.editing_studio_ui.audio_tts_status,
            AudioTtsStatus::Preflight | AudioTtsStatus::Generating
        ) {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn start_audio_tts_duo_generation(&mut self) {
        let project_id = self.shell.project_id.clone();
        let manifest_path = self
            .workspaces
            .editing_studio_ui
            .audio_tts_duo
            .manifest_path
            .clone();
        if project_id.is_empty() || project_id == "desktop-global" {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error =
                Some("Sélectionne un projet Studio actif avant de générer le duo.".to_owned());
            return;
        }
        if manifest_path.trim().is_empty() {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                "Choisis un manifeste de duo dans production/ avant de lancer la génération."
                    .to_owned(),
            );
            return;
        }
        if super::editing_studio_audio_ui::gemini_voiceover_is_busy(
            &self.workspaces.editing_studio_ui,
        ) {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                "Une génération Google Gemini est en cours. Termine-la avant de lancer Edge TTS."
                    .to_owned(),
            );
            return;
        }

        super::editing_studio_audio_ui::invalidate_tts_result(
            &mut self.workspaces.editing_studio_ui,
            true,
        );
        let editor = &mut self.workspaces.editing_studio_ui;
        editor.audio_tts_project_id = project_id.clone();
        editor.audio_tts_composition_id.clear();
        editor.audio_tts_project_result = None;
        editor.audio_tts_status = super::app_state::AudioTtsStatus::Generating;
        editor.audio_tts_error = None;
        editor.audio_tts_notice =
            Some("Préparation du script duo et de ses validations locales…".to_owned());
        editor.audio_tts_duo.active = true;
        editor.audio_tts_duo.project_id = project_id;
        editor.audio_tts_duo.plan_sent = false;
        editor.audio_tts_duo.approval_sent = false;
        editor.audio_tts_duo.run_sent = false;
        editor.audio_tts_duo.pending_result_request_id = None;
        editor.audio_tts_duo.result_refresh_attempts = 0;
        editor.audio_tts_workflow = Default::default();
        self.scripts.run = None;
        self.scripts.plan = None;
        self.scripts.plan_pending = false;
        self.scripts.pending_approval = None;
        self.scripts.pending_approval_request_id = None;
    }

    fn advance_audio_tts_duo_generation(&mut self, ctx: &egui::Context) {
        let (project_id, manifest_path, plan_sent, approval_sent, run_sent) = {
            let duo = &self.workspaces.editing_studio_ui.audio_tts_duo;
            (
                duo.project_id.clone(),
                duo.manifest_path.clone(),
                duo.plan_sent,
                duo.approval_sent,
                duo.run_sent,
            )
        };
        if !plan_sent {
            if project_id != self.shell.project_id {
                self.fail_audio_tts_duo_generation(
                    "Le projet actif a changé avant le précontrôle. Reviens au projet d’origine pour relancer le duo.".to_owned(),
                );
                return;
            }
            self.launch_audio_tts_duo_plan(&project_id, &manifest_path);
            return;
        }
        if let Some(run) = self.matching_audio_tts_duo_run(&project_id, &manifest_path) {
            self.consume_audio_tts_duo_run(ctx, run);
        } else if self.audio_tts_duo_plan_ready(&project_id, &manifest_path)
            && !approval_sent
            && !run_sent
        {
            if project_id != self.shell.project_id {
                self.fail_audio_tts_duo_generation(
                    "Le projet actif a changé avant le lancement du duo. Reviens au projet d’origine et relance la génération.".to_owned(),
                );
            } else if self.script_requires_approval() {
                self.launch_audio_tts_duo_approval(&project_id, &manifest_path);
            } else {
                self.launch_audio_tts_duo_run(&project_id, &manifest_path);
            }
        } else if self.scripts.pending_approval.is_none()
            && self.scripts.pending_approval_request_id.is_none()
            && approval_sent
        {
            if self.shell.error.is_some() {
                self.fail_audio_tts_duo_generation(
                    self.shell.error.clone().unwrap_or_else(|| {
                        "La confirmation Desktop du duo a été annulée.".to_owned()
                    }),
                );
            }
        } else if self.scripts.plan.is_some()
            && !self.scripts.plan_pending
            && !approval_sent
            && !run_sent
        {
            self.fail_audio_tts_duo_generation(
                "Le plan de narration duo ne correspond plus au projet ou au manifeste choisi."
                    .to_owned(),
            );
        } else if let Some(run) = self.matching_audio_tts_duo_run(&project_id, &manifest_path) {
            self.consume_audio_tts_duo_run(ctx, run);
        } else if !self.scripts.plan_pending
            && self.scripts.plan.is_none()
            && self.shell.error.is_some()
        {
            self.fail_audio_tts_duo_generation(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "Le précontrôle du duo a échoué.".to_owned()),
            );
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn launch_audio_tts_duo_plan(&mut self, project_id: &str, manifest_path: &str) {
        self.shell.module_action_id = "audio.voice-narration-duo".to_owned();
        self.scripts.selected_id = "audio.voice-narration-duo".to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("manifestPath".to_owned(), manifest_path.to_owned());
        self.scripts.plan = None;
        self.scripts.plan_pending = self.scripts.bridge.is_some();
        self.scripts.plan_project_id = project_id.to_owned();
        self.clear_pending_script_approval();
        self.scripts.stage = 1;
        let inputs = self.scripts_inputs_json();
        let sent = self.send_script_request(
            "scripts.plan",
            "plan",
            serde_json::json!({
                "script_id": "audio.voice-narration-duo",
                "project_id": project_id,
                "inputs": inputs,
            }),
        );
        if sent {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_duo.plan_sent = true;
            editor.audio_tts_notice =
                Some("Plan vérifié; attente de l’exécution contrôlée…".to_owned());
        } else {
            self.fail_audio_tts_duo_generation(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "Le plan de génération duo n’a pas pu démarrer.".to_owned()),
            );
        }
    }

    fn audio_tts_duo_plan_ready(&self, project_id: &str, manifest_path: &str) -> bool {
        self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id")
                .and_then(serde_json::Value::as_str)
                == Some("audio.voice-narration-duo")
                && self.scripts.plan_project_id == project_id
                && plan
                    .pointer("/resolved_inputs/manifestPath")
                    .and_then(serde_json::Value::as_str)
                    == Some(manifest_path)
                && self.script_plan_matches_selection()
        })
    }

    fn launch_audio_tts_duo_approval(&mut self, project_id: &str, manifest_path: &str) {
        let payload = serde_json::json!({
            "script_id": "audio.voice-narration-duo",
            "project_id": project_id,
            "inputs": { "manifestPath": manifest_path },
        });
        self.scripts.pending_approval = Some(payload.clone());
        if self.send_script_request("scripts.approve", "approve", payload) {
            self.workspaces
                .editing_studio_ui
                .audio_tts_duo
                .approval_sent = true;
            self.workspaces.editing_studio_ui.audio_tts_notice =
                Some("Confirmation du script duo transmise au moteur Desktop…".to_owned());
        } else {
            self.fail_audio_tts_duo_generation(self.shell.error.clone().unwrap_or_else(|| {
                "La confirmation du script duo n’a pas pu démarrer.".to_owned()
            }));
        }
    }

    fn launch_audio_tts_duo_run(&mut self, project_id: &str, manifest_path: &str) {
        self.scripts.run = None;
        self.scripts.stage = 3;
        let sent = self.send_script_request(
            "scripts.run",
            "run",
            serde_json::json!({
                "script_id": "audio.voice-narration-duo",
                "project_id": project_id,
                "inputs": { "manifestPath": manifest_path },
            }),
        );
        if !sent {
            self.fail_audio_tts_duo_generation(self.shell.error.clone().unwrap_or_else(|| {
                "La génération du duo n’a pas été transmise au moteur.".to_owned()
            }));
        } else {
            self.workspaces.editing_studio_ui.audio_tts_duo.run_sent = true;
        }
    }

    fn matching_audio_tts_duo_run(
        &self,
        project_id: &str,
        manifest_path: &str,
    ) -> Option<serde_json::Value> {
        let run = self.scripts.run.as_ref()?;
        (run.get("scriptId").and_then(serde_json::Value::as_str)
            == Some("audio.voice-narration-duo")
            && run.get("projectId").and_then(serde_json::Value::as_str) == Some(project_id)
            && run
                .pointer("/inputs/manifestPath")
                .and_then(serde_json::Value::as_str)
                == Some(manifest_path))
        .then(|| run.clone())
    }

    fn consume_audio_tts_duo_run(&mut self, ctx: &egui::Context, run: serde_json::Value) {
        let status = run
            .get("status")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        if !matches!(status, "completed" | "succeeded") {
            let error = run
                .get("error")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Le script de narration duo n’a pas abouti.")
                .to_owned();
            self.fail_audio_tts_duo_generation(error);
            return;
        }
        let output = super::script_stdout_json(&run);
        let Some(output) = output.filter(|output| {
            output.get("status").and_then(serde_json::Value::as_str)
                == Some("awaiting_studio_review")
                && output.get("project_id").and_then(serde_json::Value::as_str)
                    == Some(
                        self.workspaces
                            .editing_studio_ui
                            .audio_tts_duo
                            .project_id
                            .as_str(),
                    )
                && output
                    .get("request_id")
                    .and_then(serde_json::Value::as_str)
                    .is_some()
        }) else {
            self.fail_audio_tts_duo_generation(
                "Le script est terminé, mais sa sortie ne contient pas le reçu Studio attendu."
                    .to_owned(),
            );
            return;
        };
        let request_id = output
            .get("request_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_id = self
            .workspaces
            .editing_studio_ui
            .audio_tts_duo
            .project_id
            .clone();
        let editor = &mut self.workspaces.editing_studio_ui;
        editor.audio_tts_duo.active = false;
        editor.audio_tts_duo.plan_sent = false;
        editor.audio_tts_duo.approval_sent = false;
        editor.audio_tts_duo.run_sent = false;
        editor.audio_tts_duo.pending_result_request_id = Some(request_id);
        editor.audio_tts_duo.result_refresh_attempts = 0;
        editor.audio_tts_status = super::app_state::AudioTtsStatus::Idle;
        editor.audio_tts_error = None;
        editor.audio_tts_notice = Some(
            "Le rendu est terminé; Studio vérifie maintenant son reçu et ses empreintes."
                .to_owned(),
        );
        super::editing_studio_audio_ui::refresh_project_audio_results(ctx, editor, &project_id);
    }

    fn fail_audio_tts_duo_generation(&mut self, error: String) {
        let editor = &mut self.workspaces.editing_studio_ui;
        editor.audio_tts_duo.active = false;
        editor.audio_tts_duo.plan_sent = false;
        editor.audio_tts_duo.approval_sent = false;
        editor.audio_tts_duo.run_sent = false;
        editor.audio_tts_duo.pending_result_request_id = None;
        editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
        editor.audio_tts_error = Some(error);
        editor.audio_tts_notice = None;
    }

    fn launch_audio_tts_preflight_plan(&mut self) {
        let Some(request_path) = self
            .workspaces
            .editing_studio_ui
            .audio_tts_request_path
            .clone()
        else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some("Le chemin de la demande TTS est absent.".to_owned());
            return;
        };
        let request_sha256 = self
            .workspaces
            .editing_studio_ui
            .audio_tts_request_sha256
            .clone();
        if self.shell.project_id != self.workspaces.editing_studio_ui.audio_tts_project_id {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error =
                Some("Le projet actif ne correspond plus à cette demande vocale.".to_owned());
            return;
        }
        self.shell.module_action_id = "audio.tts-preflight".to_owned();
        self.scripts.selected_id = "audio.tts-preflight".to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path.clone());
        self.scripts
            .inputs
            .insert("requestSha256".to_owned(), request_sha256);
        self.scripts.plan = None;
        self.scripts.plan_pending = self.scripts.bridge.is_some();
        self.scripts.plan_project_id = self.shell.project_id.clone();
        self.clear_pending_script_approval();
        self.scripts.stage = 1;
        let inputs = self.scripts_inputs_json();
        let project_id = if self.shell.project_id.is_empty() {
            "desktop-global".to_owned()
        } else {
            self.shell.project_id.clone()
        };
        let sent = self.send_script_request(
            "scripts.plan",
            "plan",
            serde_json::json!({
                "script_id": "audio.tts-preflight",
                "project_id": project_id,
                "inputs": inputs,
            }),
        );
        if sent {
            self.workspaces
                .editing_studio_ui
                .audio_tts_workflow
                .preflight_plan_sent = true;
        } else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "Le précontrôle n’a pas pu démarrer.".to_owned()),
            );
        }
    }

    fn audio_tts_preflight_plan_ready(&self) -> bool {
        self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(|v| v.as_str()) == Some("audio.tts-preflight")
        }) && self.script_plan_matches_selection()
    }

    fn launch_audio_tts_preflight_run(&mut self) {
        self.scripts.run = None;
        self.scripts.stage = 3;
        {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_run = None;
            editor.audio_tts_workflow.receipt_wait_started_at = None;
        }
        let inputs = self.scripts_inputs_json();
        let project_id = if self.shell.project_id.is_empty() {
            "desktop-global".to_owned()
        } else {
            self.shell.project_id.clone()
        };
        let sent = self.send_script_request(
            "scripts.run",
            "run",
            serde_json::json!({
                "script_id": "audio.tts-preflight",
                "project_id": project_id,
                "inputs": inputs,
            }),
        );
        if sent {
            self.workspaces
                .editing_studio_ui
                .audio_tts_workflow
                .preflight_run_sent = true;
        } else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "Le précontrôle n’a pas été envoyé.".to_owned()),
            );
        }
    }

    fn audio_tts_run_matches_current_request(
        &self,
        run: &serde_json::Value,
        script_id: &str,
    ) -> bool {
        let editor = &self.workspaces.editing_studio_ui;
        run.get("scriptId").and_then(serde_json::Value::as_str) == Some(script_id)
            && run.get("projectId").and_then(serde_json::Value::as_str)
                == Some(editor.audio_tts_project_id.as_str())
            && run
                .pointer("/inputs/requestPath")
                .and_then(serde_json::Value::as_str)
                == editor.audio_tts_request_path.as_deref()
            && run
                .pointer("/inputs/requestSha256")
                .and_then(serde_json::Value::as_str)
                == Some(editor.audio_tts_request_sha256.as_str())
    }

    fn ensure_audio_tts_run(&mut self, script_id: &str) -> Option<serde_json::Value> {
        if let Some(run) = self
            .workspaces
            .editing_studio_ui
            .audio_tts_run
            .clone()
            .filter(|run| self.audio_tts_run_matches_current_request(run, script_id))
        {
            return Some(run);
        }
        let run = self
            .scripts
            .run
            .clone()
            .filter(|run| self.audio_tts_run_matches_current_request(run, script_id))?;
        self.process_voice_tts_script_result(&run);
        self.workspaces.editing_studio_ui.audio_tts_run.clone()
    }

    fn consume_audio_tts_preflight_result(&mut self) {
        use super::app_state::AudioTtsStatus;

        let Some(run) = self.ensure_audio_tts_run("audio.tts-preflight") else {
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let status = run
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let (project_id, request_path, request_sha256, request_id, purpose) = {
            let editor = &self.workspaces.editing_studio_ui;
            (
                editor.audio_tts_project_id.clone(),
                editor.audio_tts_request_path.clone(),
                editor.audio_tts_request_sha256.clone(),
                editor.audio_tts_request_id.clone(),
                editor.audio_tts_purpose.clone(),
            )
        };
        if script_id != "audio.tts-preflight"
            || run.get("projectId").and_then(serde_json::Value::as_str) != Some(project_id.as_str())
            || run
                .pointer("/inputs/requestPath")
                .and_then(serde_json::Value::as_str)
                != request_path.as_deref()
            || run
                .pointer("/inputs/requestSha256")
                .and_then(serde_json::Value::as_str)
                != Some(request_sha256.as_str())
        {
            return;
        }
        match status.as_str() {
            "completed" | "succeeded" => {
                let preflight = self.voice.tts_preflight.as_ref().filter(|preflight| {
                    preflight
                        .get("projectId")
                        .and_then(serde_json::Value::as_str)
                        == Some(project_id.as_str())
                        && super::voice_tts_preflight_request_id(preflight) == request_id.as_deref()
                        && preflight
                            .get("requestSha256")
                            .and_then(serde_json::Value::as_str)
                            == Some(request_sha256.as_str())
                        && preflight.get("purpose").and_then(serde_json::Value::as_str)
                            == Some(purpose.as_str())
                });
                if preflight.is_none() && self.voice.tts_error.is_none() {
                    let timed_out = {
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor
                            .audio_tts_workflow
                            .receipt_wait_started_at
                            .get_or_insert_with(Instant::now)
                            .elapsed()
                            >= TTS_PREFLIGHT_RECEIPT_WAIT_TIMEOUT
                    };
                    let editor = &mut self.workspaces.editing_studio_ui;
                    if timed_out {
                        editor.audio_tts_status = AudioTtsStatus::Error;
                        editor.audio_tts_notice = None;
                        editor.audio_tts_error = Some(
                            "Le run Edge TTS est terminé, mais son reçu n’a pas été validé en 60 secondes. Relance « Tester la voix »; aucune synthèse audio n’a été lancée.".to_owned(),
                        );
                        editor.audio_tts_workflow.receipt_wait_started_at = None;
                    } else {
                        editor.audio_tts_notice =
                            Some("Validation du reçu de précontrôle en cours…".to_owned());
                    }
                    return;
                }
                let ready = preflight
                    .and_then(|p| p.get("ready").and_then(serde_json::Value::as_bool))
                    .unwrap_or(false);
                if ready {
                    let editor = &mut self.workspaces.editing_studio_ui;
                    editor.audio_tts_status = AudioTtsStatus::Generating;
                    editor.audio_tts_notice = None;
                    editor.audio_tts_run = None;
                    editor.audio_tts_workflow = Default::default();
                } else {
                    let editor = &mut self.workspaces.editing_studio_ui;
                    editor.audio_tts_status = AudioTtsStatus::Error;
                    editor.audio_tts_notice = None;
                    editor.audio_tts_error =
                        Some(self.voice.tts_error.clone().unwrap_or_else(|| {
                            "Le précontrôle Edge TTS n’a pas validé cette demande.".to_owned()
                        }));
                }
            }
            "cancelled" => {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Idle;
                editor.audio_tts_notice = Some("Précontrôle annulé.".to_owned());
                editor.audio_tts_workflow = Default::default();
            }
            "failed" | "error" => {
                let run_error = run
                    .get("error")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Error;
                editor.audio_tts_notice = None;
                editor.audio_tts_workflow.receipt_wait_started_at = None;
                editor.audio_tts_error = Some(
                    self.voice
                        .tts_error
                        .clone()
                        .or(run_error)
                        .unwrap_or_else(|| "Le précontrôle a échoué.".to_owned()),
                );
            }
            _ => {}
        }
    }

    fn launch_audio_tts_generate_plan(&mut self) {
        let (
            project_id,
            request_path,
            request_sha256,
            request_id,
            purpose,
            text,
            language,
            voice,
            profile,
            settings,
        ) = {
            let editor = &self.workspaces.editing_studio_ui;
            (
                editor.audio_tts_project_id.clone(),
                editor.audio_tts_request_path.clone(),
                editor.audio_tts_request_sha256.clone(),
                editor.audio_tts_request_id.clone(),
                editor.audio_tts_purpose.clone(),
                editor.audio_tts_request_text.clone(),
                editor.audio_tts_language.clone(),
                editor.audio_tts_voice.clone(),
                editor.audio_tts_profile.clone(),
                super::editing_studio_audio_ui::effective_tts_settings(editor),
            )
        };
        let request_matches_voice_state = request_path.as_ref().is_some_and(|path| {
            self.voice
                .tts_request_path
                .as_ref()
                .is_some_and(|voice_path| voice_path.to_string_lossy().as_ref() == path)
        }) && self.voice.tts_request_id
            == request_id.clone().unwrap_or_default()
            && self.voice.tts_request_sha256 == request_sha256
            && self.voice.tts_text == text
            && self.voice.tts_purpose == purpose
            && self.voice.tts_language == language
            && self.voice.tts_voice == voice
            && self.voice.tts_profile == profile
            && self.voice.tts_settings == settings;
        if project_id != self.shell.project_id || !request_matches_voice_state {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                "La demande TTS ou le projet a changé depuis le précontrôle. Recommence le précontrôle.".to_owned(),
            );
            return;
        }
        self.prepare_voice_tts_generation();
        if let Some(err) = self.voice.tts_error.clone() {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(err);
            return;
        }
        let Some(request_path) = request_path else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some("Le chemin de la demande vocale est absent.".to_owned());
            return;
        };
        self.shell.module_action_id = "audio.tts-generate".to_owned();
        self.scripts.selected_id = "audio.tts-generate".to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path);
        self.scripts
            .inputs
            .insert("requestSha256".to_owned(), request_sha256);
        self.scripts.plan = None;
        self.scripts.plan_pending = self.scripts.bridge.is_some();
        self.scripts.plan_project_id = self.shell.project_id.clone();
        self.clear_pending_script_approval();
        self.scripts.stage = 1;
        let inputs = self.scripts_inputs_json();
        let project_id = if self.shell.project_id.is_empty() {
            "desktop-global".to_owned()
        } else {
            self.shell.project_id.clone()
        };
        let sent = self.send_script_request(
            "scripts.plan",
            "plan",
            serde_json::json!({
                "script_id": "audio.tts-generate",
                "project_id": project_id,
                "inputs": inputs,
            }),
        );
        if sent {
            self.workspaces
                .editing_studio_ui
                .audio_tts_workflow
                .generate_plan_sent = true;
        } else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "Le plan TTS n’a pas pu démarrer.".to_owned()),
            );
        }
    }

    fn audio_tts_generate_plan_ready(&self) -> bool {
        self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(|v| v.as_str()) == Some("audio.tts-generate")
        }) && self.script_plan_matches_selection()
    }

    fn launch_audio_tts_generate_approval(&mut self) {
        let inputs = self.scripts_inputs_json();
        let project_id = if self.shell.project_id.is_empty() {
            "desktop-global".to_owned()
        } else {
            self.shell.project_id.clone()
        };
        let payload = serde_json::json!({
            "script_id": "audio.tts-generate",
            "project_id": project_id,
            "inputs": inputs,
        });
        self.scripts.pending_approval = Some(payload.clone());
        let sent = self.send_script_request("scripts.approve", "approve", payload);
        if sent {
            self.workspaces
                .editing_studio_ui
                .audio_tts_workflow
                .generate_approval_sent = true;
        } else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error =
                Some(self.shell.error.clone().unwrap_or_else(|| {
                    "La confirmation du rendu TTS n’a pas pu démarrer.".to_owned()
                }));
        }
    }

    fn audio_tts_generate_approval_ready(&self) -> bool {
        // script_ui.rs injecte approval_id dans pending_approval après le
        // round-trip "scripts.approve" et déclenche lui-même scripts.run.
        // On attend donc que pending_approval soit rempli ET que le plan
        // ait disparu pour considérer l'approbation finalisée.
        let editor = &self.workspaces.editing_studio_ui;
        self.scripts.pending_approval.is_none()
            && self.scripts.run.as_ref().is_some_and(|run| {
                run.get("scriptId").and_then(serde_json::Value::as_str)
                    == Some("audio.tts-generate")
                    && run.get("projectId").and_then(serde_json::Value::as_str)
                        == Some(editor.audio_tts_project_id.as_str())
                    && run
                        .pointer("/inputs/requestPath")
                        .and_then(serde_json::Value::as_str)
                        == editor.audio_tts_request_path.as_deref()
                    && run
                        .pointer("/inputs/requestSha256")
                        .and_then(serde_json::Value::as_str)
                        == Some(editor.audio_tts_request_sha256.as_str())
            })
    }

    fn launch_audio_tts_generate_run(&mut self) {
        self.scripts.run = None;
        self.scripts.stage = 3;
        {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_run = None;
            editor.audio_tts_workflow.receipt_wait_started_at = None;
        }
        let inputs = self.scripts_inputs_json();
        let sent = self.send_script_request(
            "scripts.run",
            "run",
            serde_json::json!({
                "script_id": "audio.tts-generate",
                "project_id": self.shell.project_id,
                "inputs": inputs,
            }),
        );
        if sent {
            self.workspaces
                .editing_studio_ui
                .audio_tts_workflow
                .generate_run_sent = true;
            self.workspaces
                .editing_studio_ui
                .audio_tts_workflow
                .generate_approval_sent = false;
        } else {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_status = super::app_state::AudioTtsStatus::Error;
            editor.audio_tts_error = Some(
                self.shell
                    .error
                    .clone()
                    .unwrap_or_else(|| "La génération TTS n’a pas été envoyée.".to_owned()),
            );
        }
    }

    fn consume_audio_tts_generate_result(&mut self) {
        use super::app_state::AudioTtsStatus;

        let Some(run) = self.ensure_audio_tts_run("audio.tts-generate") else {
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let status = run
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        if script_id != "audio.tts-generate" {
            return;
        }
        let request_matches = {
            let editor = &self.workspaces.editing_studio_ui;
            run.get("projectId").and_then(serde_json::Value::as_str)
                == Some(editor.audio_tts_project_id.as_str())
                && run
                    .pointer("/inputs/requestPath")
                    .and_then(serde_json::Value::as_str)
                    == editor.audio_tts_request_path.as_deref()
                && run
                    .pointer("/inputs/requestSha256")
                    .and_then(serde_json::Value::as_str)
                    == Some(editor.audio_tts_request_sha256.as_str())
                && editor.audio_tts_purpose == editor.audio_tts_result_purpose
                && editor.audio_tts_request_id.is_some()
        };
        if !request_matches {
            return;
        }
        match status.as_str() {
            "completed" | "succeeded" => {
                let validated_receipt = {
                    let editor = &self.workspaces.editing_studio_ui;
                    validated_audio_tts_receipt(
                        &run,
                        &self.shell.operations,
                        &editor.audio_tts_project_id,
                        editor.audio_tts_request_path.as_deref().unwrap_or_default(),
                        &editor.audio_tts_request_sha256,
                        editor.audio_tts_request_id.as_deref().unwrap_or_default(),
                        &editor.audio_tts_result_purpose,
                    )
                };
                let receipt = match validated_receipt {
                    Ok(Some(receipt)) => Some(receipt.clone()),
                    Ok(None) => {
                        if let Some(error) = self.voice.tts_error.clone() {
                            let editor = &mut self.workspaces.editing_studio_ui;
                            editor.audio_tts_status = AudioTtsStatus::Error;
                            editor.audio_tts_notice = None;
                            editor.audio_tts_error = Some(error);
                            editor.audio_tts_workflow.receipt_wait_started_at = None;
                        } else {
                            let timed_out = {
                                let editor = &mut self.workspaces.editing_studio_ui;
                                editor
                                    .audio_tts_workflow
                                    .receipt_wait_started_at
                                    .get_or_insert_with(Instant::now)
                                    .elapsed()
                                    >= TTS_GENERATION_RECEIPT_WAIT_TIMEOUT
                            };
                            if timed_out {
                                let editor = &mut self.workspaces.editing_studio_ui;
                                editor.audio_tts_status = AudioTtsStatus::Error;
                                editor.audio_tts_notice = None;
                                editor.audio_tts_error = Some(
                                    "Le run Edge TTS est terminé, mais l’inscription de son résultat a dépassé 120 secondes. Vérifie le journal de cette exécution avant de relancer la synthèse, pour éviter un doublon.".to_owned(),
                                );
                                editor.audio_tts_workflow.receipt_wait_started_at = None;
                            }
                        }
                        return;
                    }
                    Err(error) => {
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor.audio_tts_status = AudioTtsStatus::Error;
                        editor.audio_tts_notice = None;
                        editor.audio_tts_error = Some(error);
                        editor.audio_tts_workflow.receipt_wait_started_at = None;
                        return;
                    }
                };
                let receipt_matches = receipt.as_ref().is_some_and(|receipt| {
                    let editor = &self.workspaces.editing_studio_ui;
                    let is_batch = receipt.get("format").and_then(serde_json::Value::as_str)
                        == Some("track-content-voice-tts-batch-result-v1");
                    receipt.get("projectId").and_then(serde_json::Value::as_str)
                        == Some(editor.audio_tts_project_id.as_str())
                        && (if is_batch {
                            receipt.get("batchId").and_then(serde_json::Value::as_str)
                                == editor.audio_tts_request_id.as_deref()
                        } else {
                            receipt.get("requestId").and_then(serde_json::Value::as_str)
                                == editor.audio_tts_request_id.as_deref()
                        })
                        && receipt
                            .get("requestSha256")
                            .and_then(serde_json::Value::as_str)
                            == Some(editor.audio_tts_request_sha256.as_str())
                        && receipt.get("purpose").and_then(serde_json::Value::as_str)
                            == Some(editor.audio_tts_result_purpose.as_str())
                });
                if !receipt_matches {
                    let editor = &mut self.workspaces.editing_studio_ui;
                    editor.audio_tts_status = AudioTtsStatus::Error;
                    editor.audio_tts_notice = None;
                    editor.audio_tts_error = Some(
                        "Le reçu TTS ne correspond pas à la demande courante. Le résultat est écarté.".to_owned(),
                    );
                    return;
                }
                let mut variants = Vec::new();
                let mut result_receipt = None;
                let mut result_profile = None;
                let mut result_settings = None;
                let (path, duration_us, result_request_id) = if let Some(receipt) = receipt.as_ref()
                {
                    match receipt.get("format").and_then(serde_json::Value::as_str) {
                        Some("track-content-voice-tts-result-v1") => {
                            let path = receipt
                                .get("outputDir")
                                .and_then(serde_json::Value::as_str)
                                .map(|dir| {
                                    std::path::Path::new(dir)
                                        .join("narration.mp3")
                                        .to_string_lossy()
                                        .into_owned()
                                });
                            let duration = receipt
                                .get("durationSeconds")
                                .and_then(serde_json::Value::as_f64)
                                .map(|seconds| (seconds * 1_000_000.0) as i64);
                            let request_id = receipt
                                .get("requestId")
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned);
                            result_receipt = Some(receipt.clone());
                            (path, duration, request_id)
                        }
                        Some("track-content-voice-tts-batch-result-v1") => {
                            variants = match parse_audio_tts_audition_variants(
                                receipt,
                                &self.workspaces.editing_studio_ui.audio_tts_project_id,
                                &self.workspaces.editing_studio_ui.audio_tts_request_sha256,
                            ) {
                                Ok(variants) => variants,
                                Err(error) => {
                                    let editor = &mut self.workspaces.editing_studio_ui;
                                    editor.audio_tts_status = AudioTtsStatus::Error;
                                    editor.audio_tts_notice = None;
                                    editor.audio_tts_error = Some(error);
                                    return;
                                }
                            };
                            let natural = variants
                                .first()
                                .filter(|variant| variant.profile == "natural");
                            if let Some(variant) = natural {
                                result_profile = Some(variant.profile.clone());
                                result_settings = Some(variant.settings.clone());
                                result_receipt = Some(variant.receipt.clone());
                                (
                                    Some(variant.path.clone()),
                                    variant.duration_us,
                                    Some(variant.request_id.clone()),
                                )
                            } else {
                                variants.clear();
                                (None, None, None)
                            }
                        }
                        _ => (None, None, None),
                    }
                } else {
                    (None, None, None)
                };
                let result_text = self
                    .workspaces
                    .editing_studio_ui
                    .audio_tts_request_text
                    .clone();
                let editor = &mut self.workspaces.editing_studio_ui;
                if let Some(path) = path {
                    if let Some(profile) = result_profile {
                        editor.audio_tts_profile = profile;
                    }
                    if let Some(settings) = result_settings {
                        editor.audio_tts_settings = settings;
                    }
                    editor.audio_tts_result_path = Some(path);
                    editor.audio_tts_result_duration_us = duration_us;
                    editor.audio_tts_result_request_id = result_request_id;
                    editor.audio_tts_result_text = Some(result_text);
                    editor.audio_tts_variants = variants;
                    editor.audio_tts_result_receipt = result_receipt;
                    editor.audio_tts_status = AudioTtsStatus::Ready;
                    editor.audio_tts_run = None;
                    editor.audio_tts_workflow.receipt_wait_started_at = None;
                    if editor.audio_tts_candidate_mode
                        && editor.audio_tts_result_purpose == "narration"
                    {
                        editor.audio_tts_result_approved = true;
                        editor.audio_tts_insert_requested = true;
                        editor.audio_tts_notice = Some(
                            "Génération terminée · dépôt de la prise candidate sur la timeline…"
                                .to_owned(),
                        );
                    } else {
                        editor.audio_tts_notice = Some(
                            if editor.audio_tts_result_purpose == "audition" {
                            "Quatre auditions générées. Compare-les, écoute ton choix en entier puis valide la voix."
                            } else {
                            "Narration générée. Écoute-la en entier puis valide-la pour l’insérer."
                            }
                            .to_owned(),
                        );
                    }
                } else {
                    editor.audio_tts_status = AudioTtsStatus::Error;
                    editor.audio_tts_notice = None;
                    editor.audio_tts_error =
                        Some("Le résultat TTS est indisponible ou mal formaté.".to_owned());
                }
            }
            "cancelled" => {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Idle;
                editor.audio_tts_notice = Some("Génération annulée.".to_owned());
                editor.audio_tts_run = None;
                editor.audio_tts_workflow = Default::default();
            }
            "failed" | "error" => {
                let run_error = run
                    .get("error")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_status = AudioTtsStatus::Error;
                editor.audio_tts_notice = None;
                editor.audio_tts_workflow.receipt_wait_started_at = None;
                editor.audio_tts_error = Some(
                    self.voice
                        .tts_error
                        .clone()
                        .or(run_error)
                        .unwrap_or_else(|| "La génération TTS a échoué.".to_owned()),
                );
            }
            _ => {}
        }
    }

    fn scripts_inputs_json(&self) -> serde_json::Value {
        let map: serde_json::Map<String, serde_json::Value> = self
            .scripts
            .inputs
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::json!(v)))
            .collect();
        serde_json::Value::Object(map)
    }

    fn insert_audio_tts_into_timeline(&mut self, ctx: &egui::Context) {
        use super::app_state::AudioTtsStatus;
        use crate::editing_studio::import_composition_asset;

        if self.workspaces.editing_studio_ui.audio_tts_candidate_mode {
            self.insert_edge_tts_candidate(ctx);
            return;
        }

        let project_result = self
            .workspaces
            .editing_studio_ui
            .audio_tts_project_result
            .clone();
        let active_composition_id = self
            .workspaces
            .editing_studio
            .composition
            .active
            .as_ref()
            .filter(|composition| composition.project_id == self.shell.project_id)
            .map(|composition| composition.composition_id.clone());
        let project_result_approval_valid = project_result.as_ref().is_some_and(|result| {
            active_composition_id.as_deref()
                == Some(
                    self.workspaces
                        .editing_studio_ui
                        .audio_tts_composition_id
                        .as_str(),
                )
                && self
                    .workspaces
                    .editing_studio
                    .composition
                    .active
                    .as_ref()
                    .is_some_and(|composition| {
                        super::editing_studio_audio_ui::project_audio_clip_id(
                            composition,
                            &result.audio.sha256,
                        )
                        .is_none()
                    })
                && active_composition_id
                    .as_deref()
                    .is_some_and(|composition_id| {
                        crate::editing_studio::verify_project_audio_approval(
                            result,
                            &self.shell.project_id,
                            composition_id,
                        )
                        .is_ok()
                    })
        });

        let insertable = {
            let editor = &self.workspaces.editing_studio_ui;
            let composition = self.workspaces.editing_studio.composition.active.as_ref();
            editor.audio_tts_status == AudioTtsStatus::Ready
                && editor.audio_tts_purpose == "narration"
                && editor.audio_tts_result_purpose == "narration"
                && editor.audio_tts_result_approved
                && if project_result.is_some() {
                    project_result_approval_valid
                } else {
                    editor
                        .audio_tts_approved_voice
                        .as_ref()
                        .is_some_and(|approval| {
                            approval.matches(
                                self.shell.project_id.as_str(),
                                &editor.audio_tts_voice,
                                &editor.audio_tts_language,
                                &editor.audio_tts_profile,
                                &super::editing_studio_audio_ui::effective_tts_settings(editor),
                            )
                        })
                }
                && editor.audio_tts_result_path.is_some()
                && editor.audio_tts_result_request_id.is_some()
                && editor.audio_tts_result_matches_request()
                && editor.audio_tts_result_text.as_deref() == Some(editor.audio_tts_text.as_str())
                && editor.audio_tts_project_id == self.shell.project_id
                && composition.is_some_and(|composition| {
                    composition.project_id == self.shell.project_id
                        && project_result.as_ref().map_or(true, |_| {
                            composition.composition_id
                                == self.workspaces.editing_studio_ui.audio_tts_composition_id
                        })
                        && project_result.as_ref().map_or(true, |result| {
                            super::editing_studio_audio_ui::project_audio_clip_id(
                                composition,
                                &result.audio.sha256,
                            )
                            .is_none()
                        })
                        && !editor
                            .audio_tts_inserted_clip_id
                            .as_ref()
                            .is_some_and(|inserted_id| {
                                composition
                                    .audio_clips
                                    .iter()
                                    .any(|clip| &clip.clip_id == inserted_id)
                            })
                })
        };
        if !insertable {
            self.workspaces.editing_studio_ui.audio_tts_error = Some(
                "Seule une narration complète écoutée et validée dans son projet peut être insérée.".to_owned(),
            );
            return;
        }

        let editor = &self.workspaces.editing_studio_ui;
        let Some(ref mp3_path) = editor.audio_tts_result_path else {
            return;
        };
        let mp3_path = mp3_path.clone();
        let narration_text = editor.audio_tts_text.clone();

        let workspace = &mut self.workspaces.editing_studio;
        let project_id = workspace.composition.project_id.clone();
        let playhead_us = workspace.composition.playhead_us;

        let (composition_id, track_id) = match &workspace.composition.active {
            Some(comp) => {
                let track = comp
                    .tracks
                    .iter()
                    .find(|t| super::editing_studio_audio_ui::is_voice_track_name(&t.name));
                let track_id = match track {
                    Some(t) if !t.locked => t.track_id.clone(),
                    Some(_) => {
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor.audio_tts_error = Some(
                            "La piste cible est verrouillée. Déverrouille-la pour insérer."
                                .to_owned(),
                        );
                        return;
                    }
                    None => {
                        let editor = &mut self.workspaces.editing_studio_ui;
                        editor.audio_tts_error =
                            Some("La composition ne possède aucune piste Voix.".to_owned());
                        return;
                    }
                };
                (comp.composition_id.clone(), track_id)
            }
            None => {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_error = Some("Aucune composition active.".to_owned());
                return;
            }
        };

        let source_path = std::path::Path::new(&mp3_path);
        let asset = match import_composition_asset(
            &project_id,
            &composition_id,
            source_path,
            crate::editing_studio::CompositionAssetKind::Audio,
        ) {
            Ok(a) => a,
            Err(msg) => {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_error = Some(format!("Échec d'import du fichier audio : {msg}"));
                return;
            }
        };

        workspace.composition.snapshot_undo_coalesced("tts-insert");
        let comp = workspace.composition.active.as_mut().unwrap();
        match comp.insert_tts_clip(asset, &track_id, playhead_us, &narration_text) {
            Ok((clip_id, actual_start, adjusted)) => {
                workspace.composition.selected_clip_id = Some(clip_id.clone());
                workspace.composition.mark_changed();
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_inserted_clip_id = Some(clip_id);
                editor.audio_tts_error = None;
                if let Some(result) = project_result.as_ref() {
                    match crate::editing_studio::record_project_audio_insertion(
                        result,
                        &project_id,
                        &composition_id,
                    ) {
                        Ok(decision) => {
                            let mut updated_result = result.clone();
                            updated_result.review_status = Some(decision.decision);
                            updated_result.review_composition_id = Some(composition_id.clone());
                            editor.audio_tts_project_result = Some(updated_result);
                            super::editing_studio_audio_ui::update_project_audio_result_review(
                                editor,
                                &result.request_id,
                                "inserted",
                                &composition_id,
                            );
                        }
                        Err(error) => {
                            editor.audio_tts_error = Some(format!(
                                "Le clip est inséré, mais son reçu Studio n’a pas pu mémoriser cette insertion : {error}"
                            ));
                        }
                    }
                }
                if adjusted {
                    editor.audio_tts_notice = Some(format!(
                        "Clip Voix off inséré à {:.2} s (position ajustée pour éviter un chevauchement).",
                        actual_start as f64 / 1_000_000.0
                    ));
                } else {
                    editor.audio_tts_notice = Some(format!(
                        "Clip Voix off inséré à {:.2} s sur la piste Voix.",
                        actual_start as f64 / 1_000_000.0
                    ));
                }
            }
            Err(msg) => {
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_error = Some(msg);
            }
        }
    }

    fn insert_edge_tts_candidate(&mut self, ctx: &egui::Context) {
        use super::app_state::AudioTtsStatus;

        let editor_ui = &self.workspaces.editing_studio_ui;
        if editor_ui.audio_tts_status != AudioTtsStatus::Ready
            || !editor_ui.audio_tts_result_matches_request()
            || editor_ui.audio_tts_result_text.as_deref() != Some(editor_ui.audio_tts_text.as_str())
            || editor_ui.audio_tts_project_id != self.shell.project_id
        {
            self.workspaces.editing_studio_ui.audio_tts_error = Some(
                "La génération a changé depuis le résultat; la prise candidate n’a pas été déposée."
                    .into(),
            );
            return;
        }
        let Some(path) = editor_ui
            .audio_tts_result_path
            .as_deref()
            .map(std::path::PathBuf::from)
        else {
            self.workspaces.editing_studio_ui.audio_tts_error =
                Some("Le fichier généré est introuvable.".into());
            return;
        };
        let Some(generation_id) = editor_ui.audio_tts_result_request_id.clone() else {
            self.workspaces.editing_studio_ui.audio_tts_error =
                Some("La génération Edge TTS n’a pas d’identifiant de prise.".into());
            return;
        };
        let project_id = self.shell.project_id.clone();
        let Some(composition_id) = self
            .workspaces
            .editing_studio
            .composition
            .active
            .as_ref()
            .filter(|composition| composition.project_id == project_id)
            .map(|composition| composition.composition_id.clone())
        else {
            self.workspaces.editing_studio_ui.audio_tts_error =
                Some("Aucun montage actif dans le projet courant.".into());
            return;
        };
        if composition_id != editor_ui.audio_tts_composition_id {
            let editor = &mut self.workspaces.editing_studio_ui;
            editor.audio_tts_insert_requested = false;
            editor.audio_tts_error = Some(
                "Le montage actif a changé pendant la synthèse. La prise n’a pas été déplacée dans un autre montage.".into(),
            );
            return;
        }
        let replace_candidate_clip_id = editor_ui.audio_tts_candidate_replace_clip_id.clone();
        let take = replace_candidate_clip_id
            .as_deref()
            .and_then(|clip_id| {
                self.workspaces
                    .editing_studio
                    .composition
                    .active
                    .as_ref()?
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)?
                    .voiceover_generation
                    .as_ref()
                    .map(|metadata| metadata.take.saturating_add(1))
            })
            .unwrap_or(1);
        let metadata = crate::editing_studio::VoiceoverGenerationMetadata {
            status: crate::editing_studio::VoiceoverCandidateStatus::Candidate,
            provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
            source_text: editor_ui.audio_tts_text.clone(),
            voice: editor_ui.audio_tts_voice.clone(),
            language: editor_ui.audio_tts_language.clone(),
            take,
            generation_id,
            settings: serde_json::json!({
                "profile": editor_ui.audio_tts_profile,
                "values": super::editing_studio_audio_ui::effective_tts_settings(editor_ui),
            }),
        };
        let result = self
            .workspaces
            .editing_studio
            .composition
            .import_voiceover_candidate(
                path,
                &project_id,
                &composition_id,
                metadata,
                replace_candidate_clip_id,
                None,
                ctx,
            );
        match result {
            Ok(()) => {
                super::editing_studio_audio_ui::close_audio_voice_generator(
                    &mut self.workspaces.editing_studio_ui,
                );
                let editor = &mut self.workspaces.editing_studio_ui;
                editor.audio_tts_candidate_replace_clip_id = None;
                editor.audio_tts_insert_requested = false;
                editor.audio_tts_status = AudioTtsStatus::Idle;
                editor.audio_tts_result_path = None;
                editor.audio_tts_result_text = None;
                editor.audio_tts_result_request_id = None;
                editor.audio_tts_result_approved = false;
                editor.audio_tts_inserted_clip_id = None;
                editor.audio_tts_error = None;
                editor.audio_tts_notice =
                    Some("Prise candidate déposée sur la timeline avec sa forme d’onde.".into());
            }
            Err(error) => self.workspaces.editing_studio_ui.audio_tts_error = Some(error),
        }
    }
}

#[cfg(not(windows))]
fn editing_studio_project_picker(
    ui: &mut egui::Ui,
    projects: &[crate::storage::ProjectRegistryProjection],
    selected_project: &mut String,
    ctx: &egui::Context,
    force_open: &mut bool,
    width: f32,
) -> bool {
    let response = egui::ComboBox::from_id_salt("editing-studio-project")
        .selected_text(
            projects
                .iter()
                .find(|project| project.project_id == *selected_project && !project.archived)
                .map(|project| project.title.as_str())
                .unwrap_or("Choisir un projet…"),
        )
        .width(width)
        .show_ui(ui, |ui| {
            for project in projects.iter().filter(|project| !project.archived) {
                ui.selectable_value(selected_project, project.project_id.clone(), &project.title)
                    .on_hover_text(&project.project_id);
            }
        });
    update_project_picker_popup(ctx, &response, force_open)
}

fn studio_editor_label(ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("ÉDITEUR DE MONTAGE")
            .small()
            .strong()
            .color(ACCENT()),
    );
}

pub(super) fn studio_action_bar(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    ctx: &egui::Context,
    editing_view_active: bool,
    allow_wrap: bool,
) {
    ui.with_layout(
        egui::Layout::right_to_left(egui::Align::Center)
            .with_main_wrap(allow_wrap)
            .with_main_align(if allow_wrap {
                egui::Align::Max
            } else {
                egui::Align::Center
            }),
        |ui| {
            composition_export_button(ui, workspace, editing_view_active);
            super::editing_studio_editor_ui::studio_view_visibility_control(
                ui,
                ctx,
                workspace,
                editor_ui,
                super::studio_shell_theme::HEADER_VIEWS_CONTROL_SIZE,
                egui::RectAlign::BOTTOM_END,
            );
        },
    );
}

pub(super) fn composition_export_button(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editing_view_active: bool,
) {
    if workspace.composition_render.running() {
        let cancel_btn = egui::Button::new(
            egui::RichText::new("Annuler le rendu")
                .size(11.5)
                .color(ERROR()),
        )
        .min_size(egui::vec2(120.0, 26.0))
        .corner_radius(egui::CornerRadius::same(5))
        .fill(STATUS_ERROR_BG())
        .stroke(egui::Stroke::new(1.0, ERROR()));
        if ui.add(cancel_btn).clicked() {
            workspace.cancel_composition_render();
        }
        return;
    }
    let has_renderable_content = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            !composition.video_clips.is_empty()
                || !composition.image_clips.is_empty()
                || !composition.text_clips.is_empty()
        });
    let has_valid_revision = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| composition.revision > 0);
    let enabled = editing_view_active
        && has_renderable_content
        && has_valid_revision
        && !workspace.composition.dirty
        && !workspace.composition.saving
        && !workspace.composition.loading
        && !workspace.composition.media_import_pending();
    let export_button = if enabled {
        egui::Button::new(
            egui::RichText::new("⤓ Exporter la timeline")
                .size(11.5)
                .strong()
                .color(ON_ACCENT()),
        )
        .min_size(egui::vec2(136.0, 26.0))
        .corner_radius(egui::CornerRadius::same(5))
        .fill(ACCENT())
        .stroke(egui::Stroke::new(1.0, ACCENT_HOVER()))
    } else {
        egui::Button::new(
            egui::RichText::new("⤓ Exporter la timeline")
                .size(11.5)
                .color(TEXT_DISABLED()),
        )
        .min_size(egui::vec2(136.0, 26.0))
        .corner_radius(egui::CornerRadius::same(5))
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
    };
    let button = ui.add_enabled(enabled, export_button);
    if button.clicked() {
        let _ = workspace.start_composition_render();
    }
    button.on_hover_text(if !editing_view_active {
        "Ouvre Texte/Audio ou Timeline pour exporter le montage actif."
    } else if workspace.composition.media_import_pending() {
        "Attends la fin de l’import des médias avant d’exporter le montage."
    } else if workspace.composition.dirty || workspace.composition.saving {
        "Attends la sauvegarde du montage avant de l’exporter."
    } else if workspace.composition.loading {
        "Attends le chargement du montage avant de l’exporter."
    } else if !has_renderable_content {
        "Ajoute une vidéo, une image ou un titre au montage."
    } else if !has_valid_revision {
        "Enregistre une révision du montage avant de l’exporter."
    } else {
        "Rendre le montage et ajouter la version à Bibliothèque → Rendus."
    });
}

pub(super) fn composition_render_status_ui(ui: &mut egui::Ui, workspace: &StudioWorkspace) {
    let Some(render) = &workspace.composition_render.status else {
        return;
    };
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if render.running {
                    ui.spinner();
                }
                ui.label(egui::RichText::new(&render.message).color(TEXT()));
                if let Some(version) = &render.completed_version {
                    ui.label(
                        egui::RichText::new(format!("Version {}", version.version_number))
                            .small()
                            .color(ACCENT()),
                    );
                }
            });
            if render.running {
                ui.add(egui::ProgressBar::new(render.progress.clamp(0.0, 1.0)).show_percentage());
            }
            if let Some(error) = &render.error {
                ui.colored_label(ERROR(), error);
            }
            if render.completed_version.is_some() {
                ui.small("Le fichier vidéo et son reçu restent enregistrés dans le dossier du montage. La version est aussi disponible dans Bibliothèque → Rendus.");
            }
        });
}

fn review_status_ui(ui: &mut egui::Ui, error: Option<&str>, pending: bool) -> bool {
    if error.is_none() && !pending {
        return false;
    }

    let ctx = ui.ctx().clone();
    let studio_rect = ui.clip_rect();
    let error = error.map(str::to_owned);
    let max_toast_width = (studio_rect.width() - 8.0).clamp(112.0, 180.0);
    let toast_position = studio_rect.right_bottom() - egui::vec2(4.0, 4.0);
    let mut retry_requested = false;
    // Keep the asynchronous status out of the layout and inside the Studio viewport.
    egui::Area::new(egui::Id::new("studio-review-status-toast"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(toast_position)
        .default_size(egui::vec2(140.0, 28.0))
        .constrain_to(studio_rect)
        .interactable(error.is_some())
        .show(&ctx, |ui| {
            ui.set_max_width(max_toast_width);
            let status_color = error
                .as_deref()
                .map(|_| crate::ui_theme::error(ui))
                .unwrap_or_else(|| crate::ui_theme::accent(ui));
            egui::Frame::popup(ui.style())
                .stroke(egui::Stroke::new(1.0, status_color))
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.set_max_width(max_toast_width - 12.0);
                    ui.horizontal(|ui| {
                        if let Some(error) = error.as_deref() {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new("Erreur").small().color(status_color),
                                )
                                .truncate(),
                            )
                            .on_hover_text(error);
                            retry_requested = ui
                                .small_button("Réessayer")
                                .on_hover_text("Réessayer la lecture du Studio")
                                .clicked();
                        } else {
                            ui.add(egui::Spinner::new().size(10.0).color(status_color));
                            ui.add(
                                egui::Label::new(egui::RichText::new("Actualisation…").small())
                                    .truncate(),
                            )
                            .on_hover_text("Actualisation des données du Studio…");
                        }
                    });
                });
        });

    retry_requested
}

#[cfg(not(windows))]
fn update_project_picker_popup(
    ctx: &egui::Context,
    response: &egui::InnerResponse<Option<()>>,
    force_open: &mut bool,
) -> bool {
    if std::mem::take(force_open) {
        egui::Popup::open_id(ctx, response.response.id.with("popup"));
    }
    egui::ComboBox::is_open(ctx, response.response.id)
}

#[cfg(test)]
mod review_status_layout_tests {
    use super::{egui, review_status_ui};

    #[test]
    fn review_status_changes_keep_following_content_position_and_size() {
        let long_error = "Erreur de lecture très longue : ".repeat(40);
        for width in [320.0, 480.0, 1182.0, 1920.0] {
            let ctx = egui::Context::default();
            let mut baseline = None;
            for cycle in 0..10 {
                for (state, error, pending) in [
                    ("idle", None, false),
                    ("pending", None, true),
                    ("error", Some(long_error.as_str()), true),
                ] {
                    let mut geometry = None;
                    let _ = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 1028.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                review_status_ui(ui, error, pending);
                                geometry = Some((ui.next_widget_position(), ui.available_size()));
                            });
                        },
                    );
                    let expected = baseline.get_or_insert(geometry.unwrap());
                    assert_eq!(
                        geometry.unwrap(),
                        *expected,
                        "{width}px, {state}, cycle {cycle}"
                    );
                }
            }
            println!("{width}px: 30 status changes, stable geometry {baseline:?}");
        }
    }
}

#[cfg(test)]
mod validated_audio_tts_receipt_tests {
    use super::{parse_audio_tts_audition_variants, validated_audio_tts_receipt};
    use crate::storage::OperationRecord;
    use serde_json::{Value, json};

    const PROJECT_ID: &str = "project-a";
    const REQUEST_PATH: &str = "C:\\Desktop\\agent-inputs\\voice-tts-batch.json";
    const REQUEST_ID: &str = "batch-a";
    const REQUEST_SHA256: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn completed_operation(receipt_validated: bool) -> OperationRecord {
        OperationRecord {
            operation_id: "voice-agent-run-a".to_owned(),
            project_id: PROJECT_ID.to_owned(),
            draft_id: None,
            tool_id: "voice".to_owned(),
            status: "completed".to_owned(),
            settings: json!({
                "scriptId": "audio.tts-generate",
                "purpose": "audition",
                "requestSha256": REQUEST_SHA256,
                "receiptValidated": receipt_validated,
            }),
            inputs: json!({
                "requestPath": REQUEST_PATH,
                "requestSha256": REQUEST_SHA256,
            }),
            outputs: json!({
                "format": "track-content-voice-tts-batch-result-v1",
                "status": "completed",
                "projectId": PROJECT_ID,
                "batchId": REQUEST_ID,
                "requestSha256": REQUEST_SHA256,
                "purpose": "audition",
            }),
            error: None,
            created_at_ms: 1,
            started_at_ms: Some(1),
            completed_at_ms: Some(2),
            duration_ms: Some(1),
        }
    }

    fn run() -> Value {
        json!({"runId":"run-a"})
    }

    fn batch_receipt() -> Value {
        let results = ["natural", "warm", "clear", "dynamic"]
            .into_iter()
            .map(|profile| {
                json!({
                    "format":"track-content-voice-tts-result-v1",
                    "status":"completed",
                    "projectId":PROJECT_ID,
                    "purpose":"audition",
                    "profile":profile,
                    "requestId":format!("request-{profile}"),
                    "requestSha256":REQUEST_SHA256,
                    "outputDir":format!("C:\\Desktop\\outputs\\{profile}"),
                    "durationSeconds":1.25,
                    "settings":{"rate":0,"pitch":0,"volume":0},
                })
            })
            .collect::<Vec<_>>();
        json!({
            "format":"track-content-voice-tts-batch-result-v1",
            "status":"completed",
            "projectId":PROJECT_ID,
            "purpose":"audition",
            "requestSha256":REQUEST_SHA256,
            "results":results,
        })
    }

    #[test]
    fn waits_for_durable_receipt_registration_before_exposing_results() {
        assert!(
            validated_audio_tts_receipt(
                &run(),
                &[],
                PROJECT_ID,
                REQUEST_PATH,
                REQUEST_SHA256,
                REQUEST_ID,
                "audition",
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn rejects_completed_but_unvalidated_receipts() {
        let operations = [completed_operation(false)];
        assert!(
            validated_audio_tts_receipt(
                &run(),
                &operations,
                PROJECT_ID,
                REQUEST_PATH,
                REQUEST_SHA256,
                REQUEST_ID,
                "audition",
            )
            .is_err()
        );
    }

    #[test]
    fn accepts_only_the_registered_receipt_matching_the_exact_request() {
        let operations = [completed_operation(true)];
        let receipt = validated_audio_tts_receipt(
            &run(),
            &operations,
            PROJECT_ID,
            REQUEST_PATH,
            REQUEST_SHA256,
            REQUEST_ID,
            "audition",
        )
        .unwrap()
        .unwrap();
        assert_eq!(receipt["batchId"], REQUEST_ID);
        assert!(
            validated_audio_tts_receipt(
                &run(),
                &operations,
                PROJECT_ID,
                REQUEST_PATH,
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                REQUEST_ID,
                "audition",
            )
            .is_err()
        );
    }

    #[test]
    fn parses_exactly_four_ordered_unique_audition_variants() {
        let variants =
            parse_audio_tts_audition_variants(&batch_receipt(), PROJECT_ID, REQUEST_SHA256)
                .unwrap();
        assert_eq!(
            variants
                .iter()
                .map(|variant| variant.profile.as_str())
                .collect::<Vec<_>>(),
            ["natural", "warm", "clear", "dynamic"]
        );
        assert_eq!(variants[0].request_id, "request-natural");
        assert!(variants[0].path.ends_with("natural\\narration.mp3"));
        assert_eq!(variants[0].duration_us, Some(1_250_000));
        assert!(!variants.iter().any(|variant| variant.listened));
    }

    #[test]
    fn rejects_incomplete_reordered_or_duplicate_audition_variants() {
        let mut incomplete = batch_receipt();
        incomplete["results"].as_array_mut().unwrap().pop();
        assert!(
            parse_audio_tts_audition_variants(&incomplete, PROJECT_ID, REQUEST_SHA256,).is_err()
        );

        let mut reordered = batch_receipt();
        reordered["results"].as_array_mut().unwrap().swap(0, 1);
        assert!(
            parse_audio_tts_audition_variants(&reordered, PROJECT_ID, REQUEST_SHA256,).is_err()
        );

        let mut duplicate = batch_receipt();
        let duplicated_id = duplicate["results"][0]["requestId"].clone();
        duplicate["results"][1]["requestId"] = duplicated_id;
        assert!(
            parse_audio_tts_audition_variants(&duplicate, PROJECT_ID, REQUEST_SHA256,).is_err()
        );
    }
}
