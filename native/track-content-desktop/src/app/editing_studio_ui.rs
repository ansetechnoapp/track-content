use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use super::{Screen, TrackContentApp, egui};
use crate::editing_studio::{
    Comment, ReviewFilter, StudioStore, Version, Workspace as StudioWorkspace,
};

const COMPACT_WIDTH: f32 = 1100.0;

pub(super) const STUDIO_CANVAS: egui::Color32 = egui::Color32::from_rgb(14, 20, 22);
pub(super) const STUDIO_BORDER: egui::Color32 = egui::Color32::from_rgb(54, 69, 70);
pub(super) const STUDIO_ACCENT: egui::Color32 = egui::Color32::from_rgb(16, 156, 128);

impl TrackContentApp {
    pub(super) fn editing_studio_screen(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
    ) -> (Option<egui::Rect>, bool, bool) {
        let studio_content_rect = ui.max_rect();
        let central_panel_rect =
            egui::Frame::central_panel(&ui.style()).outer_rect(studio_content_rect);
        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, STUDIO_CANVAS);
        super::editing_studio_editor_ui::apply_studio_theme(ui);
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
        self.handle_studio_shortcuts(ctx);
        #[cfg(feature = "gui-diagnostics")]
        let mut force_open_project_picker =
            std::mem::take(&mut self.diagnostic_open_project_picker);
        #[cfg(not(feature = "gui-diagnostics"))]
        let mut force_open_project_picker = false;
        let projects = self.project_catalog.registry_projects.clone();
        let workspaces = &mut self.workspaces;
        let workspace = &mut workspaces.editing_studio;
        let editor_ui = &mut workspaces.editing_studio_ui;
        workspace.poll_workers(ctx);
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
        if workspace.event_poll_at.elapsed() >= Duration::from_secs(1) {
            workspace.event_poll_at = Instant::now();
            match StudioStore::open().and_then(|store| store.latest_event_id()) {
                Ok(event_id) if event_id != workspace.last_event_id => {
                    workspace.last_event_id = event_id;
                    workspace.refresh(true);
                    workspace.refresh_correction_review();
                }
                Ok(_) => {}
                Err(error) => workspace.refresh_error = Some(error),
            }
        }
        let mut selected_project = workspace.project_id.clone();
        let page_width = ui.available_width().max(1.0);
        let compact = page_width < COMPACT_WIDTH;
        let mut project_picker_open = false;
        if compact {
            ui.horizontal(|ui| {
                ui.heading("Studio de montage");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.small("PROJET ACTIF");
                        let response = egui::ComboBox::from_id_salt("editing-studio-project")
                            .selected_text(
                                projects
                                    .iter()
                                    .find(|project| {
                                        project.project_id == selected_project && !project.archived
                                    })
                                    .map(|project| project.title.as_str())
                                    .unwrap_or("Choisir un projet…"),
                            )
                            .width((page_width * 0.28).clamp(180.0, 260.0))
                            .show_ui(ui, |ui| {
                                for project in projects.iter().filter(|project| !project.archived) {
                                    ui.selectable_value(
                                        &mut selected_project,
                                        project.project_id.clone(),
                                        &project.title,
                                    )
                                    .on_hover_text(&project.project_id);
                                }
                            });
                        project_picker_open = update_project_picker_popup(
                            ctx,
                            &response,
                            &mut force_open_project_picker,
                        );
                    });
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("ÉDITEUR PROPOSÉ")
                        .small()
                        .strong()
                        .color(egui::Color32::from_rgb(105, 220, 191)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled(false, egui::Button::new("Exporter la timeline"))
                        .on_hover_text("L’export sera disponible avec le moteur d’édition.");
                    ui.add_enabled(false, egui::Button::new("Importer des médias"))
                        .on_hover_text("L’import sera disponible avec la bibliothèque Assets.");
                    if !workspace.project_id.is_empty() && ui.small_button("Bibliothèque").clicked()
                    {
                        editor_ui.library_drawer_open = !editor_ui.library_drawer_open;
                    }
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.heading("Studio de montage");
                    ui.label(
                        egui::RichText::new(if workspace.current_version().is_some() {
                            "Espace de travail · rendu sélectionné"
                        } else {
                            "Espace de travail · aucun rendu sélectionné"
                        })
                        .weak(),
                    );
                });
                ui.add_space((page_width * 0.095).clamp(96.0, 150.0));
                ui.vertical(|ui| {
                    ui.small("PROJET ACTIF");
                    let response = egui::ComboBox::from_id_salt("editing-studio-project")
                        .selected_text(
                            projects
                                .iter()
                                .find(|project| {
                                    project.project_id == selected_project && !project.archived
                                })
                                .map(|project| project.title.as_str())
                                .unwrap_or("Choisir un projet…"),
                        )
                        .width((page_width * 0.24).clamp(185.0, 380.0))
                        .show_ui(ui, |ui| {
                            for project in projects.iter().filter(|project| !project.archived) {
                                ui.selectable_value(
                                    &mut selected_project,
                                    project.project_id.clone(),
                                    &project.title,
                                )
                                .on_hover_text(&project.project_id);
                            }
                        });
                    project_picker_open =
                        update_project_picker_popup(ctx, &response, &mut force_open_project_picker);
                });
                ui.add_space(24.0);
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(27, 75, 64))
                    .corner_radius(egui::CornerRadius::same(7))
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Éditeur proposé")
                                .strong()
                                .color(egui::Color32::from_rgb(177, 243, 224)),
                        );
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !workspace.project_id.is_empty() && ui.button("Bibliothèque").clicked() {
                        editor_ui.library_drawer_open = !editor_ui.library_drawer_open;
                    }
                    ui.add_enabled(false, egui::Button::new("Exporter la timeline"))
                        .on_hover_text("L’export sera disponible avec le moteur d’édition.");
                    ui.add_enabled(false, egui::Button::new("Importer des médias"))
                        .on_hover_text("L’import sera disponible avec la bibliothèque Assets.");
                });
            });
        }
        ui.add_space(8.0);
        ui.separator();

        if selected_project != workspace.project_id {
            editor_ui.library_drawer_open = false;
            if workspace.use_project(&selected_project) {
                workspace.refresh(true);
            }
        }
        if let Some(error) = workspace.refresh_error.as_deref() {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = workspace.notice.clone() {
            ui.horizontal(|ui| {
                ui.label(notice);
                if ui.small_button("Fermer").clicked() {
                    workspace.notice = None;
                }
            });
        }
        if workspace.project_id.is_empty() {
            editor_ui.library_drawer_open = false;
            egui::Frame::group(ui.style())
                .fill(egui::Color32::from_rgb(22, 31, 33))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(54, 69, 70)))
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.heading(
                        egui::RichText::new("Choisissez un projet existant")
                            .color(egui::Color32::from_rgb(231, 239, 236)),
                    );
                    ui.label("Le Studio reprend les projets du registre canonique.");
                    if ui.button("Ouvrir les projets").clicked() {
                        self.navigate_to_primary(Screen::Projects);
                    }
                });
            return (None, project_picker_open, false);
        }

        let (reader_rect, choose_file, continue_to_agents) =
            super::editing_studio_editor_ui::render_editor_workspace(ui, ctx, workspace, editor_ui);
        if choose_file {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Vidéo MP4", &["mp4"])
                .pick_file()
            {
                workspace.import_path = Some(path);
                workspace.import_target_new = workspace.render_id.is_empty();
                workspace.import_render_id = workspace.render_id.clone();
                workspace.import_render_name.clear();
                workspace.import_dialog_open = true;
                workspace.import_feedback = None;
            }
        }
        batch_confirmation_window(ctx, workspace);
        import_confirmation_window(ctx, workspace);
        info_window(ctx, workspace);
        edit_history_window(ctx, workspace);
        workspace.refresh(false);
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
                    .rect_filled(right_margin, egui::CornerRadius::ZERO, STUDIO_CANVAS);
            }
        }
        (reader_rect, popup_open, continue_to_agents)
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
            apply_studio_action(&mut self.workspaces.editing_studio, action);
            ctx.request_repaint();
        }
    }
}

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

