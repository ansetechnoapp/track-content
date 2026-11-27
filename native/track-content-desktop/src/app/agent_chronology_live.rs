use super::{TrackContentApp, WorkspaceTab, app_state::EditingStudioView};
use crate::agent_runtime::contract::StudioChronologyOperation;
use crate::editing_studio::CompositionEditorState;

pub(super) fn apply(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioChronologyOperation,
) -> Result<String, String> {
    app.ensure_agent_studio_project(project_id)?;
    let outcome = {
        let editor = &mut app.workspaces.editing_studio.composition;
        if editor.loading {
            return Err("Attends la fin du chargement des chronologies.".into());
        }
        editor.error = None;
        match operation {
            StudioChronologyOperation::Select { composition_id } => {
                if !editor.select_composition(composition_id) {
                    return Err(take_editor_error(
                        editor,
                        "Impossible de sélectionner cette chronologie.",
                    ));
                }
                "Chronologie sélectionnée.".to_string()
            }
            StudioChronologyOperation::Create {} => {
                if let Some(new_id) = editor.create_new_chronology() {
                    if let Some(error) = editor.error.take() {
                        return Err(error);
                    }
                    with_pending_persistence(
                        format!("Chronologie {new_id} créée."),
                        editor.dirty || editor.saving,
                    )
                } else if editor.chronology_creation_pending() {
                    if let Some(error) = editor.error.take() {
                        return Err(error);
                    }
                    return Err(
                        "Sauvegarde de Chronologie 01 lancée ; réessaie la création juste après l’enregistrement.".into(),
                    );
                } else {
                    return Err(take_editor_error(
                        editor,
                        "Impossible de créer la chronologie.",
                    ));
                }
            }
            StudioChronologyOperation::Rename {
                composition_id,
                name,
            } => {
                let persistence_pending = editor.active.as_ref().is_some_and(|active| {
                    active.composition_id == composition_id.as_str()
                }) || editor.compositions.iter().any(|composition| {
                    composition.composition_id == composition_id.as_str() && composition.revision > 0
                });
                let renamed = editor.rename_chronology(composition_id, name)?;
                if let Some(error) = editor.error.take() {
                    return Err(error);
                }
                with_pending_persistence(
                    format!("Chronologie renommée en « {renamed} »."),
                    persistence_pending,
                )
            }
            StudioChronologyOperation::Duplicate { composition_id } => {
                let Some(new_id) = editor.duplicate_chronology(composition_id) else {
                    return Err(take_editor_error(
                        editor,
                        "Impossible de dupliquer cette chronologie.",
                    ));
                };
                if let Some(error) = editor.error.take() {
                    return Err(error);
                }
                with_pending_persistence(
                    format!("Chronologie dupliquée ({new_id})."),
                    editor.dirty || editor.saving,
                )
            }
            StudioChronologyOperation::SetPrimary { composition_id } => {
                let reorder_pending = editor
                    .compositions
                    .first()
                    .is_some_and(|first| first.composition_id != composition_id.as_str());
                if !editor.set_primary_chronology(composition_id) {
                    return Err(take_editor_error(
                        editor,
                        "Impossible d’épingler cette chronologie.",
                    ));
                }
                with_pending_persistence(
                    "Chronologie épinglée comme principale.".to_string(),
                    reorder_pending,
                )
            }
            StudioChronologyOperation::Delete {
                composition_id,
                expected_revision,
            } => {
                let delete_pending = editor
                    .compositions
                    .iter()
                    .any(|composition| {
                        composition.composition_id == composition_id.as_str()
                            && composition.revision > 0
                    });
                if !editor.delete_chronology_checked(composition_id, *expected_revision) {
                    return Err(take_editor_error(
                        editor,
                        "Impossible de supprimer cette chronologie.",
                    ));
                }
                if delete_pending {
                    "Chronologie supprimée ; suppression en cours.".to_string()
                } else {
                    "Chronologie supprimée.".to_string()
                }
            }
        }
    };
    if !app
        .workspaces
        .editing_studio_ui
        .view
        .uses_composition_player()
    {
        app.workspaces.editing_studio_ui.view = EditingStudioView::Timeline;
    }
    app.workspaces.editing_studio_ui.design_board_open = false;
    app.open_or_focus_tab(WorkspaceTab::for_screen(super::Screen::EditingStudio));
    app.shell.notice = Some(outcome.clone());
    Ok(outcome)
}

fn with_pending_persistence(message: String, pending: bool) -> String {
    if pending {
        format!("{message} Enregistrement en cours.")
    } else {
        message
    }
}

