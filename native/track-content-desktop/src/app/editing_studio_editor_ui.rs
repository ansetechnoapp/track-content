use std::collections::BTreeMap;

use super::{
    app_state::{EditingStudioLibraryTab, EditingStudioUiState, EditingStudioView},
    editing_studio_design_ui::{
        board_inline_ui, board_strip_ui, comments_panel_ui, frame_panel_ui,
    },
    editing_studio_render_ui::{
        format_timestamp, open_comment_at_playhead, reader_ui, render_list_ui, review_panel_ui,
        timeline_group_window,
    },
    egui,
};
use crate::editing_studio::{Comment, Workspace as StudioWorkspace};

use super::editing_studio_theme::*;

const STUDIO_VIEWS: [EditingStudioView; 5] = [
    EditingStudioView::MontageVideo,
    EditingStudioView::FrameReview,
    EditingStudioView::VideoReview,
    EditingStudioView::Timeline,
    EditingStudioView::TextAudioWorkshop,
];

const REVIEW_COLUMN_GAP: f32 = 12.0;
const REVIEW_SPLITTER_WIDTH: f32 = 8.0;
const REVIEW_PANEL_MIN_WIDTH: f32 = 220.0;
const FRAME_REVIEW_STAGE_MIN_WIDTH: f32 = 294.0;
const VIDEO_REVIEW_STAGE_MIN_WIDTH: f32 = 250.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewAvailability {
    Unknown,
    Loading,
    Error,
    Empty,
    Present,
}

impl ViewAvailability {
    fn automatic_status(self) -> &'static str {
        match self {
            Self::Unknown => "En attente de vérification · visible",
            Self::Loading => "Mise à jour en cours · visible",
            Self::Error => "Vérification impossible · visible",
            Self::Empty => "Masquée automatiquement",
            Self::Present => "Automatique · contenu présent",
        }
    }
}

fn empty_view_status(view: EditingStudioView) -> &'static str {
    match view {
        EditingStudioView::MontageVideo | EditingStudioView::Timeline => "aucun média ni clip",
        EditingStudioView::TextAudioWorkshop => "atelier disponible",
        EditingStudioView::FrameReview => "aucune frame",
        EditingStudioView::VideoReview => "aucun rendu",
    }
}

fn visibility_status(
    availability: ViewAvailability,
    view: EditingStudioView,
    override_value: Option<bool>,
) -> String {
    match override_value {
        Some(false) => "Masquée manuellement".to_owned(),
        Some(true) => match availability {
            ViewAvailability::Present => "Affichée manuellement · contenu présent".to_owned(),
            ViewAvailability::Empty => {
                format!("Affichée manuellement · {}", empty_view_status(view))
            }
            ViewAvailability::Unknown => "Affichée manuellement · statut inconnu".to_owned(),
            ViewAvailability::Loading => "Affichée manuellement · mise à jour en cours".to_owned(),
            ViewAvailability::Error => "Affichée manuellement · vérification impossible".to_owned(),
        },
        None if availability == ViewAvailability::Empty => format!(
            "{} · {}",
            availability.automatic_status(),
            empty_view_status(view)
        ),
        None => availability.automatic_status().to_owned(),
    }
}

fn view_availability(workspace: &StudioWorkspace, view: EditingStudioView) -> ViewAvailability {
    let project_id = workspace.project_id.as_str();
    if project_id.trim().is_empty() {
        return ViewAvailability::Unknown;
    }

    match view {
        EditingStudioView::TextAudioWorkshop => ViewAvailability::Present,
        EditingStudioView::MontageVideo | EditingStudioView::Timeline => {
            let editor = &workspace.composition;
            if editor.project_id != project_id || !editor.loaded_for(project_id) {
                if editor.loading {
                    ViewAvailability::Loading
                } else if editor.load_failed {
                    ViewAvailability::Error
                } else {
                    ViewAvailability::Unknown
                }
            } else if editor.dirty || editor.saving || editor.media_import_pending() {
                ViewAvailability::Loading
            } else if editor
                .compositions
                .iter()
                .chain(editor.active.iter())
                .any(composition_has_content)
            {
                ViewAvailability::Present
            } else {
                ViewAvailability::Empty
            }
        }
        EditingStudioView::FrameReview => {
            if workspace.design_availability_pending() {
                return ViewAvailability::Loading;
            }
            match workspace
                .design
                .board
                .as_ref()
                .filter(|board| board.project_id == project_id)
            {
                Some(board) => {
                    if board.scenes.iter().any(|scene| {
                        scene.state == "preparing"
                            || scene.frames.iter().any(|frame| {
                                !frame.current.revision_id.is_empty() || !frame.revisions.is_empty()
                            })
                    }) {
                        ViewAvailability::Present
                    } else {
                        ViewAvailability::Empty
                    }
                }
                None if workspace.design.loading => ViewAvailability::Loading,
                None if workspace.design.error.is_some() => ViewAvailability::Error,
                None => ViewAvailability::Unknown,
            }
        }
        EditingStudioView::VideoReview => {
            if workspace.renders_loaded_for(project_id) {
                if workspace
                    .renders
                    .iter()
                    .any(|render| render.latest_version.is_some())
                {
                    ViewAvailability::Present
                } else {
                    ViewAvailability::Empty
                }
            } else if workspace.render_list_loading() {
                ViewAvailability::Loading
            } else if workspace.render_list_failed() {
                ViewAvailability::Error
            } else {
                ViewAvailability::Unknown
            }
        }
    }
}