#[derive(Clone, Copy)]
enum StudioAction {
    PlayPause,
    Step(i64),
    Second(f64),
    First,
    Last,
    Comment,
}

fn apply_studio_action(workspace: &mut StudioWorkspace, action: StudioAction) {
    match action {
        StudioAction::PlayPause => {
            let _ = workspace.player.command(
                if workspace.is_playing {
                    "pause"
                } else {
                    "play"
                },
                None,
            );
        }
        StudioAction::Step(delta) => {
            let index = workspace.current_frame_index as i64 + delta;
            if index >= 0 {
                workspace.seek_frame(index as u64);
            }
        }
        StudioAction::Second(delta) => {
            workspace.seek_seconds(workspace.current_time_seconds + delta)
        }
        StudioAction::First => workspace.seek_frame(0),
        StudioAction::Last => {
            if let Some(index) = workspace.frame_index.as_ref() {
                workspace.seek_frame(index.points.len().saturating_sub(1) as u64);
            }
        }
        StudioAction::Comment => workspace.request_comment(),
    }
}

pub(super) fn render_list_ui(ui: &mut egui::Ui, workspace: &mut StudioWorkspace, query: &str) {
    ui.horizontal(|ui| {
        ui.heading("Rendus");
        ui.label(workspace.renders.len().to_string());
    });
    ui.separator();
    if workspace.renders.is_empty() {
        ui.label("Aucun rendu présenté pour ce projet.");
        ui.add_space(8.0);
        ui.small("Un agent peut présenter une version avec la commande editing-studio present, ou vous pouvez ajouter un fichier local.");
    } else if !query.trim().is_empty()
        && !workspace
            .renders
            .iter()
            .any(|render| render.name.to_lowercase().contains(&query.to_lowercase()))
    {
        ui.label("Aucun rendu ne correspond à la recherche.");
    }
    egui::ScrollArea::vertical()
        .id_salt("studio-renders-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let renders = workspace
                .renders
                .iter()
                .filter(|render| render.name.to_lowercase().contains(&query.to_lowercase()))
                .cloned()
                .collect::<Vec<_>>();
            for render in renders {
                let selected = render.render_id == workspace.render_id;
                egui::Frame::group(ui.style())
                    .fill(if selected {
                        ui.visuals().selection.bg_fill
                    } else {
                        ui.visuals().faint_bg_color
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if ui.selectable_label(selected, &render.name).clicked() {
                            workspace.select_render(&render.render_id);
                        }
                        if let Some(version) = render.latest_version.as_ref() {
                            if let Some(texture) = workspace
                                .thumbnail_paths
                                .get(&version.version_id)
                                .and_then(|path| workspace.preview_textures.get(path))
                            {
                                let source = texture.size_vec2();
                                let scale = (148.0 / source.x).min(84.0 / source.y).min(1.0);
                                ui.image((texture.id(), source * scale));
                            } else {
                                ui.small(
                                    if workspace.thumbnail_attempted.contains(&version.version_id) {
                                        "Miniature indisponible"
                                    } else {
                                        "Miniature en préparation…"
                                    },
                                );
                            }
                        }
                        ui.small(format!(
                            "{} version(s) · {} remarque(s) ouverte(s)",
                            render
                                .latest_version
                                .as_ref()
                                .map_or(0, |version| version.version_number as usize),
                            render.open_comment_count
                        ));
                        if selected {
                            ui.separator();
                            for version in workspace.versions.clone() {
                                let active = workspace.version_id == version.version_id;
                                let state = version_state_label(workspace, &version);
                                let label = format!("Version {} · {state}", version.version_number);
                                if ui.selectable_label(active, label).clicked() && !active {
                                    workspace.select_version(&version.version_id);
                                }
                                ui.small(format!(
                                    "{} · {} × {} · {}",
                                    format_duration(version.duration_seconds()),
                                    version.width,
                                    version.height,
                                    if version.origin == "user" {
                                        "ajout local"
                                    } else {
                                        "agent"
                                    }
                                ));
                                ui.small(format!(
                                    "Présentée le {}",
                                    format_local_datetime(version.created_at_ms)
                                ));
                            }
                            if let Some(version) = workspace.current_version().cloned() {
                                if ui.button("Ouvrir").clicked() {
                                    workspace.open_version(&version.version_id);
                                }
                                if ui.button("Enregistrer une copie…").clicked() {
                                    export_version(workspace, &version);
                                }
                                if ui.button("Voir les informations").clicked() {
                                    workspace.info_dialog_version =
                                        Some(version.version_id.clone());
                                }
                            }
                        }
                    });
                ui.add_space(6.0);
            }
        });
}

