use std::{collections::HashSet, time::Duration};

use super::{
    agent_context_share::{
        ShareSurface, composition_instant_payload, selection_payload, share_button,
        share_icon_button,
    },
    app_state::{
        EditingStudioCompactCompositionPane, EditingStudioCompositionPanel,
        EditingStudioTimelineSidebar, EditingStudioUiState, EditingStudioView,
    },
    editing_studio_render_ui::format_timestamp,
    egui,
};
use crate::editing_studio::{
    AnimationProperty, AudioClipKind, Composition, CompositionAssetKind, CompositionEditorState,
    CompositionTrack, KeyframeInterpolation, TextAlignment, TimelineDragMode, TimelineEdit,
    Workspace as StudioWorkspace, evaluate_property, frame_to_us, max_keyframe_frame,
    prune_keyframes_for_clip, timeline_share_target_label, us_to_frame,
};

#[path = "editing_studio_composition_ui/animation.rs"]
mod animation;
#[path = "editing_studio_composition_ui/share_selection.rs"]
mod share_selection;
#[path = "editing_studio_composition_ui/track_controls.rs"]
mod track_controls;

use super::editing_studio_theme::*;

const TIMELINE_RESIZE_GRIP_WIDTH: f32 = 12.0;

type TimelineTrack = CompositionTrack;

fn timeline_track_layout(composition: &Composition) -> Vec<TimelineTrack> {
    composition.tracks.clone()
}

fn track_row(tracks: &[TimelineTrack], track_id: &str) -> usize {
    tracks
        .iter()
        .position(|track| track.track_id == track_id)
        .unwrap_or(0)
}

fn timeline_visible_sidebars(editor_ui: &EditingStudioUiState) -> (bool, bool) {
    (
        editor_ui.timeline_workspace_panel_open,
        editor_ui.timeline_inspector_panel_open,
    )
}

fn timeline_panel_commands(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState) {
    for (panel, label, help) in [
        (
            EditingStudioCompositionPanel::Media,
            "Médias",
            "Afficher ou masquer les médias de la composition",
        ),
        (
            EditingStudioCompositionPanel::Sequences,
            "Séquences",
            "Afficher ou masquer la liste des séquences",
        ),
    ] {
        let (workspace_open, _) = timeline_visible_sidebars(editor_ui);
        let selected = workspace_open && editor_ui.timeline_composition_panel == panel;
        let response = ui
            .add(
                egui::Button::new(
                    egui::RichText::new(label)
                        .color(if selected { TEXT } else { TEXT_MUTED })
                        .strong(),
                )
                .frame(false)
                .min_size(egui::vec2(0.0, STRIP_HEIGHT - 8.0)),
            )
            .on_hover_text(help);
        if selected {
            ui.painter().hline(
                response.rect.x_range(),
                response.rect.bottom() + 2.0,
                egui::Stroke::new(2.0, ACCENT),
            );
        }
        if response.clicked() {
            if selected {
                editor_ui.timeline_workspace_panel_open = false;
                editor_ui.timeline_last_open_sidebar = editor_ui
                    .timeline_inspector_panel_open
                    .then_some(EditingStudioTimelineSidebar::Inspector);
            } else {
                editor_ui.timeline_workspace_panel_open = true;
                editor_ui.timeline_last_open_sidebar =
                    Some(EditingStudioTimelineSidebar::Workspace);
                editor_ui.timeline_composition_panel = panel;
            }
        }
    }

    let (_, inspector_open) = timeline_visible_sidebars(editor_ui);
    let inspector_response = ui
        .add(
            egui::Button::new(
                egui::RichText::new("Inspecteur")
                    .color(if inspector_open { TEXT } else { TEXT_MUTED })
                    .strong(),
            )
            .frame(false)
            .min_size(egui::vec2(0.0, STRIP_HEIGHT - 8.0)),
        )
        .on_hover_text("Afficher ou masquer les propriétés de l’élément sélectionné");
    if inspector_open {
        ui.painter().hline(
            inspector_response.rect.x_range(),
            inspector_response.rect.bottom() + 2.0,
            egui::Stroke::new(2.0, ACCENT),
        );
    }
    if inspector_response.clicked() {
        if inspector_open {
            editor_ui.timeline_inspector_panel_open = false;
            editor_ui.timeline_last_open_sidebar = editor_ui
                .timeline_workspace_panel_open
                .then_some(EditingStudioTimelineSidebar::Workspace);
        } else {
            editor_ui.timeline_inspector_panel_open = true;
            editor_ui.timeline_last_open_sidebar = Some(EditingStudioTimelineSidebar::Inspector);
        }
    }
}

