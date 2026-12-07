use super::{
    app_state::{
        AudacityUiState, EditingStudioLibraryTab, EditingStudioUiState, EditingStudioView,
        ScriptUiState,
    },
    editing_studio_design_ui::{
        board_inline_ui, board_strip_ui, comments_panel_ui, frame_panel_ui,
    },
    editing_studio_render_ui::{reader_ui, render_list_ui, review_panel_ui},
    egui, panel_resize,
};
use crate::editing_studio::Workspace as StudioWorkspace;

use super::editing_studio_theme::*;

const STUDIO_VIEWS: [EditingStudioView; 10] = [
    EditingStudioView::MontageVideo,
    EditingStudioView::ReferenceComparison,
    EditingStudioView::Timeline,
    EditingStudioView::TextAudioWorkshop,
    EditingStudioView::AudioWorkshop,
    EditingStudioView::ScriptVisuals,
    EditingStudioView::Rhythm,
    EditingStudioView::CodeArtefacts,
    EditingStudioView::FrameReview,
    EditingStudioView::VideoReview,
];

const REVIEW_COLUMN_GAP: f32 = 12.0;
const REVIEW_SPLITTER_WIDTH: f32 = panel_resize::SPLITTER_WIDTH;
const REVIEW_PANEL_MIN_WIDTH: f32 = 220.0;
const FRAME_REVIEW_LEFT_COLUMN_MIN_WIDTH: f32 = 600.0;
const FRAME_REVIEW_BOARD_COLUMN_MIN_WIDTH: f32 = 320.0;
const FRAME_REVIEW_WIDE_MIN_WIDTH: f32 = 1000.0;
const FRAME_REVIEW_WIDE_MIN_HEIGHT: f32 = 480.0;
const FRAME_REVIEW_PREVIEW_MIN_HEIGHT: f32 = 190.0;
const FRAME_REVIEW_COMPACT_PREVIEW_MAX_HEIGHT: f32 = 410.0;
const FRAME_REVIEW_COMPACT_COMMENTS_MIN_HEIGHT: f32 = 180.0;
const VIDEO_REVIEW_STAGE_MIN_WIDTH: f32 = 250.0;
const FRAME_REVIEW_TIMELINE_DEFAULT_HEIGHT: f32 = 270.0;
const FRAME_REVIEW_TIMELINE_MIN_HEIGHT: f32 = 210.0;
const FRAME_REVIEW_TIMELINE_MAX_HEIGHT: f32 = 500.0;
const FRAME_REVIEW_STAGE_MIN_HEIGHT: f32 = 320.0;
const FRAME_REVIEW_STAGE_SCROLL_MIN_HEIGHT: f32 = 160.0;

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
            Self::Empty => "Vide · disponible",
            Self::Present => "Automatique · contenu présent",
        }
    }
}

fn empty_view_status(view: EditingStudioView) -> &'static str {
    match view {
        EditingStudioView::MontageVideo | EditingStudioView::Timeline => "aucun média ni clip",
        EditingStudioView::ReferenceComparison => "aucune vidéo exemple chargée",
        EditingStudioView::TextAudioWorkshop => "atelier disponible",
        EditingStudioView::AudioWorkshop => "atelier audio disponible",
        EditingStudioView::ScriptVisuals => "recherche et synchronisation indépendantes",
        EditingStudioView::Rhythm => "atelier de rythme disponible",
        EditingStudioView::CodeArtefacts => "code de fabrication & hygiène disque",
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
        EditingStudioView::ReferenceComparison => {
            let references = &workspace.reference_players;
            if references
                .visible_slots()
                .any(|slot| slot.source.is_some())
                || !references.catalog.is_empty()
            {
                ViewAvailability::Present
            } else if references.catalog_loading {
                ViewAvailability::Loading
            } else if references.catalog_error.is_some() {
                ViewAvailability::Error
            } else {
                ViewAvailability::Empty
            }
        }
        EditingStudioView::TextAudioWorkshop
        | EditingStudioView::AudioWorkshop
        | EditingStudioView::ScriptVisuals
        | EditingStudioView::Rhythm => ViewAvailability::Present,
        EditingStudioView::CodeArtefacts => ViewAvailability::Present,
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
        || !composition.quiz_clips.is_empty()
        || !composition.audio_clips.is_empty()
}

pub(super) fn studio_view_label(view: EditingStudioView) -> &'static str {
    match view {
        EditingStudioView::MontageVideo => "Montage vidéo",
        EditingStudioView::ReferenceComparison => "Comparaison",
        EditingStudioView::FrameReview => "Frame sélectionnée",
        EditingStudioView::VideoReview => "Lecteur vidéo",
        EditingStudioView::Timeline => "Timeline",
        EditingStudioView::TextAudioWorkshop => "Texte",
        EditingStudioView::AudioWorkshop => "Audio",
        EditingStudioView::ScriptVisuals => "Visuels",
        EditingStudioView::Rhythm => "Rythme",
        EditingStudioView::CodeArtefacts => "Code & Artefacts",
    }
}