pub(super) fn reader_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    height: f32,
) -> Option<egui::Rect> {
    let selected = workspace.current_version().cloned();
    let available_width = ui.available_width().max(1.0);
    let available_height = ui.available_height().min(height);
    let max_video_height = (available_height - 130.0).max(72.0);
    let video_height = max_video_height.min(available_width * 9.0 / 16.0);
    let video_width = (video_height * 16.0 / 9.0).min(available_width);
    let horizontal_inset = ((available_width - video_width) * 0.5).max(0.0);
    ui.add_space(4.0);
    let mut video_rect = egui::Rect::NOTHING;
    ui.horizontal(|ui| {
        ui.add_space(horizontal_inset);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(video_width, video_height), egui::Sense::hover());
        video_rect = rect;
    });
    ui.painter().rect_filled(
        video_rect,
        egui::CornerRadius::same(5),
        egui::Color32::from_rgb(15, 20, 21),
    );
    if let Some(version) = &selected
        && let Some(texture) = workspace
            .thumbnail_paths
            .get(&version.version_id)
            .and_then(|path| workspace.preview_textures.get(path))
    {
        ui.painter().image(
            texture.id(),
            video_rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
    ui.painter().rect_stroke(
        video_rect,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, egui::Color32::from_rgb(55, 69, 69)),
        egui::StrokeKind::Inside,
    );
    if selected.is_none() {
        ui.painter().text(
            video_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Sélectionnez ou présentez un rendu",
            egui::FontId::proportional(14.0),
            egui::Color32::from_rgb(168, 183, 181),
        );
    }
    if selected.is_some() && workspace.player_error.is_some() {
        ui.painter().text(
            video_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Le lecteur n’est pas disponible. Consultez l’erreur au-dessus.",
            egui::FontId::proportional(13.0),
            ui.visuals().error_fg_color,
        );
    }
    let player_available = selected.is_some();
    let controls_bounds = egui::Rect::from_min_size(
        egui::pos2(video_rect.left(), ui.next_widget_position().y),
        egui::vec2(video_width, ui.available_height()),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(controls_bounds)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(video_width);
            ui.set_clip_rect(controls_bounds);
            let controls_frame = egui::Frame::new()
                .fill(egui::Color32::from_rgb(25, 35, 37))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(54, 69, 70)))
                .corner_radius(egui::CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().button_padding = egui::vec2(5.0, 2.0);
                    ui.spacing_mut().interact_size.y = 25.0;
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                player_available,
                                egui::Button::new(if workspace.is_playing { "Ⅱ" } else { "▶" })
                                    .min_size(egui::vec2(30.0, 26.0)),
                            )
                            .on_hover_text("Lecture ou pause · Espace")
                            .clicked()
                        {
                            apply_studio_action(workspace, StudioAction::PlayPause);
                        }
                        if ui
                            .add_enabled(
                                player_available,
                                egui::Button::new("|◀").min_size(egui::vec2(32.0, 26.0)),
                            )
                            .on_hover_text("Revenir au début · Début")
                            .clicked()
                        {
                            workspace.seek_frame(0);
                        }
                        if ui
                            .add_enabled(
                                player_available,
                                egui::Button::new("▶|").min_size(egui::vec2(32.0, 26.0)),
                            )
                            .on_hover_text("Aller à la dernière image · Fin")
                            .clicked()
                        {
                            if let Some(index) = workspace.frame_index.as_ref() {
                                workspace.seek_frame(index.points.len().saturating_sub(1) as u64);
                            }
                        }
                        if ui
                            .add_enabled(
                                player_available,
                                egui::Button::new("‹").min_size(egui::vec2(28.0, 26.0)),
                            )
                            .on_hover_text("Image précédente")
                            .clicked()
                        {
                            apply_studio_action(workspace, StudioAction::Step(-1));
                        }
                        if ui
                            .add_enabled(
                                player_available,
                                egui::Button::new("›").min_size(egui::vec2(28.0, 26.0)),
                            )
                            .on_hover_text("Image suivante")
                            .clicked()
                        {
                            apply_studio_action(workspace, StudioAction::Step(1));
                        }
                        if ui
                            .add_enabled(player_available, egui::Button::new("− 1 s"))
                            .clicked()
                        {
                            workspace.seek_seconds(workspace.current_time_seconds - 1.0);
                        }
                        if ui
                            .add_enabled(player_available, egui::Button::new("＋ 1 s"))
                            .clicked()
                        {
                            workspace.seek_seconds(workspace.current_time_seconds + 1.0);
                        }
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · image {}",
                                format_timestamp(workspace.current_time_seconds),
                                workspace.current_frame_index + 1
                            ))
                            .monospace()
                            .small()
                            .strong(),
                        );
                    });
                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 30.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().slider_width = 82.0;
                            if ui
                                .add_enabled(player_available, egui::Button::new("100 %"))
                                .clicked()
                            {
                                let _ = workspace.player.command("actual", None);
                            }
                            if ui
                                .add_enabled(
                                    player_available,
                                    egui::Button::new("Cadre").min_size(egui::vec2(44.0, 26.0)),
                                )
                                .on_hover_text("Adapter au cadre")
                                .clicked()
                            {
                                let _ = workspace.player.command("fit", None);
                            }
                            if ui
                                .add_enabled(
                                    player_available,
                                    egui::Button::new(if workspace.muted { "Muet" } else { "Son" }),
                                )
                                .clicked()
                            {
                                workspace.muted = !workspace.muted;
                                let _ = workspace
                                    .player
                                    .command("mute", Some(if workspace.muted { 1.0 } else { 0.0 }));
                            }
                            let volume = ui.add_enabled(
                                player_available,
                                egui::Slider::new(&mut workspace.volume, 0.0..=1.0)
                                    .show_value(false)
                                    .max_decimals(1)
                                    .trailing_fill(true)
                                    .clamping(egui::SliderClamping::Always)
                                    .step_by(0.05),
                            );
                            if volume.changed() {
                                let _ = workspace
                                    .player
                                    .command("volume", Some(workspace.volume as f64));
                            }
                            ui.small("Volume");
                        },
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut workspace.time_entry)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(96.0)
                                .hint_text("00:12.433"),
                        );
                        if response.changed() {
                            workspace.editing_time_entry = true;
                        }
                        if response.lost_focus() {
                            workspace.editing_time_entry = false;
                        }
                        if ui
                            .add_enabled(player_available, egui::Button::new("Aller"))
                            .clicked()
                        {
                            if let Some(seconds) = parse_timestamp(&workspace.time_entry) {
                                workspace.seek_seconds(seconds);
                                workspace.editing_time_entry = false;
                            } else {
                                workspace.notice = Some(
                                    "Saisissez un temps en secondes, MM:SS.mmm ou HH:MM:SS.mmm."
                                        .into(),
                                );
                            }
                        }
                        ui.add_space(6.0);
                        ui.small("Maj + ←/→ : ± 1 seconde · C : commenter");
                        if workspace.composing {
                            if ui.small_button("Annuler le commentaire").clicked() {
                                workspace.cancel_composer();
                            }
                        }
                    });
                });
            let visible_controls_rect = egui::Rect::from_min_size(
                egui::pos2(controls_bounds.left(), controls_frame.response.rect.top()),
                egui::vec2(video_width, controls_frame.response.rect.height()),
            );
            ui.painter().rect_stroke(
                visible_controls_rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(54, 69, 70)),
                egui::StrokeKind::Inside,
            );
        },
    );
    selected.map(|_| video_rect)
}