pub(super) fn composition_editor_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
    project_title: &str,
) -> Option<egui::Rect> {
    if !workspace.composition.timeline_share_selection().enabled() {
        handle_shortcuts(ctx, workspace);
    }
    if let Some(notice) = workspace
        .composition
        .timeline_share_selection_mut()
        .take_notice()
    {
        workspace.composition.notice = Some(notice);
    }
    let compact = ui.available_width() < 920.0;
    #[cfg(windows)]
    let inline_navigation =
        super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
    #[cfg(not(windows))]
    let inline_navigation = false;
    #[cfg(windows)]
    let navigation_header_in_previous_row = !inline_navigation
        && super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(workspace, editor_ui);
    #[cfg(not(windows))]
    let navigation_header_in_previous_row = false;
    let composition_selector_in_header =
        inline_navigation || navigation_header_in_previous_row || (!compact && !expanded_timeline);
    #[cfg(windows)]
    let separate_common_toolbar = ui.available_width() < 920.0;
    let preview_expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);

    let band_bounds = ui.available_rect_before_wrap();
    let band_shape = ui.painter().add(egui::Shape::Noop);
    let band = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            #[cfg(windows)]
            {
                if !editor_ui.design_board_open && !navigation_header_in_previous_row {
                    if inline_navigation {
                        super::editing_studio_ui::studio_project_heading_inline(ui, project_title);
                    } else {
                        super::editing_studio_ui::studio_project_heading(ui, project_title);
                    }
                    ui.separator();
                }
            }
            #[cfg(windows)]
            if inline_navigation {
                super::editing_studio_editor_ui::render_studio_view_navigation_inline(
                    ui, workspace, editor_ui,
                );
            }
            let title = if expanded_timeline {
                "Timeline de composition"
            } else {
                "Montage vidéo"
            };
            if !inline_navigation && !navigation_header_in_previous_row {
                ui.heading(egui::RichText::new(title).color(TEXT));
            }
            if composition_selector_in_header {
                composition_selector(ui, &mut workspace.composition);
            } else if !compact && let Some(composition) = &workspace.composition.active {
                ui.label(
                    egui::RichText::new(&composition.name)
                        .small()
                        .color(TEXT_MUTED),
                );
            }
            if workspace.composition.active.is_none() || preview_expanded {
                let text_enabled = workspace.composition.active.is_some();
                super::editing_studio_rush_ui::add_clip_menu(ui, workspace, text_enabled);
            }
            ui.add_enabled(
                workspace.composition.dirty && !workspace.composition.saving,
                egui::Button::new("Enregistrer"),
            )
            .clicked()
            .then(|| workspace.composition.retry_save());
            let status = if workspace.composition.loading {
                "Chargement…"
            } else if workspace.composition.saving {
                "Sauvegarde…"
            } else if workspace.composition.dirty {
                "Modifications à enregistrer"
            } else if workspace.composition.active.is_some() {
                "Enregistré"
            } else {
                "Aucun montage"
            };
            ui.label(egui::RichText::new(status).small().color(
                if workspace.composition.error.is_some() {
                    ERROR
                } else {
                    TEXT_MUTED
                },
            ));
            if expanded_timeline && workspace.composition.active.is_some() && !preview_expanded {
                timeline_panel_commands(ui, editor_ui);
            }
            #[cfg(windows)]
            if !editor_ui.design_board_open && !separate_common_toolbar {
                ui.separator();
                let action_order = if inline_navigation {
                    super::editing_studio_ui::StudioActionOrder::Wide
                } else {
                    super::editing_studio_ui::StudioActionOrder::Compact
                };
                super::editing_studio_ui::studio_action_bar(
                    ui,
                    workspace,
                    editor_ui,
                    ctx,
                    true,
                    action_order,
                    false,
                );
            }
        });
        #[cfg(windows)]
        if !editor_ui.design_board_open && separate_common_toolbar {
            ui.horizontal_wrapped(|ui| {
                let action_row_width = ui.available_width();
                ui.set_width(action_row_width);
                super::editing_studio_ui::studio_action_bar(
                    ui,
                    workspace,
                    editor_ui,
                    ctx,
                    true,
                    super::editing_studio_ui::StudioActionOrder::Compact,
                    true,
                );
            });
        }
    });
    let band_rect = egui::Rect::from_min_max(
        egui::pos2(band_bounds.left() - 10.0, band.response.rect.top() - 2.0),
        egui::pos2(
            band_bounds.right() + 10.0,
            band.response.rect.bottom() + 4.0,
        ),
    );
    ui.painter().set(
        band_shape,
        egui::Shape::rect_filled(band_rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP),
    );
    ui.painter().line_segment(
        [band_rect.left_bottom(), band_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR),
    );

    if !editor_ui.design_board_open {
        super::editing_studio_ui::composition_render_status_ui(ui, workspace);
    }

    if let Some(error) = &workspace.composition.error {
        ui.colored_label(ERROR, error);
        if workspace.composition.dirty
            && !workspace.composition.saving
            && ui.small_button("Réessayer la sauvegarde").clicked()
        {
            workspace.composition.retry_save();
        }
        if workspace.composition.load_failed && ui.small_button("Réessayer le chargement").clicked()
        {
            workspace.composition.retry_load(ctx);
        }
    } else {
        let selection = workspace.composition.timeline_share_selection();
        let selection_notice = selection.persistent_notice().map(str::to_owned);
        let notice = if selection.enabled() {
            workspace
                .composition
                .notice
                .as_deref()
                .filter(|notice| !share_selection::is_share_selection_notice(notice))
                .map(str::to_owned)
        } else {
            selection_notice.or_else(|| workspace.composition.notice.clone())
        };
        if let Some(notice) = notice {
            ui.small(notice);
        }
    }

    if workspace.project_id.is_empty() {
        empty_state(
            ui,
            "Aucun projet actif",
            "Sélectionne un projet dans l’en-tête du Studio pour créer un montage.",
            None,
        );
        return None;
    }
    if workspace.composition.loading {
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement des montages de ce projet…");
        });
        ctx.request_repaint_after(Duration::from_millis(150));
        return None;
    }
    if workspace.composition.active.is_none() {
        let selected_version = workspace.current_version().cloned();
        let mut start_from_selected = false;
        egui::Frame::new()
            .fill(PANEL)
            .stroke(egui::Stroke::new(1.0, SEPARATOR))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(22))
            .show(ui, |ui| {
                ui.set_min_height((ui.available_height() - 12.0).max(280.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(32.0);
                    ui.heading("Crée ton montage vidéo");
                    ui.label("Importe un rush, puis sélectionne, coupe ou supprime ses extraits dans la timeline.");
                    ui.add_space(8.0);
                    ui.label("Le montage et ses médias seront enregistrés dans le projet actif.");
                    ui.add_space(22.0);
                    ui.horizontal(|ui| {
                        if let Some(version) = &selected_version {
                            start_from_selected = ui
                                .add(
                                    egui::Button::new("Créer depuis le rendu sélectionné")
                                        .fill(ACCENT),
                                )
                                .clicked();
                            ui.label(format!(
                                "{} · {} × {} · {}",
                                version.version_number,
                                version.width,
                                version.height,
                                format_timestamp(version.duration_seconds())
                            ));
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("＋ Nouvelle composition vide").clicked() {
                            workspace.composition.create_blank(&workspace.project_id);
                        }
                        if ui.button("＋ Importer une vidéo…").clicked() {
                            workspace.composition.request_video_import(ctx);
                        }
                    });
                    ui.add_space(16.0);
                    if workspace.composition.compositions.is_empty() {
                        ui.label(
                            egui::RichText::new("Aucun montage enregistré dans ce projet.")
                                .small()
                                .color(TEXT_MUTED),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(
                                "Choisis un montage dans la bibliothèque pour continuer.",
                            )
                            .small()
                            .color(TEXT_MUTED),
                        );
                    }
                });
            });
        if start_from_selected {
            if let Some(version) = selected_version.as_ref() {
                workspace
                    .composition
                    .create_from_version(&workspace.project_id, version);
            }
        }
        return None;
    }

    if preview_expanded {
        super::editing_studio_rush_ui::expanded_preview_controls(ui, ctx, workspace);
        let height = ui.available_height().max(120.0);
        return preview_panel(
            ui,
            ctx,
            workspace,
            editor_ui,
            project_title,
            compact,
            height,
        );
    }

    let total_height = ui.available_height();
    let track_count = workspace
        .composition
        .active
        .as_ref()
        .map(timeline_track_layout)
        .map_or(3, |tracks| tracks.len());
    let compact_minimum = 90.0 + 20.0 * track_count as f32;
    let (timeline_ratio, timeline_ceiling) = if expanded_timeline {
        (0.46, 450.0_f32)
    } else if editor_ui.view == EditingStudioView::TextAudio && compact {
        (0.34, 320.0_f32)
    } else if editor_ui.view == EditingStudioView::TextAudio {
        (0.42, 450.0_f32)
    } else {
        (0.34, 320.0_f32)
    };
    let maximum_height = timeline_ceiling.min((total_height - 210.0).max(160.0));
    let minimum_height = (if expanded_timeline {
        220.0
    } else if compact {
        compact_minimum
    } else {
        205.0
    })
    .min(maximum_height);
    let automatic_timeline_height =
        (total_height * timeline_ratio).clamp(minimum_height, maximum_height);
    let timeline_height = workspace
        .timeline_height_override
        .unwrap_or(automatic_timeline_height)
        .clamp(minimum_height, maximum_height);
    let content_height = (total_height - timeline_height - 20.0).max(150.0);
    let inner_height = (content_height - if compact { 16.0 } else { 24.0 }).max(120.0);
    let (timeline_workspace_open, timeline_inspector_open) = timeline_visible_sidebars(editor_ui);

    let mut preview_rect = None;
    let (content_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), content_height),
        egui::Sense::hover(),
    );
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-bounded-preview-inspector")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    content_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(if compact { 8 } else { 12 }))
        .show(&mut content_ui, |ui| {
            ui.set_min_height(inner_height);
            ui.set_max_height(inner_height);
            let available = ui.available_size();
            let left_width = if expanded_timeline {
                if timeline_workspace_open {
                    (available.x * 0.30).clamp(260.0, 560.0)
                } else {
                    0.0
                }
            } else {
                (available.x * 0.42).clamp(320.0, 420.0)
            };
            let inspector_width = if expanded_timeline {
                if timeline_inspector_open {
                    (available.x * 0.28)
                        .clamp(300.0, 520.0)
                        .min((available.x - left_width - 320.0).max(260.0))
                } else {
                    0.0
                }
            } else {
                (available.x * 0.30)
                    .clamp(300.0, 560.0)
                    .min((available.x - left_width - 320.0).max(260.0))
            };
            let gap = 10.0;
            let visible_gaps = (if left_width > 0.0 { gap } else { 0.0 })
                + if inspector_width > 0.0 { gap } else { 0.0 };
            if compact && !expanded_timeline && editor_ui.view == EditingStudioView::TextAudio {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let tab_width = ((ui.available_width() - 12.0) / 3.0).max(0.0);
                        for (pane, label, tooltip) in [
                            (
                                EditingStudioCompactCompositionPane::Media,
                                "Médias",
                                "Choisir une source à glisser sur la timeline",
                            ),
                            (
                                EditingStudioCompactCompositionPane::Preview,
                                "Aperçu",
                                "Prévisualiser le montage",
                            ),
                            (
                                EditingStudioCompactCompositionPane::Inspector,
                                "Inspecteur",
                                "Modifier les propriétés de la sélection",
                            ),
                        ] {
                            let selected = editor_ui.composition_compact_pane == pane;
                            let response = ui
                                .add_sized(
                                    egui::vec2(tab_width, 30.0),
                                    egui::Button::selectable(selected, label),
                                )
                                .on_hover_text(tooltip);
                            if response.clicked() {
                                editor_ui.composition_compact_pane = pane;
                            }
                        }
                    });
                    ui.add_space(gap);
                    let pane = editor_ui.composition_compact_pane;
                    let pane_size = ui.available_size();
                    let pane_response = ui.allocate_ui_with_layout(
                        pane_size,
                        egui::Layout::top_down(egui::Align::Min),
                        |panel_ui| match pane {
                            EditingStudioCompactCompositionPane::Media => {
                                composition_workspace_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    false,
                                    true,
                                    composition_selector_in_header,
                                );
                            }
                            EditingStudioCompactCompositionPane::Preview => {
                                preview_rect = preview_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    true,
                                    pane_size.y,
                                );
                            }
                            EditingStudioCompactCompositionPane::Inspector => {
                                inspector_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    false,
                                );
                            }
                        },
                    );
                    preview_rect = preview_rect
                        .map(|rect| rect.intersect(pane_response.response.rect))
                        .filter(|rect| rect.is_positive());
                });
            } else if compact {
                let preview_height = (available.x * 9.0 / 16.0 + 120.0).clamp(300.0, 620.0);
                let composition_height = available.y.clamp(260.0, 380.0);
                let inspector_height = available.y.clamp(280.0, 420.0);
                let scroll_output = egui::ScrollArea::vertical()
                    .id_salt(if expanded_timeline {
                        "studio-timeline-stacked-panels"
                    } else {
                        "studio-composition-stacked-panels"
                    })
                    .auto_shrink([false, false])
                    .max_height(available.y)
                    .show(ui, |ui| {
                        ui.set_width(available.x);
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, gap);
                        if !expanded_timeline || timeline_workspace_open {
                            ui.allocate_ui_with_layout(
                                egui::vec2(available.x, composition_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    composition_workspace_panel(
                                        ui,
                                        ctx,
                                        workspace,
                                        editor_ui,
                                        expanded_timeline,
                                        false,
                                        composition_selector_in_header,
                                    )
                                },
                            );
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(available.x, preview_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                preview_rect = preview_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    true,
                                    preview_height,
                                );
                            },
                        );
                        if !expanded_timeline || timeline_inspector_open {
                            ui.allocate_ui_with_layout(
                                egui::vec2(available.x, inspector_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    inspector_panel(
                                        ui,
                                        ctx,
                                        workspace,
                                        editor_ui,
                                        project_title,
                                        expanded_timeline,
                                    )
                                },
                            );
                        }
                    });
                preview_rect = preview_rect
                    .map(|rect| rect.intersect(scroll_output.inner_rect))
                    .filter(|rect| rect.is_positive());
            } else {
                let preview_width =
                    (available.x - left_width - inspector_width - visible_gaps).max(220.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if left_width > 0.0 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_width, available.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                composition_workspace_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    expanded_timeline,
                                    false,
                                    composition_selector_in_header,
                                )
                            },
                        );
                        if preview_width > 0.0 || inspector_width > 0.0 {
                            ui.add_space(gap);
                        }
                    }
                    if preview_width > 0.0 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(preview_width, available.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                preview_rect = preview_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    false,
                                    available.y,
                                );
                            },
                        );
                        if inspector_width > 0.0 {
                            ui.add_space(gap);
                        }
                    }
                    if inspector_width > 0.0 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(inspector_width, available.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                inspector_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    expanded_timeline,
                                )
                            },
                        );
                    }
                });
            }
        });

    ui.add_space(8.0);
    let timeline_panel_rect = draw_timeline_panel(
        ui,
        ctx,
        workspace,
        timeline_height,
        expanded_timeline,
        compact,
    );
    if !ctx.wants_keyboard_input() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        workspace.composition.cancel_timeline_drag();
        workspace
            .composition
            .timeline_share_selection_mut()
            .cancel_range();
        egui::DragAndDrop::clear_payload(ctx);
        ctx.request_repaint();
    }
    if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
        egui::DragAndDrop::clear_payload(ctx);
    }
    if let Some(panel_rect) = timeline_panel_rect {
        timeline_resize_handle(
            ui,
            ctx,
            workspace,
            content_rect,
            panel_rect,
            timeline_height,
            minimum_height,
            maximum_height,
        );
    }
    let _ = editor_ui;
    preview_rect
        .map(|rect| rect.intersect(content_rect))
        .filter(|rect| rect.is_positive())
}

pub(super) fn timeline_share_selection_button(
    ui: &mut egui::Ui,
    editor: &mut CompositionEditorState,
) {
    share_selection::timeline_selection_button(ui, editor);
}

fn empty_state(ui: &mut egui::Ui, title: &str, detail: &str, action: Option<&str>) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(22))
        .show(ui, |ui| {
            ui.set_min_height((ui.available_height() - 10.0).max(240.0));
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                ui.heading(title);
                ui.add_space(8.0);
                ui.label(detail);
                if let Some(action) = action {
                    ui.add_space(16.0);
                    let _ = ui.button(action);
                }
            });
        });
}

pub(super) fn composition_selector(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
    let current = editor
        .active
        .as_ref()
        .map(|composition| composition.composition_id.clone())
        .unwrap_or_default();
    egui::ComboBox::from_id_salt("studio-composition-select")
        .selected_text(
            editor
                .active
                .as_ref()
                .map_or("Choisir un montage", |composition| &composition.name),
        )
        .show_ui(ui, |ui| {
            let items = editor.compositions.clone();
            for composition in items {
                let response =
                    ui.selectable_label(current == composition.composition_id, &composition.name);
                if response.clicked() {
                    editor.select_composition(&composition.composition_id);
                }
            }
        });
}

fn composition_workspace_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
    hide_composition_tabs: bool,
    selector_in_header: bool,
) {
    let panel_height = ui.available_height();
    let show_composition_tabs = !expanded_timeline && !hide_composition_tabs;
    let panel_margin = if show_composition_tabs { 6 } else { 10 };
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(panel_margin))
        .show(ui, |ui| {
            ui.set_min_height((panel_height - 2.0 * panel_margin as f32).max(0.0));
            if show_composition_tabs {
                let tab_bar = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (tab, label, tab_width) in [
                        (EditingStudioCompositionPanel::Sequences, "Séquences", 120.0),
                        (EditingStudioCompositionPanel::Media, "Médias", 100.0),
                    ] {
                        let selected = editor_ui.composition_panel == tab;
                        let response = ui.add_sized(
                            egui::vec2(tab_width, 34.0),
                            egui::Button::new(
                                egui::RichText::new(label).small().color(if selected {
                                    ACCENT
                                } else {
                                    TEXT
                                }),
                            )
                            .frame(false),
                        );
                        if response.clicked() {
                            editor_ui.composition_panel = tab;
                        }
                        if selected {
                            ui.painter().line_segment(
                                [
                                    response.rect.left_bottom() - egui::vec2(0.0, 1.0),
                                    response.rect.right_bottom() - egui::vec2(0.0, 1.0),
                                ],
                                egui::Stroke::new(2.0, ACCENT),
                            );
                        }
                    }
                });
                let divider_y = tab_bar.response.rect.bottom();
                ui.painter().line_segment(
                    [
                        egui::pos2(tab_bar.response.rect.left(), divider_y),
                        egui::pos2(ui.max_rect().right(), divider_y),
                    ],
                    egui::Stroke::new(1.0, SEPARATOR),
                );
                ui.add_space(6.0);
            } else {
                ui.label(
                    egui::RichText::new("MONTAGE")
                        .small()
                        .strong()
                        .color(ACCENT),
                );
                if !selector_in_header {
                    composition_selector(ui, &mut workspace.composition);
                }
                ui.add_space(6.0);
                ui.separator();
            }
            let panel = if expanded_timeline {
                editor_ui.timeline_composition_panel
            } else if hide_composition_tabs {
                EditingStudioCompositionPanel::Media
            } else {
                editor_ui.composition_panel
            };
            match panel {
                EditingStudioCompositionPanel::Sequences => {
                    composition_sequence_list(ui, &mut workspace.composition)
                }
                EditingStudioCompositionPanel::Media => composition_assets_panel_ui(
                    ui,
                    ctx,
                    &mut workspace.composition,
                    if expanded_timeline {
                        "studio-timeline-media-list"
                    } else {
                        "studio-composition-media-list"
                    },
                    show_composition_tabs,
                ),
            }
        });
}