fn studio_view_is_visible(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
    view: EditingStudioView,
) -> bool {
    editor_ui
        .studio_view_visibility_override(&workspace.project_id, view)
        .unwrap_or(true)
}

pub(super) fn visible_studio_views(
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
        select_studio_view(editor_ui, visible[0]);
    }
}

pub(super) fn select_studio_view(editor_ui: &mut EditingStudioUiState, view: EditingStudioView) {
    if editor_ui.view == view {
        return;
    }
    let leaving_rhythm = editor_ui.view == EditingStudioView::Rhythm;
    editor_ui.view = view;
    editor_ui.design_board_open = false;
    if view == EditingStudioView::Rhythm {
        editor_ui.composition_compact_pane =
            super::app_state::EditingStudioCompactCompositionPane::Rhythm;
    } else if leaving_rhythm
        && editor_ui.composition_compact_pane
            == super::app_state::EditingStudioCompactCompositionPane::Rhythm
    {
        editor_ui.composition_compact_pane =
            super::app_state::EditingStudioCompactCompositionPane::Preview;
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
            | EditingStudioView::ReferenceComparison
            | EditingStudioView::Timeline
            | EditingStudioView::TextAudioWorkshop
            | EditingStudioView::AudioWorkshop
            | EditingStudioView::ScriptVisuals
            | EditingStudioView::Rhythm
            | EditingStudioView::CodeArtefacts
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
        let color = if selected { TEXT() } else { TEXT_MUTED() };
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
                egui::Stroke::new(2.0, ACCENT()),
            );
        }
        if response.clicked() {
            select_studio_view(editor_ui, view);
            ui.ctx().request_repaint();
        }
        response.on_hover_text(label);
    }
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.x = previous_spacing;
}

/// Icône de vue utilisée par les capsules du panneau latéral.
fn studio_view_sidebar_icon(view: EditingStudioView) -> crate::shell_icons::Icon {
    match view {
        EditingStudioView::MontageVideo => crate::shell_icons::Icon::Production,
        EditingStudioView::ReferenceComparison => crate::shell_icons::Icon::PanelLayout,
        EditingStudioView::Timeline => crate::shell_icons::Icon::Timeline,
        EditingStudioView::TextAudioWorkshop => crate::shell_icons::Icon::TextLines,
        EditingStudioView::AudioWorkshop => crate::shell_icons::Icon::Microphone,
        EditingStudioView::ScriptVisuals => crate::shell_icons::Icon::SelectMedia,
        EditingStudioView::Rhythm => crate::shell_icons::Icon::Timeline,
        EditingStudioView::CodeArtefacts => crate::shell_icons::Icon::Terminal,
        EditingStudioView::FrameReview => crate::shell_icons::Icon::FrameTarget,
        EditingStudioView::VideoReview => crate::shell_icons::Icon::Play,
    }
}

/// Section « Vues du Studio » du panneau latéral : une capsule par vue visible, précédée du
/// contrôle de visibilité posé à droite du titre. Renvoie la vue demandée sans la muter — la
/// coque applique la sélection et navigue si nécessaire.
pub(super) fn studio_views_sidebar_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> Option<EditingStudioView> {
    crate::app::studio_shell_theme::sidebar_section_label(
        ui,
        "VUES DU STUDIO",
        crate::app::studio_shell_theme::SIDEBAR_VIEWS_CONTROL_SIZE.x,
        |ui| {
            studio_view_visibility_control(
                ui,
                ctx,
                workspace,
                editor_ui,
                crate::app::studio_shell_theme::SIDEBAR_VIEWS_CONTROL_SIZE,
                egui::RectAlign::BOTTOM_START,
            );
        },
    );
    let views = visible_studio_views(workspace, editor_ui);
    if views.is_empty() {
        ui.label(
            egui::RichText::new("Aucune vue disponible pour ce projet.")
                .size(11.5)
                .color(TEXT_MUTED()),
        );
        return None;
    }
    let mut requested = None;
    for view in views {
        let label = studio_view_label(view);
        let response = crate::app::studio_shell_theme::sidebar_row_ui(
            ui,
            Some(studio_view_sidebar_icon(view)),
            label,
            editor_ui.view == view,
            crate::app::studio_shell_theme::VIEW_ROW_HEIGHT,
        );
        if response.clicked() {
            requested = Some(view);
        }
    }
    requested
}

#[allow(dead_code)]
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
                .rect_filled(rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP());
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

