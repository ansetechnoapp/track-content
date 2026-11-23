use super::egui;
#[cfg(windows)]
use std::time::{Duration, Instant};

#[cfg(windows)]
pub(super) const PROJECT_PANEL_HOVER_CLOSE_DELAY: Duration = Duration::from_millis(180);

#[cfg(windows)]
const PROJECTS_OPEN_ID: &str = "project-sidebar-projects-open";

#[cfg(windows)]
pub(super) fn projects_list_expanded(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(egui::Id::new(PROJECTS_OPEN_ID)))
        .unwrap_or(true)
}

#[cfg(windows)]
pub(super) fn toggle_projects_list(ctx: &egui::Context) {
    let expanded = !projects_list_expanded(ctx);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(PROJECTS_OPEN_ID), expanded));
    ctx.request_repaint();
}

#[cfg(windows)]
pub(super) struct ProjectPanelInteraction {
    pinned_open: bool,
    hover_suppressed_until_trigger_exit: bool,
    hover_close_at: Option<Instant>,
    trigger_rect: Option<egui::Rect>,
}

#[cfg(windows)]
impl Default for ProjectPanelInteraction {
    fn default() -> Self {
        Self {
            pinned_open: true,
            hover_suppressed_until_trigger_exit: false,
            hover_close_at: None,
            trigger_rect: None,
        }
    }
}

#[cfg(windows)]
impl ProjectPanelInteraction {
    pub(super) fn observe_toggle(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        panel_open: &mut bool,
    ) {
        self.trigger_rect = Some(response.rect);
        if response.clicked() {
            self.toggle_pinned(ctx, panel_open);
        } else if response.hovered()
            && !self.pinned_open
            && !self.hover_suppressed_until_trigger_exit
        {
            self.hover_close_at = None;
            if !*panel_open {
                *panel_open = true;
                ctx.request_repaint();
            }
        }
    }

    /// Bascule épinglée du panneau, partagée avec la capsule de projet de la barre de titre.
    pub(super) fn toggle_pinned(&mut self, ctx: &egui::Context, panel_open: &mut bool) {
        if self.pinned_open {
            self.pinned_open = false;
            self.hover_suppressed_until_trigger_exit = true;
            self.hover_close_at = None;
            *panel_open = false;
        } else {
            self.pinned_open = true;
            self.hover_suppressed_until_trigger_exit = false;
            self.hover_close_at = None;
            *panel_open = true;
        }
        ctx.request_repaint();
    }

    pub(super) fn close_for_compact_layout(&mut self) {
        self.pinned_open = false;
        self.hover_suppressed_until_trigger_exit = true;
        self.hover_close_at = None;
    }

    /// Ouvre le panneau en mode épinglé : sans épinglage, la fermeture par survol
    /// annulerait l'ouverture demandée par une capture diagnostique sans pointeur.
    #[cfg(feature = "gui-diagnostics")]
    pub(super) fn pin_open(&mut self, panel_open: &mut bool) {
        self.pinned_open = true;
        self.hover_suppressed_until_trigger_exit = false;
        self.hover_close_at = None;
        *panel_open = true;
    }

    pub(super) fn update_hover_visibility(
        &mut self,
        ctx: &egui::Context,
        sidebar_rect: Option<egui::Rect>,
        panel_open: &mut bool,
    ) {
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        let over_trigger = pointer.is_some_and(|position| {
            self.trigger_rect
                .is_some_and(|rect| rect.contains(position))
        });
        let over_sidebar = pointer
            .is_some_and(|position| sidebar_rect.is_some_and(|rect| rect.contains(position)));

        if self.hover_suppressed_until_trigger_exit && !over_trigger {
            self.hover_suppressed_until_trigger_exit = false;
        }

        if self.pinned_open || !*panel_open {
            self.hover_close_at = None;
            return;
        }
        if over_trigger || over_sidebar {
            self.hover_close_at = None;
            return;
        }

        let now = Instant::now();
        match self.hover_close_at {
            Some(close_at) if close_at <= now => {
                self.hover_close_at = None;
                *panel_open = false;
                ctx.request_repaint();
            }
            Some(close_at) => {
                ctx.request_repaint_after(close_at.saturating_duration_since(now));
            }
            None => {
                self.hover_close_at = Some(now + PROJECT_PANEL_HOVER_CLOSE_DELAY);
                ctx.request_repaint_after(PROJECT_PANEL_HOVER_CLOSE_DELAY);
            }
        }
    }
}