fn composition_has_content(composition: &crate::editing_studio::Composition) -> bool {
    !composition.assets.is_empty()
        || !composition.video_clips.is_empty()
        || !composition.image_clips.is_empty()
        || !composition.text_clips.is_empty()
        || !composition.audio_clips.is_empty()
}

fn studio_view_label(view: EditingStudioView) -> &'static str {
    match view {
        EditingStudioView::MontageVideo => "Montage vidéo",
        EditingStudioView::FrameReview => "Frame sélectionnée",
        EditingStudioView::VideoReview => "Lecteur vidéo",
        EditingStudioView::Timeline => "Timeline",
        EditingStudioView::TextAudioWorkshop => "Texte & audio",
    }
}

fn studio_view_is_visible(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
    view: EditingStudioView,
) -> bool {
    editor_ui
        .studio_view_visibility_override(&workspace.project_id, view)
        .unwrap_or_else(|| view_availability(workspace, view) != ViewAvailability::Empty)
}

fn visible_studio_views(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
) -> Vec<EditingStudioView> {
    STUDIO_VIEWS
        .into_iter()
        .filter(|view| studio_view_is_visible(workspace, editor_ui, *view))
        .collect()
}

fn reconcile_studio_view(workspace: &StudioWorkspace, editor_ui: &mut EditingStudioUiState) {
    let visible = visible_studio_views(workspace, editor_ui);
    if visible.is_empty() {
        editor_ui.design_board_open = false;
    } else if !visible.contains(&editor_ui.view) {
        editor_ui.view = visible[0];
        editor_ui.design_board_open = false;
    }
}

pub(super) fn studio_view_uses_merged_toolbar(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
) -> bool {
    if editor_ui.design_board_open {
        return false;
    }
    let visible = visible_studio_views(workspace, editor_ui);
    let Some(view) = visible
        .iter()
        .copied()
        .find(|view| *view == editor_ui.view)
        .or_else(|| visible.first().copied())
    else {
        return false;
    };
    matches!(
        view,
        EditingStudioView::MontageVideo
            | EditingStudioView::Timeline
            | EditingStudioView::TextAudioWorkshop
    )
}

pub(super) fn render_studio_view_navigation_inline(
    ui: &mut egui::Ui,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let previous_spacing = ui.spacing().item_spacing.x;
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.x = 16.0;
    for view in visible_studio_views(workspace, editor_ui) {
        let label = studio_view_label(view);
        let selected = editor_ui.view == view;
        let color = if selected { TEXT } else { TEXT_MUTED };
        let response = ui.add(
            egui::Button::new(egui::RichText::new(label).size(13.0).color(color))
                .frame(false)
                .min_size(egui::vec2(0.0, 30.0)),
        );
        if selected {
            ui.painter().line_segment(
                [
                    egui::pos2(response.rect.left(), response.rect.bottom()),
                    egui::pos2(response.rect.right(), response.rect.bottom()),
                ],
                egui::Stroke::new(2.0, ACCENT),
            );
        }
        if response.clicked() {
            editor_ui.view = view;
            editor_ui.design_board_open = false;
            ui.ctx().request_repaint();
        }
        response.on_hover_text(label);
    }
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.x = previous_spacing;
}

#[cfg(windows)]
fn render_studio_project_navigation_header(
    ui: &mut egui::Ui,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> egui::Rect {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, 42.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            let rect = ui.max_rect();
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(6.0);
                super::editing_studio_ui::studio_project_heading_inline(ui, project_title);
                ui.separator();
                render_studio_view_navigation_inline(ui, workspace, editor_ui);
            });
        },
    )
    .response
    .rect
}

pub(super) fn studio_view_visibility_control(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let enabled = !workspace.project_id.trim().is_empty();
    let button_response = crate::shell_icons::icon_button(
        ui,
        crate::shell_icons::Icon::StudioViews,
        false,
        enabled,
        "Afficher ou masquer les vues du Studio",
        egui::vec2(36.0, 30.0),
        None,
    );
    let popup_open =
        egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&button_response));
    // Paint the trigger as selected while its menu is open.
    if popup_open {
        ui.painter().rect_stroke(
            button_response.rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, ACCENT),
            egui::StrokeKind::Inside,
        );
    }

    let mut popup_style = ui.style().as_ref().clone();
    popup_style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    popup_style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.5, ACCENT);
    popup_style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, SEPARATOR);
    popup_style.visuals.widgets.hovered.bg_fill = HOVER;
    popup_style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, TEXT);
    popup_style.visuals.widgets.active.bg_fill = ACTIVE;
    popup_style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, TEXT);
    egui::Popup::menu(&button_response)
        .align(egui::RectAlign::BOTTOM_END)
        .width(328.0)
        .style(move |style: &mut egui::Style| *style = popup_style.clone())
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(8)),
        )
        .show(|ui| {
            ui.set_min_width(328.0);
            ui.set_max_width(328.0);
            ui.spacing_mut().item_spacing = egui::vec2(7.0, 5.0);
            ui.spacing_mut().interact_size.y = 26.0;
            ui.spacing_mut().icon_width = 18.0;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Vues du Studio")
                        .size(15.0)
                        .strong()
                        .color(TEXT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} visibles",
                            visible_studio_views(workspace, editor_ui).len()
                        ))
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                });
            });
            ui.separator();

            for view in STUDIO_VIEWS {
                let availability = view_availability(workspace, view);
                let override_value =
                    editor_ui.studio_view_visibility_override(&workspace.project_id, view);
                let mut visible = override_value.unwrap_or(availability != ViewAvailability::Empty);
                let response = ui.checkbox(
                    &mut visible,
                    egui::RichText::new(studio_view_label(view))
                        .size(14.0)
                        .color(TEXT),
                );
                if response.changed() && enabled {
                    editor_ui.set_studio_view_visibility_override(
                        &workspace.project_id,
                        view,
                        visible,
                    );
                }
                let status = visibility_status(availability, view, override_value);
                ui.indent(("studio-view-status", studio_view_label(view)), |ui| {
                    ui.label(egui::RichText::new(status).size(12.5).color(TEXT_MUTED));
                });
                if view != EditingStudioView::Timeline {
                    ui.separator();
                }
            }

            let has_overrides = editor_ui
                .studio_view_visibility_overrides
                .get(&workspace.project_id)
                .is_some_and(|overrides| !overrides.is_empty());
            if ui
                .add_enabled(
                    has_overrides,
                    egui::Button::new("Rétablir les règles automatiques"),
                )
                .clicked()
            {
                editor_ui.clear_studio_view_visibility_overrides(&workspace.project_id);
            }
        });
}

