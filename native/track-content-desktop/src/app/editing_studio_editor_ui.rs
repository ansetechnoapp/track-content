use std::collections::BTreeMap;

use super::{
    app_state::{EditingStudioLibraryTab, EditingStudioUiState, EditingStudioView},
    editing_studio_design_ui::{board_strip_ui, comments_panel_ui, frame_panel_ui},
    editing_studio_render_ui::{
        format_timestamp, open_comment_at_playhead, reader_ui, render_list_ui, review_panel_ui,
        timeline_group_window,
    },
    egui,
};
use crate::editing_studio::{Comment, Workspace as StudioWorkspace};

const PANEL_FILL: egui::Color32 = egui::Color32::from_rgb(25, 35, 37);
const PANEL_STROKE: egui::Color32 = super::editing_studio_theme::STUDIO_BORDER;
const TIMELINE_FILL: egui::Color32 = egui::Color32::from_rgb(22, 30, 33);
const TIMELINE_CANVAS: egui::Color32 = egui::Color32::from_rgb(15, 22, 24);
const ACCENT: egui::Color32 = super::editing_studio_theme::STUDIO_ACCENT;
const TIMELINE_TEXT: egui::Color32 = egui::Color32::from_rgb(226, 236, 233);

pub(super) fn apply_studio_theme(ui: &mut egui::Ui) {
    let visuals = egui::Visuals::dark();
    let style = ui.style_mut();
    style.visuals = visuals;
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(27, 75, 64);
    style.visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(27, 75, 64);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, TIMELINE_TEXT);
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(35, 52, 51);
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TIMELINE_TEXT);
}

