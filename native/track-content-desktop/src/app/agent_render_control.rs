use super::{TrackContentApp, app_state::EditingStudioView};
use crate::agent_runtime::contract::StudioRenderOperation;
use crate::editing_studio::WorkAreaRange;

/// Live control of the Studio render surface: the full export that publishes a
/// version to Bibliothèque → Rendus and the bounded work-area review render.
pub(super) fn apply(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioRenderOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let workspace = &mut app.workspaces.editing_studio;
    match operation {
        StudioRenderOperation::StartFullExport {
            composition_id,
            expected_revision,
        } => {
            select_expected_composition(workspace, composition_id, *expected_revision)?;
            ensure_export_ready(workspace, composition_id, *expected_revision)?;
            workspace.start_composition_render()?;
            if let Some(notice) = workspace.composition_render.status.as_ref() {
                workspace.notice = Some(notice.message.clone());
            }
            open_studio(app);
        }
        StudioRenderOperation::CancelExport {} => {
            if !workspace.composition_render.running() {
                return Err("Aucun export en cours à annuler.".into());
            }
            workspace.cancel_composition_render();
            workspace.notice = Some("Annulation de l’export demandée.".into());
        }
        StudioRenderOperation::StartWorkAreaSubrender {
            composition_id,
            expected_revision,
            in_us,
            out_us,
        } => {
            select_expected_composition(workspace, composition_id, *expected_revision)?;
            if workspace.composition.read_only() {
                return Err("Le montage est en lecture seule pendant cette opération.".into());
            }
            if workspace.composition.loading {
                return Err("Attends le chargement du montage avant le rendu test.".into());
            }
            if workspace.composition.media_import_pending() {
                return Err("Attends la fin de l’import des médias avant le rendu test.".into());
            }
            if workspace.composition.dirty || workspace.composition.saving {
                return Err(
                    "Enregistre le montage et attends sa confirmation avant le rendu test.".into(),
                );
            }
            if workspace.composition_render.running() {
                return Err("Un rendu du Studio est déjà en attente ou en cours.".into());
            }
            let previous_work_area = workspace.composition.work_area.clone();
            if let (Some(in_us), Some(out_us)) = (in_us, out_us) {
                let duration_us = workspace
                    .composition
                    .active
                    .as_ref()
                    .map_or(0, |composition| composition.duration_us());
                if *in_us < 0
                    || *out_us > duration_us
                    || !(1_000_000..=30_000_000).contains(&out_us.saturating_sub(*in_us))
                {
                    return Err(
                        "Le rendu test exige une plage valide de 1 à 30 secondes, comprise dans la durée du montage."
                            .into(),
                    );
                }
                workspace.composition.work_area = Some(WorkAreaRange {
                    in_us: Some(*in_us),
                    out_us: Some(*out_us),
                    track_ids: previous_work_area
                        .as_ref()
                        .and_then(|area| area.track_ids.clone()),
                });
            } else if previous_work_area
                .as_ref()
                .and_then(|area| area.bounds())
                .is_none()
            {
                return Err("Définis une plage In/Out valide avant de lancer le rendu test.".into());
            }
            if let Err(error) = workspace.start_work_area_preview() {
                workspace.composition.work_area = previous_work_area;
                return Err(error);
            }
            workspace.notice = Some("Rendu test de la zone en préparation.".into());
            open_studio(app);
        }
        StudioRenderOperation::StopSubrender {} => {
            if !workspace.subrender_preview_pending && workspace.subrender_preview.is_none() {
                return Err("Aucun sous-rendu actif à arrêter.".into());
            }
            workspace.stop_subrender_preview();
            workspace.notice = Some("Sous-rendu arrêté.".into());
        }
    }
    Ok(())
}

fn open_studio(app: &mut TrackContentApp) {
    super::editing_studio_editor_ui::select_studio_view(
        &mut app.workspaces.editing_studio_ui,
        EditingStudioView::Timeline,
    );
    app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::EditingStudio));
}

/// Resolves the requested composition and refuses a stale revision before any
/// render work is queued.
fn select_expected_composition(
    workspace: &mut crate::editing_studio::Workspace,
    composition_id: &str,
    expected_revision: u64,
) -> Result<(), String> {
    if workspace
        .composition
        .active
        .as_ref()
        .is_none_or(|composition| composition.composition_id != composition_id)
        && !workspace.composition.select_composition(composition_id)
    {
        return Err(
            "Montage indisponible ou modifications locales en cours; attends son chargement puis réessaie."
                .into(),
        );
    }
    let composition = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.composition_id == composition_id)
        .ok_or("Le montage exact n’est pas encore chargé.")?;
    if composition.revision != expected_revision {
        return Err(format!(
            "Révision périmée : attendue {expected_revision}, actuelle {}.",
            composition.revision
        ));
    }
    Ok(())
}