pub(super) fn timeline_group_window(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(ids) = workspace.timeline_group.clone() else {
        return;
    };
    let comments = workspace
        .comments
        .iter()
        .filter(|comment| ids.contains(&comment.comment_id))
        .cloned()
        .collect::<Vec<_>>();
    let mut open = true;
    let mut selected = None;
    egui::Window::new(format!("Commentaires proches · {}", comments.len()))
        .id(egui::Id::new("studio-timeline-comment-group"))
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label("Choisissez la remarque à consulter à cet instant.");
            for comment in &comments {
                if ui
                    .selectable_label(
                        false,
                        format!(
                            "{} · image {} · {}",
                            format_timestamp(comment.timestamp_us as f64 / 1_000_000.0),
                            comment.frame_index + 1,
                            comment.body.chars().take(64).collect::<String>()
                        ),
                    )
                    .clicked()
                {
                    selected = Some(comment.comment_id.clone());
                }
            }
        });
    if let Some(id) = selected {
        workspace.timeline_group = None;
        open_comment_at_playhead(workspace, &id);
    } else if !open {
        workspace.timeline_group = None;
    }
}

pub(super) fn review_panel_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    ui.horizontal(|ui| {
        ui.set_width(ui.available_width());
        ui.heading("Commentaires");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(27, 75, 64))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(workspace.comments.len().to_string())
                            .small()
                            .strong()
                            .color(egui::Color32::from_rgb(177, 243, 224)),
                    );
                });
        });
    });
    ui.horizontal_wrapped(|ui| {
        for (filter, label) in [
            (ReviewFilter::All, "Tous"),
            (ReviewFilter::NeedsCorrection, "À corriger"),
            (ReviewFilter::InProgress, "En cours"),
            (ReviewFilter::ToVerify, "À vérifier"),
            (ReviewFilter::Resolved, "Résolus"),
        ] {
            if ui
                .selectable_label(workspace.filter == filter, label)
                .clicked()
            {
                workspace.filter = filter;
            }
        }
    });
    ui.separator();
    let body_height = ui.available_height().max(36.0);
    egui::ScrollArea::vertical()
        .id_salt("studio-review-panel-body")
        .auto_shrink([false, false])
        .max_height(body_height)
        .min_scrolled_height(36.0)
        .show(ui, |ui| review_panel_body_ui(ui, workspace, ctx));
}

fn review_panel_body_ui(ui: &mut egui::Ui, workspace: &mut StudioWorkspace, ctx: &egui::Context) {
    if let Some(review) = workspace.correction_review.clone() {
        correction_review_card(ui, workspace, &review);
        return;
    }
    if workspace.comments.is_empty() {
        ui.add(
            egui::Label::new(if workspace.current_version().is_some() {
                "Aucun commentaire pour cette version."
            } else {
                "Ouvrez un rendu pour consulter ou rédiger des remarques."
            })
            .wrap(),
        );
    }
    let comments = workspace.comments.clone();
    let filter = workspace.filter;
    for comment in comments
        .iter()
        .filter(|comment| comment_matches_filter(comment, filter))
    {
        comment_card(ui, workspace, comment);
    }
    if workspace.composing {
        ui.separator();
        ui.strong(if workspace.draft_anchor.is_some() {
            "Ajouter un commentaire"
        } else {
            "Préparer l’image de référence"
        });
        if let Some(anchor) = workspace.draft_anchor.clone() {
            ui.small(format!(
                "Ancrage figé · {} · image {}",
                format_timestamp(anchor.point.timestamp_us as f64 / 1_000_000.0),
                anchor.point.frame_index + 1
            ));
            let proof_path = anchor.path.display().to_string();
            workspace.queue_comment_preview(&proof_path, &anchor.sha256);
            if let Some(texture) = workspace.preview_textures.get(&proof_path) {
                let source = texture.size_vec2();
                let scale = (ui.available_width().min(320.0) / source.x)
                    .min(140.0 / source.y)
                    .min(1.0);
                ui.image((texture.id(), source * scale));
            } else if let Some(error) = workspace.preview_errors.get(&proof_path) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Chargement de l’aperçu exact…");
                });
            }
            if ui.small_button("Utiliser l’image courante").clicked() {
                let frame = workspace.current_frame_index;
                workspace.request_proof(frame);
            }
        } else if workspace.proof_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("FFmpeg prépare l’image exacte…");
            });
        } else if let Some(error) = workspace.notice.as_deref() {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        let composer_id = egui::Id::new("studio-comment-composer");
        let save_shortcut = ctx.memory(|memory| memory.focused() == Some(composer_id))
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::Enter));
        let response = ui.add(
            egui::TextEdit::multiline(&mut workspace.draft_text)
                .id(composer_id)
                .desired_rows(3)
                .hint_text("Écrivez votre remarque sur cette image…")
                .desired_width(ui.available_width()),
        );
        if response.changed() {
            workspace.mark_draft_changed();
        }
        ui.horizontal(|ui| {
            let valid = workspace.draft_anchor.is_some()
                && !workspace.draft_text.trim().is_empty()
                && !workspace.proof_loading
                && workspace.draft_save_rx.is_none();
            if ui
                .add_enabled(valid, egui::Button::new("Enregistrer le commentaire"))
                .clicked()
            {
                save_comment(workspace);
            }
            if save_shortcut && valid {
                save_comment(workspace);
            }
            if workspace.draft_dirty {
                ui.small("Brouillon en cours de sauvegarde…");
            }
        });
        if workspace.draft_dirty && workspace.draft_save_rx.is_none() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    } else if workspace.current_version().is_some() {
        ui.separator();
        if ui.button("＋ Ajouter un commentaire · C").clicked() {
            workspace.request_comment();
        }
    }
    let selected_count = workspace
        .comments
        .iter()
        .filter(|comment| comment.selected_for_batch && comment.status == "needs_correction")
        .count();
    ui.separator();
    ui.strong("Demande groupée");
    ui.small(format!(
        "{selected_count} remarque(s) sélectionnée(s) pour cette version"
    ));
    if ui
        .add_enabled(
            selected_count > 0,
            egui::Button::new("Demander les corrections →"),
        )
        .clicked()
    {
        workspace.batch_dialog_open = true;
    }
    if selected_count > 0 {
        ui.small("Chaque lot fige le texte et les preuves de cette version.");
    }
}