/// Contrôle de visibilité des vues du Studio : même menu dans les en-têtes
/// (`HEADER_VIEWS_CONTROL_SIZE` + `BOTTOM_END`, en barre de titre et dans la barre d'actions du
/// Studio) et sur la ligne « VUES DU STUDIO » de la sidebar (`SIDEBAR_VIEWS_CONTROL_SIZE` +
/// `BOTTOM_START` pour que le menu de 328 px reste à l'écran).
pub(super) fn studio_view_visibility_control(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    size: egui::Vec2,
    popup_align: egui::RectAlign,
) {
    let enabled = !workspace.project_id.trim().is_empty();
    let button_response = crate::shell_icons::icon_button(
        ui,
        crate::shell_icons::Icon::StudioViews,
        false,
        enabled,
        "Afficher ou masquer les vues du Studio",
        size,
        None,
    );
    let popup_open =
        egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&button_response));
    // Paint the trigger as selected while its menu is open.
    if popup_open {
        ui.painter().rect_stroke(
            button_response.rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, ACCENT()),
            egui::StrokeKind::Inside,
        );
    }

    let mut popup_style = ui.style().as_ref().clone();
    popup_style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT());
    popup_style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.5, ACCENT());
    popup_style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, SEPARATOR());
    popup_style.visuals.widgets.hovered.bg_fill = HOVER();
    popup_style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, TEXT());
    popup_style.visuals.widgets.active.bg_fill = ACTIVE();
    popup_style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, TEXT());
    egui::Popup::menu(&button_response)
        .align(popup_align)
        .width(328.0)
        .style(move |style: &mut egui::Style| *style = popup_style.clone())
        .frame(
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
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
                        .color(TEXT()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} visibles",
                            visible_studio_views(workspace, editor_ui).len()
                        ))
                        .size(12.0)
                        .color(TEXT_MUTED()),
                    );
                });
            });
            ui.separator();

            for view in STUDIO_VIEWS {
                let availability = view_availability(workspace, view);
                let override_value =
                    editor_ui.studio_view_visibility_override(&workspace.project_id, view);
                let mut visible = override_value.unwrap_or(true);
                let response = ui.checkbox(
                    &mut visible,
                    egui::RichText::new(studio_view_label(view))
                        .size(14.0)
                        .color(TEXT()),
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
                    ui.label(egui::RichText::new(status).size(12.5).color(TEXT_MUTED()));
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

#[allow(clippy::too_many_arguments)]
pub(super) fn render_editor_workspace(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    sites_workspace: &mut crate::sites::Workspace,
    studio_bounds: egui::Rect,
    project_title: &str,
    audacity: &mut AudacityUiState,
    scripts: &mut ScriptUiState,
) -> (Option<egui::Rect>, bool) {
    apply_studio_theme(ui);
    let studio_rect = ui.clip_rect().intersect(ctx.content_rect());
    let content_width = studio_content_width(ui, ctx);
    let content_height = studio_content_height(ui, ctx);
    ui.set_max_width(content_width);
    ui.set_max_height(content_height);
    #[cfg(windows)]
    {
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 0.0);
    }
    #[cfg(not(windows))]
    {
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
    }
    reconcile_studio_view(workspace, editor_ui);
    let navigation_inline =
        super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
    #[cfg(windows)]
    let navigation_rect = ui.available_rect_before_wrap();
    #[cfg(not(windows))]
    let navigation_rect = render_view_navigation(ui, editor_ui, workspace);
    super::editing_studio_composition_ui::restrict_rhythm_only_tools(workspace, editor_ui);
    let has_visible_views = !visible_studio_views(workspace, editor_ui).is_empty();
    workspace.set_design_board_mode(editor_ui.design_board_open && has_visible_views);
    workspace.set_design_center_mode(
        has_visible_views
            && (editor_ui.design_board_open || editor_ui.view == EditingStudioView::FrameReview),
    );

    // Sous Windows, la sidebar « VUES DU STUDIO » affiche déjà en direct la vue active :
    // aucun titre de page redondant n’est dessiné en haut afin de libérer l’espace vertical.

    let mut reader_rect = None;
    let mut add_render_requested = false;
    if has_visible_views {
        match editor_ui.view {
            EditingStudioView::MontageVideo | EditingStudioView::Rhythm => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                apply_pending_script_visuals_open(workspace, editor_ui);
                if !navigation_inline && !cfg!(windows) {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if !cfg!(windows) {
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
            EditingStudioView::CodeArtefacts => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                reader_rect = super::editing_studio_code_artefacts_ui::code_artefacts_workbench_ui(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    project_title,
                );
            }
            EditingStudioView::ReferenceComparison => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                reader_rect = super::editing_studio_comparison_ui::comparison_workbench_ui(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    project_title,
                );
            }
            EditingStudioView::FrameReview => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                if !navigation_inline && !cfg!(windows) {
                    ui.add_space(8.0);
                }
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
                    frame_review_layout(ui, ctx, workspace, editor_ui, project_title);
                });
            }
            EditingStudioView::VideoReview => {
                if !navigation_inline && !cfg!(windows) {
                    ui.add_space(8.0);
                }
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
                apply_pending_script_visuals_open(workspace, editor_ui);
                if !navigation_inline && !cfg!(windows) {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if !cfg!(windows) {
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
                if !navigation_inline && !cfg!(windows) {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if !cfg!(windows) {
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
            EditingStudioView::AudioWorkshop => {
                workspace
                    .composition
                    .ensure_loaded(&workspace.project_id, ctx);
                if !navigation_inline && !cfg!(windows) {
                    ui.add_space(8.0);
                }
                let preview_locked = workspace.composition.read_only();
                if !cfg!(windows) && workspace.composition.cached_state_stale() {
                    ui.small(if workspace.composition.load_failed {
                        "Montage mémorisé · actualisation impossible pour le moment."
                    } else {
                        "Montage mémorisé · vérification du projet en cours."
                    });
                }
                reader_rect = ui
                    .add_enabled_ui(!preview_locked, |ui| {
                        super::editing_studio_audio_ui::audio_workbench_ui(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            project_title,
                            studio_bounds,
                            audacity,
                            scripts,
                        )
                    })
                    .inner;
            }
            EditingStudioView::ScriptVisuals => {
                reader_rect = super::editing_studio_script_visuals_ui::script_visuals_ui(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    sites_workspace,
                    project_title,
                );
            }
        }
    } else {
        ui.add_space(8.0);
        egui::Frame::group(ui.style())
            .fill(PANEL())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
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
    if editor_ui.text_motion_skill_guide_open.is_some()
        || editor_ui.video_montage_skill_guide_open.is_some()
        || editor_ui.audio_skill_guide_open.is_some()
        || editor_ui.visual_research_skill_guide_open.is_some()
        || editor_ui.audio_voice_generator.open
    {
        reader_rect = None;
    }
    let reader_rect = reader_rect
        .map(|rect| rect.intersect(ui.max_rect()))
        .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0);
    (reader_rect, add_render_requested)
}

fn apply_pending_script_visuals_open(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition_id) = editor_ui
        .script_visuals_pending_open_composition_id
        .as_deref()
    else {
        return;
    };
    if workspace.composition.project_id != workspace.project_id
        || !workspace.composition.loaded_for(&workspace.project_id)
    {
        return;
    }
    if workspace
        .composition
        .compositions
        .iter()
        .any(|composition| composition.composition_id == composition_id)
        && workspace.composition.select_composition(composition_id)
    {
        editor_ui.script_visuals_pending_open_composition_id = None;
    } else if workspace.composition.load_failed {
        editor_ui.script_visuals.notice = Some(
            "Le transfert est enregistré. Le montage n’a pas encore pu être rechargé; utilise le sélecteur de montage pour réessayer.".into(),
        );
        editor_ui.script_visuals_pending_open_composition_id = None;
    }
}

#[allow(dead_code)]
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
            EditingStudioView::ReferenceComparison,
            "Comparaison",
            "Comparaison",
            "Montage · exemples 1–4",
            if compact_labels { 82.0 } else { 166.0 },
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
            "Texte",
            "Texte",
            "Script · passages · revue",
            if compact_labels { 72.0 } else { 130.0 },
        ),
        (
            EditingStudioView::AudioWorkshop,
            "Audio",
            "Audio",
            "Sources · mixage · ancres · pauses",
            if compact_labels { 64.0 } else { 150.0 },
        ),
        (
            EditingStudioView::ScriptVisuals,
            "Visuels",
            "Visuels",
            "Recherche · correspondance · synchronisation",
            if compact_labels { 72.0 } else { 178.0 },
        ),
        (
            EditingStudioView::Rhythm,
            "Rythme",
            "Rythme",
            "Habillage B-roll · teaser · séquenceur d’images",
            if compact_labels { 72.0 } else { 130.0 },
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
                STRIP(),
            );
            ui.painter().line_segment(
                [
                    navigation_rect.left_bottom(),
                    navigation_rect.right_bottom(),
                ],
                egui::Stroke::new(1.0, SEPARATOR()),
            );
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.add_space(6.0);
                for (view, full_label, compact_label, detail, button_width) in entries {
                    let selected = editor_ui.view == view;
                    let color = if selected { TEXT() } else { TEXT_MUTED() };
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
                            egui::Stroke::new(2.0, ACCENT()),
                        );
                    }
                    if response.clicked() {
                        select_studio_view(editor_ui, view);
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

pub(super) fn studio_content_width(ui: &egui::Ui, ctx: &egui::Context) -> f32 {
    let available = ui.available_rect_before_wrap();
    let visible_bounds = ui.clip_rect().intersect(ctx.viewport_rect());
    let visible_left = available.left().max(visible_bounds.left());
    let visible_right = ui.max_rect().right().min(visible_bounds.right());
    let width_to_visible_right = (visible_right - visible_left).max(320.0);
    ui.available_width().min(width_to_visible_right)
}

pub(super) fn studio_content_height(ui: &egui::Ui, ctx: &egui::Context) -> f32 {
    let available = ui.available_rect_before_wrap();
    let visible_bounds = ui.clip_rect().intersect(ctx.viewport_rect());
    let visible_top = available.top().max(visible_bounds.top());
    let visible_bottom = ui.max_rect().bottom().min(visible_bounds.bottom());
    let height_to_visible_bottom = (visible_bottom - visible_top).max(160.0);
    ui.available_height().min(height_to_visible_bottom)
}

fn frame_review_columns_fit(width: f32, height: f32) -> bool {
    let minimum_width = (FRAME_REVIEW_LEFT_COLUMN_MIN_WIDTH
        + FRAME_REVIEW_BOARD_COLUMN_MIN_WIDTH
        + REVIEW_COLUMN_GAP
        + REVIEW_SPLITTER_WIDTH)
        .max(FRAME_REVIEW_WIDE_MIN_WIDTH);
    width >= minimum_width && height >= FRAME_REVIEW_WIDE_MIN_HEIGHT
}

fn frame_review_layout(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let width = studio_content_width(ui, ctx);
    let available_height = studio_content_height(ui, ctx);
    let splitter_height = panel_resize::SPLITTER_WIDTH;
    let fits_vertical_split = available_height
        >= FRAME_REVIEW_STAGE_MIN_HEIGHT + splitter_height + FRAME_REVIEW_TIMELINE_MIN_HEIGHT;

    let timeline_delta = if fits_vertical_split {
        let max_timeline_height =
            (available_height - FRAME_REVIEW_STAGE_MIN_HEIGHT - splitter_height)
                .min(FRAME_REVIEW_TIMELINE_MAX_HEIGHT)
                .max(FRAME_REVIEW_TIMELINE_MIN_HEIGHT);
        let timeline_height = editor_ui
            .frame_review_timeline_height_override
            .unwrap_or(FRAME_REVIEW_TIMELINE_DEFAULT_HEIGHT)
            .clamp(FRAME_REVIEW_TIMELINE_MIN_HEIGHT, max_timeline_height);
        let stage_height = (available_height - timeline_height - splitter_height)
            .max(FRAME_REVIEW_STAGE_MIN_HEIGHT);
        Some(frame_review_timeline_split(
            ui,
            ctx,
            workspace,
            editor_ui,
            width,
            stage_height,
            timeline_height,
            project_title,
        ))
    } else {
        let max_timeline_height =
            (available_height - splitter_height - FRAME_REVIEW_STAGE_SCROLL_MIN_HEIGHT)
                .max(FRAME_REVIEW_TIMELINE_MIN_HEIGHT)
                .min(FRAME_REVIEW_TIMELINE_MAX_HEIGHT);
        let timeline_height = editor_ui
            .frame_review_timeline_height_override
            .unwrap_or(FRAME_REVIEW_TIMELINE_DEFAULT_HEIGHT)
            .clamp(FRAME_REVIEW_TIMELINE_MIN_HEIGHT, max_timeline_height);
        let visible_stage_height = (available_height - splitter_height - timeline_height).max(0.0);
        egui::ScrollArea::vertical()
            .id_salt((
                "editing-studio-frame-review-stage-scroll",
                workspace.project_id.clone(),
            ))
            .auto_shrink([false, false])
            .max_height(visible_stage_height)
            .show(ui, |ui| {
                ui.set_width(width);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, FRAME_REVIEW_STAGE_MIN_HEIGHT),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| frame_review_panels_layout(ui, ctx, workspace, editor_ui),
                );
            });
        Some(frame_review_timeline_panel(
            ui,
            ctx,
            workspace,
            editor_ui,
            width,
            timeline_height,
            project_title,
        ))
    };

    if let Some(Some(delta)) = timeline_delta {
        let minimum_stage_height = if fits_vertical_split {
            FRAME_REVIEW_STAGE_MIN_HEIGHT
        } else {
            FRAME_REVIEW_STAGE_SCROLL_MIN_HEIGHT
        };
        let available_for_timeline = (available_height - minimum_stage_height - splitter_height)
            .max(FRAME_REVIEW_TIMELINE_MIN_HEIGHT);
        let maximum = FRAME_REVIEW_TIMELINE_MAX_HEIGHT.min(available_for_timeline);
        let current = editor_ui
            .frame_review_timeline_height_override
            .unwrap_or(FRAME_REVIEW_TIMELINE_DEFAULT_HEIGHT);
        editor_ui.frame_review_timeline_height_override = Some((current + delta).clamp(
            FRAME_REVIEW_TIMELINE_MIN_HEIGHT,
            maximum.max(FRAME_REVIEW_TIMELINE_MIN_HEIGHT),
        ));
        ctx.request_repaint();
    }
}