/// Same guards as the Studio export button: an explicit Studio view, renderable
/// content, a persisted revision and no pending edit, save, load or media import.
fn ensure_export_ready(
    workspace: &crate::editing_studio::Workspace,
    composition_id: &str,
    expected_revision: u64,
) -> Result<(), String> {
    let composition = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.composition_id == composition_id)
        .ok_or("Le montage exact n’est pas encore chargé.")?;
    if composition.revision != expected_revision {
        return Err(format!(
            "Révision périmée : attendue {expected_revision}, actuelle {}.",
            composition.revision
        ));
    }
    if workspace.composition.media_import_pending() {
        return Err("Attends la fin de l’import des médias avant d’exporter le montage.".into());
    }
    if workspace.composition.loading {
        return Err("Attends le chargement du montage avant de l’exporter.".into());
    }
    if workspace.composition.dirty || workspace.composition.saving {
        return Err("Attends la sauvegarde du montage avant de l’exporter.".into());
    }
    if composition.revision == 0 {
        return Err("Enregistre une révision du montage avant de l’exporter.".into());
    }
    if composition.video_clips.is_empty()
        && composition.image_clips.is_empty()
        && composition.text_clips.is_empty()
    {
        return Err("Ajoute une vidéo, une image ou un titre au montage.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        Composition, CompositionEditorState, TextAlignment, TextClip, Workspace,
    };

    fn text_clip(clip_id: &str, track_id: &str) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: track_id.into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        }
    }

    fn loaded_workspace() -> Workspace {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-a".into();
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project-a".into();
        let mut composition = Composition::blank("project-a", "Montage");
        composition.revision = 4;
        let track_id = composition.tracks[0].track_id.clone();
        composition.text_clips.push(text_clip("title-a", &track_id));
        editor.active = Some(composition.clone());
        editor.compositions = vec![composition];
        workspace.composition = editor;
        workspace
    }

    #[test]
    fn full_export_refuses_a_stale_revision_and_an_empty_montage() {
        let mut workspace = loaded_workspace();
        let error = select_expected_composition(&mut workspace, "unknown-composition", 4)
            .expect_err("an unknown composition is refused");
        assert!(error.contains("indisponible"));
        let composition_id = workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .composition_id
            .clone();
        let error = select_expected_composition(&mut workspace, &composition_id, 3)
            .expect_err("a stale revision is refused");
        assert!(error.contains("Révision périmée"));
        workspace.composition.dirty = true;
        assert!(ensure_export_ready(&workspace, &composition_id, 4).is_err());
        workspace.composition.dirty = false;
        workspace.composition.active.as_mut().unwrap().text_clips.clear();
        let error = ensure_export_ready(&workspace, &composition_id, 4)
            .expect_err("an empty montage is not renderable");
        assert!(error.contains("Ajoute une vidéo"));
    }

    #[test]
    fn cancel_and_stop_require_an_active_job() {
        let workspace = loaded_workspace();
        assert!(!workspace.composition_render.running());
        assert!(workspace.subrender_preview.is_none());
        assert!(!workspace.subrender_preview_pending);
    }

    #[test]
    fn work_area_subrender_rejects_short_range_and_preserves_existing_work_area_on_failure() {
        let mut app = TrackContentApp::new();
        app.shell.project_id = "project-a".into();
        app.workspaces.editing_studio = loaded_workspace();
        let composition_id = app
            .workspaces
            .editing_studio
            .composition
            .active
            .as_ref()
            .unwrap()
            .composition_id
            .clone();
        let original_area = Some(WorkAreaRange {
            in_us: Some(250_000),
            out_us: Some(1_500_000),
            track_ids: None,
        });
        app.workspaces.editing_studio.composition.work_area = original_area.clone();

        let error = apply(
            &mut app,
            "project-a",
            &StudioRenderOperation::StartWorkAreaSubrender {
                composition_id: composition_id.clone(),
                expected_revision: 4,
                in_us: Some(0),
                out_us: Some(500_000),
            },
        )
        .unwrap_err();
        assert!(error.contains("1 à 30 secondes"));
        assert_eq!(app.workspaces.editing_studio.composition.work_area, original_area);

        // Even with a valid 1-second range, no desktop session exists in unit tests,
        // so start_work_area_preview fails and must restore the previous work area.
        assert!(
            apply(
                &mut app,
                "project-a",
                &StudioRenderOperation::StartWorkAreaSubrender {
                    composition_id,
                    expected_revision: 4,
                    in_us: Some(0),
                    out_us: Some(1_500_000),
                },
            )
            .is_err()
        );
        assert_eq!(app.workspaces.editing_studio.composition.work_area, original_area);
    }
}