#[cfg(windows)]
pub(super) enum ProjectSidebarRequest {
    /// Ouvre le dossier actif dans l’onglet du Dock partagé sans quitter le Studio.
    OpenDossierTab,
    /// Monte un montage vide dans le projet actif, puis l'écran du Studio.
    NewBlankComposition,
    /// Ouvre le tiroir Bibliothèque existant dans le Studio.
    OpenLibrary,
    /// Ouvre l'onglet Scripts agents existant.
    OpenAgentScripts,
    /// Sélectionne une vue du Studio ; la coque y navigue si l'utilisateur en est sorti.
    StudioViewSelected(super::app_state::EditingStudioView),
}

#[cfg(windows)]
pub(super) struct ProjectSidebarOutput {
    pub(super) selected_project: Option<crate::storage::ProjectRegistryProjection>,
    pub(super) rect: Option<egui::Rect>,
    pub(super) request: Option<ProjectSidebarRequest>,
}

#[cfg(windows)]
pub(super) fn project_panel_toggle_button(
    ui: &mut egui::Ui,
    panel_open: bool,
    studio_sidebar: bool,
) -> egui::Response {
    let (icon, tooltip) = if panel_open {
        (
            crate::shell_icons::Icon::CollapseSidebar,
            if studio_sidebar {
                "Masquer la liste Projets"
            } else {
                "Masquer le panneau Projets"
            },
        )
    } else {
        (
            crate::shell_icons::Icon::ExpandSidebar,
            if studio_sidebar {
                "Afficher la liste Projets"
            } else {
                "Afficher le panneau Projets"
            },
        )
    };
    let response = crate::shell_icons::icon_button(
        ui,
        icon,
        panel_open,
        true,
        tooltip,
        egui::vec2(32.0, 30.0),
        None,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    response
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
pub(super) fn active_project_sidebar(
    ctx: &egui::Context,
    panel_open: bool,
    sidebar_width: f32,
    studio_sidebar: bool,
    projects: &[crate::storage::ProjectRegistryProjection],
    active_project_id: &str,
    search_query: &mut String,
    workspace: &crate::editing_studio::Workspace,
    editor_ui: &super::app_state::EditingStudioUiState,
    draw_global_workspace_selector: impl FnOnce(&mut egui::Ui),
) -> ProjectSidebarOutput {
    if !panel_open {
        return ProjectSidebarOutput {
            selected_project: None,
            rect: None,
            request: None,
        };
    }

    use crate::app::studio_shell_theme as tokens;
    use crate::shell_icons::Icon;

    let normalized_query = search_query.trim().to_lowercase();
    let matching_projects = projects
        .iter()
        .filter(|project| {
            !project.archived
                && (normalized_query.is_empty()
                    || project.folder_id.to_lowercase().contains(&normalized_query)
                    || project.title.to_lowercase().contains(&normalized_query))
        })
        .collect::<Vec<_>>();
    let result_count = matching_projects.len();
    let count_label = if normalized_query.is_empty() {
        format!(
            "{result_count} projet{}",
            if result_count == 1 { "" } else { "s" }
        )
    } else {
        format!(
            "{result_count} résultat{}",
            if result_count == 1 { "" } else { "s" }
        )
    };
    let mut selected_project_id = active_project_id.to_owned();
    let mut request = None;

    let search_open_id = egui::Id::new("project-sidebar-search-open");
    let projects_open_id = egui::Id::new(PROJECTS_OPEN_ID);
    let mut search_open = ctx
        .data(|data| data.get_temp::<bool>(search_open_id))
        .unwrap_or(false);
    let mut projects_expanded = ctx
        .data(|data| data.get_temp::<bool>(projects_open_id))
        .unwrap_or(true);
    let mut search_needs_focus = false;
    let mut search_has_focus = false;

    let render_status = workspace
        .composition_render
        .status_for_project(&workspace.project_id);
    let render_busy_elsewhere = workspace
        .composition_render
        .running_for_other_project(&workspace.project_id);

    let panel_response = egui::SidePanel::left("active-project-sidebar")
        .exact_width(sidebar_width)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(tokens::SIDEBAR_BG)
                .stroke(egui::Stroke::new(1.0, tokens::SEPARATOR))
                .inner_margin(egui::Margin::symmetric(10, 10)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);

            // ── En-tête : sélecteur, messages du Studio et recherche ────────────
            let header_row_width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(header_row_width, if studio_sidebar { 56.0 } else { 28.0 }),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    if studio_sidebar {
                        draw_global_workspace_selector(ui);
                        ui.add_space(2.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(header_row_width, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                project_sidebar_header_actions_ui(
                                    ui,
                                    ctx,
                                    &mut search_open,
                                    &mut search_needs_focus,
                                    search_query,
                                    workspace,
                                    render_status.is_some(),
                                    render_status.is_some_and(|status| status.error.is_some()),
                                    render_busy_elsewhere,
                                );
                            },
                        );
                    } else {
                        ui.allocate_ui_with_layout(
                            egui::vec2(header_row_width, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                draw_global_workspace_selector(ui);
                                project_sidebar_header_actions_ui(
                                    ui,
                                    ctx,
                                    &mut search_open,
                                    &mut search_needs_focus,
                                    search_query,
                                    workspace,
                                    render_status.is_some(),
                                    render_status.is_some_and(|status| status.error.is_some()),
                                    render_busy_elsewhere,
                                );
                            },
                        );
                    }
                },
            );

            let search_id = ui.make_persistent_id("active-project-sidebar-search");
            if search_open {
                ui.add_space(6.0);
                let search_width = ui.available_width();
                let search_frame = egui::Frame::new()
                    .fill(tokens::ROW_HOVER_BG)
                    .stroke(egui::Stroke::new(1.0, tokens::SEPARATOR))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 0))
                    .show(ui, |ui| {
                        ui.set_min_size(egui::vec2((search_width - 16.0).max(0.0), 28.0));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let icon_rect = ui
                                .allocate_exact_size(egui::vec2(15.0, 16.0), egui::Sense::hover())
                                .0;
                            crate::shell_icons::paint(
                                ui.painter(),
                                icon_rect,
                                Icon::Search,
                                tokens::TEXT_MUTED,
                            );
                            ui.add_sized(
                                egui::vec2(ui.available_width(), 28.0),
                                egui::TextEdit::singleline(search_query)
                                    .id(search_id)
                                    .hint_text("Rechercher par numéro ou titre…")
                                    .frame(false)
                                    .margin(egui::Margin::ZERO)
                                    .vertical_align(egui::Align::Center),
                            )
                        })
                        .inner
                    });
                if search_needs_focus {
                    search_frame.inner.request_focus();
                }
                search_has_focus = search_frame.inner.has_focus();
                if search_frame.inner.has_focus() {
                    ui.painter().rect_stroke(
                        search_frame.response.rect,
                        egui::CornerRadius::same(6),
                        egui::Stroke::new(1.0, tokens::ACCENT),
                        egui::StrokeKind::Inside,
                    );
                }
            }

            // ── Vues du Studio ──────────────────────────────────────────────
            if !studio_sidebar {
                draw_project_creation_button(ui, workspace, &mut request);
            }
            ui.add_space(8.0);
            if let Some(view) =
                super::editing_studio_editor_ui::studio_views_sidebar_ui(ui, workspace, editor_ui)
            {
                request = Some(ProjectSidebarRequest::StudioViewSelected(view));
            }
            if studio_sidebar {
                draw_project_creation_button(ui, workspace, &mut request);
            }

            // ── Arborescence des projets ────────────────────────────────────
            ui.add_space(12.0);
            let (projects_header_rect, projects_header_response) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click());
            crate::shell_icons::paint(
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(
                        projects_header_rect.left() + 6.0,
                        projects_header_rect.center().y,
                    ),
                    egui::vec2(12.0, 12.0),
                ),
                if projects_expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                if projects_expanded {
                    tokens::TEXT_PRIMARY
                } else {
                    tokens::TEXT_MUTED
                },
            );
            ui.painter().text(
                egui::pos2(
                    projects_header_rect.left() + 16.0,
                    projects_header_rect.center().y,
                ),
                egui::Align2::LEFT_CENTER,
                "Projets",
                super::editing_studio_theme::bold_font(ctx, 12.5),
                if projects_expanded {
                    tokens::TEXT_PRIMARY
                } else {
                    tokens::TEXT_SECONDARY
                },
            );
            ui.painter().text(
                egui::pos2(
                    projects_header_rect.right(),
                    projects_header_rect.center().y,
                ),
                egui::Align2::RIGHT_CENTER,
                count_label,
                super::editing_studio_theme::ui_font(ctx, 10.0),
                tokens::TEXT_MUTED,
            );
            if projects_header_response.clicked() {
                projects_expanded = !projects_expanded;
                ctx.request_repaint();
            }
            projects_header_response.on_hover_text(if projects_expanded {
                "Masquer la liste des projets"
            } else {
                "Afficher la liste des projets"
            });

            if projects_expanded {
                ui.add_space(2.0);
                let reserved_height = if studio_sidebar { 72.0 } else { 0.0 };
                let projects_max_height = (ui.available_height() - reserved_height).max(0.0);
                egui::ScrollArea::vertical()
                    .id_salt("active-project-sidebar-results")
                    .max_height(projects_max_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for project in &matching_projects {
                            let is_active = selected_project_id == project.project_id;
                            let row_label = format!("{} {}", project.folder_id, project.title);
                            let response = tokens::sidebar_row_ui_with_fill(
                                ui,
                                Some(Icon::Projects),
                                &row_label,
                                is_active,
                                tokens::PROJECT_ROW_HEIGHT,
                                tokens::PROJECT_ROW_BG,
                                tokens::PROJECT_ROW_STROKE,
                            )
                            .on_hover_text(format!("{}\n{}", project.title, project.project_id));
                            if response.clicked() {
                                selected_project_id = project.project_id.clone();
                            }
                        }

                        if matching_projects.is_empty() {
                            ui.label(
                                egui::RichText::new("Aucun projet trouvé")
                                    .size(11.5)
                                    .color(tokens::TEXT_MUTED),
                            );
                        }
                    });
            }

            if studio_sidebar {
                ui.add_space(8.0);
                if crate::app::studio_shell_theme::sidebar_row_ui(
                    ui,
                    Some(Icon::Bookmark),
                    "Bibliothèque",
                    editor_ui.library_drawer_open,
                    crate::app::studio_shell_theme::VIEW_ROW_HEIGHT,
                )
                .clicked()
                {
                    request = Some(ProjectSidebarRequest::OpenLibrary);
                }
                if crate::app::studio_shell_theme::sidebar_row_ui(
                    ui,
                    Some(Icon::TextLines),
                    "Scripts agents",
                    false,
                    crate::app::studio_shell_theme::VIEW_ROW_HEIGHT,
                )
                .clicked()
                {
                    request = Some(ProjectSidebarRequest::OpenAgentScripts);
                }
            }

            if search_has_focus
                && !normalized_query.is_empty()
                && ui.input(|input| input.key_pressed(egui::Key::Enter))
            {
                if let Some(project) = matching_projects.first() {
                    selected_project_id = project.project_id.clone();
                    search_query.clear();
                }
            }
        });
    ctx.data_mut(|data| data.insert_temp(search_open_id, search_open));
    ctx.data_mut(|data| data.insert_temp(projects_open_id, projects_expanded));
    let panel_rect = panel_response.response.rect;

    if selected_project_id == active_project_id {
        return ProjectSidebarOutput {
            selected_project: None,
            rect: Some(panel_rect),
            request,
        };
    }
    search_query.clear();
    let selected_project = projects
        .iter()
        .find(|project| project.project_id == selected_project_id && !project.archived)
        .cloned();
    ProjectSidebarOutput {
        selected_project,
        rect: Some(panel_rect),
        request,
    }
}