fn comment_card(ui: &mut egui::Ui, workspace: &mut StudioWorkspace, comment: &Comment) {
    let focused = workspace.selected_comment_id.as_deref() == Some(&comment.comment_id);
    let card = egui::Frame::group(ui.style()).fill(if focused{ui.visuals().selection.bg_fill}else{ui.visuals().faint_bg_color}).show(ui,|ui|{
        ui.set_width(ui.available_width());
        ui.horizontal(|ui|{
            let mut selected=comment.selected_for_batch;
            if ui.checkbox(&mut selected,"").on_hover_text("Inclure dans une demande groupée").changed(){if let Err(error)=StudioStore::open().and_then(|store|store.toggle_comment_selection(&workspace.project_id,&comment.comment_id,selected)){workspace.notice=Some(error);}else if let Some(item)=workspace.comments.iter_mut().find(|item|item.comment_id==comment.comment_id){item.selected_for_batch=selected;item.status=if selected{"needs_correction".into()}else{item.status.clone()};}}
            if ui.link(format!("{} · image {}",format_timestamp(comment.timestamp_us as f64/1_000_000.0),comment.frame_index+1)).clicked(){open_comment_at_playhead(workspace,&comment.comment_id);}
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(248, 238, 218))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(status_label(&comment.status))
                                .small()
                                .color(egui::Color32::from_rgb(145, 94, 24)),
                        );
                    });
            });
        });
        ui.horizontal(|ui|{
            if let Some(texture)=workspace.preview_textures.get(&comment.proof_path){if ui.add(egui::Image::new((texture.id(),egui::vec2(76.0,50.0))).sense(egui::Sense::click())).clicked(){open_comment_at_playhead(workspace,&comment.comment_id);}}
            ui.vertical(|ui|{
                if let Some((edit_id,revision,text))=workspace.editing_comment.clone().filter(|(id,_,_)|id==&comment.comment_id){
                    let mut updated=text;let response=ui.add(egui::TextEdit::multiline(&mut updated).desired_rows(3).desired_width(ui.available_width()));
                    if response.changed(){workspace.editing_comment=Some((edit_id,revision,updated));}
                    ui.horizontal(|ui|{if ui.button("Enregistrer la modification").clicked(){if let Some((id,revision,text))=workspace.editing_comment.take(){match StudioStore::open().and_then(|mut store|store.edit_comment(&workspace.project_id,&id,revision,&text)){Ok(())=>{workspace.notice=Some("Modification enregistrée; l’ancienne révision reste consultable.".into());workspace.refresh(true)},Err(error)=>{workspace.notice=Some(error);workspace.editing_comment=Some((id,revision,text));}}}}if ui.button("Annuler").clicked(){workspace.editing_comment=None;}});
                }else{ui.label(&comment.body);}
                if let Some(correction)=&comment.correction{
                    match correction.result_status.as_deref(){
                        Some("corrected")=>{ui.small(correction.explanation.as_deref().unwrap_or("Correction proposée."));if comment.status=="to_verify"&&ui.button("Voir la correction").clicked(){open_correction(workspace,comment);}}
                        Some("blocked")=>{ui.colored_label(egui::Color32::from_rgb(234,171,92),format!("Bloqué : {}",correction.blocked_reason.as_deref().unwrap_or("cause non fournie")));}
                        _=>{ui.small(status_label(&comment.status));}
                    }
                }
                ui.horizontal_wrapped(|ui|{
                    if ui.small_button("Modifier").clicked(){workspace.editing_comment=Some((comment.comment_id.clone(),comment.revision,comment.body.clone()));}
                    if ui.small_button("Historique").clicked(){workspace.history_comment_id=Some(comment.comment_id.clone());}
                    if matches!(comment.status.as_str(),"resolved"|"blocked"|"to_verify")&&ui.small_button("Rouvrir").clicked(){match StudioStore::open().and_then(|mut store|store.reopen_comment(&workspace.project_id,&comment.comment_id,comment.revision)){Ok(())=>workspace.refresh(true),Err(error)=>workspace.notice=Some(error)}}
                    if comment.status=="to_verify"&&ui.small_button("Valider la correction").clicked(){match StudioStore::open().and_then(|mut store|store.resolve_comment(&workspace.project_id,&comment.comment_id,comment.revision)){Ok(())=>{workspace.notice=Some("Correction validée.".into());workspace.refresh(true);},Err(error)=>workspace.notice=Some(error)}}
                    if comment.status!="withdrawn"&&ui.small_button("Retirer").clicked(){match StudioStore::open().and_then(|mut store|store.withdraw_comment(&workspace.project_id,&comment.comment_id,comment.revision)){Ok(())=>workspace.refresh(true),Err(error)=>workspace.notice=Some(error)}}
                });
            });
        });
    });
    if ui.is_rect_visible(card.response.rect) {
        workspace.queue_comment_preview(&comment.proof_path, &comment.proof_sha256);
    }
}