pub(super) fn apply_studio_theme(ui: &mut egui::Ui) {
    let bound = fonts_bound(ui.ctx());
    apply_visuals(ui.style_mut(), bound);
}

pub(super) fn render_editor_workspace(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    studio_bounds: egui::Rect,
    project_title: &str,
) -> (Option<egui::Rect>, bool) {
    apply_studio_theme(ui);
    let studio_rect = ui.clip_rect().intersect(ctx.content_rect());
    ui.set_max_width(studio_content_width(ui, ctx));
    ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
    reconcile_studio_view(workspace, editor_ui);
    if editor_ui.view != EditingStudioView::MontageVideo {
        editor_ui.video_ab_assembly.reset();
    }
    let navigation_inline =
        super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
    #[cfg(windows)]
    let navigation_rect = if navigation_inline {
        ui.available_rect_before_wrap()
    } else if studio_view_uses_merged_toolbar(workspace, editor_ui) {
        render_studio_project_navigation_header(ui, workspace, editor_ui, project_title)
    } else {
        render_view_navigation(ui, editor_ui, workspace)
    };
    #[cfg(not(windows))]
    let navigation_rect = render_view_navigation(ui, editor_ui, workspace);
    let has_visible_views = !visible_studio_views(workspace, editor_ui).is_empty();
    workspace.set_design_board_mode(editor_ui.design_board_open && has_visible_views);
    workspace.set_design_center_mode(
        has_visible_views
            && (editor_ui.design_board_open || editor_ui.view == EditingStudioView::FrameReview),
    );

    let mut reader_rect = None;
    let mut add_render_requested = false;
    if has_visible_views {
        match editor_ui.view {
            EditingStudioView::MontageVideo => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                if !navigation_inline {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if workspace.composition.proposal_preview_read_only {
                    ui.small(
                        "Preview d’une variante en cours · édition temporairement désactivée.",
                    );
                } else if workspace.composition.cached_state_stale() {
                    ui.small(if workspace.composition.load_failed {
                        "Montage mémorisé · actualisation impossible pour le moment."
                    } else {
                        "Montage mémorisé · vérification du projet en cours."
                    });
                    if workspace.composition.load_failed
                        && ui.small_button("Réessayer l’actualisation").clicked()
                    {
                        workspace.composition.retry_load(ctx);
                    }
                }
                reader_rect = ui
                    .add_enabled_ui(!preview_locked, |ui| {
                        super::editing_studio_composition_ui::composition_editor_ui(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            false,
                            project_title,
                        )
                    })
                    .inner;
            }
            EditingStudioView::FrameReview => {
                ui.add_space(8.0);
                if workspace.design.stale_cache {
                    ui.horizontal(|ui| {
                        ui.small(if workspace.design.loading {
                            "Planche mémorisée · vérification du projet en cours."
                        } else if workspace.design.error.is_some() {
                            "Planche mémorisée · actualisation impossible pour le moment."
                        } else {
                            "Planche mémorisée · actualisation à venir."
                        });
                        if workspace.design.error.is_some()
                            && ui.small_button("Réessayer").clicked()
                        {
                            workspace.refresh_design(true);
                        }
                    });
                }
                let cached_design_read_only = workspace.design.stale_cache;
                ui.add_enabled_ui(!cached_design_read_only, |ui| {
                    frame_review_layout(ui, ctx, workspace, editor_ui);
                });
            }
            EditingStudioView::VideoReview => {
                ui.add_space(8.0);
                if workspace.render_list_loading()
                    && workspace.renders_loaded_for(&workspace.project_id)
                {
                    ui.small("Rendus mémorisés · vérification du projet en cours.");
                }
                reader_rect = video_review_layout(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    project_title,
                    ui.available_height(),
                );
            }
            EditingStudioView::Timeline => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                if !navigation_inline {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if workspace.composition.proposal_preview_read_only {
                    ui.small(
                        "Preview d’une variante en cours · édition temporairement désactivée.",
                    );
                } else if workspace.composition.cached_state_stale() {
                    ui.small(if workspace.composition.load_failed {
                        "Montage mémorisé · actualisation impossible pour le moment."
                    } else {
                        "Montage mémorisé · vérification du projet en cours."
                    });
                    if workspace.composition.load_failed
                        && ui.small_button("Réessayer l’actualisation").clicked()
                    {
                        workspace.composition.retry_load(ctx);
                    }
                }
                reader_rect = ui
                    .add_enabled_ui(!preview_locked, |ui| {
                        super::editing_studio_composition_ui::composition_editor_ui(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            true,
                            project_title,
                        )
                    })
                    .inner;
            }
            EditingStudioView::TextAudioWorkshop => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                if !navigation_inline {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if workspace.composition.proposal_preview_read_only {
                    ui.small(
                        "Preview d’une variante en cours · édition temporairement désactivée.",
                    );
                } else if workspace.composition.cached_state_stale() {
                    ui.small(if workspace.composition.load_failed {
                        "Montage mémorisé · actualisation impossible pour le moment."
                    } else {
                        "Montage mémorisé · vérification du projet en cours."
                    });
                    if workspace.composition.load_failed
                        && ui.small_button("Réessayer l’actualisation").clicked()
                    {
                        workspace.composition.retry_load(ctx);
                    }
                }
                reader_rect = ui
                    .add_enabled_ui(!preview_locked, |ui| {
                        super::editing_studio_text_audio_ui::text_audio_workbench_ui(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            project_title,
                        )
                    })
                    .inner;
            }
        }
    } else {
        ui.add_space(8.0);
        egui::Frame::group(ui.style())
            .fill(PANEL)
            .stroke(egui::Stroke::new(1.0, SEPARATOR))
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                ui.set_min_height(180.0);
                ui.vertical_centered(|ui| {
                    ui.heading("Aucune vue affichée");
                    ui.label(
                        "Ouvre « Gérer les vues du Studio » dans l’en-tête pour réactiver une vue.",
                    );
                });
            });
    }

    if editor_ui.library_drawer_open {
        add_render_requested |= library_drawer(ctx, workspace, editor_ui, studio_rect);
    }
    if editor_ui.design_board_open {
        design_board_modal(ctx, workspace, editor_ui, navigation_rect, studio_bounds);
        reader_rect = None;
    }
    (reader_rect, add_render_requested)
}