pub(super) fn render_editor_workspace(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> (Option<egui::Rect>, bool, bool) {
    apply_studio_theme(ui);
    let studio_rect = ui.clip_rect().intersect(ctx.content_rect());
    ui.set_max_width(studio_content_width(ui, ctx));
    ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
    let navigation_rect = render_view_navigation(ui, editor_ui);
    workspace.set_design_board_mode(editor_ui.design_board_open);
    workspace.set_design_center_mode(
        editor_ui.design_board_open || editor_ui.view == EditingStudioView::FrameReview,
    );

    let mut reader_rect = None;
    let mut add_render_requested = false;
    let mut continue_to_agents = false;
    match editor_ui.view {
        EditingStudioView::TextAudio => {
            workspace
                .composition
                .ensure_loaded(&workspace.project_id, ctx);
            ui.add_space(8.0);
            reader_rect = super::editing_studio_composition_ui::composition_editor_ui(
                ui, ctx, workspace, editor_ui, false,
            );
        }
        EditingStudioView::FrameReview => {
            ui.add_space(8.0);
            frame_review_layout(ui, ctx, workspace, editor_ui, &mut continue_to_agents);
        }
        EditingStudioView::VideoReview => {
            ui.add_space(8.0);
            reader_rect = video_review_layout(ui, ctx, workspace, ui.available_height());
        }
        EditingStudioView::Timeline => {
            workspace
                .composition
                .ensure_loaded(&workspace.project_id, ctx);
            ui.add_space(8.0);
            reader_rect = super::editing_studio_composition_ui::composition_editor_ui(
                ui, ctx, workspace, editor_ui, true,
            );
        }
    }

    if editor_ui.library_drawer_open {
        add_render_requested |= library_drawer(ctx, workspace, editor_ui);
    }
    if editor_ui.design_board_open {
        design_board_modal(
            ctx,
            workspace,
            editor_ui,
            navigation_rect,
            studio_rect,
            &mut continue_to_agents,
        );
        reader_rect = None;
    }
    (reader_rect, add_render_requested, continue_to_agents)
}

fn render_view_navigation(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState) -> egui::Rect {
    let navigation_width = ui.available_width();
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(22, 31, 33))
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_min_width((navigation_width - 16.0).max(0.0));
            ui.horizontal_wrapped(|ui| {
                for (view, label, detail) in [
                    (
                        EditingStudioView::TextAudio,
                        "Montage vidéo",
                        "Rushs · coupes · titres · son",
                    ),
                    (
                        EditingStudioView::FrameReview,
                        "Frame sélectionnée",
                        "Direction · commentaires",
                    ),
                    (
                        EditingStudioView::VideoReview,
                        "Lecteur vidéo",
                        "Lecture · revue",
                    ),
                    (
                        EditingStudioView::Timeline,
                        "Timeline",
                        "Lecture · multipiste",
                    ),
                ] {
                    let selected = editor_ui.view == view;
                    let fill = if selected {
                        egui::Color32::from_rgb(27, 75, 64)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    let color = if selected {
                        egui::Color32::from_rgb(224, 248, 240)
                    } else {
                        egui::Color32::from_rgb(175, 192, 188)
                    };
                    let response = ui.add(
                        egui::Button::new(egui::RichText::new(label).color(color).strong())
                            .fill(fill)
                            .stroke(egui::Stroke::new(
                                1.0,
                                if selected {
                                    ACCENT
                                } else {
                                    egui::Color32::TRANSPARENT
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(6))
                            .min_size(egui::vec2(166.0, 38.0)),
                    );
                    if response.clicked() {
                        editor_ui.view = view;
                        editor_ui.design_board_open = false;
                    }
                    response.on_hover_text(detail);
                }
            });
        })
        .response
        .rect
}

fn studio_content_width(ui: &egui::Ui, ctx: &egui::Context) -> f32 {
    ui.available_width()
        .min((ctx.content_rect().width() - 24.0).max(320.0))
}

fn frame_review_layout(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    continue_to_agents: &mut bool,
) {
    let available = egui::vec2(studio_content_width(ui, ctx), ui.available_height());
    let gap = 12.0;
    let grip_width = 8.0;
    let inspector_width = (if available.x < 1100.0 {
        (available.x * 0.42).clamp(320.0, 400.0)
    } else {
        workspace.right_width.clamp(320.0, 500.0)
    })
    .min((available.x - 280.0 - gap - grip_width).max(220.0));
    let stage_width = (available.x - inspector_width - gap - grip_width).max(260.0);
    let mut review_delta = 0.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            egui::vec2(stage_width, available.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(20, 29, 31))
                    .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        frame_panel_ui(
                            ui,
                            ctx,
                            workspace,
                            &mut editor_ui.design_board_open,
                            available.y - 24.0,
                        );
                    });
            },
        );
        ui.add_space(gap);
        let grip = ui.allocate_response(egui::vec2(grip_width, available.y), egui::Sense::drag());
        ui.painter().vline(
            grip.rect.center().x,
            grip.rect.y_range(),
            egui::Stroke::new(
                1.0,
                if grip.hovered() || grip.dragged() {
                    ACCENT
                } else {
                    PANEL_STROKE
                },
            ),
        );
        if grip.dragged() {
            review_delta = ui.input(|input| input.pointer.delta().x);
        }
        ui.allocate_ui_with_layout(
            egui::vec2(inspector_width, available.y),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(PANEL_FILL)
                    .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        comments_panel_ui(ui, ctx, workspace, continue_to_agents)
                    });
            },
        );
    });
    if review_delta != 0.0 {
        workspace.right_width = (workspace.right_width - review_delta).clamp(320.0, 500.0);
    }
}

fn design_board_modal(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    navigation_rect: egui::Rect,
    studio_rect: egui::Rect,
    continue_to_agents: &mut bool,
) {
    let screen = ctx.content_rect();
    let work_area = design_board_work_area(screen, studio_rect, navigation_rect);
    let id = egui::Id::new("editing-studio-design-board-modal");
    let margin = 8.0_f32.min(work_area.width() * 0.02);
    let panel_top = (navigation_rect.bottom() + 8.0).min(work_area.bottom() - 150.0);
    let panel_bottom = (work_area.bottom() - 8.0).max(panel_top + 120.0);
    let panel_rect = egui::Rect::from_min_max(
        egui::pos2(work_area.left() + margin, panel_top),
        egui::pos2(work_area.right() - margin, panel_bottom),
    );
    let backdrop_response = egui::Area::new(id.with("backdrop"))
        .fixed_pos(work_area.min)
        .order(egui::Order::Middle)
        .constrain(false)
        .movable(false)
        .interactable(true);

    let mut close_button_clicked = false;
    let backdrop_response = backdrop_response
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(work_area.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::ZERO,
                egui::Color32::from_black_alpha(132),
            );
            response
        })
        .inner;
    egui::Area::new(id.with("panel"))
        .fixed_pos(panel_rect.min)
        .order(egui::Order::Foreground)
        .constrain(false)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            apply_studio_theme(ui);
            let inner_width = (panel_rect.width() - 30.0).max(180.0);
            let inner_height = (panel_rect.height() - 30.0).max(120.0);
            ui.set_min_size(panel_rect.size());
            ui.set_max_size(panel_rect.size());
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(20, 29, 31))
                .stroke(egui::Stroke::new(1.0, ACCENT))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(inner_width);
                    ui.set_min_height(inner_height);
                    ui.set_max_height(inner_height);
                    ui.horizontal(|ui| {
                        ui.heading("Frames de conception");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Fermer").clicked() {
                                close_button_clicked = true;
                            }
                        });
                    });
                    ui.separator();
                    ui.add_space(4.0);
                    board_strip_ui(
                        ui,
                        workspace,
                        ui.available_height(),
                        &mut editor_ui.view,
                        &mut editor_ui.design_board_open,
                        &mut editor_ui.design_board_columns,
                        continue_to_agents,
                    );
                });
        });
    let escape_pressed =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if close_button_clicked || backdrop_response.clicked() || escape_pressed {
        editor_ui.design_board_open = false;
    }
}