fn correction_review_card(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    review: &crate::editing_studio::CorrectionReview,
) {
    let comment = review.source_comment.clone();
    workspace.queue_comment_preview(&comment.proof_path, &comment.proof_sha256);
    ui.horizontal(|ui| {
        ui.heading("Correction proposée");
        if ui.small_button("Retour aux remarques").clicked() {
            workspace.correction_review = None;
            workspace.select_version(&review.source_version_id);
        }
    });
    ui.label(format!(
        "{} · image {}",
        format_timestamp(comment.timestamp_us as f64 / 1_000_000.0),
        comment.frame_index + 1
    ));
    ui.separator();
    ui.label("Remarque d’origine");
    ui.label(&comment.body);
    if let Some(texture) = workspace.preview_textures.get(&comment.proof_path) {
        ui.image((texture.id(), egui::vec2(130.0, 86.0)));
    }
    if let Some(correction) = comment.correction {
        ui.label("Explication de l’agent");
        ui.label(
            correction
                .explanation
                .as_deref()
                .unwrap_or("Aucune explication."),
        );
        if ui.button("Retour à l’image originale").clicked() {
            workspace.return_to_correction_origin();
        }
        ui.horizontal(|ui| {
            if ui.button("Valider la correction").clicked() {
                match StudioStore::open().and_then(|mut store| {
                    store.resolve_comment(
                        &workspace.project_id,
                        &comment.comment_id,
                        comment.revision,
                    )
                }) {
                    Ok(()) => {
                        workspace.notice = Some("Correction validée.".into());
                        workspace.correction_review = None;
                        workspace.select_version(&review.source_version_id);
                    }
                    Err(error) => workspace.notice = Some(error),
                }
            }
            if ui.button("Demander une autre correction").clicked() {
                match StudioStore::open().and_then(|mut store| {
                    store.reopen_comment(
                        &workspace.project_id,
                        &comment.comment_id,
                        comment.revision,
                    )
                }) {
                    Ok(()) => {
                        let id = comment.comment_id.clone();
                        let project = workspace.project_id.clone();
                        workspace.correction_review = None;
                        workspace.select_version(&review.source_version_id);
                        if let Err(error) = StudioStore::open()
                            .and_then(|store| store.toggle_comment_selection(&project, &id, true))
                        {
                            workspace.notice = Some(error)
                        } else {
                            workspace.refresh(true);
                            workspace.notice = Some(
                                "Remarque rouverte et sélectionnée pour une nouvelle demande."
                                    .into(),
                            )
                        }
                    }
                    Err(error) => workspace.notice = Some(error),
                }
            }
        });
    }
}

fn batch_confirmation_window(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if !workspace.batch_dialog_open {
        return;
    }
    let mut open = true;
    let mut submit = false;
    egui::Window::new("Préparer la demande de corrections")
        .id(egui::Id::new("studio-batch-confirmation"))
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(format!(
                "Version de départ : {} · Version {}",
                workspace
                    .current_render()
                    .map(|render| render.name.as_str())
                    .unwrap_or("Rendu"),
                workspace
                    .current_version()
                    .map_or(0, |version| version.version_number)
            ));
            ui.label("Les remarques sélectionnées et leurs images seront figées dans ce lot.");
            ui.separator();
            let selected_comments = workspace
                .comments
                .iter()
                .filter(|comment| {
                    comment.selected_for_batch && comment.status == "needs_correction"
                })
                .cloned()
                .collect::<Vec<_>>();
            for comment in &selected_comments {
                workspace.queue_comment_preview(&comment.proof_path, &comment.proof_sha256);
            }
            let list_height = (ui.available_height() - 104.0).max(100.0);
            egui::ScrollArea::vertical()
                .max_height(list_height)
                .show(ui, |ui| {
                    for comment in &selected_comments {
                        ui.horizontal(|ui| {
                            if let Some(texture) =
                                workspace.preview_textures.get(&comment.proof_path)
                            {
                                let source = texture.size_vec2();
                                let scale = (80.0 / source.x).min(54.0 / source.y).min(1.0);
                                ui.image((texture.id(), source * scale));
                            }
                            ui.vertical(|ui| {
                                ui.label(format!(
                                    "{} · image {}",
                                    format_timestamp(comment.timestamp_us as f64 / 1_000_000.0),
                                    comment.frame_index + 1
                                ));
                                ui.label(&comment.body);
                            });
                        });
                        ui.separator();
                    }
                });
            ui.add(
                egui::TextEdit::multiline(&mut workspace.instruction_general)
                    .desired_rows(3)
                    .hint_text("Consigne générale (facultative)"),
            );
            ui.horizontal(|ui| {
                if ui.button("Créer la demande").clicked() {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    workspace.batch_dialog_open = false;
                }
            });
        });
    if !open {
        workspace.batch_dialog_open = false;
    }
    if submit {
        let request_id = uuid::Uuid::new_v4().to_string();
        match StudioStore::open().and_then(|mut store| {
            store.create_batch(
                &workspace.project_id,
                &workspace.version_id,
                &request_id,
                &workspace.instruction_general,
            )
        }) {
            Ok(batch) => {
                workspace.notice = Some(format!(
                    "Demande {} créée : en attente de prise en charge par un agent.",
                    &batch.batch_id
                ));
                workspace.batch_dialog_open = false;
                workspace.instruction_general.clear();
                workspace.refresh(true)
            }
            Err(error) => workspace.notice = Some(error),
        }
    }
}