fn composition_sequence_list(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
    ui.label(
        egui::RichText::new("PISTES")
            .font(bold_font(ui.ctx(), TEXT_PANEL_TITLE))
            .color(ACCENT),
    );
    ui.add_space(4.0);
    let Some(composition) = &editor.active else {
        ui.label(egui::RichText::new("Aucun montage actif").color(TEXT_MUTED));
        return;
    };
    let mut clips = Vec::new();
    clips.extend(composition.video_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Vidéo", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("VIDÉO · {name}"),
            clip.duration_us,
        )
    }));
    clips.extend(composition.image_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Image", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("IMAGE · {name}"),
            clip.duration_us,
        )
    }));
    clips.extend(composition.text_clips.iter().map(|clip| {
        (
            clip.clip_id.clone(),
            format!("TEXTE · {}", clip.text),
            clip.duration_us,
        )
    }));
    clips.extend(composition.audio_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Audio", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("{} · {name}", clip.kind.label()),
            clip.duration_us,
        )
    }));
    if clips.is_empty() {
        ui.label(
            egui::RichText::new("Les pistes apparaîtront ici quand tu ajouteras des éléments.")
                .small()
                .color(TEXT_MUTED),
        );
    } else {
        egui::ScrollArea::vertical()
            .id_salt("studio-composition-sequence-list")
            .show(ui, |ui| {
                for (clip_id, label, duration_us) in clips {
                    let selected = editor.selected_clip_id.as_deref() == Some(clip_id.as_str());
                    if ui
                        .selectable_label(
                            selected,
                            format!("{label}\n{:.3} s", duration_us.max(0) as f64 / 1_000_000.0),
                        )
                        .clicked()
                    {
                        editor.select_clip(Some(clip_id));
                    }
                }
            });
    }
}

pub(super) fn composition_assets_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    reference_layout: bool,
) {
    if reference_layout {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(
                egui::RichText::new("MÉDIAS DE LA COMPOSITION")
                    .small()
                    .strong()
                    .color(ACCENT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                composition_import_menu(ui, ctx, editor, true)
            });
        });
        ui.add_space(2.0);
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("MÉDIAS DE LA COMPOSITION")
                    .small()
                    .strong()
                    .color(ACCENT),
            );
            ui.add_space(8.0);
            composition_import_menu(ui, ctx, editor, false);
        });
        ui.separator();
        ui.add_space(6.0);
    }

    let assets = editor
        .active
        .as_ref()
        .map(|composition| composition.assets.clone());
    let Some(assets) = assets else {
        ui.strong("Choisis ou crée un montage pour gérer ses médias");
        ui.add_space(5.0);
        ui.label("L’import créera un montage dans le projet courant si nécessaire.");
        return;
    };
    if assets.is_empty() {
        ui.strong("Aucun média importé dans ce montage");
        ui.add_space(5.0);
        ui.label("Les sources ajoutées seront copiées dans le projet actif.");
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt(list_id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if reference_layout {
                ui.set_width((ui.available_width() - 7.0).max(0.0));
            }
            for asset in assets {
                match asset.kind {
                    CompositionAssetKind::Image => {
                        editor.request_image_preview(&asset.asset_id, &asset.path, ctx)
                    }
                    CompositionAssetKind::Video => {
                        editor.request_video_preview(&asset.asset_id, &asset.path, 0, ctx)
                    }
                    CompositionAssetKind::Audio => {
                        if let Some(path) = asset.waveform_path.as_deref() {
                            editor.request_waveform_preview(&asset.asset_id, path, ctx);
                        }
                    }
                }
                let texture = match asset.kind {
                    CompositionAssetKind::Image => {
                        editor.video_preview_texture(&asset.asset_id).cloned()
                    }
                    CompositionAssetKind::Video => {
                        editor.video_preview_texture(&asset.asset_id).cloned()
                    }
                    CompositionAssetKind::Audio => {
                        editor.waveform_texture(&asset.asset_id).cloned()
                    }
                };
                let card = egui::Frame::new()
                    .fill(PANEL)
                    .stroke(egui::Stroke::new(1.0, SEPARATOR))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(if reference_layout {
                        egui::Margin {
                            left: 12,
                            right: 6,
                            top: 6,
                            bottom: 6,
                        }
                    } else {
                        egui::Margin::same(7)
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (thumbnail_rect, _) = ui.allocate_exact_size(
                                egui::vec2(72.0, if reference_layout { 66.0 } else { 56.0 }),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                thumbnail_rect,
                                egui::CornerRadius::same(3),
                                CANVAS,
                            );
                            if let Some(texture) = &texture {
                                let size = texture.size_vec2();
                                let scale = (thumbnail_rect.width() / size.x.max(1.0))
                                    .min(thumbnail_rect.height() / size.y.max(1.0));
                                let image_rect = egui::Rect::from_center_size(
                                    thumbnail_rect.center(),
                                    size * scale,
                                );
                                ui.painter().image(
                                    texture.id(),
                                    image_rect,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    TEXTURE_TINT,
                                );
                            } else {
                                let placeholder = match asset.kind {
                                    CompositionAssetKind::Image => "IMAGE",
                                    CompositionAssetKind::Video => "VIDÉO",
                                    CompositionAssetKind::Audio => "AUDIO",
                                };
                                ui.painter().text(
                                    thumbnail_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    placeholder,
                                    ui_font(ui.ctx(), TEXT_SMALL),
                                    TEXT_MUTED,
                                );
                            }
                            ui.add_space(if reference_layout { 14.0 } else { 3.0 });
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                ui.add(egui::Label::new(&asset.name).truncate());
                                let details = match asset.kind {
                                    CompositionAssetKind::Image => {
                                        format!("IMAGE · {} × {} px", asset.width, asset.height)
                                    }
                                    CompositionAssetKind::Video => format!(
                                        "VIDÉO · {:.3} s",
                                        asset.duration_us.max(0) as f64 / 1_000_000.0
                                    ),
                                    CompositionAssetKind::Audio => format!(
                                        "AUDIO · {:.3} s",
                                        asset.duration_us.max(0) as f64 / 1_000_000.0
                                    ),
                                };
                                ui.small(details);
                            });
                        });
                    });
                let drag_response = ui.interact(
                    card.response.rect,
                    egui::Id::new(("studio-media-asset-drag", list_id, asset.asset_id.as_str())),
                    egui::Sense::click_and_drag(),
                );
                if drag_response.drag_started() {
                    egui::DragAndDrop::set_payload(ctx, asset.asset_id.clone());
                }
                drag_response
                    .on_hover_cursor(egui::CursorIcon::Grab)
                    .on_hover_text("Glisser ce média sur une piste pour y créer un clip");
                ui.add_space(5.0);
            }
        });
}

pub(super) fn preview_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    compact: bool,
    height_budget: f32,
) -> Option<egui::Rect> {
    let mut preview_rect = None;
    panel_with_margin(ui, if compact { 6 } else { 10 }, |ui| {
        const PREVIEW_HEADER_ROW_HEIGHT: f32 = 32.0;
        const PREVIEW_VERTICAL_GAP: f32 = 6.0;
        const TRANSPORT_ROW_HEIGHT: f32 = 30.0;
        ui.spacing_mut().item_spacing.y = 0.0;
        let dimensions = workspace
            .composition
            .active
            .as_ref()
            .map(|composition| format!("{} × {}", composition.width, composition.height));
        let small_font = ui_font(ui.ctx(), TEXT_SMALL);
        let button_font = ui.style().text_styles[&egui::TextStyle::Button].clone();
        let title_width = ui
            .painter()
            .layout_no_wrap("APERÇU DU MONTAGE".to_owned(), small_font.clone(), ACCENT)
            .size()
            .x
            + 8.0;
        let left_group_width = title_width
            + dimensions.as_ref().map_or(0.0, |dimensions| {
                ui.painter()
                    .layout_no_wrap(dimensions.clone(), small_font.clone(), TEXT_MUTED)
                    .size()
                    .x
            });
        let selection_label = if editor_ui.context_share.is_busy() {
            "Préparation…"
        } else {
            "Partager cette sélection"
        };
        let selection_button_width = ui
            .painter()
            .layout_no_wrap(selection_label.to_owned(), button_font, TEXT)
            .size()
            .x
            + ui.spacing().button_padding.x * 2.0;
        let group_spacing = ui.spacing().item_spacing.x;
        let fixed_action_width = 32.0 * 2.0 + group_spacing;
        let action_group_width = fixed_action_width
            + if compact {
                selection_button_width + group_spacing
            } else {
                0.0
            };
        let available_width = ui.available_width();
        let header_rows: usize =
            if available_width >= left_group_width + action_group_width + group_spacing {
                1
            } else if available_width >= action_group_width || !compact {
                2
            } else {
                3
            };
        let header_row_size = egui::vec2(available_width, PREVIEW_HEADER_ROW_HEIGHT);

        if header_rows == 1 {
            ui.allocate_ui_with_layout(
                header_row_size,
                egui::Layout::left_to_right(egui::Align::Center),
                |row| {
                    preview_header_identity(row, dimensions.as_deref());
                    row.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |actions| {
                            preview_header_actions(
                                actions,
                                ctx,
                                workspace,
                                editor_ui,
                                project_title,
                                compact,
                                true,
                            );
                        },
                    );
                },
            );
        } else {
            ui.allocate_ui_with_layout(
                header_row_size,
                egui::Layout::left_to_right(egui::Align::Center),
                |row| preview_header_identity(row, dimensions.as_deref()),
            );
            ui.add_space(PREVIEW_VERTICAL_GAP);
            ui.allocate_ui_with_layout(
                header_row_size,
                egui::Layout::right_to_left(egui::Align::Center),
                |actions| {
                    preview_header_actions(
                        actions,
                        ctx,
                        workspace,
                        editor_ui,
                        project_title,
                        compact && header_rows == 2,
                        true,
                    );
                },
            );
            if header_rows == 3 {
                ui.add_space(PREVIEW_VERTICAL_GAP);
                ui.allocate_ui_with_layout(
                    header_row_size,
                    egui::Layout::right_to_left(egui::Align::Center),
                    |actions| {
                        composition_selection_share_controls(
                            actions,
                            workspace,
                            editor_ui,
                            project_title,
                        );
                    },
                );
            }
        }

        let feedback_height_before = ui.available_height();
        editor_ui
            .context_share
            .feedback_ui(ui, ctx, &ShareSurface::CompositionInstant);
        if compact {
            editor_ui
                .context_share
                .feedback_ui(ui, ctx, &ShareSurface::CompositionSelection);
        }
        let feedback_height = (feedback_height_before - ui.available_height()).max(0.0);
        let has_share_feedback = feedback_height > 0.5;
        if has_share_feedback {
            ui.add_space(4.0);
        }
        ui.add_space(PREVIEW_VERTICAL_GAP);
        let composition_has_content =
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| {
                    !composition.video_clips.is_empty()
                        || !composition.image_clips.is_empty()
                        || !composition.text_clips.is_empty()
                        || !composition.audio_clips.is_empty()
                });
        let media_loading = workspace.player.composition_media_loading();
        let player_error = workspace
            .player
            .error()
            .or(workspace.player_error.as_deref());
        let status_height = if composition_has_content && (media_loading || player_error.is_some())
        {
            ui.spacing().interact_size.y
        } else {
            0.0
        };
        let header_height = header_rows as f32 * PREVIEW_HEADER_ROW_HEIGHT
            + header_rows.saturating_sub(1) as f32 * PREVIEW_VERTICAL_GAP;
        let panel_margin = if compact { 6.0 } else { 10.0 };
        let panel_edge_height = panel_margin * 2.0 + 2.0;
        let feedback_gap = if has_share_feedback { 4.0 } else { 0.0 };
        let footer_height = PREVIEW_VERTICAL_GAP + TRANSPORT_ROW_HEIGHT;
        let height_limited_preview = (height_budget
            - panel_edge_height
            - header_height
            - feedback_height
            - feedback_gap
            - PREVIEW_VERTICAL_GAP
            - status_height
            - footer_height
            - 2.0)
            .max(0.0);
        let visible_preview_space = ui
            .available_rect_before_wrap()
            .intersect(ui.clip_rect())
            .height();
        let available_preview_height =
            (visible_preview_space - status_height - footer_height).max(0.0);
        let preview_height = height_limited_preview.min(available_preview_height);
        let available_width = ui.available_width();
        let (preview_area, _) = ui.allocate_exact_size(
            egui::vec2(available_width, preview_height),
            egui::Sense::hover(),
        );
        if composition_has_content {
            let aspect = workspace
                .composition
                .active
                .as_ref()
                .map(|composition| composition.width as f32 / composition.height.max(1) as f32)
                .unwrap_or(16.0 / 9.0);
            let width = available_width.min(preview_height * aspect).max(1.0);
            let height = (width / aspect).min(preview_height);
            let video_rect =
                egui::Rect::from_center_size(preview_area.center(), egui::vec2(width, height));
            ui.painter()
                .rect_filled(video_rect, egui::CornerRadius::same(4), CANVAS);
            preview_rect = Some(video_rect);
            if media_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Préparation des médias…");
                });
            } else if let Some(error) = player_error {
                ui.colored_label(ERROR, error);
            }
        } else {
            ui.painter()
                .rect_filled(preview_area, egui::CornerRadius::same(4), CANVAS);
            ui.painter().text(
                preview_area.center(),
                egui::Align2::CENTER_CENTER,
                "Ajoute une vidéo pour démarrer l’aperçu",
                ui_font(ui.ctx(), TEXT_BODY),
                TEXT_MUTED,
            );
        }
        ui.add_space(PREVIEW_VERTICAL_GAP);
        transport_controls(ui, ctx, workspace);
    });
    preview_rect
}