fn design_board_work_area(
    screen: egui::Rect,
    studio_rect: egui::Rect,
    navigation_rect: egui::Rect,
) -> egui::Rect {
    let studio_rect = studio_rect.intersect(screen);
    let studio_right = navigation_rect.right().min(studio_rect.right());
    egui::Rect::from_min_max(
        egui::pos2(studio_rect.left(), screen.top()),
        egui::pos2(studio_right.max(studio_rect.left()), studio_rect.bottom()),
    )
}

fn video_review_layout(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
) -> Option<egui::Rect> {
    let available = egui::vec2(studio_content_width(ui, ctx), ui.available_height());
    let gap = 12.0;
    let grip_width = 8.0;
    let review_width = (if available.x < 1100.0 {
        (available.x * 0.42).clamp(320.0, 400.0)
    } else {
        workspace.right_width.clamp(320.0, 500.0)
    })
    .min((available.x - 250.0 - gap - grip_width).max(220.0));
    let stage_width = (available.x - review_width - gap - grip_width).max(250.0);
    let mut reader_rect = None;
    let mut review_delta = 0.0;
    ui.allocate_ui_with_layout(
        egui::vec2(available.x, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(stage_width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::new()
                            .fill(egui::Color32::from_rgb(20, 29, 31))
                            .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
                            .corner_radius(egui::CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(16))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.heading("Lecteur vidéo");
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if workspace.frame_index.is_none()
                                                && workspace.current_version().is_some()
                                            {
                                                ui.spinner();
                                                ui.small("Indexation des images…");
                                            } else {
                                                ui.small("16:9 · aperçu du rendu sélectionné");
                                            }
                                        },
                                    );
                                });
                                ui.add_space(8.0);
                                reader_rect = reader_ui(ui, workspace, height - 24.0);
                            });
                    },
                );
                ui.add_space(gap);
                let grip =
                    ui.allocate_response(egui::vec2(grip_width, height), egui::Sense::drag());
                ui.painter().vline(
                    grip.rect.center().x,
                    grip.rect.y_range(),
                    egui::Stroke::new(
                        1.0,
                        if grip.hovered() || grip.dragged() {
                            ACCENT
                        } else {
                            PANEL_STROKE
                        },
                    ),
                );
                if grip.dragged() {
                    review_delta = ui.input(|input| input.pointer.delta().x);
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(review_width, height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::new()
                            .fill(PANEL_FILL)
                            .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
                            .corner_radius(egui::CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(14))
                            .show(ui, |ui| review_panel_ui(ui, workspace, ctx));
                    },
                );
            });
        },
    );
    if review_delta != 0.0 {
        workspace.right_width = (workspace.right_width - review_delta).clamp(320.0, 500.0);
    }
    reader_rect
}