fn render_view_navigation(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    workspace: &StudioWorkspace,
) -> egui::Rect {
    reconcile_studio_view(workspace, editor_ui);
    let navigation_width = ui.available_width();
    let compact_labels = navigation_width < 660.0;
    let entries = [
        (
            EditingStudioView::MontageVideo,
            "Montage vidéo",
            "Montage",
            "Rushs · coupes · titres · son",
            if compact_labels { 72.0 } else { 166.0 },
        ),
        (
            EditingStudioView::FrameReview,
            "Frame sélectionnée",
            "Frame",
            "Direction · commentaires",
            if compact_labels { 58.0 } else { 178.0 },
        ),
        (
            EditingStudioView::VideoReview,
            "Lecteur vidéo",
            "Lecteur",
            "Lecture · revue",
            if compact_labels { 68.0 } else { 150.0 },
        ),
        (
            EditingStudioView::Timeline,
            "Timeline",
            "Timeline",
            "Lecture · multipiste",
            if compact_labels { 72.0 } else { 110.0 },
        ),
        (
            EditingStudioView::TextAudioWorkshop,
            "Texte & audio",
            "Texte & audio",
            "Script · mouvement · son · revue",
            if compact_labels { 100.0 } else { 164.0 },
        ),
    ];
    let entries = entries
        .into_iter()
        .filter(|(view, ..)| studio_view_is_visible(workspace, editor_ui, *view))
        .collect::<Vec<_>>();
    let mut rows = usize::from(!entries.is_empty());
    let mut row_width = 0.0;
    for (_, _, _, _, button_width) in &entries {
        let next_width = if row_width == 0.0 {
            *button_width
        } else {
            row_width + 8.0 + *button_width
        };
        if row_width > 0.0 && next_width > navigation_width {
            rows += 1;
            row_width = *button_width;
        } else {
            row_width = next_width;
        }
    }
    let navigation_height = if entries.is_empty() {
        34.0
    } else {
        42.0 * rows as f32
    };
    ui.allocate_ui_with_layout(
        egui::vec2(navigation_width, navigation_height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            let navigation_rect = ui.max_rect();
            ui.painter().rect_filled(
                navigation_rect,
                egui::CornerRadius::same(RADIUS_PANEL),
                STRIP,
            );
            ui.painter().line_segment(
                [
                    navigation_rect.left_bottom(),
                    navigation_rect.right_bottom(),
                ],
                egui::Stroke::new(1.0, SEPARATOR),
            );
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.add_space(6.0);
                for (view, full_label, compact_label, detail, button_width) in entries {
                    let selected = editor_ui.view == view;
                    let color = if selected { TEXT } else { TEXT_MUTED };
                    let label = if compact_labels {
                        compact_label
                    } else {
                        full_label
                    };
                    let response = ui.add(
                        egui::Button::new(egui::RichText::new(label).color(color))
                            .frame(false)
                            .min_size(egui::vec2(button_width, STRIP_HEIGHT)),
                    );
                    if selected {
                        let rect = response.rect;
                        ui.painter().line_segment(
                            [
                                egui::pos2(rect.left() + 6.0, rect.bottom()),
                                egui::pos2(rect.right() - 6.0, rect.bottom()),
                            ],
                            egui::Stroke::new(2.0, ACCENT),
                        );
                    }
                    if response.clicked() {
                        editor_ui.view = view;
                        editor_ui.design_board_open = false;
                    }
                    response.on_hover_text(if compact_labels {
                        format!("{full_label} · {detail}")
                    } else {
                        detail.to_owned()
                    });
                }
            });
        },
    )
    .response
    .rect
}