fn preview_header_identity(ui: &mut egui::Ui, dimensions: Option<&str>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            egui::RichText::new("APERÇU DU MONTAGE")
                .small()
                .strong()
                .color(ACCENT),
        );
        if let Some(dimensions) = dimensions {
            ui.small(dimensions);
        }
    });
}

fn preview_header_actions(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    include_selection: bool,
    include_preview_toggle: bool,
) {
    ui.spacing_mut().item_spacing.x = 8.0;
    if include_selection {
        composition_selection_share_controls(ui, workspace, editor_ui, project_title);
    }
    composition_instant_share_controls(ui, workspace, editor_ui, project_title);
    if include_preview_toggle {
        let expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);
        let (icon, label) = if expanded {
            (
                crate::shell_icons::Icon::PreviewCollapse,
                "Réduire l’aperçu du montage",
            )
        } else {
            (
                crate::shell_icons::Icon::PreviewExpand,
                "Agrandir l’aperçu du montage",
            )
        };
        if crate::shell_icons::action_icon_button(
            ui,
            icon,
            true,
            label,
            label,
            egui::vec2(32.0, 28.0),
        )
        .clicked()
        {
            super::editing_studio_rush_ui::set_preview_expanded(ctx, workspace, !expanded);
        }
    }
}

fn composition_instant_share_controls(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let composition = workspace.composition.active.clone();
    let edit_revision = workspace.composition.edit_revision();
    let dirty = workspace.composition.dirty;
    let playhead_us = workspace.composition.playhead_us;
    let enabled = !workspace.composition.project_id.is_empty() && composition.is_some();
    share_icon_button(
        ui,
        &mut editor_ui.context_share,
        ShareSurface::CompositionInstant,
        crate::shell_icons::Icon::Share,
        enabled,
        "Partager cet instant",
        move || {
            let composition = composition.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de partager cet instant.".to_owned()
            })?;
            let frame_capture = workspace.player.capture_composition_frame_png(
                composition,
                edit_revision,
                playhead_us,
            )?;
            composition_instant_payload(
                project_title,
                composition,
                edit_revision,
                dirty,
                playhead_us,
                frame_capture,
            )
        },
    );
}

fn composition_selection_share_controls(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let composition = workspace.composition.active.clone();
    let snapshot = workspace.composition.timeline_share_selection().snapshot();
    let edit_revision = workspace.composition.edit_revision();
    let dirty = workspace.composition.dirty;
    let playhead_us = workspace.composition.playhead_us;
    let fallback_clip_id = workspace.composition.selected_clip_id.clone();
    let has_selection = snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.targets.is_empty())
        || composition.as_ref().is_some_and(|composition| {
            fallback_clip_id
                .as_deref()
                .is_some_and(|clip_id| composition.clip_exists(clip_id))
        });
    let enabled =
        !workspace.composition.project_id.is_empty() && composition.is_some() && has_selection;
    share_button(
        ui,
        &mut editor_ui.context_share,
        ShareSurface::CompositionSelection,
        enabled,
        "Partager cette sélection",
        move || {
            let composition = composition.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de partager la sélection.".to_owned()
            })?;
            selection_payload(
                project_title,
                snapshot.as_ref(),
                composition,
                edit_revision,
                dirty,
                playhead_us,
                fallback_clip_id.as_deref(),
            )
        },
    );
}

pub(super) fn transport_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
) {
    let duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.duration_us());
    let duration_seconds = duration_us as f64 / 1_000_000.0;
    let current_time = format_timestamp(workspace.composition.playhead_us as f64 / 1_000_000.0);
    let duration_label = format_timestamp(duration_seconds);
    let time_label_width = ui
        .painter()
        .layout_no_wrap(
            format!("{current_time} / {duration_label}"),
            ui_font(ui.ctx(), TEXT_SMALL),
            TEXT,
        )
        .size()
        .x;
    let fullscreen = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
    let fullscreen_icon = if fullscreen {
        crate::shell_icons::Icon::PreviewCollapse
    } else {
        crate::shell_icons::Icon::PreviewExpand
    };
    let fullscreen_label = if fullscreen {
        "Quitter le plein écran"
    } else {
        "Passer en plein écran"
    };
    let control_width = ui
        .max_rect()
        .intersect(ui.clip_rect())
        .intersect(ui.available_rect_before_wrap())
        .width();
    let button_size = egui::vec2(36.0, 28.0);
    let fullscreen_size = egui::vec2(28.0, 28.0);
    let item_spacing = 6.0;
    let left_control_width = button_size.x * 2.0 + item_spacing * 2.0;
    let right_control_width = time_label_width + fullscreen_size.x + item_spacing * 2.0;
    let slider_width = (control_width - left_control_width - right_control_width).max(48.0);
    ui.allocate_ui_with_layout(
        egui::vec2(control_width, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(control_width);
            ui.spacing_mut().item_spacing.x = item_spacing;
            let play_label = if workspace.is_playing {
                "Mettre en pause"
            } else {
                "Lire"
            };
            let play_response = ui
                .add_sized(
                    button_size,
                    egui::Button::new(if workspace.is_playing { "⏸" } else { "▶" }),
                )
                .on_hover_text(play_label);
            play_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, play_label)
            });
            if play_response.clicked() {
                workspace.is_playing = !workspace.is_playing;
            }
            let stop_response = ui
                .add_sized(button_size, egui::Button::new("⏹"))
                .on_hover_text("Arrêter et revenir au début");
            stop_response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    "Arrêter et revenir au début",
                )
            });
            if stop_response.clicked() {
                let _ = workspace.player.command("stop", None);
                workspace.is_playing = false;
                workspace.composition.set_playhead_us(0);
                workspace.current_time_seconds = 0.0;
            }
            let mut seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
            let response = ui.add_sized(
                egui::vec2(slider_width, 20.0),
                egui::Slider::new(&mut seconds, 0.0..=duration_seconds.max(0.01)).show_value(false),
            );
            if response.changed() {
                let playhead_us = (seconds * 1_000_000.0).round() as i64;
                workspace.composition.set_playhead_us(playhead_us);
                workspace.current_time_seconds = seconds;
                let _ = workspace.player.command("seek", Some(seconds));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label(
                    egui::RichText::new(format!("{} / ", format_timestamp(seconds)))
                        .small()
                        .color(ACCENT),
                );
                ui.label(egui::RichText::new(&duration_label).small().color(TEXT));
            });
            if crate::shell_icons::action_icon_button(
                ui,
                fullscreen_icon,
                true,
                fullscreen_label,
                fullscreen_label,
                fullscreen_size,
            )
            .clicked()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
            }
        },
    );
    if workspace.is_playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    composition_layers: bool,
) {
    let selected = workspace.composition.selected_clip_id.clone();
    let clip_kind = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected.as_deref().and_then(|selected| {
                if composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Text)
                } else if composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Audio)
                } else if composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Video)
                } else if composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Image)
                } else {
                    None
                }
            })
        });
    let share_composition = workspace.composition.active.clone();
    let share_snapshot = workspace.composition.timeline_share_selection().snapshot();
    let share_edit_revision = workspace.composition.edit_revision();
    let share_dirty = workspace.composition.dirty;
    let share_playhead_us = workspace.composition.playhead_us;
    let fallback_clip_id = selected.clone();
    let has_selection = share_snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.targets.is_empty())
        || share_composition.as_ref().is_some_and(|composition| {
            fallback_clip_id
                .as_deref()
                .is_some_and(|clip_id| composition.clip_exists(clip_id))
        });
    let share_enabled = !workspace.composition.project_id.is_empty()
        && share_composition.is_some()
        && has_selection;
    panel(ui, |ui| {
        ui.label(
            egui::RichText::new("INSPECTEUR")
                .small()
                .strong()
                .color(ACCENT),
        );
        ui.separator();
        share_button(
            ui,
            &mut editor_ui.context_share,
            ShareSurface::CompositionSelection,
            share_enabled,
            "Partager cette sélection",
            move || {
                let composition = share_composition.as_ref().ok_or_else(|| {
                    "Aucun montage actif ne permet de partager la sélection.".to_owned()
                })?;
                selection_payload(
                    project_title,
                    share_snapshot.as_ref(),
                    composition,
                    share_edit_revision,
                    share_dirty,
                    share_playhead_us,
                    fallback_clip_id.as_deref(),
                )
            },
        );
        editor_ui
            .context_share
            .feedback_ui(ui, ctx, &ShareSurface::CompositionSelection);
        ui.add_space(6.0);
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("studio-composition-inspector")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match clip_kind {
                    Some(InspectorKind::Text) => edit_selected_text(ui, workspace),
                    Some(InspectorKind::Audio) => edit_selected_audio(ui, ctx, workspace),
                    Some(InspectorKind::Video) => {
                        super::editing_studio_rush_ui::video_inspector(ui, workspace)
                    }
                    Some(InspectorKind::Image) => edit_selected_image(ui, ctx, workspace),
                    None => {
                        ui.label(
                            "Sélectionne un élément dans la piste pour régler ses propriétés.",
                        );
                        ui.add_space(8.0);
                        if let Some(composition) = &workspace.composition.active {
                            let media_count = composition
                                .video_clips
                                .iter()
                                .map(|clip| clip.asset_id.as_str())
                                .chain(
                                    composition
                                        .image_clips
                                        .iter()
                                        .map(|clip| clip.asset_id.as_str()),
                                )
                                .chain(
                                    composition
                                        .audio_clips
                                        .iter()
                                        .map(|clip| clip.asset_id.as_str()),
                                )
                                .collect::<HashSet<_>>()
                                .len();
                            ui.small(format!(
                                "{} médias utilisés · {} éléments",
                                media_count,
                                composition.video_clips.len()
                                    + composition.image_clips.len()
                                    + composition.text_clips.len()
                                    + composition.audio_clips.len()
                            ));
                            ui.small(format!(
                                "{} × {} · {} i/s",
                                composition.width,
                                composition.height,
                                composition.fps_num / composition.fps_den.max(1)
                            ));
                        }
                    }
                }
                if composition_layers {
                    if let Some(clip_id) = selected.as_deref() {
                        let pruned =
                            workspace
                                .composition
                                .active
                                .as_mut()
                                .is_some_and(|composition| {
                                    let before = composition.keyframes.clone();
                                    prune_keyframes_for_clip(composition, clip_id);
                                    composition.keyframes != before
                                });
                        if pruned {
                            workspace.composition.mark_changed();
                        }
                    }
                    animation::inspector_controls(ui, ctx, workspace);
                }
            });
    });
}