fn library_drawer(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> bool {
    let screen = ctx.content_rect();
    let overlay = egui::LayerId::new(egui::Order::Middle, egui::Id::new("studio-library-scrim"));
    ctx.layer_painter(overlay).rect_filled(
        screen,
        egui::CornerRadius::ZERO,
        egui::Color32::from_black_alpha(132),
    );
    let mut add_render_requested = false;
    egui::Area::new(egui::Id::new("editing-studio-library-drawer"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-18.0, 92.0))
        .constrain(true)
        .show(ctx, |ui| {
            apply_studio_theme(ui);
            ui.set_width(
                workspace
                    .left_width
                    .clamp(290.0, 440.0)
                    .min(screen.width() - 36.0)
                    .max(290.0),
            );
            ui.set_max_height((screen.height() - 116.0).max(220.0));
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(20, 29, 31))
                .stroke(egui::Stroke::new(1.0, ACCENT))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Bibliothèque");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Fermer").clicked() {
                                editor_ui.library_drawer_open = false;
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("editing-studio-library-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            add_render_requested =
                                library_panel_ui(ui, ctx, workspace, editor_ui, None);
                        });
                });
        });
    add_render_requested
}

fn library_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    minimum_height: Option<f32>,
) -> bool {
    let mut add_render_requested = false;
    egui::Frame::new()
        .fill(PANEL_FILL)
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(11))
        .show(ui, |ui| {
            if let Some(height) = minimum_height {
                ui.set_min_height((height - 22.0).max(0.0));
            }
            ui.horizontal(|ui| {
                library_tab(
                    ui,
                    editor_ui,
                    EditingStudioLibraryTab::Compositions,
                    "Compositions",
                );
                library_tab(ui, editor_ui, EditingStudioLibraryTab::Assets, "Assets");
                library_tab(ui, editor_ui, EditingStudioLibraryTab::Renders, "Rendus");
            });
            ui.add_space(9.0);
            ui.add(
                egui::TextEdit::singleline(&mut editor_ui.library_search)
                    .desired_width(ui.available_width())
                    .hint_text("Rechercher dans le projet…"),
            );
            ui.add_space(10.0);

            match editor_ui.library_tab {
                EditingStudioLibraryTab::Compositions => compositions_tab(ui, workspace, editor_ui),
                EditingStudioLibraryTab::Assets => assets_tab(ui, ctx, workspace),
                EditingStudioLibraryTab::Renders => {
                    ui.horizontal(|ui| {
                        if ui.small_button("Actualiser").clicked() {
                            workspace.refresh(true);
                        }
                        if ui.small_button("＋ Ajouter un rendu…").clicked() {
                            add_render_requested = true;
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    render_list_ui(ui, ctx, workspace, &editor_ui.library_search);
                }
            }
        });
    add_render_requested
}

fn library_tab(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    tab: EditingStudioLibraryTab,
    label: &str,
) {
    let selected = editor_ui.library_tab == tab;
    let response = ui.selectable_label(selected, label);
    if response.clicked() {
        editor_ui.library_tab = tab;
    }
}

fn compositions_tab(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("COMPOSITIONS DU PROJET")
                .small()
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("＋ Nouvelle").clicked() {
                workspace.composition.create_blank(&workspace.project_id);
                editor_ui.view = super::app_state::EditingStudioView::TextAudio;
                editor_ui.library_drawer_open = false;
            }
        });
    });
    ui.separator();
    ui.add_space(10.0);
    if workspace.composition.compositions.is_empty() {
        ui.strong("Aucun montage enregistré");
        ui.add_space(5.0);
        ui.label("Crée une composition puis retrouve ici ses médias et ses pistes.");
        return;
    }
    let search = workspace
        .composition
        .compositions
        .iter()
        .filter(|composition| {
            editor_ui.library_search.trim().is_empty()
                || composition
                    .name
                    .to_lowercase()
                    .contains(&editor_ui.library_search.to_lowercase())
        })
        .cloned()
        .collect::<Vec<_>>();
    for composition in search {
        let selected = workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|active| active.composition_id == composition.composition_id);
        let response = ui.selectable_label(
            selected,
            format!(
                "{} · {} × {} · {} éléments",
                composition.name,
                composition.width,
                composition.height,
                composition.video_clips.len()
                    + composition.text_clips.len()
                    + composition.audio_clips.len()
            ),
        );
        if response.clicked() {
            workspace
                .composition
                .select_composition(&composition.composition_id);
            editor_ui.view = super::app_state::EditingStudioView::TextAudio;
            editor_ui.library_drawer_open = false;
        }
    }
}