#[allow(clippy::too_many_arguments)]
fn frame_review_timeline_split(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    width: f32,
    stage_height: f32,
    timeline_height: f32,
    project_title: &str,
) -> Option<f32> {
    ui.allocate_ui_with_layout(
        egui::vec2(width, stage_height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| frame_review_panels_layout(ui, ctx, workspace, editor_ui),
    );
    frame_review_timeline_panel(
        ui,
        ctx,
        workspace,
        editor_ui,
        width,
        timeline_height,
        project_title,
    )
}

fn frame_review_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    width: f32,
    timeline_height: f32,
    project_title: &str,
) -> Option<f32> {
    let delta = panel_resize::horizontal_panel_resize_handle(
        ui,
        ctx,
        "frame-review-timeline-resize-handle",
        "Redimensionner la hauteur de la timeline de conception",
        "Glisser vers le bas agrandit la timeline; les flèches haut/bas l’ajustent par pas.",
    );
    ui.allocate_ui_with_layout(
        egui::vec2(width, timeline_height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            super::editing_studio_composition_ui::embedded_timeline_panel_ui(
                ui,
                ctx,
                workspace,
                editor_ui,
                timeline_height,
                project_title,
            );
        },
    );
    delta
}

fn frame_review_panels_layout(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let available = egui::vec2(
        studio_content_width(ui, ctx),
        studio_content_height(ui, ctx),
    );
    let scrub_preview_active = editor_ui
        .design_timeline
        .scrub_preview_revision_id
        .is_some();
    let columns_fit = frame_review_columns_fit(available.x, available.y);
    if columns_fit {
        let maximum_left_width = available.x
            - FRAME_REVIEW_BOARD_COLUMN_MIN_WIDTH
            - REVIEW_COLUMN_GAP
            - REVIEW_SPLITTER_WIDTH;
        let default_left_width = (available.x * 0.42).clamp(600.0, 720.0);
        let left_width = editor_ui
            .frame_review_left_column_width_override
            .unwrap_or(default_left_width)
            .clamp(FRAME_REVIEW_LEFT_COLUMN_MIN_WIDTH, maximum_left_width);
        let board_width = (available.x - left_width - REVIEW_COLUMN_GAP - REVIEW_SPLITTER_WIDTH)
            .max(FRAME_REVIEW_BOARD_COLUMN_MIN_WIDTH);
        let preview_height = (available.y * 0.62)
            .min((available.y - 202.0).max(FRAME_REVIEW_PREVIEW_MIN_HEIGHT))
            .clamp(FRAME_REVIEW_PREVIEW_MIN_HEIGHT, 520.0);
        let comments_height = (available.y - preview_height - REVIEW_COLUMN_GAP).max(140.0);
        let mut review_delta = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                egui::vec2(left_width, available.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    frame_review_preview_panel(ui, ctx, workspace, editor_ui, left_width, preview_height);
                    ui.add_space(REVIEW_COLUMN_GAP);
                    frame_review_comments_panel(
                        ui,
                        workspace,
                        editor_ui,
                        left_width,
                        comments_height,
                        false,
                        scrub_preview_active,
                    );
                },
            );
            review_delta = panel_resize::vertical_panel_resize_handle(
                ui,
                ctx,
                "frame-review-comments-resize-handle",
                "Redimensionner la colonne aperçu et commentaires",
                "Glisser vers la droite élargit cette colonne; vers la gauche, la réduit au profit de la planche.",
            );
            board_inline_panel_ui(
                ui,
                board_width,
                available.y,
                workspace,
                editor_ui,
            );
        });
        if let Some(delta) = review_delta {
            editor_ui.frame_review_left_column_width_override = Some(
                (left_width + delta).clamp(FRAME_REVIEW_LEFT_COLUMN_MIN_WIDTH, maximum_left_width),
            );
            ctx.request_repaint();
        }
    } else {
        let preview_min_height = if workspace.video_capture.active
            || !workspace.design.selected_revision_id.is_empty()
        {
            330.0
        } else {
            FRAME_REVIEW_PREVIEW_MIN_HEIGHT
        };
        let preview_height =
            (available.y * 0.4).clamp(preview_min_height, FRAME_REVIEW_COMPACT_PREVIEW_MAX_HEIGHT);
        let comments_height = (available.y - preview_height - REVIEW_COLUMN_GAP)
            .max(FRAME_REVIEW_COMPACT_COMMENTS_MIN_HEIGHT);
        let board_height = (available.y * 0.65).clamp(220.0, 420.0);
        let scroll_output = egui::ScrollArea::vertical()
            .id_salt("editing-studio-frame-review-columns-stack")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .max_height(available.y)
            .show(ui, |ui| {
                let stack_width = ui.available_width().max(1.0);
                ui.set_width(stack_width);
                ui.spacing_mut().item_spacing.y = 0.0;
                frame_review_preview_panel(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    stack_width,
                    preview_height,
                );
                ui.add_space(REVIEW_COLUMN_GAP);
                frame_review_comments_panel(
                    ui,
                    workspace,
                    editor_ui,
                    stack_width,
                    comments_height,
                    true,
                    scrub_preview_active,
                );
                ui.add_space(REVIEW_COLUMN_GAP);
                board_inline_panel_ui(ui, stack_width, board_height, workspace, editor_ui);
            });
        workspace.design.image_rect = workspace
            .design
            .image_rect
            .map(|rect| rect.intersect(scroll_output.inner_rect))
            .filter(|rect| rect.is_positive());
    }
}