fn take_editor_error(editor: &mut CompositionEditorState, fallback: &str) -> String {
    editor
        .error
        .take()
        .filter(|error| !error.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

#[cfg(test)]
mod tests {
    use super::apply;
    use crate::agent_runtime::contract::StudioChronologyOperation;
    use crate::app::TrackContentApp;
    use crate::editing_studio::Composition;

    fn app_with_chronologies() -> TrackContentApp {
        let mut app = TrackContentApp::new();
        app.shell.project_id = "project-a".into();
        app.workspaces.editing_studio.project_id = "project-a".into();
        let editor = &mut app.workspaces.editing_studio.composition;
        editor.project_id = "project-a".into();
        let mut first = Composition::blank("project-a", "Chronologie 01");
        first.revision = 0;
        let mut second = Composition::blank("project-a", "Chronologie 02");
        second.revision = 0;
        editor.compositions = vec![first.clone(), second];
        editor.active = Some(first);
        editor.saving = true;
        app
    }

    #[test]
    fn rename_chronology_handles_active_inactive_invalid_and_read_only_states() {
        let mut app = app_with_chronologies();
        let editor = &mut app.workspaces.editing_studio.composition;
        let first_id = editor.active.as_ref().unwrap().composition_id.clone();
        let second_id = editor.compositions[1].composition_id.clone();

        assert_eq!(
            editor.rename_chronology(&first_id, "  Actif  ").unwrap(),
            "Actif"
        );
        assert_eq!(editor.active.as_ref().unwrap().name, "Actif");
        editor.rename_chronology(&second_id, "Inactive").unwrap();
        assert_eq!(editor.compositions[1].name, "Inactive");
        assert!(editor.rename_chronology(&first_id, "   ").is_err());
        assert!(editor.rename_chronology(&first_id, &"x".repeat(81)).is_err());
        assert!(editor.rename_chronology("missing", "Nom").is_err());

        editor.proposal_preview_read_only = true;
        assert!(editor.rename_chronology(&first_id, "Refusé").is_err());
        assert_eq!(editor.active.as_ref().unwrap().name, "Actif");
    }

    #[test]
    fn chronology_live_operations_update_the_editor_and_focus_the_timeline() {
        let mut app = app_with_chronologies();
        app.workspaces.editing_studio_ui.view = super::super::app_state::EditingStudioView::FrameReview;
        app.workspaces.editing_studio_ui.design_board_open = true;
        let second_id = app.workspaces.editing_studio.composition.compositions[1]
            .composition_id
            .clone();

        apply(
            &mut app,
            "project-a",
            &StudioChronologyOperation::Select {
                composition_id: second_id.clone(),
            },
        )
        .unwrap();
        assert_eq!(
            app.workspaces.editing_studio.composition.active.as_ref().unwrap().composition_id,
            second_id
        );
        assert_eq!(
            app.workspaces.editing_studio_ui.view,
            super::super::app_state::EditingStudioView::Timeline
        );
        assert!(!app.workspaces.editing_studio_ui.design_board_open);

        let created_message = apply(
            &mut app,
            "project-a",
            &StudioChronologyOperation::Create {},
        )
        .unwrap();
        assert!(created_message.ends_with("Enregistrement en cours."));
        assert_eq!(app.workspaces.editing_studio.composition.compositions.len(), 3);
        let created_id = app.workspaces.editing_studio.composition.active.as_ref().unwrap()
            .composition_id
            .clone();
        let renamed_message = apply(
            &mut app,
            "project-a",
            &StudioChronologyOperation::Rename {
                composition_id: created_id.clone(),
                name: "Renommée".into(),
            },
        )
        .unwrap();
        assert!(renamed_message.ends_with("Enregistrement en cours."));
        assert_eq!(
            app.workspaces.editing_studio.composition.active.as_ref().unwrap().name,
            "Renommée"
        );
        app.workspaces.editing_studio.composition.dirty = false;
        let duplicated_message = apply(
            &mut app,
            "project-a",
            &StudioChronologyOperation::Duplicate {
                composition_id: created_id,
            },
        )
        .unwrap();
        assert!(duplicated_message.ends_with("Enregistrement en cours."));
        assert_eq!(app.workspaces.editing_studio.composition.compositions.len(), 4);
        let duplicated_id = app.workspaces.editing_studio.composition.active.as_ref().unwrap()
            .composition_id
            .clone();
        apply(
            &mut app,
            "project-a",
            &StudioChronologyOperation::SetPrimary {
                composition_id: duplicated_id.clone(),
            },
        )
        .unwrap();
        assert_eq!(
            app.workspaces.editing_studio.composition.compositions[0].composition_id,
            duplicated_id
        );
        assert_eq!(app.shell.notice.as_deref(), Some("Chronologie épinglée comme principale. Enregistrement en cours."));

        assert!(
            apply(
                &mut app,
                "project-other",
                &StudioChronologyOperation::Create {},
            )
            .is_err()
        );
    }

    #[test]
    fn chronology_duplicate_rejects_a_dirty_active_source_without_losing_edits() {
        let mut app = app_with_chronologies();
        let editor = &mut app.workspaces.editing_studio.composition;
        let source_id = editor.active.as_ref().unwrap().composition_id.clone();
        editor.saving = false;
        editor.dirty = true;
        editor.active.as_mut().unwrap().name = "Modifications non enregistrées".into();
        let before = editor.active.clone();

        assert!(editor.duplicate_chronology(&source_id).is_none());
        assert_eq!(editor.active, before);
        assert_eq!(editor.compositions.len(), 2);
        assert!(editor.error.as_deref().is_some_and(|error| error.contains("avant de la dupliquer")));
    }

    #[test]
    fn chronology_delete_preserves_at_least_one_composition() {
        let mut app = app_with_chronologies();
        let second_id = app.workspaces.editing_studio.composition.compositions[1]
            .composition_id
            .clone();
        assert!(
            apply(
                &mut app,
                "project-a",
                &StudioChronologyOperation::Delete {
                    composition_id: second_id.clone(),
                    expected_revision: 1,
                },
            )
            .is_err()
        );
        assert_eq!(app.workspaces.editing_studio.composition.compositions.len(), 2);
        apply(
            &mut app,
            "project-a",
            &StudioChronologyOperation::Delete {
                composition_id: second_id.clone(),
                expected_revision: 0,
            },
        )
        .unwrap();
        assert_eq!(app.workspaces.editing_studio.composition.compositions.len(), 1);
        let remaining_id = app.workspaces.editing_studio.composition.compositions[0]
            .composition_id
            .clone();
        assert!(
            apply(
                &mut app,
                "project-a",
                &StudioChronologyOperation::Delete {
                    composition_id: remaining_id,
                    expected_revision: 0,
                },
            )
            .is_err()
        );
    }
}