fn studio_content_width(ui: &egui::Ui, ctx: &egui::Context) -> f32 {
    ui.available_width()
        .min((ctx.content_rect().width() - 24.0).max(320.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FrameReviewStageLayout {
    board_beside_preview: bool,
    board_width: f32,
    preview_width: f32,
    stacked_preview_height: f32,
    stacked_board_height: f32,
}

fn frame_review_stage_layout(width: f32, height: f32) -> FrameReviewStageLayout {
    let board_gap = 12.0;
    let board_beside_preview = width >= 372.0;
    let board_width = if board_beside_preview {
        (width * 0.38)
            .clamp(160.0, 520.0)
            .min(width - 200.0 - board_gap)
    } else {
        width
    };
    let preview_width = if board_beside_preview {
        width - board_width - board_gap
    } else {
        width
    };
    let stacked_preview_height = (height * 0.65).clamp(360.0, 640.0);
    let stacked_board_height = (height - stacked_preview_height - board_gap).max(160.0);

    FrameReviewStageLayout {
        board_beside_preview,
        board_width,
        preview_width,
        stacked_preview_height,
        stacked_board_height,
    }
}

fn frame_review_layout(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let available = egui::vec2(studio_content_width(ui, ctx), ui.available_height());
    let columns_fit = available.x
        >= FRAME_REVIEW_STAGE_MIN_WIDTH
            + REVIEW_PANEL_MIN_WIDTH
            + REVIEW_COLUMN_GAP
            + REVIEW_SPLITTER_WIDTH;
    if columns_fit {
        let inspector_width = (if available.x < 1100.0 {
            (available.x * 0.42).clamp(320.0, 400.0)
        } else {
            workspace.right_width.clamp(320.0, 500.0)
        })
        .min(
            (available.x
                - FRAME_REVIEW_STAGE_MIN_WIDTH
                - REVIEW_COLUMN_GAP
                - REVIEW_SPLITTER_WIDTH)
                .max(REVIEW_PANEL_MIN_WIDTH),
        );
        let stage_width = available.x - inspector_width - REVIEW_COLUMN_GAP - REVIEW_SPLITTER_WIDTH;
        let mut review_delta = 0.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            frame_review_stage_panel(ui, ctx, workspace, editor_ui, stage_width, available.y);
            ui.add_space(REVIEW_COLUMN_GAP);
            let grip = ui.allocate_response(
                egui::vec2(REVIEW_SPLITTER_WIDTH, available.y),
                egui::Sense::drag(),
            );
            ui.painter().vline(
                grip.rect.center().x,
                grip.rect.y_range(),
                egui::Stroke::new(
                    1.0,
                    if grip.hovered() || grip.dragged() {
                        ACCENT
                    } else {
                        SEPARATOR
                    },
                ),
            );
            if grip.dragged() {
                review_delta = ui.input(|input| input.pointer.delta().x);
            }
            frame_review_comments_panel(ui, workspace, inspector_width, available.y);
        });
        if review_delta != 0.0 {
            workspace.right_width = (workspace.right_width - review_delta).clamp(320.0, 500.0);
        }
    } else {
        let stage_height = (available.y * 0.65).clamp(360.0, 560.0);
        let comments_height = (available.y * 0.65).clamp(320.0, 500.0);
        let scroll_output = egui::ScrollArea::vertical()
            .id_salt("editing-studio-frame-review-columns-stack")
            .auto_shrink([false, false])
            .max_height(available.y)
            .show(ui, |ui| {
                ui.set_width(available.x);
                ui.spacing_mut().item_spacing.y = REVIEW_COLUMN_GAP;
                frame_review_stage_panel(ui, ctx, workspace, editor_ui, available.x, stage_height);
                frame_review_comments_panel(ui, workspace, available.x, comments_height);
            });
        workspace.design.image_rect = workspace
            .design
            .image_rect
            .map(|rect| rect.intersect(scroll_output.inner_rect))
            .filter(|rect| rect.is_positive());
    }
}

fn frame_review_stage_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    width: f32,
    height: f32,
) {
    let stage_inner_width = (width - 34.0).max(180.0);
    let stage_inner_height = (height - 34.0).max(200.0);
    let layout = frame_review_stage_layout(stage_inner_width, stage_inner_height);
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2(stage_inner_width, stage_inner_height));
                    if layout.board_beside_preview {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.allocate_ui_with_layout(
                                egui::vec2(layout.preview_width, stage_inner_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| frame_panel_ui(ui, ctx, workspace, stage_inner_height),
                            );
                            ui.add_space(REVIEW_COLUMN_GAP);
                            board_inline_panel_ui(
                                ui,
                                layout.board_width,
                                stage_inner_height,
                                workspace,
                                editor_ui,
                            );
                        });
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("editing-studio-frame-review-stacked-scroll")
                            .auto_shrink([false, false])
                            .max_height(stage_inner_height)
                            .show(ui, |ui| {
                                ui.set_width(stage_inner_width);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(layout.preview_width, layout.stacked_preview_height),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        frame_panel_ui(
                                            ui,
                                            ctx,
                                            workspace,
                                            layout.stacked_preview_height,
                                        )
                                    },
                                );
                                ui.add_space(REVIEW_COLUMN_GAP);
                                board_inline_panel_ui(
                                    ui,
                                    layout.board_width,
                                    layout.stacked_board_height,
                                    workspace,
                                    editor_ui,
                                );
                            });
                    }
                });
        },
    );
}

