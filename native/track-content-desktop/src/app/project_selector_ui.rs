use super::egui;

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