#[cfg(windows)]
fn draw_project_creation_button(
    ui: &mut egui::Ui,
    workspace: &crate::editing_studio::Workspace,
    request: &mut Option<ProjectSidebarRequest>,
) {
    use crate::app::studio_shell_theme as tokens;
    use crate::shell_icons::Icon;

    ui.add_space(8.0);
    let create_button = tokens::sidebar_button_ui(
        ui,
        Icon::Plus,
        Some("Nouveau projet / montage"),
        egui::vec2(ui.available_width(), tokens::PRIMARY_BUTTON_HEIGHT),
    );
    let has_active_project = !workspace.project_id.trim().is_empty();
    egui::Popup::menu(&create_button)
        .align(egui::RectAlign::TOP_START)
        .width(252.0)
        .style(sidebar_popup_style)
        .frame(sidebar_popup_frame())
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let blank_label = if has_active_project {
                "Crée un montage vide dans le projet actif."
            } else {
                "Sélectionne d’abord un projet actif."
            };
            if ui
                .add_enabled(
                    has_active_project,
                    egui::Button::new("Nouveau montage vide"),
                )
                .on_hover_text(blank_label)
                .clicked()
            {
                *request = Some(ProjectSidebarRequest::NewBlankComposition);
            }
            if ui
                .button("Dossier & Prompts")
                .on_hover_text("Ouvre le brief, le plan, les prompts et le script du projet actif.")
                .clicked()
            {
                *request = Some(ProjectSidebarRequest::OpenDossierTab);
            }
        });
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
fn project_sidebar_header_actions_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    search_open: &mut bool,
    search_needs_focus: &mut bool,
    search_query: &mut String,
    workspace: &crate::editing_studio::Workspace,
    render_active: bool,
    render_error: bool,
    render_busy_elsewhere: bool,
) {
    use crate::app::studio_shell_theme as tokens;
    use crate::shell_icons::Icon;

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let loupe = tokens::sidebar_button_ui(ui, Icon::Search, None, egui::vec2(26.0, 26.0));
        let loupe_rect = loupe.rect;
        let loupe_clicked = loupe.clicked();
        let bell = tokens::sidebar_button_ui(ui, Icon::Bell, None, egui::vec2(26.0, 26.0));
        if render_active || render_busy_elsewhere {
            let badge = if render_error {
                super::editing_studio_theme::ERROR
            } else {
                tokens::ACCENT
            };
            ui.painter().circle_filled(
                egui::pos2(bell.rect.right() - 4.0, bell.rect.top() + 5.0),
                3.0,
                badge,
            );
        }
        if loupe_clicked {
            *search_open = !*search_open;
            *search_needs_focus = *search_open;
            if !*search_open {
                search_query.clear();
            }
            ctx.request_repaint();
        }
        if *search_open {
            ui.painter().rect_stroke(
                loupe_rect,
                tokens::CAPSULE_RADIUS,
                egui::Stroke::new(1.0, tokens::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        loupe.on_hover_text("Rechercher un projet");
        egui::Popup::menu(&bell)
            .align(egui::RectAlign::TOP_START)
            .width(300.0)
            .style(sidebar_popup_style)
            .frame(sidebar_popup_frame())
            .show(|ui| {
                super::studio_message_center::composition_render_messages_ui(ui, workspace);
            });
        bell.on_hover_text("Messages du Studio");
    });
}

/// Habillage des popups du panneau latéral, aligné sur les menus du Studio.
#[cfg(windows)]
fn sidebar_popup_style(style: &mut egui::Style) {
    use crate::app::studio_shell_theme as tokens;
    style.visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0, super::editing_studio_theme::TEXT);
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, tokens::TEXT_SECONDARY);
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, tokens::SEPARATOR);
    style.visuals.widgets.hovered.bg_fill = super::editing_studio_theme::HOVER;
    style.visuals.widgets.hovered.fg_stroke =
        egui::Stroke::new(1.0, super::editing_studio_theme::TEXT);
    style.visuals.widgets.active.bg_fill = super::editing_studio_theme::ACTIVE;
    style.visuals.widgets.active.fg_stroke =
        egui::Stroke::new(1.0, super::editing_studio_theme::TEXT);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.interact_size.y = 26.0;
}