fn frame_review_comments_panel(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    width: f32,
    height: f32,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| comments_panel_ui(ui, workspace));
        },
    );
}

fn board_inline_panel_ui(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2(
                        (width - 22.0).max(120.0),
                        (height - 22.0).max(120.0),
                    ));
                    board_inline_ui(
                        ui,
                        workspace,
                        &mut editor_ui.view,
                        &mut editor_ui.design_board_open,
                        &mut editor_ui.design_board_columns,
                    );
                });
        },
    );
}

fn design_board_modal(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    navigation_rect: egui::Rect,
    studio_bounds: egui::Rect,
) {
    let screen = ctx.content_rect();
    let work_area = design_board_work_area(screen, studio_bounds);
    let id = egui::Id::new("editing-studio-design-board-modal");
    let panel_rect = design_board_panel_rect(work_area, navigation_rect);
    let backdrop_response = studio_backdrop(ctx, id.with("backdrop"), work_area);

    let mut close_button_clicked = false;
    egui::Area::new(id.with("panel"))
        .fixed_pos(panel_rect.min)
        .default_size(panel_rect.size())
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
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, ACCENT))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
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
                    );
                });
        });
    let escape_pressed =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if close_button_clicked || backdrop_response.clicked() || escape_pressed {
        editor_ui.design_board_open = false;
    }
}

fn design_board_work_area(screen: egui::Rect, studio_bounds: egui::Rect) -> egui::Rect {
    studio_bounds.intersect(screen)
}

fn studio_backdrop(ctx: &egui::Context, id: egui::Id, bounds: egui::Rect) -> egui::Response {
    egui::Area::new(id)
        .fixed_pos(bounds.min)
        .order(egui::Order::Middle)
        .constrain(false)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(bounds.size(), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::ZERO, BACKDROP);
        })
        .response
}

fn design_board_panel_rect(work_area: egui::Rect, navigation_rect: egui::Rect) -> egui::Rect {
    let margin = 8.0_f32.min(work_area.width() * 0.02);
    let panel_top = (navigation_rect.bottom() + 8.0).min(work_area.bottom() - 150.0);
    let panel_bottom = (work_area.bottom() - 8.0).max(panel_top + 120.0);
    let panel_width = (work_area.width() - margin * 2.0).max(0.0);
    egui::Rect::from_min_max(
        egui::pos2(work_area.left() + margin, panel_top),
        egui::pos2(work_area.left() + margin + panel_width, panel_bottom),
    )
}

fn video_review_layout(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    height: f32,
) -> Option<egui::Rect> {
    let available = egui::vec2(studio_content_width(ui, ctx), ui.available_height());
    let columns_fit = available.x
        >= VIDEO_REVIEW_STAGE_MIN_WIDTH
            + REVIEW_PANEL_MIN_WIDTH
            + REVIEW_COLUMN_GAP
            + REVIEW_SPLITTER_WIDTH;
    let mut reader_rect = None;
    if columns_fit {
        let review_width = (if available.x < 1100.0 {
            (available.x * 0.42).clamp(320.0, 400.0)
        } else {
            workspace.right_width.clamp(320.0, 500.0)
        })
        .min(
            (available.x
                - VIDEO_REVIEW_STAGE_MIN_WIDTH
                - REVIEW_COLUMN_GAP
                - REVIEW_SPLITTER_WIDTH)
                .max(REVIEW_PANEL_MIN_WIDTH),
        );
        let stage_width = available.x - review_width - REVIEW_COLUMN_GAP - REVIEW_SPLITTER_WIDTH;
        let mut review_delta = 0.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            video_review_stage_panel(
                ui,
                ctx,
                workspace,
                editor_ui,
                project_title,
                stage_width,
                height,
                &mut reader_rect,
            );
            ui.add_space(REVIEW_COLUMN_GAP);
            let grip = ui.allocate_response(
                egui::vec2(REVIEW_SPLITTER_WIDTH, height),
                egui::Sense::drag(),
            );
            ui.painter().vline(
                grip.rect.center().x,
                grip.rect.y_range(),
                egui::Stroke::new(
                    1.0,
                    if grip.hovered() || grip.dragged() {
                        ACCENT
                    } else {
                        SEPARATOR
                    },
                ),
            );
            if grip.dragged() {
                review_delta = ui.input(|input| input.pointer.delta().x);
            }
            video_review_panel(ui, workspace, ctx, review_width, height);
        });
        if review_delta != 0.0 {
            workspace.right_width = (workspace.right_width - review_delta).clamp(320.0, 500.0);
        }
    } else {
        let stage_height = (height * 0.62).clamp(320.0, 560.0);
        let review_height = (height * 0.62).clamp(320.0, 520.0);
        let scroll_output = egui::ScrollArea::vertical()
            .id_salt("editing-studio-video-review-columns-stack")
            .auto_shrink([false, false])
            .max_height(available.y)
            .show(ui, |ui| {
                ui.set_width(available.x);
                ui.spacing_mut().item_spacing.y = REVIEW_COLUMN_GAP;
                video_review_stage_panel(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    project_title,
                    available.x,
                    stage_height,
                    &mut reader_rect,
                );
                video_review_panel(ui, workspace, ctx, available.x, review_height);
            });
        reader_rect = reader_rect
            .map(|rect| rect.intersect(scroll_output.inner_rect))
            .filter(|rect| rect.is_positive());
    }
    reader_rect
        .map(|rect| rect.intersect(ui.clip_rect()))
        .filter(|rect| rect.is_positive())
}

