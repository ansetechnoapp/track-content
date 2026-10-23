use super::egui;

pub(super) fn active_project_selector(
    ui: &mut egui::Ui,
    projects: &[crate::storage::ProjectRegistryProjection],
    active_project_id: &str,
    active_project_title: &str,
    force_open: bool,
) -> (Option<crate::storage::ProjectRegistryProjection>, bool) {
    let mut selected_project_id = active_project_id.to_owned();
    let selected_title = projects
        .iter()
        .find(|project| project.project_id == active_project_id && !project.archived)
        .map(|project| project.title.clone())
        .or_else(|| {
            (!active_project_title.is_empty()).then(|| active_project_title.to_owned())
        })
        .unwrap_or_else(|| "Choisir un projet…".to_owned());
    let response = egui::ComboBox::from_id_salt("active-project-selector")
        .selected_text(selected_title)
        .width(270.0)
        .show_ui(ui, |ui| {
            for project in projects.iter().filter(|project| !project.archived) {
                ui.selectable_value(
                    &mut selected_project_id,
                    project.project_id.clone(),
                    &project.title,
                )
                .on_hover_text(&project.project_id);
            }
        });
    let popup_id = response.response.id.with("popup");
    if force_open {
        egui::Popup::open_id(ui.ctx(), popup_id);
    }
    let popup_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    response
        .response
        .on_hover_text("Sélectionner le projet actif dans le registre.");

    let selected_project = (selected_project_id != active_project_id).then(|| {
        projects
            .iter()
            .find(|project| {
                project.project_id == selected_project_id && !project.archived
            })
            .cloned()
    });
    (selected_project.flatten(), popup_open)
}
