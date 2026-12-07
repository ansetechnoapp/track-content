//! Live Studio view and side-panel controls exposed to the agent runtime.

use crate::agent_runtime::contract::StudioViewVisibility;

use super::app_state::{
    DesignBoardColumns, EditingStudioCompositionPanel, EditingStudioTemplateCatalogTab,
    EditingStudioTimelineSidebar, EditingStudioUiState, EditingStudioView, RhythmToolChoice,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    editor: &mut EditingStudioUiState,
    project_id: &str,
    composition_panel: Option<&str>,
    rhythm_tool: Option<&str>,
    workspace_panel_open: Option<bool>,
    inspector_panel_open: Option<bool>,
    view_visibility: Option<&[StudioViewVisibility]>,
    design_board_columns: Option<u8>,
) -> Result<String, String> {
    if let Some(panel) = composition_panel {
        let selected_panel = match panel {
            "sequences" => EditingStudioCompositionPanel::Sequences,
            "media" => EditingStudioCompositionPanel::Media,
            "text" | "texte" => EditingStudioCompositionPanel::Text,
            "skills" => EditingStudioCompositionPanel::Skills,
            "effects" => EditingStudioCompositionPanel::Effects,
            "quiz" => {
                editor.template_catalog_tab = EditingStudioTemplateCatalogTab::Scenes;
                editor.template_search_query = "quiz".to_owned();
                EditingStudioCompositionPanel::Template
            }
            "template" => EditingStudioCompositionPanel::Template,
            _ => return Err("Panneau de composition inconnu.".into()),
        };
        editor.library_drawer_open = false;
        editor.composition_panel = selected_panel;
        editor.timeline_composition_panel = selected_panel;
    }
    if let Some(tool) = rhythm_tool {
        editor.rhythm_tool = match tool {
            "broll" => RhythmToolChoice::Broll,
            "recap" => RhythmToolChoice::Recap,
            "sequencer" => RhythmToolChoice::Sequencer,
            _ => return Err("Outil Rythme inconnu.".into()),
        };
    }

    if let Some(open) = workspace_panel_open {
        editor.timeline_workspace_panel_open = open;
        if open {
            editor.timeline_last_open_sidebar = Some(EditingStudioTimelineSidebar::Workspace);
        }
    }
    if let Some(open) = inspector_panel_open {
        editor.timeline_inspector_panel_open = open;
        if open {
            editor.timeline_last_open_sidebar = Some(EditingStudioTimelineSidebar::Inspector);
        }
    }
    if editor.timeline_last_open_sidebar == Some(EditingStudioTimelineSidebar::Workspace)
        && !editor.timeline_workspace_panel_open
    {
        editor.timeline_last_open_sidebar = editor
            .timeline_inspector_panel_open
            .then_some(EditingStudioTimelineSidebar::Inspector);
    } else if editor.timeline_last_open_sidebar == Some(EditingStudioTimelineSidebar::Inspector)
        && !editor.timeline_inspector_panel_open
    {
        editor.timeline_last_open_sidebar = editor
            .timeline_workspace_panel_open
            .then_some(EditingStudioTimelineSidebar::Workspace);
    }

    if let Some(overrides) = view_visibility {
        let project_overrides = editor
            .studio_view_visibility_overrides
            .entry(project_id.to_owned())
            .or_default();
        for item in overrides {
            let view = match item.view.as_str() {
                "montage_video" => EditingStudioView::MontageVideo,
                "comparison" => EditingStudioView::ReferenceComparison,
                "design" | "frame" => EditingStudioView::FrameReview,
                "video" => EditingStudioView::VideoReview,
                "timeline" => EditingStudioView::Timeline,
                "text_audio_workbench" => EditingStudioView::TextAudioWorkshop,
                "audio_workbench" => EditingStudioView::AudioWorkshop,
                "script_visuals" => EditingStudioView::ScriptVisuals,
                "rhythm" => EditingStudioView::Rhythm,
                "code_artefacts" => EditingStudioView::CodeArtefacts,
                _ => return Err(format!("Vue Studio inconnue : {}.", item.view)),
            };
            project_overrides.insert(view, item.visible);
        }
    }
    if let Some(columns) = design_board_columns {
        editor.design_board_columns = match columns {
            1 => DesignBoardColumns::One,
            2 => DesignBoardColumns::Two,
            3 => DesignBoardColumns::Three,
            4 => DesignBoardColumns::Four,
            5 => DesignBoardColumns::Five,
            6 => DesignBoardColumns::Six,
            _ => return Err("Colonnes du tableau de conception inconnues.".into()),
        };
    }
    Ok("Panneaux et vues du Studio mis à jour.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_timeline_panels_rhythm_tool_visibility_and_board_columns() {
        let mut editor = EditingStudioUiState::default();
        let visibility = [
            StudioViewVisibility {
                view: "rhythm".into(),
                visible: true,
            },
            StudioViewVisibility {
                view: "code_artefacts".into(),
                visible: false,
            },
        ];

        apply(
            &mut editor,
            "project-a",
            Some("quiz"),
            Some("recap"),
            Some(true),
            Some(true),
            Some(&visibility),
            Some(6),
        )
        .unwrap();

        assert_eq!(
            editor.timeline_composition_panel,
            EditingStudioCompositionPanel::Template
        );
        assert_eq!(editor.template_catalog_tab, EditingStudioTemplateCatalogTab::Scenes);
        assert_eq!(editor.template_search_query, "quiz");
        assert_eq!(editor.rhythm_tool, RhythmToolChoice::Recap);
        assert!(editor.timeline_workspace_panel_open);
        assert!(editor.timeline_inspector_panel_open);
        assert_eq!(editor.design_board_columns, DesignBoardColumns::Six);
        apply(&mut editor, "project-a", None, None, None, None, None, Some(4)).unwrap();
        assert_eq!(editor.design_board_columns, DesignBoardColumns::Four);
        let overrides = editor
            .studio_view_visibility_overrides
            .get("project-a")
            .unwrap();
        assert_eq!(overrides.get(&EditingStudioView::Rhythm), Some(&true));
        assert_eq!(overrides.get(&EditingStudioView::CodeArtefacts), Some(&false));
    }

    #[test]
    fn accepts_text_panel_aliases() {
        for panel in ["text", "texte"] {
            let mut editor = EditingStudioUiState::default();
            apply(
                &mut editor,
                "project-a",
                Some(panel),
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();

            assert_eq!(
                editor.composition_panel,
                EditingStudioCompositionPanel::Text
            );
            assert_eq!(
                editor.timeline_composition_panel,
                EditingStudioCompositionPanel::Text
            );
        }
    }
}
