use super::egui;

#[cfg(windows)]
pub(super) fn project_panel_toggle_button(ui: &mut egui::Ui, panel_open: bool) -> bool {
    let (icon, tooltip) = if panel_open {
        (
            crate::shell_icons::Icon::CollapseSidebar,
            "Masquer le panneau Projets",
        )
    } else {
        (
            crate::shell_icons::Icon::ExpandSidebar,
            "Afficher le panneau Projets",
        )
    };
    crate::shell_icons::icon_button(
        ui,
        icon,
        panel_open,
        true,
        tooltip,
        egui::vec2(32.0, 30.0),
        None,
    )
    .clicked()
}

#[cfg(windows)]
pub(super) fn active_project_sidebar(
    ctx: &egui::Context,
    panel_open: bool,
    projects: &[crate::storage::ProjectRegistryProjection],
    active_project_id: &str,
    active_project_title: &str,
    search_query: &mut String,
    draw_global_workspace_selector: impl FnOnce(&mut egui::Ui),
) -> Option<crate::storage::ProjectRegistryProjection> {
    if !panel_open {
        return None;
    }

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

    egui::SidePanel::left("active-project-sidebar")
        .exact_width(crate::layout::PROJECT_SIDEBAR_WIDTH)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(ctx.style().visuals.panel_fill)
                .stroke(ctx.style().visuals.widgets.noninteractive.bg_stroke)
                .inner_margin(egui::Margin::symmetric(12, 10)),
        )
        .show(ctx, |ui| {
            draw_global_workspace_selector(ui);
            ui.add_space(8.0);

            let accent = ui.visuals().hyperlink_color;
            let muted_text = ui.visuals().widgets.noninteractive.fg_stroke.color;
            let primary_text = ui.visuals().widgets.inactive.fg_stroke.color;
            let active_project_title = if active_project_title.trim().is_empty() {
                "Aucun projet actif"
            } else {
                active_project_title
            };
            let header_width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(header_width, 22.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new("PROJETS")
                            .size(13.0)
                            .strong()
                            .color(primary_text),
                    );
                    let count_width = ui
                        .painter()
                        .layout_no_wrap(
                            count_label.clone(),
                            egui::FontId::proportional(10.0),
                            muted_text,
                        )
                        .size()
                        .x
                        + 16.0;
                    ui.add_space((ui.available_width() - count_width).max(0.0));
                    egui::Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&count_label)
                                    .size(10.0)
                                    .color(muted_text),
                            );
                        });
                },
            );

            let search_id = ui.make_persistent_id("active-project-sidebar-search");
            ui.add_space(8.0);
            let search_width = ui.available_width();
            let search_frame = egui::Frame::new()
                .fill(ui.visuals().widgets.inactive.bg_fill)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(egui::CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_min_size(egui::vec2((search_width - 16.0).max(0.0), 34.0));
                    ui.horizontal(|ui| {
                        let icon_rect = ui
                            .allocate_exact_size(egui::vec2(15.0, 16.0), egui::Sense::hover())
                            .0;
                        let icon_center = icon_rect.center() - egui::vec2(1.5, 1.0);
                        let icon_stroke = egui::Stroke::new(1.35, muted_text);
                        ui.painter().circle_stroke(icon_center, 4.6, icon_stroke);
                        ui.painter().line_segment(
                            [
                                icon_center + egui::vec2(3.4, 3.4),
                                icon_center + egui::vec2(6.5, 6.5),
                            ],
                            icon_stroke,
                        );
                        ui.add_sized(
                            egui::vec2(ui.available_width(), 34.0),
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
            if search_frame.inner.has_focus() {
                ui.painter().rect_stroke(
                    search_frame.response.rect,
                    egui::CornerRadius::same(7),
                    ui.visuals().selection.stroke,
                    egui::StrokeKind::Inside,
                );
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("PROJET ACTIF")
                    .size(10.0)
                    .strong()
                    .color(muted_text),
            );
            ui.add_space(1.0);
            ui.label(
                egui::RichText::new(active_project_title)
                    .size(12.5)
                    .strong()
                    .color(primary_text),
            )
            .on_hover_text(active_project_title);
            ui.add_space(5.0);
            let (divider_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().hline(
                divider_rect.x_range(),
                divider_rect.center().y,
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            ui.add_space(5.0);

            egui::ScrollArea::vertical()
                .id_salt("active-project-sidebar-results")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for project in &matching_projects {
                        let is_active = selected_project_id == project.project_id;
                        let row_width = ui.available_width();
                        let mut label = egui::text::LayoutJob::default();
                        label.halign = egui::Align::Min;
                        label.wrap.max_width = (row_width - 20.0).max(1.0);
                        label.append(
                            &project.folder_id,
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(10.0, egui::FontFamily::Monospace),
                                color: muted_text,
                                ..Default::default()
                            },
                        );
                        label.append("\n", 0.0, egui::TextFormat::default());
                        label.append(
                            &project.title,
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::proportional(12.5),
                                color: primary_text,
                                ..Default::default()
                            },
                        );
                        let row_fill = if is_active {
                            ui.visuals().selection.bg_fill
                        } else {
                            ui.visuals().widgets.inactive.bg_fill
                        };
                        let row_stroke = if is_active {
                            ui.visuals().selection.stroke
                        } else {
                            ui.visuals().widgets.noninteractive.bg_stroke
                        };
                        let response = ui
                            .scope(|ui| {
                                ui.spacing_mut().button_padding = egui::vec2(8.0, 1.0);
                                ui.add(
                                    egui::Button::selectable(
                                        is_active,
                                        egui::WidgetText::from(label),
                                    )
                                    .wrap()
                                    .frame(true)
                                    .frame_when_inactive(true)
                                    .fill(row_fill)
                                    .stroke(row_stroke)
                                    .min_size(egui::vec2(row_width, 40.0))
                                    .corner_radius(egui::CornerRadius::same(6)),
                                )
                            })
                            .inner
                            .on_hover_text(format!("{}\n{}", project.title, project.project_id));
                        if response.hovered() || response.has_focus() {
                            let focus_stroke = if response.has_focus() || is_active {
                                ui.visuals().selection.stroke
                            } else {
                                ui.visuals().widgets.hovered.bg_stroke
                            };
                            ui.painter().rect_stroke(
                                response.rect.shrink(0.5),
                                egui::CornerRadius::same(6),
                                focus_stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        if is_active {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_max(
                                    response.rect.left_top(),
                                    egui::pos2(response.rect.left() + 3.0, response.rect.bottom()),
                                ),
                                egui::CornerRadius::same(2),
                                accent,
                            );
                        }
                        if response.clicked() {
                            selected_project_id = project.project_id.clone();
                        }
                        ui.add_space(1.0);
                    }

                    if matching_projects.is_empty() {
                        ui.label("Aucun projet trouvé");
                    }
                });

            if search_frame.inner.has_focus()
                && !normalized_query.is_empty()
                && ui.input(|input| input.key_pressed(egui::Key::Enter))
            {
                if let Some(project) = matching_projects.first() {
                    selected_project_id = project.project_id.clone();
                    search_query.clear();
                }
            }
        });

    if selected_project_id == active_project_id {
        return None;
    }
    search_query.clear();
    projects
        .iter()
        .find(|project| project.project_id == selected_project_id && !project.archived)
        .cloned()
}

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
