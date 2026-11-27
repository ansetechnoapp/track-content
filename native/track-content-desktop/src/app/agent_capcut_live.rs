//! Live control of the CapCut caption panel, limited to read-only preflight and
//! native timeline import. Writing into the external CapCut draft stays a human
//! decision in the Desktop UI.
use super::{Screen, TrackContentApp, WorkspaceTab};
use crate::agent_runtime::contract::StudioCapcutOperation;
use eframe::egui;

fn capcut_link_ready(
    state: &super::editing_studio_capcut_ui::CapcutCaptionUiState,
    active_project_id: &str,
    composition_project_id: &str,
) -> bool {
    state
        .linked_draft_id
        .as_deref()
        .is_some_and(|draft_id| !draft_id.trim().is_empty())
        && state.active_project_id == active_project_id
        && state.linked_capcut_title.as_deref() == Some(state.active_project_title.as_str())
        && composition_project_id == state.active_project_id
}

pub(super) fn apply(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
    project_id: &str,
    operation: &StudioCapcutOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    app.sync_capcut_caption_panel();
    let active_project_id = app.shell.project_id.clone();
    let composition_project_id = app.workspaces.editing_studio.composition.project_id.clone();
    let linked = capcut_link_ready(
        &app.workspaces.editing_studio_ui.capcut_caption,
        &active_project_id,
        &composition_project_id,
    );
    if !linked {
        return Err(
            "Action bloquée : relie d’abord le brouillon CapCut exact au projet actif et garde les titres identiques."
                .into(),
        );
    }
    match operation {
        StudioCapcutOperation::RunPreflight {} => {
            if app.capcut_caption_has_active_run() {
                return Err("Une action CapCut est déjà en cours pour ce projet.".into());
            }
            app.workspaces
                .editing_studio_ui
                .capcut_caption
                .agent_preflight_queued = true;
            app.request_capcut_caption_plan(false, false);
            if let Some(error) = app
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .result_error
                .clone()
            {
                app.workspaces
                    .editing_studio_ui
                    .capcut_caption
                    .agent_preflight_queued = false;
                return Err(error);
            }
        }
        StudioCapcutOperation::ImportCaptions {} => {
            if !app.capcut_caption_preflight_is_ready() {
                return Err(
                    "Import bloqué : relance un précontrôle prêt pour le brouillon CapCut lié."
                        .into(),
                );
            }
            if !app.capcut_caption_composition_ready() {
                return Err(
                    "Import bloqué : le montage actif n’est pas prêt à recevoir les légendes."
                        .into(),
                );
            }
            app.import_capcut_caption_receipt(ctx);
            if let Some(error) = app
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .result_error
                .clone()
            {
                return Err(error);
            }
        }
        StudioCapcutOperation::RetryConversion {} => {
            if app
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .retry_context
                .is_none()
            {
                return Err("Aucun résultat de conversion en attente d’une nouvelle lecture.".into());
            }
            app.retry_caption_conversion_result(ctx);
        }
        StudioCapcutOperation::SetTransitionWorkspace { open } => {
            app.workspaces
                .editing_studio_ui
                .capcut_caption
                .transition_workspace_open = *open;
        }
    }
    app.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::capcut_link_ready;
    use crate::app::editing_studio_capcut_ui::CapcutCaptionUiState;

    #[test]
    fn preflight_requires_an_exact_linked_draft_with_matching_titles() {
        let mut state = CapcutCaptionUiState::default();
        state.active_project_id = "project-a".into();
        state.active_project_title = "Projet A".into();

        assert!(!capcut_link_ready(&state, "project-a", "project-a"));

        state.linked_draft_id = Some("draft-1".into());
        assert!(!capcut_link_ready(&state, "project-a", "project-a"));

        state.linked_capcut_title = Some("Projet A".into());
        assert!(capcut_link_ready(&state, "project-a", "project-a"));
        assert!(!capcut_link_ready(&state, "project-a", "project-b"));
        assert!(!capcut_link_ready(&state, "project-b", "project-a"));

        state.linked_draft_id = Some("   ".into());
        assert!(!capcut_link_ready(&state, "project-a", "project-a"));
    }
}