fn frame_review_preview_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    width: f32,
    height: f32,
) {
    let preview_revision_id = editor_ui.design_timeline.scrub_preview_revision_id.clone();
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    let inner_width = (width - 22.0).max(120.0);
                    let inner_height = (height - 22.0).max(120.0);
                    ui.set_min_size(egui::vec2(inner_width, inner_height));
                    frame_panel_ui(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        inner_height,
                        preview_revision_id.as_deref(),
                    );
                });
        },
    );
}

fn frame_review_comments_panel(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    width: f32,
    height: f32,
    compact_stack: bool,
    scrub_preview_active: bool,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    if scrub_preview_active {
                        ui.label(egui::RichText::new("Commentaires").strong().color(TEXT()));
                        ui.add_space(8.0);
                        ui.colored_label(
                            ACCENT(),
                            "Relâche le curseur pour synchroniser les remarques avec cette frame.",
                        );
                    } else {
                        comments_panel_ui(ui, workspace, editor_ui, compact_stack);
                    }
                });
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
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2(
                        (width - 22.0).max(120.0),
                        (height - 22.0).max(120.0),
                    ));
                    board_inline_ui(ui, workspace, editor_ui);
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
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, ACCENT()))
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
                        &mut editor_ui.design_timeline.board_selection_revision_id,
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