fn video_review_stage_panel(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    width: f32,
    height: f32,
    reader_rect: &mut Option<egui::Rect>,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading("Lecteur vidéo");
                        if workspace.frame_index.is_none() && workspace.current_version().is_some()
                        {
                            ui.spinner();
                            ui.small("Indexation des images…");
                        } else {
                            ui.small("16:9 · aperçu du rendu sélectionné");
                        }
                    });
                    ui.add_space(8.0);
                    *reader_rect = reader_ui(
                        ui,
                        workspace,
                        editor_ui,
                        project_title,
                        (height - 24.0).max(120.0),
                    );
                });
        },
    );
}

fn video_review_panel(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
    width: f32,
    height: f32,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| review_panel_ui(ui, workspace, ctx));
        },
    );
}

fn library_drawer(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    studio_rect: egui::Rect,
) -> bool {
    let screen = ctx.content_rect();
    let studio_bounds = studio_rect.intersect(screen);
    let backdrop_response =
        studio_backdrop(ctx, egui::Id::new("studio-library-scrim"), studio_bounds);
    let mut add_render_requested = false;
    let drawer_width = (studio_bounds.width() * 0.5).max(1.0);
    let drawer_top = studio_bounds.top() + 8.0;
    let drawer_left = (studio_bounds.right() - 18.0 - drawer_width).max(studio_bounds.left() + 8.0);
    egui::Area::new(egui::Id::new("editing-studio-library-drawer"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(drawer_left, drawer_top))
        .constrain(false)
        .show(ctx, |ui| {
            apply_studio_theme(ui);
            ui.set_width(drawer_width);
            ui.set_max_height((studio_bounds.bottom() - drawer_top - 8.0).max(120.0));
            egui::Frame::new()
                .fill(PANEL)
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
    if backdrop_response.clicked() {
        editor_ui.library_drawer_open = false;
    }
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
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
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
                editor_ui.view = super::app_state::EditingStudioView::MontageVideo;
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
            editor_ui.view = super::app_state::EditingStudioView::MontageVideo;
            editor_ui.library_drawer_open = false;
        }
    }
}

fn assets_tab(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    super::editing_studio_composition_ui::composition_assets_panel_ui(
        ui,
        ctx,
        &mut workspace.composition,
        "studio-library-composition-assets",
        false,
    );
}

fn editor_timeline_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().interact_size.y = 27.0;
            let toolbar = ui.horizontal_wrapped(|ui| {
                ui.heading(egui::RichText::new("Pistes").color(TEXT));
                ui.separator();
                ui.label(
                    egui::RichText::new(if workspace.current_version().is_some() {
                        "Rendu sélectionné · lecture seule"
                    } else {
                        "Aucune composition active"
                    })
                    .small()
                    .color(TEXT_MUTED),
                );
                ui.add_enabled(false, egui::Button::new("Annuler"));
                ui.add_enabled(false, egui::Button::new("Rétablir"));
                egui::Frame::new()
                    .fill(ACCENT)
                    .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
                    .inner_margin(egui::Margin::symmetric(11, 5))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Sélection")
                                .small()
                                .strong()
                                .color(ON_ACCENT),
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
    painter.rect_filled(rect, egui::CornerRadius::same(4), CANVAS);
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
        GUTTER,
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
            egui::Stroke::new(1.0, GRID),
        );
        if duration > 0.0 {
            let seconds = start + (end - start) * ratio as f64;
            painter.text(
                egui::pos2(x + 4.0, rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                format_timestamp(seconds),
                egui::FontId::monospace(9.0),
                TEXT_MUTED,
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
            if index % 2 == 0 { CANVAS } else { ROW_SELECTED },
        );
        painter.line_segment(
            [row.left_bottom(), row.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR),
        );
        painter.text(
            egui::pos2(rect.left() + 12.0, row.center().y - 5.0),
            egui::Align2::LEFT_CENTER,
            *code,
            egui::FontId::proportional(12.0),
            TEXT,
        );
        painter.text(
            egui::pos2(rect.left() + 39.0, row.center().y - 5.0),
            egui::Align2::LEFT_CENTER,
            *label,
            egui::FontId::proportional(9.0),
            TEXT_MUTED,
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
                TEXT_DISABLED,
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
        painter.rect_filled(clip, egui::CornerRadius::same(RADIUS_CLIP), CLIP_VIDEO_BODY);
        painter.rect_stroke(
            clip,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(1.0, CLIP_VIDEO_HEAD),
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
            TEXT,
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
            TEXT_MUTED,
        );
    }

    let marker_y = rect.top() + ruler_height - 5.0;
    for comments in comment_groups.values() {
        let comment = comments[0];
        let seconds = comment.timestamp_us as f64 / 1_000_000.0;
        let x = timeline_left + ((seconds - start) * px_per_second) as f32;
        let color = if comments.iter().any(|item| item.status == "to_verify") {
            COMMENT_TO_VERIFY
        } else if comments.iter().any(|item| item.status == "resolved") {
            COMMENT_RESOLVED
        } else {
            COMMENT_OPEN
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
                TEXT,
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
            egui::Stroke::new(2.0, PLAYHEAD),
        );
        painter.circle_filled(
            egui::pos2(playhead_x, rect.top() + ruler_height),
            4.0,
            PLAYHEAD,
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
    use super::{
        design_board_modal, design_board_panel_rect, design_board_work_area, egui,
        frame_review_stage_layout, library_drawer,
    };
    use crate::{app::app_state::EditingStudioUiState, editing_studio::Workspace};

    fn click_at(
        ctx: &egui::Context,
        screen: egui::Rect,
        position: egui::Pos2,
        mut render_ui: impl FnMut(&egui::Context),
    ) {
        let mut render = |events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| render_ui(ctx),
            );
        };

        render(vec![egui::Event::PointerMoved(position)]);
        render(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        render(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }

    #[test]
    fn frame_review_stage_keeps_preview_and_board_accessible_at_compact_sizes() {
        let side_by_side = frame_review_stage_layout(372.0, 500.0);
        assert!(side_by_side.board_beside_preview);
        assert_eq!(side_by_side.preview_width, 200.0);
        assert_eq!(side_by_side.board_width, 160.0);

        let stacked = frame_review_stage_layout(320.0, 300.0);
        assert!(!stacked.board_beside_preview);
        assert_eq!(stacked.preview_width, 320.0);
        assert_eq!(stacked.board_width, 320.0);
        assert_eq!(stacked.stacked_preview_height, 360.0);
        assert_eq!(stacked.stacked_board_height, 160.0);
        assert!(stacked.stacked_preview_height + 12.0 + stacked.stacked_board_height > 300.0);
    }

    #[test]
    fn design_board_backdrop_covers_the_full_studio_width_and_stays_inside_its_bounds() {
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 1000.0));
        let studio = egui::Rect::from_min_max(egui::pos2(0.0, 64.0), egui::pos2(1180.0, 920.0));
        let editor_column =
            egui::Rect::from_min_max(egui::pos2(0.0, 64.0), egui::pos2(620.0, 920.0));

        let work_area = design_board_work_area(screen, studio);

        assert_eq!(work_area, studio);
        assert!(work_area.top() >= studio.top());
        assert!(work_area.right() <= studio.right());
        assert!(work_area.bottom() <= studio.bottom());
        assert!(work_area.right() > editor_column.right());

        let navigation = egui::Rect::from_min_max(egui::pos2(0.0, 64.0), egui::pos2(620.0, 120.0));
        let panel = design_board_panel_rect(work_area, navigation);
        assert_eq!(panel.width(), work_area.width() - 16.0);
        assert_eq!(panel.left(), 8.0);

        let narrow_work_area =
            egui::Rect::from_min_max(egui::pos2(0.0, 64.0), egui::pos2(500.0, 920.0));
        let narrow_panel = design_board_panel_rect(narrow_work_area, navigation);
        assert!(narrow_panel.width() <= narrow_work_area.width() - 16.0);
    }

    #[test]
    fn library_drawer_backdrop_click_closes_drawer_without_clicking_content_behind_it() {
        let ctx = egui::Context::default();
        let studio = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let click_pos = egui::pos2(80.0, 80.0);
        let mut workspace = Workspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.library_drawer_open = true;
        let background_clicks = std::cell::Cell::new(0);

        click_at(&ctx, studio, click_pos, |ctx| {
            let background_response = egui::Area::new(egui::Id::new(
                "library-drawer-backdrop-click-test-background",
            ))
            .fixed_pos(studio.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.allocate_exact_size(studio.size(), egui::Sense::click())
                    .1
            })
            .inner;
            if background_response.clicked() {
                background_clicks.set(background_clicks.get() + 1);
            }
            library_drawer(ctx, &mut workspace, &mut editor_ui, studio);
        });

        assert_eq!(
            background_clicks.get(),
            0,
            "the backdrop click must not reach the content behind the drawer"
        );
        assert!(!editor_ui.library_drawer_open);
    }

    #[test]
    fn design_board_backdrop_click_closes_modal_without_clicking_content_behind_it() {
        let ctx = egui::Context::default();
        let studio = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let navigation = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 50.0));
        let click_pos = egui::pos2(80.0, 20.0);
        let mut workspace = Workspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.design_board_open = true;
        let background_clicks = std::cell::Cell::new(0);

        click_at(&ctx, studio, click_pos, |ctx| {
            let background_response =
                egui::Area::new(egui::Id::new("design-board-backdrop-click-test-background"))
                    .fixed_pos(studio.min)
                    .order(egui::Order::Middle)
                    .show(ctx, |ui| {
                        ui.allocate_exact_size(studio.size(), egui::Sense::click())
                            .1
                    })
                    .inner;
            if background_response.clicked() {
                background_clicks.set(background_clicks.get() + 1);
            }
            design_board_modal(ctx, &mut workspace, &mut editor_ui, navigation, studio);
        });

        assert_eq!(
            background_clicks.get(),
            0,
            "the backdrop click must not reach the content behind the modal"
        );
        assert!(!editor_ui.design_board_open);
    }
}