fn composition_import_menu(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    reference_layout: bool,
) {
    let track_locked = editor
        .active_track_id()
        .zip(editor.active.as_ref())
        .is_some_and(|(track_id, composition)| composition.track_is_locked(&track_id));
    let menu_contents = |ui: &mut egui::Ui| {
        let image_response = ui
            .add_enabled(!track_locked, egui::Button::new("Image fixe…"))
            .on_disabled_hover_text("Déverrouille la piste sélectionnée pour y ajouter un média.");
        if image_response.clicked() {
            editor.request_image_import(ctx);
            ui.close();
        }
        let video_response = ui
            .add_enabled(!track_locked, egui::Button::new("Vidéo source…"))
            .on_disabled_hover_text("Déverrouille la piste sélectionnée pour y ajouter un média.");
        if video_response.clicked() {
            editor.request_video_import(ctx);
            ui.close();
        }
        for (kind, label) in [
            (AudioClipKind::Voiceover, "Voix off…"),
            (AudioClipKind::Music, "Musique…"),
            (AudioClipKind::Effect, "Effet sonore…"),
        ] {
            let response = ui
                .add_enabled(!track_locked, egui::Button::new(label))
                .on_disabled_hover_text(
                    "Déverrouille la piste sélectionnée pour y ajouter un clip audio.",
                );
            if response.clicked() {
                editor.request_audio_import(kind, ctx);
                ui.close();
            }
        }
    };
    if reference_layout {
        let response = egui::containers::menu::MenuButton::from_button(
            egui::Button::new("+ Importer").min_size(egui::vec2(109.0, 30.0)),
        )
        .ui(ui, menu_contents)
        .0;
        let center = egui::pos2(response.rect.right() - 13.0, response.rect.center().y);
        let painter = ui.painter();
        let stroke = egui::Stroke::new(1.2, TEXT_MUTED);
        painter.line_segment([center + egui::vec2(-3.0, -1.0), center], stroke);
        painter.line_segment([center, center + egui::vec2(3.0, -1.0)], stroke);
    } else {
        ui.menu_button("＋ Importer", menu_contents);
    }
}

#[derive(Clone, Copy)]
enum InspectorKind {
    Text,
    Audio,
    Video,
    Image,
}

fn edit_selected_text(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(mut clip) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
        })
    else {
        return;
    };
    let track_locked = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| composition.track_is_locked(&clip.track_id));
    ui.label(egui::RichText::new("TEXTE À L’ÉCRAN").small().strong());
    ui.add_space(6.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        ui.label("Texte");
        changed |= ui
            .add(
                egui::TextEdit::multiline(&mut clip.text)
                    .desired_rows(3)
                    .hint_text("Saisis le texte à afficher…"),
            )
            .changed();
        ui.add_space(6.0);
        changed |= time_field(ui, "Début", &mut clip.start_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Taille");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut clip.font_size_px)
                        .range(8.0..=512.0)
                        .speed(1.0)
                        .suffix(" px"),
                )
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("Couleur");
            let rgb =
                crate::editing_studio::parse_color(&clip.color_hex).unwrap_or([255, 255, 255]);
            let mut color = color_from_rgb(rgb);
            if ui.color_edit_button_srgba(&mut color).changed() {
                clip.color_hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Alignement");
            for (alignment, label) in [
                (TextAlignment::Left, "Gauche"),
                (TextAlignment::Center, "Centre"),
                (TextAlignment::Right, "Droite"),
            ] {
                if ui
                    .selectable_label(clip.alignment == alignment, label)
                    .clicked()
                {
                    clip.alignment = alignment;
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Position");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut clip.x_percent)
                        .range(0.0..=100.0)
                        .speed(0.5)
                        .suffix(" % X"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut clip.y_percent)
                        .range(0.0..=100.0)
                        .speed(0.5)
                        .suffix(" % Y"),
                )
                .changed();
        });
        changed |= ui.checkbox(&mut clip.bold, "Gras").changed();
        if changed {
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(1),
            );
            clip.duration_us = clip.duration_us.clamp(
                1,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.start_us),
            );
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("text:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    }
}

fn edit_selected_image(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let track_locked = composition.track_is_locked(&clip.track_id);
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(egui::RichText::new("IMAGE FIXE").small().strong());
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(TEXT_MUTED));
        ui.small(format!("{} × {} px", asset.width, asset.height));
        workspace
            .composition
            .request_image_preview(&asset.asset_id, &asset.path, ctx);
        if let Some(texture) = workspace.composition.video_preview_texture(&asset.asset_id) {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x.max(1.0)).min(180.0 / size.y.max(1.0));
            ui.add(egui::Image::new((texture.id(), size * scale)));
        }
    }
    ui.add_space(8.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        changed |= time_field(ui, "Position", &mut clip.start_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        if changed {
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(1),
            );
            clip.duration_us = clip.duration_us.clamp(
                1,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.start_us),
            );
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("image:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .image_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    }
}

fn edit_selected_audio(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let track_locked = composition.track_is_locked(&clip.track_id);
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(
        egui::RichText::new(clip.kind.label().to_uppercase())
            .small()
            .strong(),
    );
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(TEXT_MUTED));
        if let Some(path) = &asset.waveform_path {
            if let Some(texture) = workspace.composition.waveform_texture(&asset.asset_id) {
                ui.add(egui::Image::new((
                    texture.id(),
                    egui::vec2(ui.available_width(), 64.0),
                )));
            } else {
                workspace
                    .composition
                    .request_waveform_preview(&asset.asset_id, path, ctx);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Calcul de la forme d’onde…");
                });
            }
        }
    }
    ui.add_space(6.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        changed |= time_field(ui, "Position", &mut clip.start_us);
        changed |= time_field(ui, "Début source", &mut clip.source_in_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        ui.horizontal(|ui| {
            ui.label("Volume");
            changed |= ui
                .add(egui::Slider::new(&mut clip.gain, 0.0..=4.0).show_value(true))
                .changed();
        });
        changed |= time_field(ui, "Fondu d’entrée", &mut clip.fade_in_us);
        changed |= time_field(ui, "Fondu de sortie", &mut clip.fade_out_us);
        ui.add_space(8.0);
        ui.label("Texte de narration associé");
        changed |= ui
            .add(
                egui::TextEdit::multiline(&mut clip.narration_text)
                    .desired_rows(3)
                    .hint_text("Texte prononcé dans ce segment…"),
            )
            .changed();
        if changed {
            if let Some(asset) = &asset {
                clip.source_in_us = clip
                    .source_in_us
                    .clamp(0, asset.duration_us.saturating_sub(1));
                clip.duration_us = clip
                    .duration_us
                    .clamp(1, asset.duration_us.saturating_sub(clip.source_in_us));
            }
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.duration_us),
            );
            clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
            clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("audio:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .audio_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    }
}

fn time_field(ui: &mut egui::Ui, label: &str, value_us: &mut i64) -> bool {
    let mut seconds = *value_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        ui.label(label);
        let changed = ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .range(if label == "Durée" { 0.001 } else { 0.0 }..=21_600.0)
                    .speed(0.05)
                    .suffix(" s"),
            )
            .changed();
        if changed {
            *value_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
        }
        changed
    })
    .inner
}

fn timeline_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    content_rect: egui::Rect,
    panel_rect: egui::Rect,
    timeline_height: f32,
    minimum_height: f32,
    maximum_height: f32,
) {
    let gap_height = (panel_rect.top() - content_rect.bottom()).max(0.0);
    if gap_height <= 0.0 {
        return;
    }
    let hit_rect = egui::Rect::from_min_max(
        egui::pos2(panel_rect.left(), content_rect.bottom()),
        egui::pos2(panel_rect.right(), panel_rect.top() + 2.0),
    );
    let response = ui
        .interact(
            hit_rect,
            ui.id().with("studio-timeline-resize-handle"),
            egui::Sense::drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            "Redimensionner la hauteur de la timeline",
        )
    });
    let response = response.on_hover_text(
        "Glisser toute la séparation vers le haut agrandit la timeline; vers le bas, la réduit.",
    );

    let drag_height = response.dragged().then(|| {
        let delta_y = ctx.input(|input| input.pointer.delta().y);
        (timeline_height - delta_y).clamp(minimum_height, maximum_height)
    });
    if let Some(height) = drag_height {
        if (height - timeline_height).abs() > f32::EPSILON {
            workspace.timeline_height_override = Some(height);
            ctx.request_repaint();
        }
    }

    let active = response.hovered() || response.dragged();
    let grip_color = if active { ACCENT } else { GRID };
    let painter = ui.painter();
    // The timeline panel's top border is the full-width divider; only the
    // subtle center grip is painted over it.
    for offset in [-1.0, 1.0] {
        painter.line_segment(
            [
                egui::pos2(
                    panel_rect.center().x - TIMELINE_RESIZE_GRIP_WIDTH * 0.5,
                    panel_rect.top() + offset,
                ),
                egui::pos2(
                    panel_rect.center().x + TIMELINE_RESIZE_GRIP_WIDTH * 0.5,
                    panel_rect.top() + offset,
                ),
            ],
            egui::Stroke::new(1.0, grip_color),
        );
    }
}

