use std::time::{Duration, Instant};

use super::editing_studio_render_ui::{StudioAction, apply_studio_action};
use super::editing_studio_theme::{
    ACCENT, APP_BG, ERROR, ON_ACCENT, PANEL, SEPARATOR, TEXT, install_fonts,
};
use super::{Screen, TrackContentApp, egui};
use crate::editing_studio::{AudioClipKind, Workspace as StudioWorkspace};

const COMPACT_HEADER_WIDTH: f32 = 1000.0;
const STACKED_HEADER_WIDTH: f32 = 520.0;
const COMPACT_HEADER_SUBTITLE_WIDTH: f32 = 780.0;
const INLINE_HEADER_MIN_WIDTH: f32 = 1400.0;
const INLINE_HEADER_HEIGHT: f32 = 30.0;
#[cfg(windows)]
// Reserve room for the capped 420 pt project title, Timeline's extra panel
// controls, the shared action group and their spacing before using one row.
pub(super) const MERGED_TOOLBAR_SINGLE_ROW_MIN_WIDTH: f32 = 1800.0;
#[cfg(windows)]
// The Montage vidéo toolbar has fewer local controls than Timeline, so it can
// match the reference composition at a narrower useful viewport.
pub(super) const MONTAGE_VIDEO_SINGLE_ROW_MIN_WIDTH: f32 = 1440.0;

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
        .layout_no_wrap(title.to_owned(), egui::FontId::proportional(14.0), TEXT)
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
    ui: &egui::Ui,
    workspace: &StudioWorkspace,
    editor_ui: &super::app_state::EditingStudioUiState,
) -> bool {
    #[cfg(windows)]
    {
        let threshold = if editor_ui.view == super::app_state::EditingStudioView::TextAudio {
            MONTAGE_VIDEO_SINGLE_ROW_MIN_WIDTH
        } else {
            MERGED_TOOLBAR_SINGLE_ROW_MIN_WIDTH
        };
        ui.available_width() >= threshold
            && super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(
                workspace, editor_ui,
            )
    }
    #[cfg(not(windows))]
    {
        let _ = (ui, workspace, editor_ui);
        false
    }
}

impl TrackContentApp {
    pub(super) fn editing_studio_screen(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
    ) -> (Option<egui::Rect>, bool) {
        let studio_content_rect = ui.max_rect();
        install_fonts(ctx);
        let central_panel_rect =
            egui::Frame::central_panel(&ui.style()).outer_rect(studio_content_rect);
        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, APP_BG);
        super::editing_studio_editor_ui::apply_studio_theme(ui);
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
        self.handle_studio_shortcuts(ctx);
        #[cfg(all(not(windows), feature = "gui-diagnostics"))]
        let mut force_open_project_picker =
            std::mem::take(&mut self.diagnostic_open_project_picker);
        #[cfg(all(not(windows), not(feature = "gui-diagnostics")))]
        let mut force_open_project_picker = false;
        let projects = self.project_catalog.registry_projects.clone();
        let active_project_title = self.shell.project_title.clone();
        let workspaces = &mut self.workspaces;
        let workspace = &mut workspaces.editing_studio;
        let editor_ui = &mut workspaces.editing_studio_ui;
        editor_ui.context_share.poll(ctx);
        let composition_preview_active = !editor_ui.design_board_open
            && matches!(
                editor_ui.view,
                super::app_state::EditingStudioView::TextAudio
                    | super::app_state::EditingStudioView::Timeline
                    | super::app_state::EditingStudioView::TextAudioWorkshop
            );
        if workspace.composition_preview_active != composition_preview_active {
            workspace.player_error = None;
        }
        workspace.composition_preview_active = composition_preview_active;
        workspace
            .composition
            .ensure_loaded(&workspace.project_id, ctx);
        workspace.poll_workers(ctx);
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
        let merge_header_into_view = cfg!(windows)
            && super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(
                workspace, editor_ui,
            );
        let header_item_spacing_y = ui.spacing().item_spacing.y;
        if page_width >= INLINE_HEADER_MIN_WIDTH && !merge_header_into_view {
            ui.spacing_mut().item_spacing.y = 0.0;
        }
        let compact = page_width < COMPACT_HEADER_WIDTH;
        let editing_view_active = matches!(
            editor_ui.view,
            super::app_state::EditingStudioView::TextAudio
                | super::app_state::EditingStudioView::Timeline
                | super::app_state::EditingStudioView::TextAudioWorkshop
        );
        let subtitle = match editor_ui.view {
            super::app_state::EditingStudioView::TextAudio => {
                "Montage vidéo · pistes texte et audio"
            }
            super::app_state::EditingStudioView::Timeline => "Montage vidéo · timeline",
            super::app_state::EditingStudioView::TextAudioWorkshop => {
                "Texte & audio · atelier de narration, mouvement et son"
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
                    studio_action_bar(
                        ui,
                        workspace,
                        editor_ui,
                        ctx,
                        editing_view_active,
                        StudioActionOrder::Compact,
                        true,
                    );
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    studio_editor_label(ui);
                    studio_action_bar(
                        ui,
                        workspace,
                        editor_ui,
                        ctx,
                        editing_view_active,
                        StudioActionOrder::Compact,
                        true,
                    );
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
                    studio_action_bar(
                        ui,
                        workspace,
                        editor_ui,
                        ctx,
                        editing_view_active,
                        StudioActionOrder::Wide,
                        false,
                    );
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
                studio_action_bar(
                    ui,
                    workspace,
                    editor_ui,
                    ctx,
                    editing_view_active,
                    StudioActionOrder::Wide,
                    true,
                );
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
        ui.spacing_mut().item_spacing.y = header_item_spacing_y;

        if !super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(workspace, editor_ui) {
            composition_render_status_ui(ui, workspace);
        }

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
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(
                    super::editing_studio_theme::RADIUS_PANEL,
                ))
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.heading(egui::RichText::new("Choisissez un projet existant").color(TEXT));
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
            studio_content_rect,
            &active_project_title,
        );
        if choose_file {
            workspace.request_import_file(ctx);
        }
        super::editing_studio_render_ui::batch_confirmation_window(ctx, workspace);
        super::editing_studio_render_ui::import_confirmation_window(ctx, workspace);
        super::editing_studio_render_ui::info_window(ctx, workspace);
        super::editing_studio_render_ui::edit_history_window(ctx, workspace);
        workspace.refresh(false);
        workspace.poll_review_reads(ctx);
        let popup_open =
            project_picker_open || editor_ui.library_drawer_open || editor_ui.design_board_open;
        self.flush_studio_draft();
        if self.shell.layout_preferences.panel_visible {
            let right_margin = egui::Rect::from_min_max(
                egui::pos2(studio_content_rect.right(), central_panel_rect.top()),
                central_panel_rect.right_bottom(),
            );
            if right_margin.is_positive() {
                ui.painter()
                    .rect_filled(right_margin, egui::CornerRadius::ZERO, APP_BG);
            }
        }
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
                !editor.design_board_open
                    && matches!(
                        editor.view,
                        super::app_state::EditingStudioView::TextAudio
                            | super::app_state::EditingStudioView::Timeline
                            | super::app_state::EditingStudioView::TextAudioWorkshop
                    )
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
            .color(ACCENT),
    );
}