fn assets_tab(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("MÉDIAS DE LA COMPOSITION")
                .small()
                .strong(),
        );
        ui.menu_button("＋ Importer", |ui| {
            if ui.button("Vidéo source…").clicked() {
                workspace.composition.request_video_import(ctx);
                ui.close();
            }
            for (kind, label) in [
                (crate::editing_studio::AudioClipKind::Voiceover, "Voix off…"),
                (crate::editing_studio::AudioClipKind::Music, "Musique…"),
                (
                    crate::editing_studio::AudioClipKind::Effect,
                    "Effet sonore…",
                ),
            ] {
                if ui.button(label).clicked() {
                    workspace.composition.request_audio_import(kind, ctx);
                    ui.close();
                }
            }
        });
    });
    ui.separator();
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(20, 29, 31))
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            if let Some(composition) = &workspace.composition.active {
                if composition.assets.is_empty() {
                    ui.strong("Aucun média importé dans ce montage");
                    ui.add_space(5.0);
                    ui.label("Les sources ajoutées seront copiées dans le projet actif.");
                } else {
                    for asset in &composition.assets {
                        let kind = match asset.kind {
                            crate::editing_studio::CompositionAssetKind::Video => "VIDÉO",
                            crate::editing_studio::CompositionAssetKind::Audio => "AUDIO",
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(kind).small().strong().color(ACCENT));
                            ui.label(&asset.name);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.small(format_timestamp(
                                        asset.duration_us as f64 / 1_000_000.0,
                                    ));
                                },
                            );
                        });
                        ui.separator();
                    }
                }
            } else {
                ui.strong("Choisis ou crée un montage pour gérer ses médias");
                ui.add_space(5.0);
                ui.label("L’import créera un montage dans le projet courant si nécessaire.");
            }
        });
}

fn editor_timeline_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
) {
    egui::Frame::new()
        .fill(TIMELINE_FILL)
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(47, 61, 64)))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().interact_size.y = 27.0;
            let toolbar = ui.horizontal_wrapped(|ui| {
                ui.heading(
                    egui::RichText::new("Pistes").color(egui::Color32::from_rgb(233, 239, 237)),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(if workspace.current_version().is_some() {
                        "Rendu sélectionné · lecture seule"
                    } else {
                        "Aucune composition active"
                    })
                    .small()
                    .color(egui::Color32::from_rgb(177, 190, 187)),
                );
                ui.add_enabled(false, egui::Button::new("Annuler"));
                ui.add_enabled(false, egui::Button::new("Rétablir"));
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(0, 107, 87))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(11, 5))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Sélection")
                                .small()
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                    });
                for tool in ["Lame", "Aimant", "Lier", "+ Piste"] {
                    ui.add_enabled(false, egui::Button::new(tool))
                        .on_hover_text("L’édition des clips sera activée avec les compositions.");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Ajuster").clicked() {
                        workspace.timeline_zoom = 1.0;
                        workspace.timeline_start_seconds = 0.0;
                    }
                    if ui.small_button("＋").clicked() {
                        workspace.zoom_timeline(1.4);
                    }
                    if ui.small_button("−").clicked() {
                        workspace.zoom_timeline(1.0 / 1.4);
                    }
                    ui.label(format!(
                        "Zoom {} %",
                        (workspace.timeline_zoom * 100.0).round() as u32
                    ));
                });
            });
            let toolbar_height = toolbar.response.rect.height();

            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(
                    ui.available_width(),
                    (height - toolbar_height - 40.0).max(48.0),
                ),
                egui::Sense::click_and_drag(),
            );
            paint_timeline(ui, workspace, rect, &response);
            ui.horizontal(|ui| {
                ui.small("Verrouiller · afficher · solo/muet");
                ui.separator();
                ui.small("Marqueurs de commentaire liés à l’image");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small("PROPOSITION · MULTIPISTE");
                });
            });
        });
    timeline_group_window(ctx, workspace);
}