fn draw_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
    expanded: bool,
    compact: bool,
) -> Option<egui::Rect> {
    let (share_context, duration_us, track_layout) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            return None;
        };
        (
            crate::editing_studio::TimelineShareContext {
                project_id: workspace.composition.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                edit_revision: workspace.composition.edit_revision(),
                fps_num: composition.fps_num,
                fps_den: composition.fps_den,
            },
            composition.duration_us(),
            timeline_track_layout(composition),
        )
    };
    let max_duration_seconds = (duration_us as f64 / 1_000_000.0).max(10.0);
    super::editing_studio_rush_ui::normalize_view(workspace, max_duration_seconds);
    let (panel_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let panel_painter = ui.painter_at(panel_rect);
    panel_painter.rect_filled(panel_rect, egui::CornerRadius::ZERO, CANVAS);
    panel_painter.rect_stroke(
        panel_rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0, SEPARATOR),
        egui::StrokeKind::Inside,
    );
    let margin = if compact { 4.0 } else { 5.0 };
    let content_rect = panel_rect.shrink(margin);
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-timeline-panel")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    let panel_top = panel_ui.cursor().min.y;
    super::editing_studio_rush_ui::toolbar(
        &mut panel_ui,
        workspace,
        max_duration_seconds,
        true,
        super::TrackContentApp::ffmpeg_executable(),
        expanded,
    );
    let share_targets = workspace
        .composition
        .timeline_share_selection()
        .targets()
        .to_vec();
    let clip_details = workspace
        .composition
        .active
        .as_ref()
        .map_or_else(Default::default, |composition| {
            share_selection::target_clip_details(composition, &share_targets)
        });
    share_selection::selection_bar(
        &mut panel_ui,
        &mut workspace.composition,
        &track_layout,
        share_context,
        &clip_details,
    );
    let _controls_height = panel_ui.cursor().min.y - panel_top;
    let ruler_height = RULER_HEIGHT;
    let maximum_row_height = match (expanded, compact) {
        (true, false) => 88.0,
        (true, true) => 58.0,
        (false, false) => 64.0,
        (false, true) => 48.0,
    };
    let (ruler_slot_rect, ruler_response) = panel_ui.allocate_exact_size(
        egui::vec2(panel_ui.available_width(), ruler_height),
        egui::Sense::click_and_drag(),
    );
    let can_create_track = track_layout.len() < crate::editing_studio::MAX_COMPOSITION_TRACKS;
    let create_track_drop_active = can_create_track
        && egui::DragAndDrop::payload::<String>(ctx).is_some_and(|asset_id| {
            workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| composition.asset(asset_id.as_str()))
                .is_some()
        });
    let rows_viewport_height = (panel_ui.available_height() - 28.0).max(22.0);
    let row_count = track_layout.len() + usize::from(create_track_drop_active);
    let row_height =
        (rows_viewport_height / row_count.max(1) as f32).clamp(22.0, maximum_row_height);
    let rows_content_height = row_height * row_count as f32;
    let tracks_scrollable = rows_content_height > rows_viewport_height + 1.0;
    let scroll_output = egui::ScrollArea::vertical()
        .id_salt("studio-timeline-track-rows")
        .max_height(rows_viewport_height)
        .stick_to_bottom(true)
        .show(&mut panel_ui, |rows_ui| {
            let (rect, background_response) = rows_ui.allocate_exact_size(
                egui::vec2(rows_ui.available_width(), rows_content_height),
                egui::Sense::click_and_drag(),
            );
            paint_timeline(
                rows_ui,
                ctx,
                workspace,
                rect,
                &background_response,
                max_duration_seconds,
                0.0,
                row_height,
                &track_layout,
                create_track_drop_active,
                tracks_scrollable,
                expanded,
            );
            if create_track_drop_active
                && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
                && rows_ui.clip_rect().contains(position)
                && position.x
                    >= timeline_time_scale(rect, workspace, max_duration_seconds).timeline_left
                && position.y >= rows_ui.clip_rect().bottom() - 30.0
            {
                let row_top = rect.top() + row_height * track_layout.len() as f32;
                let new_track_row = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), row_top),
                    egui::pos2(rect.right(), row_top + row_height),
                );
                rows_ui.scroll_to_rect(new_track_row, Some(egui::Align::BOTTOM));
                ctx.request_repaint();
            }
        });
    let ruler_rect = egui::Rect::from_min_max(
        ruler_slot_rect.left_top(),
        egui::pos2(scroll_output.inner_rect.right(), ruler_slot_rect.bottom()),
    );
    paint_timeline_ruler(
        ui,
        ctx,
        workspace,
        ruler_rect,
        &ruler_response,
        max_duration_seconds,
    );
    panel_ui.add_space(3.0);
    super::editing_studio_rush_ui::navigation(&mut panel_ui, workspace, max_duration_seconds);
    Some(panel_rect)
}

#[derive(Clone, Copy)]
struct TimelineTimeScale {
    timeline_left: f32,
    timeline_right: f32,
    timeline_width: f32,
    start: f64,
    end: f64,
    span: f64,
    px_per_second: f64,
}

fn timeline_time_scale(
    rect: egui::Rect,
    workspace: &StudioWorkspace,
    duration_seconds: f64,
) -> TimelineTimeScale {
    let label_width = (rect.width() * 0.085).clamp(148.0, 170.0);
    let timeline_left = rect.left() + label_width;
    let timeline_right = rect.right() - 2.0;
    let timeline_width = (timeline_right - timeline_left).max(1.0);
    let span = (duration_seconds / workspace.timeline_zoom.max(0.1) as f64)
        .clamp(0.1, duration_seconds.max(0.1));
    let start = workspace
        .timeline_start_seconds
        .clamp(0.0, (duration_seconds - span).max(0.0));
    let end = (start + span).min(duration_seconds);
    TimelineTimeScale {
        timeline_left,
        timeline_right,
        timeline_width,
        start,
        end,
        span,
        px_per_second: timeline_width as f64 / span.max(0.1),
    }
}

fn timeline_major_step(span: f64, timeline_width: f32, fps: f64) -> f64 {
    let desired_step = span * 76.0 / timeline_width.max(1.0) as f64;
    [
        1.0 / fps.max(1.0),
        2.0 / fps.max(1.0),
        5.0 / fps.max(1.0),
        0.1,
        0.25,
        0.5,
        1.0,
        2.0,
        5.0,
        10.0,
        15.0,
        30.0,
        60.0,
        120.0,
        300.0,
        600.0,
        900.0,
        1800.0,
        3600.0,
        7200.0,
    ]
    .into_iter()
    .filter(|step| *step >= desired_step)
    .min_by(f64::total_cmp)
    .unwrap_or(7200.0)
}

fn playhead_hover_cursor(ui: &egui::Ui, rect: egui::Rect, x: f32) {
    let hit_rect = egui::Rect::from_min_max(
        egui::pos2(x - 6.0, rect.top()),
        egui::pos2(x + 6.0, rect.bottom()),
    )
    .intersect(rect);
    if ui.rect_contains_pointer(hit_rect) && ui.ctx().dragged_id().is_none() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
}

fn paint_timeline_ruler(
    ui: &egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    response: &egui::Response,
    duration_seconds: f64,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, CANVAS);
    let scale = timeline_time_scale(rect, workspace, duration_seconds);
    let share_mode = workspace.composition.timeline_share_selection().enabled();
    painter.line_segment(
        [
            egui::pos2(scale.timeline_left, rect.top()),
            egui::pos2(scale.timeline_left, rect.bottom()),
        ],
        egui::Stroke::new(1.0, SEPARATOR),
    );
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let major_step = timeline_major_step(scale.span, scale.timeline_width, fps);
    let first_tick = (scale.start / major_step).floor() as i64;
    let tick_count = ((scale.end - scale.start) / major_step).ceil().max(1.0) as i64;
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < scale.start || time > scale.end {
            continue;
        }
        let x = scale.timeline_left + ((time - scale.start) * scale.px_per_second) as f32;
        painter.line_segment(
            [
                egui::pos2(x, rect.top()),
                egui::pos2(x, (rect.top() + 8.0).min(rect.bottom())),
            ],
            egui::Stroke::new(1.0, TEXT_DISABLED),
        );
        painter.text(
            egui::pos2(x + 4.0, rect.top() + 4.0),
            egui::Align2::LEFT_TOP,
            format_timestamp(time),
            mono_font(ctx, TEXT_MONO),
            TEXT_MUTED,
        );
    }

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= scale.start && playhead_seconds <= scale.end {
        let x =
            scale.timeline_left + ((playhead_seconds - scale.start) * scale.px_per_second) as f32;
        if !share_mode {
            playhead_hover_cursor(ui, rect, x);
        }
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.5, PLAYHEAD),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x - 4.0, rect.top()),
                egui::pos2(x + 4.0, (rect.top() + 8.0).min(rect.bottom())),
            ),
            egui::CornerRadius::same(1),
            PLAYHEAD,
        );
    }
    if share_mode {
        if let Some((fps_num, fps_den, duration_us)) =
            workspace.composition.active.as_ref().map(|composition| {
                (
                    composition.fps_num,
                    composition.fps_den,
                    composition.duration_us(),
                )
            })
        {
            share_selection::handle_range_drag(
                response,
                &mut workspace.composition,
                fps_num,
                fps_den,
                duration_us,
                scale.timeline_left,
                scale.timeline_right,
                scale.start,
                scale.px_per_second,
            );
        }
    }
    if !share_mode
        && (response.clicked() || response.dragged())
        && let Some(position) = response.interact_pointer_pos()
        && position.x >= scale.timeline_left
        && position.x <= scale.timeline_right
    {
        let seconds = scale.start + (position.x - scale.timeline_left) as f64 / scale.px_per_second;
        super::editing_studio_rush_ui::seek(workspace, seconds);
    }
    if ui.rect_contains_pointer(rect) {
        let (scroll, ctrl, position, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        if scroll != egui::Vec2::ZERO || (zoom_delta - 1.0).abs() > f32::EPSILON {
            if ctrl || (zoom_delta - 1.0).abs() > f32::EPSILON {
                let ratio = position.map_or(0.5, |position| {
                    ((position.x - scale.timeline_left) / scale.timeline_width).clamp(0.0, 1.0)
                }) as f64;
                let anchor = scale.start + ratio * scale.span;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    if (zoom_delta - 1.0).abs() > f32::EPSILON {
                        zoom_delta
                    } else {
                        (scroll.y * 0.01).exp()
                    },
                    duration_seconds,
                    anchor,
                    ratio,
                );
            } else {
                let delta = if scroll.x.abs() > scroll.y.abs() {
                    scroll.x
                } else {
                    scroll.y
                };
                workspace.timeline_start_seconds = (scale.start
                    - delta as f64 / scale.px_per_second)
                    .clamp(0.0, (duration_seconds - scale.span).max(0.0));
            }
            ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
            ctx.request_repaint();
        }
    }
}