#[derive(Clone, Copy)]
pub(super) enum StudioActionOrder {
    Wide,
    Compact,
}

pub(super) fn studio_action_bar(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    ctx: &egui::Context,
    editing_view_active: bool,
    order: StudioActionOrder,
    allow_wrap: bool,
) {
    let project_available = !workspace.project_id.is_empty();
    ui.with_layout(
        egui::Layout::right_to_left(egui::Align::Center)
            .with_main_wrap(allow_wrap)
            .with_main_align(if allow_wrap {
                egui::Align::Max
            } else {
                egui::Align::Center
            }),
        |ui| {
            if matches!(order, StudioActionOrder::Wide) {
                composition_export_button(ui, workspace, editing_view_active);
                toggle_studio_library(
                    ui,
                    project_available,
                    &mut editor_ui.library_drawer_open,
                    false,
                );
                ui.add_enabled_ui(project_available, |ui| {
                    composition_import_menu(ui, workspace, ctx);
                });
                super::editing_studio_editor_ui::studio_view_visibility_control(
                    ui, ctx, workspace, editor_ui,
                );
            } else {
                composition_export_button(ui, workspace, editing_view_active);
                toggle_studio_library(
                    ui,
                    project_available,
                    &mut editor_ui.library_drawer_open,
                    true,
                );
                ui.add_enabled_ui(project_available, |ui| {
                    composition_import_menu(ui, workspace, ctx);
                });
                super::editing_studio_editor_ui::studio_view_visibility_control(
                    ui, ctx, workspace, editor_ui,
                );
            }
        },
    );
}

fn toggle_studio_library(
    ui: &mut egui::Ui,
    project_available: bool,
    library_drawer_open: &mut bool,
    small: bool,
) {
    if project_available {
        let response = if small {
            ui.small_button("Bibliothèque")
        } else {
            ui.button("Bibliothèque")
        };
        if response.clicked() {
            *library_drawer_open = !*library_drawer_open;
        }
    }
}

fn composition_import_menu(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    ui.menu_button("Importer des médias", |ui| {
        if ui.button("Vidéo source MP4…").clicked() {
            workspace.composition.request_video_import(ctx);
            ui.close();
        }
        ui.separator();
        for (kind, label) in [
            (AudioClipKind::Voiceover, "Voix off…"),
            (AudioClipKind::Music, "Musique…"),
            (AudioClipKind::Effect, "Effet sonore…"),
        ] {
            if ui.button(label).clicked() {
                workspace.composition.request_audio_import(kind, ctx);
                ui.close();
            }
        }
    });
}

fn composition_export_button(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editing_view_active: bool,
) {
    if workspace.composition_render.running() {
        if ui.button("Annuler le rendu").clicked() {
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
    let button = if enabled {
        ui.add(
            egui::Button::new(egui::RichText::new("Exporter la timeline").color(ON_ACCENT))
                .fill(ACCENT)
                .stroke(egui::Stroke::NONE),
        )
    } else {
        ui.add_enabled(false, egui::Button::new("Exporter la timeline"))
    };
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
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if render.running {
                    ui.spinner();
                }
                ui.label(egui::RichText::new(&render.message).color(TEXT));
                if let Some(version) = &render.completed_version {
                    ui.label(
                        egui::RichText::new(format!("Version {}", version.version_number))
                            .small()
                            .color(ACCENT),
                    );
                }
            });
            if render.running {
                ui.add(egui::ProgressBar::new(render.progress.clamp(0.0, 1.0)).show_percentage());
            }
            if let Some(error) = &render.error {
                ui.colored_label(ERROR, error);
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