fn import_confirmation_window(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if !workspace.import_dialog_open {
        return;
    }
    let mut open = true;
    let mut confirm = false;
    egui::Window::new("Ajouter un rendu").id(egui::Id::new("studio-import-confirmation")).open(&mut open).resizable(false).show(ctx,|ui|{
        ui.label(workspace.import_path.as_ref().and_then(|path|path.file_name()).and_then(|name|name.to_str()).unwrap_or("Fichier MP4"));
        ui.label("Choisissez explicitement si ce fichier ouvre un nouveau rendu ou ajoute une version.");
        ui.radio_value(&mut workspace.import_target_new,true,"Créer un nouveau rendu");
        ui.radio_value(&mut workspace.import_target_new,false,"Ajouter une version au rendu sélectionné");
        if workspace.import_target_new{ui.add(egui::TextEdit::singleline(&mut workspace.import_render_name).hint_text("Nom du rendu"));}
        else{egui::ComboBox::from_id_salt("studio-import-render-target").selected_text(workspace.renders.iter().find(|render|render.render_id==workspace.import_render_id).map(|render|render.name.as_str()).unwrap_or("Choisir un rendu")).show_ui(ui,|ui|for render in &workspace.renders{ui.selectable_value(&mut workspace.import_render_id,render.render_id.clone(),&render.name);});}
        if let Some(error)=workspace.import_feedback.as_deref(){ui.colored_label(crate::ui_theme::error(ui),error);}
        ui.horizontal(|ui|{if ui.button("Présenter la version").clicked(){confirm=true;}if ui.button("Annuler").clicked(){workspace.import_dialog_open=false;}});
    });
    if !open {
        workspace.import_dialog_open = false;
    }
    if confirm {
        let Some(path) = workspace.import_path.clone() else {
            return;
        };
        if workspace.import_target_new && workspace.import_render_name.trim().is_empty() {
            workspace.import_feedback = Some("Donnez un nom explicite au nouveau rendu.".into());
            return;
        }
        if !workspace.import_target_new && workspace.import_render_id.is_empty() {
            workspace.import_feedback =
                Some("Sélectionnez le rendu auquel ajouter cette version.".into());
            return;
        }
        let (tx, rx) = mpsc::channel();
        workspace.import_rx = Some(rx);
        workspace.import_feedback =
            Some("Inspection, copie et vérification du MP4 en cours…".into());
        let project_id = workspace.project_id.clone();
        let render_id = (!workspace.import_target_new).then(|| workspace.import_render_id.clone());
        let name = workspace
            .import_target_new
            .then(|| workspace.import_render_name.trim().to_owned());
        let expected = render_id
            .as_ref()
            .and_then(|id| {
                workspace
                    .renders
                    .iter()
                    .find(|render| &render.render_id == id)
            })
            .and_then(|render| {
                render
                    .latest_version
                    .as_ref()
                    .map(|version| version.version_id.clone())
            });
        std::thread::spawn(move || {
            let result =
                crate::editing_studio::import_request(project_id, render_id, name, expected, path);
            let _ = tx.send(result);
        });
    }
    if let Some(rx) = &workspace.import_rx {
        match rx.try_recv() {
            Ok(Ok(version)) => {
                workspace.import_feedback = Some(format!(
                    "Version {} présentée et vérifiée.",
                    version.version_number
                ));
                workspace.import_dialog_open = false;
                workspace.import_rx = None;
                workspace.refresh(true);
            }
            Ok(Err(error)) => {
                workspace.import_feedback = Some(error);
                workspace.import_rx = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                workspace.import_feedback =
                    Some("La présentation du rendu s’est interrompue.".into());
                workspace.import_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
        }
    }
}

fn info_window(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(id) = workspace.info_dialog_version.clone() else {
        return;
    };
    let Some(version) = workspace
        .versions
        .iter()
        .find(|version| version.version_id == id)
        .cloned()
    else {
        workspace.info_dialog_version = None;
        return;
    };
    let mut open = true;
    egui::Window::new("Informations de la version")
        .id(egui::Id::new("studio-version-info"))
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!(
                "Durée : {}",
                format_duration(version.duration_seconds())
            ));
            ui.label(format!(
                "Dimensions : {} × {}",
                version.width, version.height
            ));
            ui.label(format!(
                "Cadence déclarée : {}/{} i/s",
                version.fps_num, version.fps_den
            ));
            ui.label(format!("Images indexées : {}", version.frame_count));
            ui.label(format!(
                "Origine : {}",
                if version.origin == "user" {
                    "Fichier ajouté localement"
                } else {
                    "Agent"
                }
            ));
            ui.label(format!(
                "Présentée : {}",
                format_local_datetime(version.created_at_ms)
            ));
            ui.label(format!("SHA-256 : {}", version.sha256));
        });
    if !open {
        workspace.info_dialog_version = None;
    }
}

fn edit_history_window(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(comment_id) = workspace.history_comment_id.clone() else {
        return;
    };
    let mut open = true;
    egui::Window::new("Historique du commentaire")
        .id(egui::Id::new("studio-comment-history"))
        .open(&mut open)
        .show(ctx, |ui| {
            match comment_revisions(&workspace.project_id, &comment_id) {
                Ok(rows) => {
                    for (revision, body, created) in rows {
                        ui.small(format!("Révision {revision} · {created} UTC"));
                        ui.label(body);
                        ui.separator();
                    }
                }
                Err(error) => {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            }
        });
    if !open {
        workspace.history_comment_id = None;
    }
}

fn comment_revisions(
    project_id: &str,
    comment_id: &str,
) -> Result<Vec<(u64, String, i64)>, String> {
    StudioStore::open()?.comment_revisions(project_id, comment_id)
}

fn export_version(workspace: &mut StudioWorkspace, version: &Version) {
    let Some(path) = rfd::FileDialog::new()
        .set_file_name(format!("version-{}.mp4", version.version_number))
        .save_file()
    else {
        return;
    };
    let source = PathBuf::from(&version.storage_path);
    let version = version.clone();
    let (tx, rx) = mpsc::channel();
    workspace.export_rx = Some(rx);
    workspace.export_status = Some("Vérification puis copie du rendu…".into());
    std::thread::spawn(move || {
        let result = (|| {
            if !crate::editing_studio::hash_file(&source)?.eq_ignore_ascii_case(&version.sha256) {
                return Err(
                    "Le rendu a changé depuis sa présentation; la copie est annulée.".into(),
                );
            }
            let mut input = std::fs::File::open(&source).map_err(|e| e.to_string())?;
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|e| {
                    format!("La destination existe déjà ou ne peut pas être créée : {e}")
                })?;
            std::io::copy(&mut input, &mut output)
                .map_err(|e| format!("Copie interrompue : {e}"))?;
            output.sync_all().map_err(|e| e.to_string())?;
            drop(output);
            if !crate::editing_studio::hash_file(&path)?.eq_ignore_ascii_case(&version.sha256) {
                let _ = std::fs::remove_file(&path);
                return Err("La copie créée ne correspond pas au rendu d’origine.".into());
            }
            Ok(path.display().to_string())
        })();
        let _ = tx.send(result);
    });
}