#[cfg(windows)]
fn sidebar_popup_frame() -> egui::Frame {
    use crate::app::studio_shell_theme as tokens;
    egui::Frame::new()
        .fill(tokens::ACTIVE_CAPSULE_BG)
        .stroke(egui::Stroke::new(1.0, tokens::ACTIVE_CAPSULE_STROKE))
        .corner_radius(tokens::CAPSULE_RADIUS)
        .inner_margin(egui::Margin::same(6))
}

#[cfg(not(windows))]
pub(super) fn active_project_selector(
    ui: &mut egui::Ui,
    projects: &[crate::storage::ProjectRegistryProjection],
    active_project_id: &str,
    active_project_title: &str,
    search_query: &mut String,
    popup_was_open: bool,
    force_open: bool,
) -> (Option<crate::storage::ProjectRegistryProjection>, bool) {
    let mut selected_project_id = active_project_id.to_owned();
    let selected_title = projects
        .iter()
        .find(|project| project.project_id == active_project_id && !project.archived)
        .map(|project| project.title.clone())
        .or_else(|| (!active_project_title.is_empty()).then(|| active_project_title.to_owned()))
        .unwrap_or_else(|| "Choisir un projet…".to_owned());

    let normalized_query = search_query.trim().to_lowercase();
    let matching_projects = projects
        .iter()
        .filter(|project| {
            !project.archived
                && (normalized_query.is_empty()
                    || project.folder_id.to_lowercase().contains(&normalized_query)
                    || project.title.to_lowercase().contains(&normalized_query))
        })
        .collect::<Vec<_>>();
    let result_count = matching_projects.len();
    let count_label = if normalized_query.is_empty() {
        format!(
            "{result_count} projet{}",
            if result_count == 1 { "" } else { "s" }
        )
    } else {
        format!(
            "{result_count} résultat{}",
            if result_count == 1 { "" } else { "s" }
        )
    };
    let mut keyboard_selection = None;
    let search_id = ui.make_persistent_id("active-project-search");

    let response = egui::ComboBox::from_id_salt("active-project-selector")
        .selected_text(selected_title)
        .width(270.0)
        .height(320.0)
        .show_ui(ui, |ui| {
            ui.set_min_width(460.0);
            let search_response = ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(search_query)
                    .id(search_id)
                    .hint_text("Rechercher par numéro ou titre…"),
            );
            if !popup_was_open {
                search_response.request_focus();
            }

            ui.add_space(4.0);
            ui.small(count_label);
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("active-project-results")
                .max_height(185.0)
                .min_scrolled_height(185.0)
                .show(ui, |ui| {
                    for project in &matching_projects {
                        let row_label = format!("{}   {}", project.folder_id, project.title);
                        let row_response = ui
                            .selectable_value(
                                &mut selected_project_id,
                                project.project_id.clone(),
                                row_label,
                            )
                            .on_hover_text(&project.project_id);
                        if !popup_was_open
                            && normalized_query.is_empty()
                            && project.project_id == active_project_id
                        {
                            row_response.scroll_to_me(Some(egui::Align::Center));
                        }
                    }

                    if matching_projects.is_empty() {
                        ui.label("Aucun projet trouvé");
                    }
                });

            if search_response.has_focus()
                && !normalized_query.is_empty()
                && ui.input(|input| input.key_pressed(egui::Key::Enter))
            {
                keyboard_selection = matching_projects
                    .first()
                    .map(|project| project.project_id.clone());
            }

            search_response
        });

    let popup_id = response.response.id.with("popup");
    if force_open {
        egui::Popup::open_id(ui.ctx(), popup_id);
        ui.ctx()
            .memory_mut(|memory| memory.request_focus(search_id));
    }
    if let Some(project_id) = keyboard_selection {
        selected_project_id = project_id;
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    let popup_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if !popup_open {
        search_query.clear();
        ui.ctx()
            .memory_mut(|memory| memory.surrender_focus(search_id));
    }
    response
        .response
        .on_hover_text("Sélectionner le projet actif dans le registre.");

    let selected_project = (selected_project_id != active_project_id).then(|| {
        projects
            .iter()
            .find(|project| project.project_id == selected_project_id && !project.archived)
            .cloned()
    });
    (selected_project.flatten(), popup_open)
}