pub(super) fn studio_backdrop(
    ctx: &egui::Context,
    id: egui::Id,
    bounds: egui::Rect,
) -> egui::Response {
    egui::Area::new(id)
        .fixed_pos(bounds.min)
        .order(egui::Order::Middle)
        .constrain_to(bounds)
        .movable(false)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(bounds.size(), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::ZERO, BACKDROP());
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
    _height: f32,
) -> Option<egui::Rect> {
    let available = egui::vec2(
        studio_content_width(ui, ctx),
        studio_content_height(ui, ctx),
    );
    let columns_fit = available.x
        >= VIDEO_REVIEW_STAGE_MIN_WIDTH + REVIEW_PANEL_MIN_WIDTH + REVIEW_SPLITTER_WIDTH;
    let mut reader_rect = None;
    if columns_fit {
        let automatic_review_width = if available.x < 1100.0 {
            (available.x * 0.42).clamp(320.0, 400.0)
        } else {
            500.0
        };
        let maximum_review_width = panel_resize::maximum_panel_width(
            available.x,
            VIDEO_REVIEW_STAGE_MIN_WIDTH,
            1,
            0.0,
            REVIEW_PANEL_MIN_WIDTH,
            500.0,
        );
        let review_width = editor_ui
            .video_review_list_width_override
            .unwrap_or(automatic_review_width)
            .clamp(REVIEW_PANEL_MIN_WIDTH, maximum_review_width);
        let stage_width = available.x - review_width - REVIEW_SPLITTER_WIDTH;
        let mut review_delta = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            video_review_stage_panel(
                ui,
                ctx,
                workspace,
                editor_ui,
                project_title,
                stage_width,
                available.y,
                &mut reader_rect,
            );
            review_delta = panel_resize::vertical_panel_resize_handle(
                ui,
                ctx,
                "video-review-list-resize-handle",
                "Redimensionner la largeur de la liste des rendus",
                "Glisser vers la droite réduit la liste des rendus; vers la gauche, l’élargit.",
            );
            video_review_panel(ui, workspace, ctx, review_width, available.y);
        });
        if let Some(delta) = review_delta {
            editor_ui.video_review_list_width_override =
                Some((review_width - delta).clamp(REVIEW_PANEL_MIN_WIDTH, maximum_review_width));
            ctx.request_repaint();
        }
    } else {
        let stage_height = (available.y * 0.62).clamp(320.0, 560.0);
        let review_height = (available.y * 0.62).clamp(320.0, 520.0);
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

#[allow(clippy::too_many_arguments)]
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
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        #[cfg(windows)]
                        ui.heading("Aperçu");
                        #[cfg(not(windows))]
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
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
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
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, ACCENT()))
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
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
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