fn save_comment(workspace: &mut StudioWorkspace) {
    if workspace.proof_loading {
        workspace.notice =
            Some("L’image exacte se prépare encore; le texte reste dans le brouillon.".into());
        return;
    }
    let (Some(anchor), Some(version)) = (
        workspace.draft_anchor.clone(),
        workspace.current_version().cloned(),
    ) else {
        return;
    };
    if workspace.draft_text.trim().is_empty()
        || anchor.version_id != version.version_id
        || workspace.proof_loading
    {
        return;
    }
    let draft = crate::editing_studio::CommentDraft {
        project_id: workspace.project_id.clone(),
        version_id: version.version_id.clone(),
        frame_index: anchor.point.frame_index,
        pts: anchor.point.pts,
        time_base_num: version.time_base_num,
        time_base_den: version.time_base_den,
        timestamp_us: anchor.point.timestamp_us,
        proof_path: anchor.path.display().to_string(),
        proof_sha256: anchor.sha256,
        body: workspace.draft_text.clone(),
        updated_at_ms: 0,
    };
    match StudioStore::open().and_then(|mut store| store.create_comment(&draft)) {
        Ok(comment) => {
            workspace.notice = Some("Commentaire enregistré sur son image exacte.".into());
            workspace.clear_composer_state();
            workspace.comments.push(comment);
            workspace
                .comments
                .sort_by_key(|comment| comment.timestamp_us);
        }
        Err(error) => workspace.notice = Some(error),
    }
}

pub(super) fn open_comment_at_playhead(workspace: &mut StudioWorkspace, id: &str) {
    if let Some(comment) = workspace
        .comments
        .iter()
        .find(|comment| comment.comment_id == id)
    {
        workspace.selected_comment_id = Some(id.to_owned());
        workspace.seek_us(comment.timestamp_us);
    }
}

fn open_correction(workspace: &mut StudioWorkspace, comment: &Comment) {
    let Some(correction) = comment.correction.as_ref() else {
        return;
    };
    let Some(version) = workspace
        .versions
        .iter()
        .find(|version| {
            version.correction_batch_id.as_deref() == Some(correction.batch_id.as_str())
        })
        .cloned()
    else {
        workspace.notice =
            Some("La version corrigée liée à cette demande n’est pas encore disponible.".into());
        return;
    };
    let seconds = correction.verification_time_us.unwrap_or(0) as f64 / 1_000_000.0;
    workspace.correction_review = Some(crate::editing_studio::CorrectionReview {
        source_version_id: comment.version_id.clone(),
        comment_id: comment.comment_id.clone(),
        source_comment: comment.clone(),
    });
    workspace.pending_seek_after_load = Some((version.version_id.clone(), seconds));
    workspace.select_version(&version.version_id);
}

fn status_label(status: &str) -> &'static str {
    match status {
        "needs_correction" => "À corriger",
        "sent" => "Envoyé",
        "in_progress" => "En cours",
        "to_verify" => "À vérifier",
        "resolved" => "Résolu",
        "blocked" => "Bloqué",
        "withdrawn" => "Retiré",
        _ => "Inconnu",
    }
}
fn version_state_label(workspace: &StudioWorkspace, version: &Version) -> &'static str {
    if version.version_id != workspace.version_id
        && workspace
            .renders
            .iter()
            .find(|render| render.render_id == workspace.render_id)
            .is_some_and(|render| {
                render
                    .latest_version
                    .as_ref()
                    .is_some_and(|latest| latest.version_id == version.version_id)
            })
        && workspace.version_id != version.version_id
    {
        "Nouvelle version disponible"
    } else if workspace
        .comments
        .iter()
        .any(|comment| comment.version_id == version.version_id && comment.status == "to_verify")
    {
        "À vérifier"
    } else if workspace.comments.iter().any(|comment| {
        comment.version_id == version.version_id && comment.status == "needs_correction"
    }) {
        "Corrections demandées"
    } else {
        "Présentée"
    }
}
fn comment_matches_filter(comment: &Comment, filter: ReviewFilter) -> bool {
    match filter {
        ReviewFilter::All => true,
        ReviewFilter::NeedsCorrection => comment.status == "needs_correction",
        ReviewFilter::InProgress => matches!(comment.status.as_str(), "sent" | "in_progress"),
        ReviewFilter::ToVerify => comment.status == "to_verify",
        ReviewFilter::Resolved => comment.status == "resolved",
    }
}
pub(super) fn format_timestamp(seconds: f64) -> String {
    let micros = (seconds.max(0.0) * 1_000_000.0).round() as u64;
    let whole = micros / 1_000_000;
    let ms = (micros % 1_000_000) / 1000;
    if whole >= 3_600 {
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            whole / 3_600,
            (whole / 60) % 60,
            whole % 60,
            ms
        )
    } else {
        format!("{:02}:{:02}.{:03}", whole / 60, whole % 60, ms)
    }
}
fn format_local_datetime(timestamp_ms: i64) -> String {
    let Ok(utc) = time::OffsetDateTime::from_unix_timestamp(timestamp_ms.div_euclid(1000)) else {
        return format!("{timestamp_ms} ms UTC");
    };
    let offset = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    utc.to_offset(offset)
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| format!("{timestamp_ms} ms UTC"))
}
fn format_duration(seconds: f64) -> String {
    format_timestamp(seconds)
}
fn parse_timestamp(value: &str) -> Option<f64> {
    let pieces = value.trim().split(':').collect::<Vec<_>>();
    let seconds = match pieces.as_slice() {
        [seconds] => seconds.parse::<f64>().ok()?,
        [minutes, seconds] => minutes
            .parse::<f64>()
            .ok()?
            .mul_add(60.0, seconds.parse::<f64>().ok()?),
        [hours, minutes, seconds] => hours.parse::<f64>().ok()?.mul_add(
            3600.0,
            minutes
                .parse::<f64>()
                .ok()?
                .mul_add(60.0, seconds.parse::<f64>().ok()?),
        ),
        _ => return None,
    };
    seconds.is_finite().then_some(seconds.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::{format_timestamp, parse_timestamp};

    #[test]
    fn direct_time_entry_accepts_seconds_minute_and_hour_forms() {
        assert!((parse_timestamp("00:12.433").unwrap() - 12.433).abs() < 0.000_001);
        assert_eq!(parse_timestamp("01:02:03.500"), Some(3723.5));
        assert_eq!(parse_timestamp("4.25"), Some(4.25));
        assert!(parse_timestamp("12:bad").is_none());
        assert_eq!(format_timestamp(3723.5), "01:02:03.500");
    }
}