fn paint_timeline(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    background_response: &egui::Response,
    duration_seconds: f64,
    ruler_height: f32,
    row_height: f32,
    track_layout: &[TimelineTrack],
    create_track_drop_active: bool,
    tracks_scrollable: bool,
    composition_layers: bool,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, CANVAS);
    let scale = timeline_time_scale(rect, workspace, duration_seconds);
    let share_mode = workspace.composition.timeline_share_selection().enabled();
    let (share_targets, share_preview) = {
        let selection = workspace.composition.timeline_share_selection();
        (selection.targets().to_vec(), selection.range_preview())
    };
    let share_grid = workspace.composition.active.as_ref().map(|composition| {
        (
            composition.fps_num,
            composition.fps_den,
            composition.duration_us(),
        )
    });
    let TimelineTimeScale {
        timeline_left,
        timeline_right,
        timeline_width,
        start,
        end,
        span,
        px_per_second,
    } = scale;
    let dragged_asset_id = egui::DragAndDrop::payload::<String>(ctx);
    let dragged_media_asset = !share_mode
        && dragged_asset_id.as_ref().is_some_and(|asset_id| {
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| composition.asset(asset_id.as_str()).is_some())
        });
    let drop_row = if !share_mode
        && (workspace.composition.timeline_drag_active() || dragged_asset_id.is_some())
    {
        ctx.input(|input| input.pointer.hover_pos())
            .and_then(|position| {
                if !ui.clip_rect().contains(position)
                    || position.x < timeline_left
                    || position.y < rect.top() + ruler_height
                    || position.y >= rect.bottom()
                {
                    return None;
                }
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
                (row < track_layout.len() && !track_layout[row].locked
                    || (create_track_drop_active
                        && dragged_media_asset
                        && row == track_layout.len()))
                .then_some(row)
            })
    } else {
        None
    };

    for (index, track) in track_layout.iter().enumerate() {
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), row_top),
            egui::pos2(timeline_right, row_top + row_height),
        );
        let is_selected =
            workspace.composition.selected_track_id.as_deref() == Some(track.track_id.as_str());
        painter.rect_filled(
            row_rect,
            egui::CornerRadius::ZERO,
            if is_selected { ROW_SELECTED } else { CANVAS },
        );
        if drop_row == Some(index) {
            painter.rect_filled(row_rect, egui::CornerRadius::ZERO, alpha(ACCENT, 38));
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        painter.line_segment(
            [row_rect.left_bottom(), row_rect.right_bottom()],
            egui::Stroke::new(1.0, GRID),
        );
        let displayed_name = if composition_layers {
            track
                .name
                .strip_prefix("Piste ")
                .filter(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or_else(|| track.name.clone(), |suffix| format!("Calque {suffix}"))
        } else {
            track.name.clone()
        };
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left - 4.0, row_top + row_height),
            ))
            .text(
                egui::pos2(rect.left() + 104.0, row_top + row_height * 0.5),
                egui::Align2::LEFT_CENTER,
                &displayed_name,
                ui_font(ui.ctx(), TEXT_SMALL),
                TEXT,
            );
        track_controls::interact(
            ui,
            ctx,
            workspace,
            track,
            rect.left(),
            row_top,
            row_height,
            share_mode,
            composition_layers,
            &displayed_name,
        );
        let track_response = ui.interact(
            egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left, row_top + row_height),
            ),
            egui::Id::new(("studio-track-label", track.track_id.as_str())),
            egui::Sense::click(),
        );
        if track_response.clicked() && !share_mode {
            workspace.composition.select_track(&track.track_id);
        }
        track_response.on_hover_text(if share_mode {
            format!("{} · incluse dans les plages cochées", displayed_name)
        } else {
            format!(
                "{} · sélectionne ce {} pour y ajouter les prochains clips",
                displayed_name,
                if composition_layers {
                    "calque"
                } else {
                    "piste"
                }
            )
        });
        let marker_response = ui.interact(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), row_top),
                egui::pos2(rect.left() + 22.0, row_top + row_height),
            ),
            egui::Id::new(("studio-track-type-marker", track.track_id.as_str())),
            egui::Sense::hover(),
        );
        marker_response.on_hover_text("Piste mixte");
    }
    if create_track_drop_active {
        let index = track_layout.len();
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), row_top),
            egui::pos2(timeline_right, row_top + row_height),
        );
        painter.rect_filled(row_rect, egui::CornerRadius::ZERO, CANVAS);
        if drop_row == Some(index) {
            painter.rect_filled(row_rect, egui::CornerRadius::ZERO, alpha(ACCENT, 38));
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, ACCENT),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, SEPARATOR),
                egui::StrokeKind::Inside,
            );
        }
        track_controls::paint_placeholder(&painter, rect.left(), row_top, row_height);
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left - 4.0, row_top + row_height),
            ))
            .text(
                egui::pos2(rect.left() + 104.0, row_top + row_height * 0.5),
                egui::Align2::LEFT_CENTER,
                if composition_layers {
                    format!("Calque {}", index + 1)
                } else {
                    format!("Piste {}", index + 1)
                },
                ui_font(ui.ctx(), TEXT_SMALL),
                if drop_row == Some(index) {
                    TEXT
                } else {
                    TEXT_MUTED
                },
            );
        painter.line_segment(
            [row_rect.left_bottom(), row_rect.right_bottom()],
            egui::Stroke::new(1.0, GRID),
        );
    }
    track_controls::rename_dialog(ctx, &mut workspace.composition, composition_layers);
    painter.line_segment(
        [
            egui::pos2(timeline_left, rect.top()),
            egui::pos2(timeline_left, rect.bottom()),
        ],
        egui::Stroke::new(1.0, SEPARATOR),
    );

    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let major_step = timeline_major_step(span, timeline_width, fps);
    let first_tick = (start / major_step).floor() as i64;
    let tick_count = ((end - start) / major_step).ceil().max(1.0) as i64;
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < start || time > end {
            continue;
        }
        let x = timeline_left + ((time - start) * px_per_second) as f32;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, GRID),
        );
    }

    let clips = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            let mut clips = Vec::new();
            clips.extend(composition.video_clips.iter().map(|clip| {
                let asset = composition.asset(&clip.asset_id);
                let fps = asset.map_or(fps, |asset| {
                    asset.fps_num as f64 / asset.fps_den.max(1) as f64
                });
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: asset.map_or_else(|| "Vidéo".to_owned(), |asset| asset.name.clone()),
                    kind_label: "VIDÉO",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: CLIP_VIDEO_BODY,
                    kind: TimelineClipKind::Video,
                    media: asset.map(|asset| TimelineClipMedia::Video {
                        asset_id: asset.asset_id.clone(),
                        path: asset.path.clone(),
                        frame_index: ((clip.source_in_us.max(0) as f64 / 1_000_000.0)
                            * fps.max(1.0))
                        .round() as u64,
                    }),
                }
            }));
            clips.extend(composition.image_clips.iter().map(|clip| {
                let asset = composition.asset(&clip.asset_id);
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: asset.map_or_else(|| "Image".to_owned(), |asset| asset.name.clone()),
                    kind_label: "IMAGE",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: CLIP_IMAGE_BODY,
                    kind: TimelineClipKind::Image,
                    media: asset.map(|asset| TimelineClipMedia::Image {
                        asset_id: asset.asset_id.clone(),
                        path: asset.path.clone(),
                    }),
                }
            }));
            clips.extend(composition.text_clips.iter().map(|clip| TimelineClip {
                id: clip.clip_id.clone(),
                label: clip.text.clone(),
                kind_label: "TEXTE",
                start_us: clip.start_us,
                duration_us: clip.duration_us,
                row: track_row(track_layout, &clip.track_id),
                fill: CLIP_TEXT_BODY,
                kind: TimelineClipKind::Text,
                media: None,
            }));
            clips.extend(composition.audio_clips.iter().map(|clip| {
                let asset = composition.asset(&clip.asset_id);
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: asset.map_or_else(|| "Audio".to_owned(), |asset| asset.name.clone()),
                    kind_label: "AUDIO",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: CLIP_AUDIO_BODY,
                    kind: TimelineClipKind::Audio,
                    media: asset.map(|asset| TimelineClipMedia::Audio {
                        asset_id: asset.asset_id.clone(),
                        waveform_path: asset.waveform_path.clone(),
                    }),
                }
            }));
            clips
        })
        .unwrap_or_default();

    for clip in clips {
        let clip_start = clip.start_us as f64 / 1_000_000.0;
        let clip_end = (clip.start_us.saturating_add(clip.duration_us)) as f64 / 1_000_000.0;
        if clip_end < start || clip_start > end {
            continue;
        }
        let left = timeline_left + ((clip_start.max(start) - start) * px_per_second) as f32;
        let right = (timeline_left + ((clip_end.min(end) - start) * px_per_second) as f32)
            .min(timeline_right);
        let top = rect.top() + ruler_height + row_height * clip.row as f32 + 3.0;
        let clip_rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
        );
        let id = egui::Id::new(("studio-composition-clip", clip.id.as_str()));
        let response = ui.interact(clip_rect, id, egui::Sense::click_and_drag());
        let selected = workspace.composition.selected_clip_id.as_deref() == Some(clip.id.as_str());
        let share_target_index =
            share_selection::selection_clip_target_index(&share_targets, &clip.id);
        painter.rect_filled(clip_rect, egui::CornerRadius::same(RADIUS_CLIP), clip.fill);
        painter.rect_stroke(
            clip_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(
                if share_target_index.is_some() {
                    2.0
                } else {
                    1.0
                },
                if selected || share_target_index.is_some() {
                    ACCENT
                } else {
                    SEPARATOR
                },
            ),
            egui::StrokeKind::Inside,
        );
        let head_height = 3.0;
        let head_rect = egui::Rect::from_min_max(
            clip_rect.left_top(),
            egui::pos2(clip_rect.right(), clip_rect.top() + head_height),
        );
        let head_fill = match clip.kind {
            TimelineClipKind::Video => CLIP_VIDEO_HEAD,
            TimelineClipKind::Image => CLIP_IMAGE_HEAD,
            TimelineClipKind::Text => CLIP_TEXT_HEAD,
            TimelineClipKind::Audio => CLIP_AUDIO_HEAD,
        };
        painter.rect_filled(
            head_rect,
            egui::CornerRadius {
                nw: RADIUS_CLIP,
                ne: RADIUS_CLIP,
                sw: 0,
                se: 0,
            },
            head_fill,
        );

        let texture = match &clip.media {
            Some(TimelineClipMedia::Video {
                asset_id,
                path,
                frame_index,
            }) => {
                let preview_id = format!("{asset_id}:{frame_index}");
                workspace
                    .composition
                    .request_video_preview(&preview_id, path, *frame_index, ctx);
                workspace
                    .composition
                    .video_preview_texture(&preview_id)
                    .cloned()
            }
            Some(TimelineClipMedia::Image { asset_id, path }) => {
                workspace
                    .composition
                    .request_image_preview(asset_id, path, ctx);
                workspace
                    .composition
                    .video_preview_texture(asset_id)
                    .cloned()
            }
            Some(TimelineClipMedia::Audio {
                asset_id,
                waveform_path: Some(path),
            }) => {
                workspace
                    .composition
                    .request_waveform_preview(asset_id, path, ctx);
                workspace.composition.waveform_texture(asset_id).cloned()
            }
            _ => None,
        };
        let inner_rect = egui::Rect::from_min_max(
            egui::pos2(clip_rect.left() + 1.0, head_rect.bottom()),
            egui::pos2(clip_rect.right() - 1.0, clip_rect.bottom() - 1.0),
        );
        painter.rect_filled(inner_rect, egui::CornerRadius::ZERO, clip.fill);
        if let Some(texture) = texture {
            match clip.kind {
                TimelineClipKind::Video | TimelineClipKind::Image => {
                    let tile_width = 72.0;
                    let mut x = inner_rect.left();
                    while x < inner_rect.right() {
                        let tile = egui::Rect::from_min_max(
                            egui::pos2(x, inner_rect.top()),
                            egui::pos2(
                                (x + tile_width).min(inner_rect.right()),
                                inner_rect.bottom(),
                            ),
                        );
                        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                        painter.image(texture.id(), tile, uv, TEXTURE_TINT);
                        x += tile_width;
                    }
                }
                TimelineClipKind::Audio => {
                    painter.image(
                        texture.id(),
                        inner_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        CLIP_AUDIO_HEAD,
                    );
                }
                TimelineClipKind::Text => {}
            }
        }
        if composition_layers && !share_mode {
            animation::paint_keyframe_markers(
                ui,
                ctx,
                workspace,
                &clip,
                clip_rect,
                timeline_left,
                start,
                px_per_second,
            );
        }
        let label_band = egui::Rect::from_min_max(
            egui::pos2(clip_rect.left() + 1.0, clip_rect.top() + head_height),
            egui::pos2(
                clip_rect.right() - 1.0,
                (clip_rect.top() + head_height + 20.0).min(clip_rect.bottom()),
            ),
        );
        let clip_painter = painter.with_clip_rect(clip_rect);
        clip_painter.rect_filled(
            label_band,
            egui::CornerRadius::ZERO,
            egui::Color32::from_rgba_unmultiplied(7, 15, 18, 220),
        );
        clip_painter.with_clip_rect(label_band).text(
            label_band.left_top() + egui::vec2(5.0, 2.0),
            egui::Align2::LEFT_TOP,
            format!("{} · {}", clip.kind_label, clip.label),
            ui_font(ui.ctx(), TEXT_SMALL),
            TEXT,
        );
        if let Some(target_index) = share_target_index {
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(
                    (clip_rect.right() - 20.0).max(clip_rect.left() + 1.0),
                    clip_rect.top() + 5.0,
                ),
                egui::vec2(18.0_f32.min((clip_rect.width() - 2.0).max(0.0)), 15.0),
            );
            let clip_painter = painter.with_clip_rect(clip_rect);
            clip_painter.rect_filled(badge_rect, egui::CornerRadius::same(2), ACCENT);
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                timeline_share_target_label(target_index),
                egui::FontId::proportional(10.0),
                egui::Color32::from_rgb(6, 40, 43),
            );
        }
        painter.rect_stroke(
            clip_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(
                if share_target_index.is_some() {
                    2.0
                } else {
                    1.0
                },
                if selected || share_target_index.is_some() {
                    ACCENT
                } else {
                    SEPARATOR
                },
            ),
            egui::StrokeKind::Inside,
        );
        if share_mode {
            if response.clicked() {
                share_selection::clear_share_selection_notice(&mut workspace.composition);
                workspace
                    .composition
                    .timeline_share_selection_mut()
                    .toggle_clip(&clip.id);
            }
            if dragged_asset_id.is_none()
                && let Some((fps_num, fps_den, duration_us)) = share_grid
            {
                share_selection::handle_range_drag(
                    &response,
                    &mut workspace.composition,
                    fps_num,
                    fps_den,
                    duration_us,
                    timeline_left,
                    timeline_right,
                    start,
                    px_per_second,
                );
            }
            if response.dragged() || response.drag_stopped() {
                ctx.request_repaint();
            }
        } else if response.clicked() {
            if let Some(track) = track_layout.get(clip.row) {
                workspace.composition.select_track(&track.track_id);
            }
            workspace.composition.select_timeline_clip(&clip.id);
            if let Some(position) = response.interact_pointer_pos() {
                super::editing_studio_rush_ui::seek(
                    workspace,
                    start + (position.x - timeline_left) as f64 / px_per_second,
                );
            }
        }
        let mut hover_text = if share_mode {
            format!(
                "{} · {} · {:.3}–{:.3} s\nCliquer pour ajouter ou retirer le clip entier · glisser pour créer un passage",
                clip.kind_label, clip.label, clip_start, clip_end
            )
        } else {
            format!(
                "{} · {} · {:.3}–{:.3} s\nGlisser le centre verticalement ou horizontalement : déplacer · les bords : rogner",
                clip.kind_label, clip.label, clip_start, clip_end
            )
        };
        if let Some(group) = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| composition.linked_clip_group(&clip.id))
        {
            hover_text.push_str(&format!(
                "\nClip lié · {} membres dans le groupe",
                group.len()
            ));
        }
        if let Some(TimelineClipMedia::Video {
            asset_id,
            frame_index,
            ..
        }) = &clip.media
        {
            let preview_id = format!("{asset_id}:{frame_index}");
            if let Some(error) = workspace.composition.video_preview_error(&preview_id) {
                hover_text.push_str("\nVignette indisponible : ");
                hover_text.push_str(error);
            }
        }
        response.clone().on_hover_text(hover_text);
        if !share_mode && response.drag_started() {
            let mode = response
                .interact_pointer_pos()
                .map_or(TimelineDragMode::Move, |position| {
                    if clip_start >= start
                        && position.x - clip_rect.left() <= 8.0_f32.min(clip_rect.width() * 0.25)
                    {
                        TimelineDragMode::TrimStart
                    } else if clip_end <= end
                        && clip_rect.right() - position.x <= 8.0_f32.min(clip_rect.width() * 0.25)
                    {
                        TimelineDragMode::TrimEnd
                    } else {
                        TimelineDragMode::Move
                    }
                });
            workspace.composition.begin_timeline_drag(&clip.id, mode);
        }
        if !share_mode
            && (response.dragged() || response.drag_stopped())
            && let Some(total_drag_delta) = response.total_drag_delta()
        {
            let delta_us = (total_drag_delta.x as f64 / px_per_second * 1_000_000.0).round() as i64;
            let target_track_id = response.interact_pointer_pos().and_then(|position| {
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor();
                if row < 0.0 {
                    None
                } else {
                    track_layout
                        .get(row as usize)
                        .map(|track| track.track_id.as_str())
                }
            });
            let snap_tolerance_us = (8_000_000.0 / px_per_second.max(0.1)).round() as i64;
            let snap_enabled = workspace.composition.snap_enabled();
            let drag_playhead_us = workspace.composition.playhead_us;
            workspace.composition.update_timeline_drag_with_snap(
                delta_us,
                target_track_id,
                snap_enabled,
                snap_tolerance_us,
                drag_playhead_us,
            );
            ctx.request_repaint();
        }
        if !share_mode && response.drag_stopped() {
            workspace.composition.finish_timeline_drag();
        }
    }

    if share_mode {
        share_selection::paint_range_targets(
            &painter,
            rect,
            timeline_left,
            timeline_right,
            start,
            end,
            px_per_second,
            ruler_height,
            row_height,
            track_layout,
            &share_targets,
            share_preview,
        );
    }

    if !share_mode
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(asset_id) =
            egui::DragAndDrop::payload::<String>(ctx).map(|payload| payload.clone())
    {
        let drop_position = ctx.input(|input| input.pointer.interact_pos());
        if let Some(position) = drop_position.filter(|position| ui.clip_rect().contains(*position))
            && position.x >= timeline_left
            && position.y >= rect.top()
        {
            let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            let dropped = if let Some(track) = track_layout.get(row) {
                workspace.composition.drop_asset_on_track(
                    asset_id.as_str(),
                    &track.track_id,
                    requested_start_us,
                )
            } else if create_track_drop_active && row == track_layout.len() && dragged_media_asset {
                workspace
                    .composition
                    .drop_asset_on_new_track(asset_id.as_str(), requested_start_us)
            } else {
                false
            };
            if dropped
                && let Some(new_duration_us) = workspace
                    .composition
                    .active
                    .as_ref()
                    .map(Composition::duration_us)
                && new_duration_us as f64 / 1_000_000.0 > duration_seconds
            {
                let new_duration_seconds = new_duration_us as f64 / 1_000_000.0;
                let desired_zoom = new_duration_seconds / span.max(0.1);
                let zoom_factor = desired_zoom / workspace.timeline_zoom.max(1.0) as f64;
                let ratio = ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0) as f64;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    zoom_factor as f32,
                    new_duration_seconds,
                    seconds,
                    ratio,
                );
            }
        }
    }

    if !share_mode
        && let Some(asset_id) = egui::DragAndDrop::payload::<String>(ctx)
        && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
        && ui.clip_rect().contains(position)
        && position.x >= timeline_left
        && position.y >= rect.top()
    {
        let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
        let asset = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| composition.asset(asset_id.as_str()).cloned());
        let target_track_id = track_layout.get(row).map(|track| track.track_id.as_str());
        let is_new_track_row =
            create_track_drop_active && dragged_media_asset && row == track_layout.len();
        if let Some(asset) = asset
            && (target_track_id.is_some() || is_new_track_row)
        {
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            if let Some((ghost_start_us, ghost_duration_us)) = workspace
                .composition
                .preview_asset_drop(asset_id.as_str(), target_track_id, requested_start_us)
            {
                let ghost_start = ghost_start_us as f64 / 1_000_000.0;
                let ghost_end =
                    (ghost_start_us.saturating_add(ghost_duration_us)) as f64 / 1_000_000.0;
                let left =
                    timeline_left + ((ghost_start.max(start) - start) * px_per_second) as f32;
                let right = (timeline_left + ((ghost_end.min(end) - start) * px_per_second) as f32)
                    .min(timeline_right);
                let top = rect.top() + ruler_height + row_height * row as f32 + 3.0;
                let ghost_rect = egui::Rect::from_min_max(
                    egui::pos2(left, top),
                    egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
                );
                let (fill, label) = match asset.kind {
                    CompositionAssetKind::Image => (
                        alpha(CLIP_IMAGE_HEAD, 125),
                        format!("IMAGE · {}", asset.name),
                    ),
                    CompositionAssetKind::Video => {
                        (alpha(ACCENT, 125), format!("VIDÉO · {}", asset.name))
                    }
                    CompositionAssetKind::Audio => (
                        alpha(CLIP_AUDIO_HEAD, 125),
                        format!("AUDIO · {}", asset.name),
                    ),
                };
                painter.rect_filled(ghost_rect, egui::CornerRadius::same(RADIUS_CLIP), fill);
                painter.rect_stroke(
                    ghost_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Stroke::new(1.2, ACCENT),
                    egui::StrokeKind::Inside,
                );
                painter.with_clip_rect(ghost_rect).text(
                    ghost_rect.left_center() + egui::vec2(5.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    ui_font(ui.ctx(), TEXT_SMALL),
                    TEXTURE_TINT,
                );
            }
        }
    }

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= start && playhead_seconds <= end {
        let x = timeline_left + ((playhead_seconds - start) * px_per_second) as f32;
        if !share_mode {
            playhead_hover_cursor(ui, rect, x);
        }
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 1.0),
                egui::pos2(x, rect.bottom()),
            ],
            egui::Stroke::new(1.5, PLAYHEAD),
        );
    }
    if share_mode
        && dragged_asset_id.is_none()
        && let Some((fps_num, fps_den, duration_us)) = share_grid
    {
        share_selection::handle_range_drag(
            background_response,
            &mut workspace.composition,
            fps_num,
            fps_den,
            duration_us,
            timeline_left,
            timeline_right,
            start,
            px_per_second,
        );
        if background_response.dragged() || background_response.drag_stopped() {
            ctx.request_repaint();
        }
    }
    if !share_mode
        && (background_response.clicked() || background_response.dragged())
        && let Some(position) = background_response.interact_pointer_pos()
        && position.x >= timeline_left
    {
        let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
        super::editing_studio_rush_ui::seek(workspace, seconds);
    }
    if ui.rect_contains_pointer(rect) {
        let (scroll, ctrl, position, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        if scroll != egui::Vec2::ZERO || (zoom_delta - 1.0).abs() > f32::EPSILON {
            if ctrl || (zoom_delta - 1.0).abs() > f32::EPSILON {
                let ratio = position.map_or(0.5, |position| {
                    ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0)
                }) as f64;
                let anchor = start + ratio * span;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    if (zoom_delta - 1.0).abs() > f32::EPSILON {
                        zoom_delta
                    } else {
                        (scroll.y * 0.01).exp()
                    },
                    duration_seconds,
                    anchor,
                    ratio,
                );
                ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                ctx.request_repaint();
            } else if tracks_scrollable {
                if scroll.x.abs() > f32::EPSILON {
                    workspace.timeline_start_seconds = (start - scroll.x as f64 / px_per_second)
                        .clamp(0.0, (duration_seconds - span).max(0.0));
                    ctx.input_mut(|input| input.smooth_scroll_delta.x = 0.0);
                    ctx.request_repaint();
                }
            } else {
                let delta = if scroll.x.abs() > scroll.y.abs() {
                    scroll.x
                } else {
                    scroll.y
                };
                workspace.timeline_start_seconds = (start - delta as f64 / px_per_second)
                    .clamp(0.0, (duration_seconds - span).max(0.0));
                ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                ctx.request_repaint();
            }
        }
    }
}