#[cfg(test)]
mod tests {
    use super::{
        composition_has_content, design_board_modal, design_board_panel_rect,
        design_board_work_area, egui, frame_review_columns_fit, library_drawer,
    };
    use crate::{
        app::app_state::EditingStudioUiState,
        editing_studio::{Composition, QuizClip, Workspace},
    };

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
    fn frame_review_columns_follow_current_width_and_height_breakpoints() {
        assert!(frame_review_columns_fit(1000.0, 480.0));
        assert!(frame_review_columns_fit(1920.0, 1028.0));
        assert!(frame_review_columns_fit(1280.0, 820.0));
        assert!(!frame_review_columns_fit(999.0, 680.0));
        assert!(!frame_review_columns_fit(980.0, 680.0));
        assert!(!frame_review_columns_fit(1280.0, 479.0));
    }

    #[test]
    fn quiz_only_composition_counts_as_studio_content() {
        let mut composition = Composition::blank("quiz-project", "Quiz Ghana");
        composition.quiz_clips.push(QuizClip::from_draft(
            "quiz-ghana".into(),
            "track-quiz".into(),
            8_000_000,
            crate::quiz_video::Draft::default(),
        ));

        assert!(composition_has_content(&composition));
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

#[cfg(test)]
mod rhythm_view_navigation_tests {
    use super::super::egui;
    use super::{STUDIO_VIEWS, select_studio_view, visible_studio_views};
    use crate::app::app_state::{
        AudacityReviewState, AudacityUiState, EditingStudioCompactCompositionPane,
        EditingStudioUiState, EditingStudioView, ScriptUiState,
    };
    use crate::editing_studio::Workspace as StudioWorkspace;

    #[test]
    fn all_studio_destinations_are_available_without_project_content() {
        let workspace = StudioWorkspace::default();
        let editor_ui = EditingStudioUiState::default();

        assert_eq!(visible_studio_views(&workspace, &editor_ui), STUDIO_VIEWS);
        assert!(STUDIO_VIEWS.contains(&EditingStudioView::ReferenceComparison));
        let mut comparison_ui = EditingStudioUiState::default();
        select_studio_view(&mut comparison_ui, EditingStudioView::ReferenceComparison);
        assert!(super::studio_view_uses_merged_toolbar(&workspace, &comparison_ui));
    }

    #[test]
    fn rhythm_is_listed_and_compact_panel_follows_the_selected_view() {
        assert!(STUDIO_VIEWS.contains(&EditingStudioView::Rhythm));

        let mut editor_ui = EditingStudioUiState::default();
        select_studio_view(&mut editor_ui, EditingStudioView::Rhythm);
        assert_eq!(editor_ui.view, EditingStudioView::Rhythm);
        assert_eq!(
            editor_ui.composition_compact_pane,
            EditingStudioCompactCompositionPane::Rhythm,
        );

        select_studio_view(&mut editor_ui, EditingStudioView::MontageVideo);
        assert_eq!(
            editor_ui.composition_compact_pane,
            EditingStudioCompactCompositionPane::Preview,
        );
    }

    #[cfg(windows)]
    fn collect_text_shapes(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::epaint::Shape::Text(text) => {
                out.push((text.galley.text().to_owned(), text.pos));
            }
            egui::epaint::Shape::Vec(shapes) => {
                for child in shapes {
                    collect_text_shapes(child, out);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn studio_content_bounds_respect_symmetric_outer_margins() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let margin = crate::ui_theme::studio_workspace_margin();
        let mut measured = None;

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.inner_margin(margin))
                    .show(ctx, |ui| {
                        let available = ui.available_rect_before_wrap();
                        let width = super::studio_content_width(ui, ctx);
                        let height = super::studio_content_height(ui, ctx);
                        measured = Some((available.left(), width, available.top(), height));
                    });
            },
        );

        let (left, width, top, height) = measured.expect("measured bounds");
        let expected_left = f32::from(margin.left);
        let expected_right_margin = f32::from(margin.right);
        assert_eq!(left, expected_left);
        assert_eq!(width, screen.width() - expected_left - expected_right_margin);
        assert_eq!(top, f32::from(margin.top));
        assert_eq!(
            height,
            screen.height() - f32::from(margin.top) - f32::from(margin.bottom)
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_studio_views_omit_duplicate_top_title_and_free_top_space() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
        let mut audacity = AudacityUiState {
            io: Default::default(),
            loaded_project_id: String::new(),
            project_path: String::new(),
            app_version: "3.7.x".to_owned(),
            project_info: None,
            link_preflight: None,
            link_status: None,
            watch_status: None,
            run_files_result: None,
            capcut_preflight: None,
            selected_track_id: String::new(),
            selected_run_id: String::new(),
            variant_profile: String::new(),
            approved_variant_profile: String::new(),
            audio_approved: false,
            transcription_approved: false,
            review: AudacityReviewState::default(),
            replace_existing: false,
            last_workflow_run_signature: String::new(),
            watch_poll_plan_pending: None,
            next_watch_poll: std::time::Instant::now(),
        };
        let mut scripts = ScriptUiState {
            artifact_io: Default::default(),
            bridge: None,
            catalog: Vec::new(),
            history: Vec::new(),
            stage: 0,
            selected_id: String::new(),
            inputs: Default::default(),
            plan: None,
            plan_pending: false,
            plan_project_id: String::new(),
            run: None,
            pending_approval: None,
            approval_sequence: 0,
            pending_approval_request_id: None,
            write_confirmed: false,
            catalog_requested: false,
            next_status_poll: std::time::Instant::now(),
        };

        for view in STUDIO_VIEWS {
            let ctx = egui::Context::default();
            let mut workspace = StudioWorkspace::default();
            let mut editor_ui = EditingStudioUiState::default();
            editor_ui.studio_views_in_sidebar = true;
            select_studio_view(&mut editor_ui, view);
            let mut sites_workspace = crate::sites::Workspace::default();
            let mut top_after_header = None;

            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin::ZERO))
                        .show(ctx, |ui| {
                            top_after_header = Some(ui.available_rect_before_wrap().top());
                            super::render_editor_workspace(
                                ui,
                                ctx,
                                &mut workspace,
                                &mut editor_ui,
                                &mut sites_workspace,
                                screen,
                                "Projet test",
                                &mut audacity,
                                &mut scripts,
                            );
                        });
                },
            );

            assert_eq!(top_after_header, Some(0.0));
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                collect_text_shapes(&clipped.shape, &mut texts);
            }
            let expected_label = super::studio_view_label(view);
            assert!(
                !texts.iter().any(|(text, _)| text == expected_label),
                "unexpected duplicate view heading {:?} rendered in {:?}",
                expected_label,
                view
            );
            if matches!(
                view,
                EditingStudioView::FrameReview | EditingStudioView::VideoReview
            ) {
                let min_text_y = texts
                    .iter()
                    .map(|(_, pos)| pos.y)
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    min_text_y <= 24.0,
                    "expected {:?} content to start near top without spacer, got min_text_y={}",
                    view,
                    min_text_y
                );
            }
        }
    }
}