fn paint_timeline(
    ui: &egui::Ui,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    response: &egui::Response,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(4), TIMELINE_CANVAS);
    let duration = workspace
        .current_version()
        .map_or(0.0, |version| version.duration_seconds());
    let header_width = (rect.width() * 0.115).clamp(118.0, 184.0);
    let ruler_height = 30.0_f32.min(rect.height() * 0.25);
    let row_count = if rect.height() >= 174.0 { 4 } else { 2 };
    let row_height = ((rect.height() - ruler_height) / row_count as f32).max(28.0);
    let timeline_left = rect.left() + header_width;
    let timeline_width = (rect.right() - timeline_left - 4.0).max(1.0);
    let span = if duration > 0.0 {
        (duration / workspace.timeline_zoom as f64).clamp(0.1, duration)
    } else {
        0.0
    };
    let start = if duration > 0.0 {
        workspace
            .timeline_start_seconds
            .clamp(0.0, (duration - span).max(0.0))
    } else {
        0.0
    };
    let end = (start + span).min(duration);
    let px_per_second = if span > 0.0 {
        timeline_width as f64 / span
    } else {
        0.0
    };

    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(header_width, rect.height())),
        egui::CornerRadius::same(4),
        egui::Color32::from_rgb(19, 27, 30),
    );
    let tracks: [(&str, &str); 4] = [
        ("V2", "TITRES"),
        ("V1", "VIDÉO"),
        ("A1", "VOIX OFF"),
        ("A2", "MUSIQUE"),
    ];
    for tick in 0..=8 {
        let ratio = tick as f32 / 8.0;
        let x = timeline_left + timeline_width * ratio;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(45, 58, 61)),
        );
        if duration > 0.0 {
            let seconds = start + (end - start) * ratio as f64;
            painter.text(
                egui::pos2(x + 4.0, rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                format_timestamp(seconds),
                egui::FontId::monospace(9.0),
                egui::Color32::from_rgb(179, 192, 189),
            );
        }
    }

    let visible_tracks = if row_count == 2 {
        &tracks[1..3]
    } else {
        &tracks[..]
    };
    for (index, (code, label)) in visible_tracks.iter().enumerate() {
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row = egui::Rect::from_min_size(
            egui::pos2(rect.left(), row_top),
            egui::vec2(rect.width(), row_height.min(rect.bottom() - row_top)),
        );
        painter.rect_filled(
            row,
            egui::CornerRadius::ZERO,
            if index % 2 == 0 {
                egui::Color32::from_rgb(22, 31, 34)
            } else {
                egui::Color32::from_rgb(25, 34, 37)
            },
        );
        painter.line_segment(
            [row.left_bottom(), row.right_bottom()],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(49, 62, 64)),
        );
        painter.text(
            egui::pos2(rect.left() + 12.0, row.center().y - 5.0),
            egui::Align2::LEFT_CENTER,
            *code,
            egui::FontId::proportional(12.0),
            egui::Color32::from_rgb(228, 236, 233),
        );
        painter.text(
            egui::pos2(rect.left() + 39.0, row.center().y - 5.0),
            egui::Align2::LEFT_CENTER,
            *label,
            egui::FontId::proportional(9.0),
            egui::Color32::from_rgb(153, 170, 166),
        );
        for (label, x) in [
            ("Voir", rect.left() + header_width - 50.0),
            ("Verrou", rect.left() + header_width - 34.0),
        ] {
            painter.text(
                egui::pos2(x, row.center().y + 8.0),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(7.0),
                egui::Color32::from_rgb(102, 120, 118),
            );
        }
    }

    let mut comment_groups: BTreeMap<i32, Vec<&Comment>> = BTreeMap::new();
    if duration > 0.0 {
        for comment in &workspace.comments {
            let seconds = comment.timestamp_us as f64 / 1_000_000.0;
            if seconds < start || seconds > end {
                continue;
            }
            let x = timeline_left + ((seconds - start) * px_per_second) as f32;
            comment_groups
                .entry((x / 9.0).round() as i32)
                .or_default()
                .push(comment);
        }
    }

    let video_row_index = if row_count == 2 { 0 } else { 1 };
    if duration > 0.0 {
        let clip_top = rect.top() + ruler_height + row_height * video_row_index as f32 + 6.0;
        let clip_bottom =
            rect.top() + ruler_height + row_height * (video_row_index + 1) as f32 - 6.0;
        let clip = egui::Rect::from_min_max(
            egui::pos2(timeline_left + 2.0, clip_top),
            egui::pos2(timeline_left + timeline_width - 2.0, clip_bottom),
        );
        painter.rect_filled(
            clip,
            egui::CornerRadius::same(5),
            egui::Color32::from_rgb(39, 66, 84),
        );
        painter.rect_stroke(
            clip,
            egui::CornerRadius::same(5),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(83, 119, 144)),
            egui::StrokeKind::Inside,
        );
        let version_number = workspace
            .current_version()
            .map_or(0, |version| version.version_number);
        painter.text(
            clip.left_top() + egui::vec2(9.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!("Rendu · Version {version_number} · lecture seule"),
            egui::FontId::proportional(10.0),
            egui::Color32::from_rgb(230, 239, 238),
        );
    } else {
        painter.text(
            egui::pos2(
                timeline_left + 12.0,
                rect.top() + ruler_height + row_height * 0.55,
            ),
            egui::Align2::LEFT_CENTER,
            "Sélectionnez un rendu dans Rendus pour afficher sa durée.",
            egui::FontId::proportional(10.0),
            egui::Color32::from_rgb(151, 168, 165),
        );
    }

    let marker_y = rect.top() + ruler_height - 5.0;
    for comments in comment_groups.values() {
        let comment = comments[0];
        let seconds = comment.timestamp_us as f64 / 1_000_000.0;
        let x = timeline_left + ((seconds - start) * px_per_second) as f32;
        let color = if comments.iter().any(|item| item.status == "to_verify") {
            egui::Color32::from_rgb(115, 180, 236)
        } else if comments.iter().any(|item| item.status == "resolved") {
            egui::Color32::from_rgb(91, 164, 126)
        } else {
            egui::Color32::from_rgb(238, 185, 77)
        };
        let marker = [
            egui::pos2(x, marker_y - 5.0),
            egui::pos2(x - 5.0, marker_y + 4.0),
            egui::pos2(x + 5.0, marker_y + 4.0),
        ];
        painter.add(egui::Shape::convex_polygon(
            marker.to_vec(),
            color,
            egui::Stroke::NONE,
        ));
        if comments.len() > 1 {
            painter.text(
                egui::pos2(x + 7.0, marker_y - 3.0),
                egui::Align2::LEFT_CENTER,
                comments.len().to_string(),
                egui::FontId::proportional(9.0),
                egui::Color32::WHITE,
            );
        }
    }

    if duration > 0.0 {
        let playhead_x =
            timeline_left + ((workspace.current_time_seconds - start) * px_per_second) as f32;
        painter.line_segment(
            [
                egui::pos2(playhead_x, rect.top() + ruler_height - 1.0),
                egui::pos2(playhead_x, rect.bottom()),
            ],
            egui::Stroke::new(2.0, egui::Color32::from_rgb(28, 180, 143)),
        );
        painter.circle_filled(
            egui::pos2(playhead_x, rect.top() + ruler_height),
            4.0,
            egui::Color32::from_rgb(28, 180, 143),
        );
    }

    if (response.clicked() || response.dragged()) && duration > 0.0 {
        if let Some(pointer) = response.interact_pointer_pos() {
            let marker_hit = comment_groups
                .values()
                .find(|comments| {
                    let seconds = comments[0].timestamp_us as f64 / 1_000_000.0;
                    let x = timeline_left + ((seconds - start) * px_per_second) as f32;
                    (x - pointer.x).abs() < 8.0 && (marker_y - pointer.y).abs() < 10.0
                })
                .map(|comments| {
                    comments
                        .iter()
                        .map(|comment| comment.comment_id.clone())
                        .collect::<Vec<_>>()
                });
            if let Some(ids) = marker_hit {
                if ids.len() > 1 {
                    workspace.timeline_group = Some(ids);
                } else if let Some(id) = ids.first() {
                    open_comment_at_playhead(workspace, id);
                }
            } else if pointer.x >= timeline_left {
                let ratio = ((pointer.x - timeline_left) / timeline_width).clamp(0.0, 1.0);
                workspace.seek_seconds(start + (end - start) * ratio as f64);
            }
        }
    }
    if response.hovered() && ui.input(|input| input.modifiers.ctrl) {
        let delta = ui.input(|input| input.raw_scroll_delta.y);
        if delta.abs() > 0.0 {
            workspace.zoom_timeline(if delta > 0.0 { 1.12 } else { 1.0 / 1.12 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{design_board_work_area, egui};

    #[test]
    fn design_board_backdrop_stays_inside_studio_and_navigation_bounds() {
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 1000.0));
        let studio = egui::Rect::from_min_max(egui::pos2(0.0, 64.0), egui::pos2(1180.0, 920.0));
        let navigation =
            egui::Rect::from_min_max(egui::pos2(24.0, 130.0), egui::pos2(1140.0, 184.0));

        let work_area = design_board_work_area(screen, studio, navigation);

        assert_eq!(
            work_area,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1140.0, 920.0))
        );
        assert!(work_area.right() < screen.right());
        assert!(work_area.bottom() < screen.bottom());
    }
}