struct TimelineClip {
    id: String,
    label: String,
    kind_label: &'static str,
    start_us: i64,
    duration_us: i64,
    row: usize,
    fill: egui::Color32,
    kind: TimelineClipKind,
    media: Option<TimelineClipMedia>,
}

#[derive(Clone, Copy)]
enum TimelineClipKind {
    Video,
    Image,
    Text,
    Audio,
}

#[derive(Clone)]
enum TimelineClipMedia {
    Video {
        asset_id: String,
        path: String,
        frame_index: u64,
    },
    Image {
        asset_id: String,
        path: String,
    },
    Audio {
        asset_id: String,
        waveform_path: Option<String>,
    },
}

fn handle_shortcuts(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let (space, delete, undo, redo) = ctx.input(|input| {
        (
            input.key_pressed(egui::Key::Space),
            input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
            input.modifiers.command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
            input.modifiers.command
                && (input.key_pressed(egui::Key::Y)
                    || (input.key_pressed(egui::Key::Z) && input.modifiers.shift)),
        )
    });
    if space {
        workspace.is_playing = !workspace.is_playing;
    }
    if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::B)) {
        workspace.composition.split_selected();
    }
    if delete {
        workspace.composition.remove_selected();
    }
    if undo {
        workspace.composition.undo();
    }
    if redo {
        workspace.composition.redo();
    }
}

fn panel(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    panel_with_margin(ui, 10, add_contents);
}

fn panel_with_margin(ui: &mut egui::Ui, margin: i8, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(margin))
        .show(ui, add_contents);
}
