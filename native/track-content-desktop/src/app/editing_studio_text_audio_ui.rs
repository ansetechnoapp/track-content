use std::time::Duration;

use super::{
    app_state::{
        EditingStudioUiState, TextAudioCompactPanel, TextMotionTemplatePreviewSession,
    },
    egui, panel_resize,
};
use crate::editing_studio::{
    AudioAnchor, AudioAnchorKind, AudioTreatment, BackgroundStyle, DuckingSettings, FrameStyle,
    GainPoint, OutlineStyle, PassageReviewState, ReviewIssue, ReviewRecord, ShadowStyle,
    TextAccent, TextAnimation, TextAnimationKey, TextAnimationProperty, TextAnimationTarget,
    TextAudioEdit, TextDecoration, TextDecorationKind, TextPassage, TextRecipe, TextRole,
    TextToken, TextTreatment, TimingSource, Workspace as StudioWorkspace,
    MAX_TEXT_AUDIO_PASSAGES,
    text_motion_template_catalog,
};

use super::editing_studio_theme::*;

const TEXT_AUDIO_TIMELINE_MIN_HEIGHT: f32 = 248.0;
const TEXT_AUDIO_SCRIPT_MIN_WIDTH: f32 = 240.0;
const TEXT_AUDIO_SCRIPT_MAX_WIDTH: f32 = 520.0;
const TEXT_AUDIO_INSPECTOR_MIN_WIDTH: f32 = 260.0;
const TEXT_AUDIO_INSPECTOR_MAX_WIDTH: f32 = 560.0;
const TEXT_AUDIO_TIMELINE_MIN_ZOOM: f32 = 0.1;
const TEXT_AUDIO_TIMELINE_MAX_ZOOM: f32 = 64.0;
const TEXT_AUDIO_TIMELINE_MAX_CANVAS_WIDTH: f32 = 8_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct TextAudioTimelineScale {
    canvas_width: f32,
    pixels_per_second: f64,
    ruler_end_seconds: f64,
}

fn text_audio_timeline_max_zoom(viewport_width: f32) -> f32 {
    (TEXT_AUDIO_TIMELINE_MAX_CANVAS_WIDTH / viewport_width.max(1.0))
        .clamp(1.0, TEXT_AUDIO_TIMELINE_MAX_ZOOM)
}

fn text_audio_timeline_scale(
    viewport_width: f32,
    duration_seconds: f64,
    zoom: f32,
) -> TextAudioTimelineScale {
    let viewport_width = viewport_width.max(1.0);
    let zoom = zoom.clamp(
        TEXT_AUDIO_TIMELINE_MIN_ZOOM,
        text_audio_timeline_max_zoom(viewport_width),
    );
    let canvas_width = ((viewport_width as f64) * (zoom.max(1.0) as f64))
        .min(TEXT_AUDIO_TIMELINE_MAX_CANVAS_WIDTH.max(viewport_width) as f64)
        .max(viewport_width as f64) as f32;
    let duration_seconds = duration_seconds.max(0.1);
    let pixels_per_second = if zoom < 1.0 {
        viewport_width as f64 * zoom as f64 / duration_seconds
    } else {
        canvas_width as f64 / duration_seconds
    };

    TextAudioTimelineScale {
        canvas_width,
        pixels_per_second,
        ruler_end_seconds: canvas_width as f64 / pixels_per_second,
    }
}

fn text_audio_timeline_tick_step(pixels_per_second: f64) -> usize {
    let desired_step_seconds = 60.0 / pixels_per_second.max(f64::MIN_POSITIVE);
    [
        1_usize, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1_800, 3_600, 7_200, 14_400, 28_800,
    ]
    .into_iter()
    .find(|step| *step as f64 >= desired_step_seconds)
    .unwrap_or_else(|| {
        let magnitude = 10.0_f64.powf(desired_step_seconds.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|factor| factor * magnitude)
            .find(|step| *step >= desired_step_seconds)
            .unwrap_or(desired_step_seconds)
            .ceil() as usize
    })
}

#[cfg(test)]
mod text_audio_timeline_scale_tests {
    use super::*;

    #[test]
    fn minimum_zoom_fits_the_duration_and_extends_the_ruler() {
        let scale = text_audio_timeline_scale(1_200.0, 600.0, TEXT_AUDIO_TIMELINE_MIN_ZOOM);

        assert_eq!(scale.canvas_width, 1_200.0);
        assert!((scale.pixels_per_second - 0.2).abs() < 1e-6);
        assert!((600.0 * scale.pixels_per_second - 120.0).abs() < 1e-3);
        assert!((scale.ruler_end_seconds - 6_000.0).abs() < 1e-3);
    }

    #[test]
    fn fit_and_zoom_in_scale_the_entire_duration_consistently() {
        let fit = text_audio_timeline_scale(1_200.0, 60.0, 1.0);
        let zoomed = text_audio_timeline_scale(1_200.0, 60.0, 2.0);

        assert_eq!(fit.canvas_width, 1_200.0);
        assert!((fit.ruler_end_seconds - 60.0).abs() < f64::EPSILON);
        assert_eq!(zoomed.canvas_width, 2_400.0);
        assert!((zoomed.ruler_end_seconds - 60.0).abs() < f64::EPSILON);
    }

    #[test]
    fn ruler_labels_stay_spaced_when_zoomed_out() {
        assert_eq!(text_audio_timeline_tick_step(0.2), 300);
        assert_eq!(text_audio_timeline_tick_step(20.0), 5);
        assert_eq!(text_audio_timeline_tick_step(0.00001), 10_000_000);
    }
}

pub(super) fn text_audio_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> Option<egui::Rect> {
    let preview_context_changed = editor_ui
        .text_motion_template_preview
        .as_ref()
        .is_some_and(|preview| {
            workspace.project_id != preview.project_id
                || workspace.composition.active.as_ref().is_none_or(|composition| {
                    composition.project_id != preview.project_id
                        || composition.composition_id != preview.composition_id
                        || composition.revision != preview.source_revision
                })
                || workspace.composition.edit_revision() != preview.source_edit_revision
        });
    if preview_context_changed {
        stop_text_motion_template_preview(workspace, editor_ui);
    }
    let preview_reached_end = editor_ui
        .text_motion_template_preview
        .as_ref()
        .is_some_and(|preview| {
            workspace.is_playing && workspace.composition.playhead_us >= preview.end_us
        });
    if preview_reached_end {
        workspace.is_playing = false;
        editor_ui.text_motion_template_message =
            Some("Aperçu terminé; la composition n’a pas été modifiée.".into());
        ctx.request_repaint();
    }
    if editor_ui.text_audio_ui_project_id != workspace.project_id {
        stop_text_motion_template_preview(workspace, editor_ui);
        editor_ui
            .text_audio_ui_project_id
            .clone_from(&workspace.project_id);
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        editor_ui.text_audio_selected_group = None;
        editor_ui.text_audio_timeline_zoom = None;
        editor_ui.text_audio_compact_panel = None;
        editor_ui.text_audio_review_note.clear();
        editor_ui.text_motion_template_passage_id = None;
        editor_ui.text_motion_template_token_id = None;
        editor_ui.text_motion_template_target_touched = false;
        editor_ui.text_motion_template_message = None;
    }
    #[cfg(feature = "gui-diagnostics")]
    let script_source_snapshot = std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_SNAPSHOT").is_some();
    #[cfg(feature = "gui-diagnostics")]
    if script_source_snapshot {
        let requested_width = std::env::var("TRACK_GUI_SCRIPT_SOURCE_WIDTH")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|width| width.is_finite() && (180.0..=TEXT_AUDIO_SCRIPT_MAX_WIDTH).contains(width));
        editor_ui.text_audio_script_width_override = Some(requested_width.unwrap_or_else(|| {
            if std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_COMPACT").is_some() {
                TEXT_AUDIO_SCRIPT_MIN_WIDTH
            } else {
                TEXT_AUDIO_SCRIPT_MAX_WIDTH
            }
        }));
    }
    #[cfg(feature = "gui-diagnostics")]
    let script_minimum_width = if script_source_snapshot
        && std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_WIDTH").is_some()
    {
        180.0
    } else {
        TEXT_AUDIO_SCRIPT_MIN_WIDTH
    };
    #[cfg(not(feature = "gui-diagnostics"))]
    let script_minimum_width = TEXT_AUDIO_SCRIPT_MIN_WIDTH;
    #[cfg(feature = "gui-diagnostics")]
    match std::env::var("TRACK_GUI_SNAPSHOT_SURFACE").as_deref() {
        Ok("editing-studio-text-audio") if !script_source_snapshot => {
            editor_ui.text_motion_templates_open = true;
        }
        Ok("editing-studio-text-audio") => {
            editor_ui.text_motion_templates_open = false;
        }
        Ok("editing-studio-text-audio-compact") if !script_source_snapshot => {
            editor_ui.text_motion_templates_open = true;
            editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Script);
        }
        Ok("editing-studio-text-audio-compact") => {
            editor_ui.text_motion_templates_open = false;
            editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Script);
        }
        _ => {}
    }
    let compact = ui.available_width() < 920.0;
    #[cfg(windows)]
    let inline_navigation =
        super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
    #[cfg(not(windows))]
    let inline_navigation = false;
    #[cfg(windows)]
    let navigation_header_in_previous_row = !inline_navigation
        && super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(workspace, editor_ui);
    #[cfg(not(windows))]
    let navigation_header_in_previous_row = false;
    #[cfg(windows)]
    let separate_common_toolbar = ui.available_width() < 920.0;
    let band_bounds = ui.available_rect_before_wrap();
    let band_shape = ui.painter().add(egui::Shape::Noop);
    let band = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal_wrapped(|ui| {
            #[cfg(windows)]
            {
                if !editor_ui.design_board_open && !navigation_header_in_previous_row {
                    if inline_navigation {
                        super::editing_studio_ui::studio_project_heading_inline(ui, project_title);
                    } else {
                        super::editing_studio_ui::studio_project_heading(ui, project_title);
                    }
                    ui.separator();
                }
            }
            #[cfg(windows)]
            if inline_navigation {
                super::editing_studio_editor_ui::render_studio_view_navigation_inline(
                    ui, workspace, editor_ui,
                );
            }
            if !inline_navigation && !navigation_header_in_previous_row {
                ui.heading(egui::RichText::new("Texte & audio").color(TEXT));
            }
            if inline_navigation || navigation_header_in_previous_row {
                let preview_active = editor_ui.text_motion_template_preview.is_some();
                ui.add_enabled_ui(!preview_active, |ui| {
                    super::editing_studio_composition_ui::composition_selector(
                        ui,
                        &mut workspace.composition,
                    );
                });
            } else if let Some(composition) = &workspace.composition.active {
                ui.label(
                    egui::RichText::new(&composition.name)
                        .small()
                        .color(TEXT_MUTED),
                );
            }
            let template_preview_active = editor_ui.text_motion_template_preview.is_some();
            if ui
                .add_enabled(
                    workspace.composition.can_undo() && !template_preview_active,
                    egui::Button::new("Annuler"),
                )
                .clicked()
            {
                workspace.composition.undo();
            }
            if ui
                .add_enabled(
                    workspace.composition.can_redo() && !template_preview_active,
                    egui::Button::new("Rétablir"),
                )
                .clicked()
            {
                workspace.composition.redo();
            }
            ui.add_enabled(
                workspace.composition.dirty
                    && !workspace.composition.saving
                    && !template_preview_active,
                egui::Button::new("Enregistrer"),
            )
            .clicked()
            .then(|| workspace.composition.retry_save());
            let status = if workspace.composition.loading {
                "Chargement…"
            } else if workspace.composition.saving {
                "Sauvegarde…"
            } else if workspace.composition.dirty {
                "Modifications à enregistrer"
            } else if workspace.composition.active.is_some() {
                "Enregistré"
            } else {
                "Aucune composition"
            };
            ui.label(egui::RichText::new(status).small().color(TEXT_MUTED));
            #[cfg(windows)]
            if !editor_ui.design_board_open && !separate_common_toolbar {
                ui.separator();
                ui.add_enabled_ui(!template_preview_active, |ui| {
                    super::editing_studio_ui::studio_action_bar(
                        ui, workspace, editor_ui, ctx, true, false,
                    );
                });
            }
        });
        #[cfg(windows)]
        if !editor_ui.design_board_open && separate_common_toolbar {
            ui.horizontal_wrapped(|ui| {
                let action_row_width = ui.available_width();
                ui.set_width(action_row_width);
                ui.add_enabled_ui(
                    editor_ui.text_motion_template_preview.is_none(),
                    |ui| {
                        super::editing_studio_ui::studio_action_bar(
                            ui, workspace, editor_ui, ctx, true, true,
                        );
                    },
                );
            });
        }
    });
    let band_rect = egui::Rect::from_min_max(
        egui::pos2(band_bounds.left() - 10.0, band.response.rect.top() - 2.0),
        egui::pos2(
            band_bounds.right() + 10.0,
            band.response.rect.bottom() + 4.0,
        ),
    );
    ui.painter().set(
        band_shape,
        egui::Shape::rect_filled(band_rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP),
    );
    ui.painter().line_segment(
        [band_rect.left_bottom(), band_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR),
    );

    if !editor_ui.design_board_open {
        super::editing_studio_ui::composition_render_status_ui(ui, workspace);
    }

    if workspace.composition.active.is_none() {
        empty_workbench(ui, ctx, workspace);
        return None;
    }

    if compact {
        ui.horizontal_wrapped(|ui| {
            let active_panel = editor_ui
                .text_audio_compact_panel
                .unwrap_or(TextAudioCompactPanel::Preview);
            for (panel, label) in [
                (TextAudioCompactPanel::Script, "Script"),
                (TextAudioCompactPanel::Preview, "Aperçu"),
                (TextAudioCompactPanel::Inspector, "Inspecteur"),
            ] {
                let selected = active_panel == panel;
                if ui.selectable_label(selected, label).clicked() {
                    editor_ui.text_audio_compact_panel = Some(panel);
                }
            }
            ui.label(
                egui::RichText::new("Choisir un panneau · partition toujours accessible")
                    .small()
                    .color(TEXT_MUTED),
            );
        });
    }

    let available_height = ui.available_height().max(0.0);
    let timeline_min_height = if compact {
        160.0
    } else {
        TEXT_AUDIO_TIMELINE_MIN_HEIGHT
    };
    let body_min_height = if compact { 128.0 } else { 150.0 };
    let proposal_row_visible =
        super::editing_studio_creative_system_ui::proposal_row_visible(editor_ui);
    let proposal_row_height = if proposal_row_visible {
        super::editing_studio_creative_system_ui::proposal_row_height(compact)
    } else {
        0.0
    };
    let body_timeline_reserve = if proposal_row_visible {
        22.0 + proposal_row_height
    } else {
        16.0
    };
    let timeline_max_height =
        (available_height - body_min_height - body_timeline_reserve).max(timeline_min_height);
    let timeline_height = editor_ui
        .text_audio_timeline_height
        .unwrap_or_else(|| (available_height * 0.42).clamp(timeline_min_height, 340.0))
        .clamp(timeline_min_height, timeline_max_height);
    let body_height =
        (available_height - timeline_height - body_timeline_reserve).max(body_min_height);
    let body_size = egui::vec2(ui.available_width(), body_height);
    let (body_rect, _) = ui.allocate_exact_size(body_size, egui::Sense::hover());
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-body")
            .max_rect(body_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    let body_width = body_rect.width();
    let focused_panel = compact
        .then_some(editor_ui.text_audio_compact_panel)
        .flatten();
    let script_visible = true;
    let inspector_visible = true;
    let compact_side_width = body_width.min(330.0);
    let center_min_width = 360.0;
    let splitter_count = script_visible as usize + inspector_visible as usize;
    let script_maximum = if compact {
        compact_side_width
    } else {
        panel_resize::maximum_panel_width(
            body_width,
            if inspector_visible {
                TEXT_AUDIO_INSPECTOR_MIN_WIDTH
            } else {
                0.0
            },
            splitter_count,
            center_min_width,
            TEXT_AUDIO_SCRIPT_MIN_WIDTH,
            TEXT_AUDIO_SCRIPT_MAX_WIDTH,
        )
    };
    let script_width = if script_visible {
        if compact {
            compact_side_width
        } else {
            editor_ui
                .text_audio_script_width_override
                .unwrap_or(body_width * 0.20)
                .clamp(script_minimum_width, script_maximum)
        }
    } else {
        0.0
    };
    let inspector_maximum = if compact {
        compact_side_width
    } else {
        panel_resize::maximum_panel_width(
            body_width,
            script_width,
            splitter_count,
            center_min_width,
            TEXT_AUDIO_INSPECTOR_MIN_WIDTH,
            TEXT_AUDIO_INSPECTOR_MAX_WIDTH,
        )
    };
    let inspector_width = if inspector_visible {
        if compact {
            compact_side_width
        } else {
            editor_ui
                .text_audio_inspector_width_override
                .unwrap_or(body_width * 0.28)
                .clamp(TEXT_AUDIO_INSPECTOR_MIN_WIDTH, inspector_maximum)
        }
    } else {
        0.0
    };
    let splitters_width = if compact {
        0.0
    } else {
        panel_resize::SPLITTER_WIDTH * splitter_count as f32
    };
    let side_width_with_gaps = script_width + inspector_width + splitters_width;
    let columns_fit =
        side_width_with_gaps == 0.0 || body_width >= side_width_with_gaps + center_min_width;
    let center_width = if side_width_with_gaps == 0.0 {
        body_width
    } else {
        (body_width - side_width_with_gaps).max(center_min_width)
    };
    let mut script_resize_delta = None;
    let mut inspector_resize_delta = None;
    let preview_rect = if compact {
        let active_panel = focused_panel.unwrap_or(TextAudioCompactPanel::Preview);
        let mut selected_panel = body.new_child(
            egui::UiBuilder::new()
                .id_salt("text-audio-compact-selected-panel")
                .max_rect(body_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        match active_panel {
            TextAudioCompactPanel::Script => {
                script_panel(&mut selected_panel, ctx, workspace, editor_ui, body_height);
                None
            }
            TextAudioCompactPanel::Preview => super::editing_studio_composition_ui::preview_panel(
                &mut selected_panel,
                ctx,
                workspace,
                editor_ui,
                project_title,
                true,
                body_height,
            ),
            TextAudioCompactPanel::Inspector => {
                inspector_panel(&mut selected_panel, ctx, workspace, editor_ui);
                None
            }
        }
    } else if columns_fit {
        if script_visible {
            let rect =
                egui::Rect::from_min_size(body.cursor().min, egui::vec2(script_width, body_height));
            let mut child = body.new_child(
                egui::UiBuilder::new()
                    .id_salt("text-audio-script")
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            script_panel(&mut child, ctx, workspace, editor_ui, body_height);
            body.advance_cursor_after_rect(rect);
            script_resize_delta = panel_resize::vertical_panel_resize_handle(
                &mut body,
                ctx,
                "text-audio-script-width-resize-handle",
                "Redimensionner la largeur du Script",
                "Glisser vers la droite élargit Script; vers la gauche, le réduit.",
            );
        }
        let center_rect =
            egui::Rect::from_min_size(body.cursor().min, egui::vec2(center_width, body_height));
        let mut center = body.new_child(
            egui::UiBuilder::new()
                .id_salt("text-audio-preview")
                .max_rect(center_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let preview_rect = super::editing_studio_composition_ui::preview_panel(
            &mut center,
            ctx,
            workspace,
            editor_ui,
            project_title,
            compact,
            body_height,
        );
        body.advance_cursor_after_rect(center_rect);
        if inspector_visible {
            inspector_resize_delta = panel_resize::vertical_panel_resize_handle(
                &mut body,
                ctx,
                "text-audio-inspector-width-resize-handle",
                "Redimensionner la largeur de l’Inspecteur",
                "Glisser vers la droite réduit l’Inspecteur; vers la gauche, l’élargit.",
            );
            let rect = egui::Rect::from_min_size(
                body.cursor().min,
                egui::vec2(inspector_width, body_height),
            );
            let mut child = body.new_child(
                egui::UiBuilder::new()
                    .id_salt("text-audio-inspector")
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            inspector_panel(&mut child, ctx, workspace, editor_ui);
            body.advance_cursor_after_rect(rect);
        }
        preview_rect
    } else {
        let script_height = (body_height * 1.1).clamp(280.0, 440.0);
        let preview_height = (body_width * 9.0 / 16.0 + 120.0).clamp(320.0, 560.0);
        let inspector_height = (body_height * 1.1).clamp(300.0, 460.0);
        let mut preview_rect = None;
        let focus_scroll_offset = match focused_panel {
            Some(TextAudioCompactPanel::Script) => Some(0.0),
            Some(TextAudioCompactPanel::Preview) => Some(script_height + 8.0),
            Some(TextAudioCompactPanel::Inspector) => Some(script_height + preview_height + 16.0),
            None => None,
        };
        let scroll_area = egui::ScrollArea::vertical()
            .id_salt("text-audio-stacked-columns")
            .auto_shrink([false, false])
            .max_height(body_height);
        let scroll_area = if let Some(offset) = focus_scroll_offset {
            scroll_area.vertical_scroll_offset(offset)
        } else {
            scroll_area
        };
        let scroll_output = scroll_area.show(&mut body, |ui| {
            ui.set_width(body_width);
            ui.spacing_mut().item_spacing.y = 8.0;
            if script_visible {
                ui.allocate_ui_with_layout(
                    egui::vec2(body_width, script_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| script_panel(ui, ctx, workspace, editor_ui, script_height),
                );
                if focused_panel == Some(TextAudioCompactPanel::Script) {
                    editor_ui.text_audio_compact_panel = None;
                }
            }
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, preview_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    preview_rect = super::editing_studio_composition_ui::preview_panel(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        project_title,
                        compact,
                        preview_height,
                    );
                },
            );
            if inspector_visible {
                ui.allocate_ui_with_layout(
                    egui::vec2(body_width, inspector_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| inspector_panel(ui, ctx, workspace, editor_ui),
                );
                if focused_panel == Some(TextAudioCompactPanel::Inspector) {
                    editor_ui.text_audio_compact_panel = None;
                }
            }
        });
        preview_rect = preview_rect
            .map(|rect| rect.intersect(scroll_output.inner_rect))
            .filter(|rect| rect.is_positive());
        preview_rect
    };

    if let Some(delta) = script_resize_delta {
        editor_ui.text_audio_script_width_override =
            Some((script_width + delta).clamp(TEXT_AUDIO_SCRIPT_MIN_WIDTH, script_maximum));
        ctx.request_repaint();
    }
    if let Some(delta) = inspector_resize_delta {
        editor_ui.text_audio_inspector_width_override = Some(
            (inspector_width - delta).clamp(TEXT_AUDIO_INSPECTOR_MIN_WIDTH, inspector_maximum),
        );
        ctx.request_repaint();
    }

    let template_preview_active = editor_ui.text_motion_template_preview.is_some();
    ui.add_enabled_ui(!template_preview_active, |ui| {
        let (splitter_rect, splitter) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), egui::Sense::drag());
        ui.painter().rect_filled(
            egui::Rect::from_center_size(splitter_rect.center(), egui::vec2(42.0, 3.0)),
            egui::CornerRadius::same(RADIUS_PANEL),
            SEPARATOR,
        );
        if splitter.dragged() {
            let current = editor_ui
                .text_audio_timeline_height
                .unwrap_or(timeline_height);
            editor_ui.text_audio_timeline_height = Some(
                (current - ctx.input(|input| input.pointer.delta().y))
                    .clamp(timeline_min_height, timeline_max_height.min(520.0)),
            );
            ctx.request_repaint();
        }
        splitter
            .on_hover_cursor(egui::CursorIcon::ResizeVertical)
            .on_hover_text("Faire glisser pour redimensionner la partition temporelle");
        super::editing_studio_creative_system_ui::proposal_timeline_row(
            ui, ctx, workspace, editor_ui, compact,
        );
        timeline_panel(ui, ctx, workspace, editor_ui, timeline_height);
    });
    if let Some(error) = &workspace.composition.error {
        ui.colored_label(ERROR, error);
    }
    preview_rect
        .map(|rect| rect.intersect(body_rect))
        .filter(|rect| rect.is_positive())
}

fn empty_workbench(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(28))
        .show(ui, |ui| {
            ui.set_min_height((ui.available_height() - 16.0).max(300.0));
            ui.vertical_centered(|ui| {
                ui.add_space(46.0);
                ui.heading("Prépare le récit avant de le mettre en mouvement");
                ui.label("Cet atelier partage le montage, la sélection et le curseur du Studio. Commence par écrire le script ou ouvrir une composition.");
                ui.add_space(20.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("＋ Nouvelle composition vide").clicked() {
                        workspace.composition.create_blank(&workspace.project_id);
                    }
                    if ui.button("＋ Importer une vidéo…").clicked() {
                        workspace.composition.request_video_import(ctx);
                    }
                });
                if workspace.composition.loading {
                    ui.add_space(12.0);
                    ui.spinner();
                    ui.label("Chargement des compositions…");
                    ctx.request_repaint_after(Duration::from_millis(150));
                } else if !workspace.composition.compositions.is_empty() {
                    ui.add_space(18.0);
                    ui.heading("Ouvrir une composition");
                    for composition in workspace.composition.compositions.clone() {
                        if ui.button(format!("{} · {} × {}", composition.name, composition.width, composition.height)).clicked() {
                            workspace.composition.select_composition(&composition.composition_id);
                        }
                    }
                }
            });
        });
}

fn panel(ui: &mut egui::Ui, id: &'static str, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());
            ui.label(egui::RichText::new(title).small().strong().color(ACCENT));
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .show(ui, contents);
        });
}

fn script_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    panel_viewport_height: f32,
) {
    let design_board_open = editor_ui.design_board_open;
    let library_tab_available = !design_board_open
        && !workspace.project_id.is_empty()
        && workspace.composition.active.is_some()
        && !workspace.composition.loading;
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());
            let header_height = if library_tab_available {
                script_panel_header(ui, workspace, editor_ui)
            } else {
                ui.label(
                    egui::RichText::new("SCRIPT SOURCE")
                        .small()
                        .strong()
                        .color(ACCENT),
                )
                .rect
                .height()
            };
            ui.add_space(6.0);
            let script_viewport_height =
                (panel_viewport_height - header_height - 28.0).max(0.0);
            if editor_ui.text_motion_templates_open {
                egui::ScrollArea::vertical()
                    .id_salt("text-audio-script-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        text_motion_templates_contents(ui, ctx, workspace, editor_ui);
                    });
            } else {
                ui.add_enabled_ui(!workspace.composition.proposal_preview_read_only, |ui| {
                    script_panel_contents(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        script_viewport_height,
                    );
                });
            }
        });
}

fn script_panel_header(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> f32 {
    let tab_bar = ui.horizontal_wrapped(|ui| {
        let compact = ui.available_width() < 300.0;
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
        let source_width = if compact { 100.0 } else { 88.0 };
        let library_width = if compact { 96.0 } else { 88.0 };
        let source_selected = !editor_ui.text_motion_templates_open;
        let source = ui
            .add_sized(
                egui::vec2(source_width, 24.0),
                egui::Button::new(
                    egui::RichText::new("SCRIPT SOURCE")
                        .small()
                        .strong()
                        .color(if source_selected { ACCENT } else { TEXT }),
                )
                .frame(false),
            )
            .on_hover_text("Écrire le script et choisir les passages");
        let templates_selected = editor_ui.text_motion_templates_open;
        let templates = ui
            .add_sized(
                egui::vec2(106.0, 24.0),
                egui::Button::new(
                    egui::RichText::new("Mises en scène")
                        .small()
                        .strong()
                        .color(if templates_selected { ACCENT } else { TEXT }),
                )
                .frame(false),
            )
            .on_hover_text("Choisir, prévisualiser et appliquer un modèle de texte animé");
        let selected = editor_ui.library_drawer_open;
        let response = ui
            .add_sized(
                egui::vec2(library_width, 24.0),
                egui::Button::new(
                    egui::RichText::new("Bibliothèque")
                        .small()
                        .color(if selected { ACCENT } else { TEXT }),
                )
                .frame(false),
            )
            .on_hover_text(if selected {
                "Fermer la bibliothèque du projet"
            } else {
                "Ouvrir la bibliothèque du projet"
            });
        (
            source.rect,
            templates.rect,
            response.rect,
            source_selected,
            templates_selected,
            selected,
            source.clicked(),
            templates.clicked(),
            response.clicked(),
        )
    });
    let (
        source_rect,
        templates_rect,
        library_rect,
        source_selected,
        templates_selected,
        library_selected,
        source_clicked,
        templates_clicked,
        library_clicked,
    ) = tab_bar.inner;
    for (rect, selected) in [
        (source_rect, source_selected),
        (templates_rect, templates_selected),
        (library_rect, library_selected),
    ] {
        if selected {
            let underline_y = rect.bottom() - 1.0;
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), underline_y),
                    egui::pos2(rect.right(), underline_y),
                ],
                egui::Stroke::new(2.0, ACCENT),
            );
        }
    }
    let divider_y = tab_bar.response.rect.bottom() + 2.0;
    ui.painter().line_segment(
        [
            egui::pos2(tab_bar.response.rect.left(), divider_y),
            egui::pos2(ui.max_rect().right(), divider_y),
        ],
        egui::Stroke::new(1.0, SEPARATOR),
    );
    if source_clicked {
        stop_text_motion_template_preview(workspace, editor_ui);
        editor_ui.text_motion_templates_open = false;
    }
    if templates_clicked {
        editor_ui.text_motion_templates_open = true;
        if !editor_ui.text_motion_template_target_touched {
            editor_ui.text_motion_template_passage_id =
                editor_ui.text_audio_selected_passage.clone();
        }
    }
    if library_clicked {
        stop_text_motion_template_preview(workspace, editor_ui);
        editor_ui.text_motion_templates_open = false;
        editor_ui.library_drawer_open = !library_selected;
    }
    tab_bar.response.rect.height()
}

fn script_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    script_viewport_height: f32,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let mut script = composition.text_audio.script.clone();
    let script_height = (script_viewport_height * 0.25).clamp(40.0, 160.0);
    let script_rows = (script_height / 18.0).round().clamp(2.0, 5.0) as usize;
    let editor_width = ui.available_width();
    let response = egui::ScrollArea::vertical()
        .id_salt("text-audio-script-editor-scroll")
        .max_height(script_height)
        .min_scrolled_height(script_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(editor_width);
            ui.add(
                egui::TextEdit::multiline(&mut script)
                    .desired_rows(script_rows)
                    .desired_width(editor_width)
                    .hint_text("Colle ici le texte à comprendre et mettre en scène…"),
            )
        })
        .inner;
    if response.changed() {
        apply_edit(workspace, TextAudioEdit::SetScript { text: script });
    }
    let passage_count = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.text_audio.passages.len())
        .unwrap_or(0);
    let has_script_text = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| !composition.text_audio.script.trim().is_empty());
    let composition_duration = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.duration_us());
    let playhead_at_end = composition_duration > 0
        && workspace.composition.playhead_us.max(0) >= composition_duration;
    let add_passage_disabled_reason = if !has_script_text {
        Some("Écris d’abord un texte pour créer un passage.".to_owned())
    } else if passage_count >= MAX_TEXT_AUDIO_PASSAGES {
        Some(format!("Limite de {MAX_TEXT_AUDIO_PASSAGES} passages atteinte."))
    } else if playhead_at_end {
        Some("Place le curseur avant la fin du montage pour créer un passage.".to_owned())
    } else {
        None
    };
    ui.horizontal(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Passages");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let response = ui.add_enabled(
                add_passage_disabled_reason.is_none(),
                egui::Button::new("+ Passage").min_size(egui::vec2(100.0, 28.0)),
            );
            let response = if let Some(reason) = &add_passage_disabled_reason {
                response.on_disabled_hover_text(reason.clone())
            } else {
                response
            };
            if response.clicked() {
                let composition = workspace.composition.active.as_ref().unwrap();
                let start_us = workspace.composition.playhead_us.max(0);
                let duration = composition.duration_us();
                let end_us = if duration > 0 {
                    start_us.saturating_add(4_000_000).min(duration)
                } else {
                    start_us.saturating_add(4_000_000)
                };
                if end_us <= start_us {
                    return;
                }
                let text = composition.text_audio.script.trim().to_owned();
                if !text.is_empty() {
                    let passage = TextPassage {
                        passage_id: uuid::Uuid::new_v4().to_string(),
                        text,
                        script_start_char: None,
                        script_end_char: None,
                        start_us,
                        end_us,
                        timing_source: TimingSource::Estimated,
                        intent: String::new(),
                        accents: Vec::new(),
                        placement_notes: String::new(),
                        review_state: PassageReviewState::InProgress,
                        linked_clip_ids: Vec::new(),
                        tokens: Vec::new(),
                        source_outdated: false,
                        timeline_outdated: false,
                        timeline_changed_clip_ids: Vec::new(),
                    };
                    let id = passage.passage_id.clone();
                    apply_edit(workspace, TextAudioEdit::UpsertPassage { passage });
                    let saved = workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| {
                            composition
                                .text_audio
                                .passages
                                .iter()
                                .any(|item| item.passage_id == id)
                        });
                    if saved {
                        let passage = workspace
                            .composition
                            .active
                            .as_ref()
                            .and_then(|composition| {
                                composition
                                    .text_audio
                                    .passages
                                    .iter()
                                    .find(|item| item.passage_id == id)
                            })
                            .cloned();
                        if let Some(passage) = passage {
                            select_passage(workspace, editor_ui, &passage);
                        }
                    }
                }
            }
        });
    });
    if let Some(reason) = &add_passage_disabled_reason {
        let hint = if has_script_text {
            reason.as_str()
        } else {
            "Écris un texte dans le champ ci-dessus pour créer un passage."
        };
        ui.small(egui::RichText::new(hint).color(TEXT_MUTED));
    }
    let passage_list_height = ui.available_height().max(0.0);
    egui::ScrollArea::vertical()
        .id_salt("text-audio-passage-list-scroll")
        .max_height(passage_list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let passages = workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .text_audio
                .passages
                .clone();
            let compact_tokens = ui.available_width() < 380.0;
            let token_columns = if ui.available_width() < 194.0 {
                1.0
            } else if compact_tokens {
                2.0
            } else {
                3.0
            };
            let time_precision = if compact_tokens { 2 } else { 3 };
            for passage in passages {
                let selected =
                    editor_ui.text_audio_selected_passage.as_deref() == Some(&passage.passage_id);
                let passage_timing = format!(
                    "{} s",
                    format_time_range(passage.start_us, passage.end_us, time_precision, true)
                );
                let status_color = passage_status_color(passage.review_state);
                let card_fill = if selected { PANEL_RAISED } else { PANEL_HEADER };
                let (card_clicked, card_hover_response) = egui::Frame::new()
                    .fill(card_fill)
                    .stroke(egui::Stroke::new(
                        1.0,
                        if selected { ACCENT } else { SEPARATOR },
                    ))
                    .corner_radius(egui::CornerRadius::same(7))
                    .inner_margin(egui::Margin::same(9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let header_clicked = ui.horizontal_wrapped(|ui| {
                            let status_clicked = ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(passage.review_state.label())
                                            .small()
                                            .strong()
                                            .color(status_color),
                                    )
                                    .sense(egui::Sense::click()),
                                )
                                .clicked();
                            let range_clicked = ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(&passage_timing).small().color(TEXT),
                                    )
                                    .sense(egui::Sense::click()),
                                )
                                .clicked();
                            let source_clicked = ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(format!(
                                            "timing {}",
                                            timing_label(passage.timing_source)
                                        ))
                                        .small()
                                        .color(TEXT_MUTED),
                                    )
                                    .sense(egui::Sense::click()),
                                )
                                .clicked();
                            status_clicked || range_clicked || source_clicked
                        });
                        ui.add_space(4.0);
                        let text_response = ui.add(
                            egui::Label::new(egui::RichText::new(&passage.text).size(12.0).color(TEXT))
                                .wrap()
                                .sense(egui::Sense::click()),
                        );
                        let no_tokens_clicked = if passage.tokens.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new("Aucun mot minuté")
                                        .small()
                                        .color(TEXT_MUTED),
                                )
                                .sense(egui::Sense::click()),
                            )
                            .clicked()
                        } else {
                            false
                        };
                        (
                            header_clicked.inner || text_response.clicked() || no_tokens_clicked,
                            text_response,
                        )
                    })
                    .inner;
                let _ = card_hover_response.on_hover_text(format!(
                    "Plage exacte : {}–{} s",
                    format_seconds(passage.start_us, 6),
                    format_seconds(passage.end_us, 6),
                ));
                if card_clicked {
                    select_passage(workspace, editor_ui, &passage);
                }
                ui.add_space(6.0);

                if !passage.tokens.is_empty() {
                    let spacing = 6.0;
                    let chip_width = ((ui.available_width() - spacing * (token_columns - 1.0))
                        / token_columns)
                        .max(1.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for token in &passage.tokens {
                            let group_label = token
                                .group_id
                                .as_deref()
                                .map(|group| format!(" · groupe {group}"))
                                .unwrap_or_default();
                            let label = format!(
                                "{}\n{} s",
                                token.text,
                                format_time_range(
                                    token.start_us,
                                    token.end_us,
                                    time_precision,
                                    false,
                                ),
                            );
                            let token_selected = editor_ui.text_audio_selected_token.as_deref()
                                == Some(&token.token_id)
                                || token.group_id.as_ref().is_some_and(|group| {
                                    editor_ui.text_audio_selected_group.as_ref() == Some(group) && selected
                                });
                            let token_fill = if token_selected {
                                PANEL_HEADER
                            } else {
                                PANEL_RAISED
                            };
                            let token_stroke = if token_selected { ACCENT } else { SEPARATOR };
                            let response = ui.add_sized(
                                egui::vec2(chip_width, 52.0),
                                egui::Button::selectable(
                                    token_selected,
                                    egui::RichText::new(label).size(11.0),
                                )
                                .wrap()
                                .frame(true)
                                .frame_when_inactive(true)
                                .fill(token_fill)
                                .stroke(egui::Stroke::new(1.0, token_stroke))
                                .corner_radius(egui::CornerRadius::same(6)),
                            );
                            let response = response.on_hover_text(format!(
                                "{} · {}–{} s{}",
                                token.text,
                                format_seconds(token.start_us, 6),
                                format_seconds(token.end_us, 6),
                                group_label,
                            ));
                            if response.clicked() {
                                editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
                                editor_ui.text_audio_selected_token = Some(token.token_id.clone());
                                editor_ui.text_audio_selected_group = None;
                                set_playhead(workspace, token.start_us);
                                select_linked_clip(workspace, &passage);
                            }
                        }
                    });
                }
                let mut groups = passage
                    .tokens
                    .iter()
                    .filter_map(|token| token.group_id.clone())
                    .collect::<Vec<_>>();
                groups.sort();
                groups.dedup();
                if !groups.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                        for group in groups {
                            let count = passage
                                .tokens
                                .iter()
                                .filter(|token| token.group_id.as_deref() == Some(group.as_str()))
                                .count();
                            let selected = editor_ui.text_audio_selected_group.as_ref() == Some(&group)
                                && editor_ui.text_audio_selected_passage.as_deref()
                                    == Some(&passage.passage_id);
                            let response = ui.add(
                                egui::Button::selectable(
                                    selected,
                                    format!("Groupe {group} · {count} mots"),
                                )
                                .wrap(),
                            );
                            if response.clicked() {
                                editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
                                editor_ui.text_audio_selected_token = None;
                                editor_ui.text_audio_selected_group = Some(group.clone());
                                if let Some(token) = passage
                                    .tokens
                                    .iter()
                                    .find(|token| token.group_id.as_deref() == Some(group.as_str()))
                                {
                                    set_playhead(workspace, token.start_us);
                                }
                                select_linked_clip(workspace, &passage);
                            }
                        }
                    });
                }
                ui.add_space(8.0);
            }
            let diagnostics = workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .text_audio_diagnostics();
            if !diagnostics.is_empty() {
                ui.small(format!("{} points à contrôler", diagnostics.len()));
            }
        });
    let _ = ctx;
}

fn passage_status_color(state: PassageReviewState) -> egui::Color32 {
    match state {
        PassageReviewState::ToPrepare => TEXT_MUTED,
        PassageReviewState::InProgress => ACCENT,
        PassageReviewState::NeedsReview => WARNING,
        PassageReviewState::Reviewed => TEXT,
    }
}

fn format_seconds(time_us: i64, decimal_places: usize) -> String {
    let scale = 10_i128.pow(decimal_places as u32);
    let time = i128::from(time_us);
    let rounded = if time >= 0 {
        (time * scale + 500_000) / 1_000_000
    } else {
        -((-time * scale + 500_000) / 1_000_000)
    };
    let magnitude = rounded.abs();
    let sign = if rounded < 0 { "-" } else { "" };
    if decimal_places == 0 {
        format!("{sign}{}", magnitude / scale)
    } else {
        format!(
            "{sign}{}.{:0width$}",
            magnitude / scale,
            magnitude % scale,
            width = decimal_places,
        )
    }
}

fn format_seconds_trimmed(time_us: i64, decimal_places: usize) -> String {
    let mut value = format_seconds(time_us, decimal_places);
    if value.contains('.') {
        while value.ends_with('0') {
            value.pop();
        }
        if value.ends_with('.') {
            value.pop();
        }
    }
    value
}

fn format_time_range(
    start_us: i64,
    end_us: i64,
    minimum_precision: usize,
    trim_zeroes: bool,
) -> String {
    let minimum_precision = minimum_precision.min(6);
    let precision = if end_us > start_us {
        (minimum_precision..=6)
            .find(|precision| {
                format_seconds(start_us, *precision) != format_seconds(end_us, *precision)
            })
            .unwrap_or(6)
    } else {
        minimum_precision
    };
    let format = |time_us| {
        if trim_zeroes {
            format_seconds_trimmed(time_us, precision)
        } else {
            format_seconds(time_us, precision)
        }
    };
    format!("{}–{}", format(start_us), format(end_us))
}

fn text_motion_templates_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        ui.label("Ouvre une composition pour utiliser les modèles.");
        return;
    };
    let passages = composition.text_audio.passages.clone();
    let composition_duration = composition.duration_us();
    if !editor_ui.text_motion_template_target_touched {
        editor_ui.text_motion_template_passage_id = editor_ui
            .text_audio_selected_passage
            .as_ref()
            .filter(|id| passages.iter().any(|passage| &passage.passage_id == *id))
            .cloned()
            .or_else(|| passages.first().map(|passage| passage.passage_id.clone()));
    } else if editor_ui
        .text_motion_template_passage_id
        .as_ref()
        .is_some_and(|id| !passages.iter().any(|passage| &passage.passage_id == id))
    {
        editor_ui.text_motion_template_passage_id = None;
        editor_ui.text_motion_template_token_id = None;
        editor_ui.text_motion_template_target_touched = false;
    }
    if !editor_ui.text_motion_template_duration_seconds.is_finite()
        || editor_ui.text_motion_template_duration_seconds <= 0.0
    {
        editor_ui.text_motion_template_duration_seconds = 3.0;
    }
    let selected_passage = editor_ui
        .text_motion_template_passage_id
        .as_deref()
        .and_then(|id| passages.iter().find(|passage| passage.passage_id == id))
        .cloned();
    let selected_template_id = if editor_ui.text_motion_template_id.is_empty() {
        text_motion_template_catalog()
            .ok()
            .and_then(|catalog| catalog.templates.first().map(|template| template.id.clone()))
            .unwrap_or_else(|| "kinetic_word_2d".into())
    } else {
        editor_ui.text_motion_template_id.clone()
    };
    editor_ui
        .text_motion_template_id
        .clone_from(&selected_template_id);
    let catalog = match text_motion_template_catalog() {
        Ok(catalog) => catalog,
        Err(error) => {
            ui.colored_label(ERROR, error);
            return;
        }
    };
    ui.label(
        egui::RichText::new(format!("MODÈLES DE TEXTE ANIMÉ · {}", catalog.templates.len()))
            .small()
            .strong()
            .color(ACCENT),
    );
    ui.small("La sélection n’altère pas le montage. Prévisualise, puis applique si le mouvement sert le message.");
    ui.add_space(5.0);

    let preview_active = editor_ui.text_motion_template_preview.is_some();
    let compact_template_choices = ui.available_width() >= 360.0;
    let mut selected_id = editor_ui.text_motion_template_id.clone();
    if compact_template_choices {
        let choice_width = ((ui.available_width() - 32.0) / 3.0).max(96.0);
        ui.horizontal_wrapped(|ui| {
            for template in &catalog.templates {
                let selected = selected_id == template.id;
                let response = ui.add_enabled(
                    !preview_active,
                    egui::Button::selectable(
                        selected,
                        egui::RichText::new(format!("{}\n{}", template.name_fr, template.summary_fr))
                            .size(11.0)
                            .color(if selected { TEXT } else { TEXT_MUTED }),
                    )
                    .wrap()
                    .min_size(egui::vec2(choice_width, 64.0)),
                );
                if response.clicked() {
                    selected_id.clone_from(&template.id);
                }
            }
        });
    } else {
        for template in &catalog.templates {
            let selected = selected_id == template.id;
            let response = ui.add_sized(
                egui::vec2(ui.available_width(), 52.0),
                egui::Button::selectable(
                    selected,
                    egui::RichText::new(format!("{}\n{}", template.name_fr, template.summary_fr))
                        .size(11.0)
                        .color(if selected { TEXT } else { TEXT_MUTED }),
                )
                .wrap(),
            );
            if response.clicked() {
                selected_id.clone_from(&template.id);
            }
        }
    }
    editor_ui.text_motion_template_id.clone_from(&selected_id);
    let Some(template) = catalog
        .templates
        .iter()
        .find(|template| template.id == selected_id)
    else {
        ui.colored_label(ERROR, "Le modèle sélectionné est absent du catalogue.");
        return;
    };
    ui.add_space(3.0);
    ui.collapsing("Détails du modèle", |ui| {
        ui.label(egui::RichText::new(&template.intent_fr).strong());
        ui.small(egui::RichText::new(format!("À utiliser : {}", template.use_when_fr)).color(TEXT_MUTED));
        ui.small(
            egui::RichText::new(format!(
                "Chorégraphie · {}",
                template.choreography_fr.join(" → ")
            ))
            .color(TEXT_MUTED),
        );
        ui.small(egui::RichText::new(&template.qualification).color(TEXT_MUTED));
    });

    let selected_label = selected_passage
        .as_ref()
        .map(|passage| format!("Passage · {} · {:.2}–{:.2} s", passage.text, passage.start_us as f64 / 1_000_000.0, passage.end_us as f64 / 1_000_000.0))
        .unwrap_or_else(|| "Texte indépendant · minutage à fournir".into());
    let mut next_passage_id = editor_ui.text_motion_template_passage_id.clone();
    ui.add_enabled_ui(!preview_active, |ui| {
        egui::ComboBox::from_id_salt("text-motion-template-target-passage")
            .width(ui.available_width())
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next_passage_id, None, "Texte indépendant");
                for passage in &passages {
                    ui.selectable_value(
                        &mut next_passage_id,
                        Some(passage.passage_id.clone()),
                        format!(
                            "{} · {:.2}–{:.2} s",
                            passage.text,
                            passage.start_us as f64 / 1_000_000.0,
                            passage.end_us as f64 / 1_000_000.0
                        ),
                    );
                }
            });
    });
    if next_passage_id != editor_ui.text_motion_template_passage_id {
        editor_ui.text_motion_template_passage_id = next_passage_id;
        editor_ui.text_motion_template_target_touched = true;
        editor_ui.text_motion_template_token_id = None;
        editor_ui.text_motion_template_text.clear();
    }

    let is_list = template.id == "sequenced_list";
    if is_list {
        ui.label(egui::RichText::new("Éléments · une ligne par élément").small().strong());
        ui.add_enabled(
            !preview_active,
            egui::TextEdit::multiline(&mut editor_ui.text_motion_template_items)
                .desired_rows(3)
                .hint_text("Ex. Facile à ouvrir\nÀ emporter\nÀ partager"),
        );
    } else if let Some(passage) = selected_passage.as_ref() {
        ui.label(egui::RichText::new("Texte source du passage").small().strong());
        ui.label(egui::RichText::new(&passage.text).color(TEXT_MUTED));
        ui.add_enabled(
            !preview_active,
            egui::TextEdit::singleline(&mut editor_ui.text_motion_template_text)
                .hint_text("Optionnel · reformuler pour le texte graphique"),
        );
        let token_compatible_text = editor_ui.text_motion_template_text.trim().is_empty()
            || editor_ui.text_motion_template_text.trim() == passage.text.trim();
        if !token_compatible_text {
            editor_ui.text_motion_template_token_id = None;
        }
        if template.id == "kinetic_word_2d" && !passage.tokens.is_empty() && token_compatible_text {
            let mut token_id = editor_ui.text_motion_template_token_id.clone();
            let token_label = token_id
                .as_deref()
                .and_then(|id| passage.tokens.iter().find(|token| token.token_id == id))
                .map(|token| format!("Mot accentué · {}", token.text))
                .unwrap_or_else(|| "Accent défini dans le passage, sinon phrase entière".into());
            ui.add_enabled_ui(!preview_active, |ui| {
                egui::ComboBox::from_id_salt("text-motion-template-token")
                    .width(ui.available_width())
                    .selected_text(token_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut token_id, None, "Accent défini dans le passage");
                        for token in &passage.tokens {
                            ui.selectable_value(
                                &mut token_id,
                                Some(token.token_id.clone()),
                                format!("{} · {:.2} s", token.text, token.start_us as f64 / 1_000_000.0),
                            );
                        }
                    });
            });
            editor_ui.text_motion_template_token_id = token_id;
        } else if template.id == "kinetic_word_2d" && !passage.tokens.is_empty() {
            ui.small("L’accent mot à mot reste disponible si le texte reprend exactement le passage.");
        }
    } else {
        ui.label(egui::RichText::new("Texte graphique à afficher").small().strong());
        ui.add_enabled(
            !preview_active,
            egui::TextEdit::multiline(&mut editor_ui.text_motion_template_text)
                .desired_rows(3)
                .hint_text("Écris le texte exact qui apparaîtra à l’écran…"),
        );
    }

    if selected_passage.is_none() {
        let maximum_start = (composition_duration as f64 / 1_000_000.0).max(30.0);
        ui.add_enabled(
            !preview_active,
            egui::Slider::new(
                &mut editor_ui.text_motion_template_start_seconds,
                0.0..=maximum_start,
            )
            .text("Départ · s"),
        );
    }
    let maximum_duration = selected_passage.as_ref().map_or(15.0, |passage| {
        ((passage.end_us.saturating_sub(passage.start_us)) as f64 / 1_000_000.0)
            .clamp(0.1, 15.0)
    });
    editor_ui.text_motion_template_duration_seconds = editor_ui
        .text_motion_template_duration_seconds
        .clamp(0.1, maximum_duration);
    ui.add_enabled(
        !preview_active,
        egui::Slider::new(
            &mut editor_ui.text_motion_template_duration_seconds,
            0.1..=maximum_duration,
        )
        .text("Durée · s"),
    );

    if let Some(message) = editor_ui.text_motion_template_message.as_deref() {
        ui.colored_label(if message.starts_with("Erreur :") { ERROR } else { TEXT_MUTED }, message);
    }

    let mut preview_requested = false;
    let mut cancel_requested = false;
    let mut apply_requested = false;
    let input_ready = if is_list {
        (2..=8)
            .contains(&editor_ui.text_motion_template_items.lines().filter(|line| !line.trim().is_empty()).count())
    } else {
        selected_passage
            .as_ref()
            .is_some_and(|passage| !passage.text.trim().is_empty())
            || !editor_ui.text_motion_template_text.trim().is_empty()
    };
    if preview_active {
        ui.add_space(4.0);
        if let Some(preview) = editor_ui.text_motion_template_preview.as_ref() {
            ui.label(
                egui::RichText::new(format!(
                    "Aperçu temporaire · {:.2}–{:.2} s · le montage reste intact",
                    preview.start_us as f64 / 1_000_000.0,
                    preview.end_us as f64 / 1_000_000.0
                ))
                .color(ACCENT)
                .strong(),
            );
        }
        ui.horizontal(|ui| {
            cancel_requested = ui.button("Arrêter l’aperçu").clicked();
            apply_requested = ui
                .add_enabled(
                    !workspace.composition.dirty && !workspace.composition.saving,
                    egui::Button::new("Appliquer ce modèle").fill(ACCENT),
                )
                .clicked();
        });
    } else {
        let can_preview = !workspace.composition.dirty
            && !workspace.composition.saving
            && !workspace.composition.loading
            && !workspace.composition.proposal_preview_read_only
            && !workspace.composition_render.running()
            && !workspace.is_playing
            && input_ready;
        preview_requested = ui
            .add_enabled(
                can_preview,
                egui::Button::new("Prévisualiser dans le lecteur partagé").fill(ACCENT),
            )
            .clicked();
        if !can_preview {
            ui.small(if !input_ready {
                if is_list {
                    "Ajoute de 2 à 8 lignes distinctes avant l’aperçu."
                } else {
                    "Choisis un passage ou écris le texte à afficher."
                }
            } else {
                "Enregistre le montage et arrête la lecture avant l’aperçu."
            });
        }
    }

    if cancel_requested {
        stop_text_motion_template_preview(workspace, editor_ui);
    } else if apply_requested {
        apply_text_motion_template_preview(workspace, editor_ui);
    } else if preview_requested {
        begin_text_motion_template_preview(ctx, workspace, editor_ui, &template.id);
    }
}

fn begin_text_motion_template_preview(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    template_id: &str,
) {
    if workspace.composition.dirty
        || workspace.composition.saving
        || workspace.composition.loading
        || workspace.composition.proposal_preview_read_only
        || workspace.composition_render.running()
        || editor_ui.creative_proposal_preview.is_some()
    {
        editor_ui.text_motion_template_message =
            Some("Erreur : enregistre le montage et termine les opérations en cours avant l’aperçu.".into());
        return;
    }
    let Some(original) = workspace.composition.active.as_ref().cloned() else {
        editor_ui.text_motion_template_message = Some("Erreur : aucune composition active.".into());
        return;
    };
    let (operation, start_us, end_us) = match build_text_motion_template_operation(workspace, editor_ui, template_id) {
        Ok(operation) => operation,
        Err(error) => {
            editor_ui.text_motion_template_message = Some(format!("Erreur : {error}"));
            return;
        }
    };
    let mut playback_composition = original.clone();
    if let Err(error) = playback_composition.apply_text_audio_edits(std::slice::from_ref(&operation)) {
        editor_ui.text_motion_template_message = Some(format!("Erreur : {error}"));
        return;
    }
    playback_composition.revision = original.revision.saturating_add(1);
    playback_composition.updated_at_ms = original.updated_at_ms.saturating_add(1);
    set_playhead(workspace, start_us);
    workspace.composition.proposal_preview_read_only = true;
    workspace.is_playing = true;
    editor_ui.text_motion_template_preview = Some(TextMotionTemplatePreviewSession {
        project_id: original.project_id,
        composition_id: original.composition_id,
        source_revision: original.revision,
        source_edit_revision: workspace.composition.edit_revision(),
        start_us,
        end_us,
        operation,
        playback_composition,
    });
    editor_ui.text_motion_template_message =
        Some("Aperçu lancé sur une copie temporaire de la composition.".into());
    ctx.request_repaint();
}

fn operation_template_window(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
) -> Result<(i64, i64), String> {
    let active = workspace
        .composition
        .active
        .as_ref()
        .ok_or("Aucune composition active.")?;
    let (start_us, maximum_duration_us) = if let Some(passage) = editor_ui
        .text_motion_template_passage_id
        .as_deref()
        .and_then(|id| active.text_audio.passages.iter().find(|passage| passage.passage_id == id))
    {
        (passage.start_us, passage.end_us.saturating_sub(passage.start_us))
    } else {
        let start_us = (editor_ui.text_motion_template_start_seconds.max(0.0) * 1_000_000.0)
            .round() as i64;
        let duration_us = (editor_ui.text_motion_template_duration_seconds.max(0.0)
            * 1_000_000.0)
            .round() as i64;
        (start_us, duration_us)
    };
    let duration_us = ((editor_ui.text_motion_template_duration_seconds.max(0.0) * 1_000_000.0)
        .round() as i64)
        .min(maximum_duration_us);
    if duration_us <= 0 {
        return Err("La durée du modèle doit être supérieure à zéro.".into());
    }
    Ok((start_us, start_us.saturating_add(duration_us)))
}

fn build_text_motion_template_operation(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
    template_id: &str,
) -> Result<(TextAudioEdit, i64, i64), String> {
    workspace
        .composition
        .active
        .as_ref()
        .ok_or("Aucune composition active.")?;
    let mut parameters = serde_json::Map::new();
    let (start_us, end_us) = operation_template_window(workspace, editor_ui)?;
    if let Some(passage_id) = editor_ui.text_motion_template_passage_id.as_deref() {
        parameters.insert("passage_id".into(), serde_json::Value::String(passage_id.into()));
        if template_id != "sequenced_list"
            && !editor_ui.text_motion_template_text.trim().is_empty()
        {
            parameters.insert(
                "text".into(),
                serde_json::Value::String(editor_ui.text_motion_template_text.clone()),
            );
        }
        if template_id == "kinetic_word_2d" {
            if let Some(token_id) = editor_ui.text_motion_template_token_id.as_deref() {
                parameters.insert("token_id".into(), serde_json::Value::String(token_id.into()));
            }
        }
    }
    if template_id == "sequenced_list" {
        let items = editor_ui
            .text_motion_template_items
            .lines()
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        parameters.insert("items".into(), serde_json::json!(items));
    } else if editor_ui.text_motion_template_passage_id.is_none()
        || !editor_ui.text_motion_template_text.trim().is_empty()
    {
        parameters.insert(
            "text".into(),
            serde_json::Value::String(editor_ui.text_motion_template_text.clone()),
        );
    }
    parameters.insert("start_us".into(), serde_json::json!(start_us));
    parameters.insert("duration_us".into(), serde_json::json!(end_us - start_us));
    let operation = TextAudioEdit::ApplyMotionTemplate {
        template_id: template_id.into(),
        instance_id: Some(uuid::Uuid::new_v4().simple().to_string()),
        parameters: serde_json::Value::Object(parameters),
    };
    Ok((operation, start_us, end_us))
}

fn stop_text_motion_template_preview(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if editor_ui.text_motion_template_preview.take().is_some() {
        workspace.composition.proposal_preview_read_only = false;
        workspace.is_playing = false;
        editor_ui.text_motion_template_message = Some("Aperçu arrêté; la composition n’a pas été modifiée.".into());
    }
}

fn apply_text_motion_template_preview(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(preview) = editor_ui.text_motion_template_preview.take() else {
        return;
    };
    let still_current = workspace.project_id == preview.project_id
        && workspace.composition.active.as_ref().is_some_and(|active| {
            active.project_id == preview.project_id
                && active.composition_id == preview.composition_id
                && active.revision == preview.source_revision
        })
        && workspace.composition.edit_revision() == preview.source_edit_revision
        && !workspace.composition.dirty
        && !workspace.composition.saving;
    workspace.composition.proposal_preview_read_only = false;
    workspace.is_playing = false;
    if !still_current {
        editor_ui.text_motion_template_message = Some(
            "Erreur : l’aperçu est périmé; actualise le montage avant d’appliquer le modèle.".into(),
        );
        return;
    }
    editor_ui.text_motion_template_message =
        Some("Modèle appliqué. Tu peux l’annuler dans l’historique du Studio.".into());
    let existing_clip_ids = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .text_clips
                .iter()
                .map(|clip| clip.clip_id.clone())
                .collect::<std::collections::HashSet<_>>()
        })
        .unwrap_or_default();
    let newly_created_clip_id = preview
        .playback_composition
        .text_clips
        .iter()
        .find(|clip| !existing_clip_ids.contains(&clip.clip_id))
        .map(|clip| clip.clip_id.clone());
    let preview_start_us = preview.start_us;
    apply_edit(workspace, preview.operation);
    if let Some(clip_id) = newly_created_clip_id.filter(|clip_id| {
        workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| composition.text_clips.iter().any(|clip| clip.clip_id == *clip_id))
    }) {
        workspace.composition.select_clip(Some(clip_id));
        set_playhead(workspace, preview_start_us);
    }
}

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    panel(ui, "text-audio-inspector-scroll", "INSPECTEUR", |ui| {
        if workspace.composition.proposal_preview_read_only
            && editor_ui.text_motion_template_preview.is_some()
        {
            ui.small("L’Inspecteur reste en lecture seule pendant l’aperçu du modèle.");
        } else {
            egui::CollapsingHeader::new("Système créatif")
                .default_open(true)
                .show(ui, |ui| {
                    super::editing_studio_creative_system_ui::creative_system_section(
                        ui, ctx, workspace, editor_ui,
                    )
                });
            ui.collapsing("Compréhension", |ui| {
                understanding_section(ui, workspace, editor_ui)
            });
            ui.collapsing("Texte & mouvement", |ui| {
                text_motion_section(ui, workspace, editor_ui)
            });
            ui.collapsing("Son", |ui| sound_section(ui, workspace, editor_ui));
            ui.collapsing("Revue", |ui| review_section(ui, workspace, editor_ui));
        }
    });
}

fn understanding_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(passage) = selected_passage(workspace, editor_ui) else {
        ui.label("Sélectionne un passage dans le script ou la partition.");
        return;
    };
    ui.label(egui::RichText::new(&passage.text).strong());
    let selected_tokens = if let Some(group_id) = editor_ui.text_audio_selected_group.as_deref() {
        passage
            .tokens
            .iter()
            .filter(|token| token.group_id.as_deref() == Some(group_id))
            .map(|token| token.token_id.clone())
            .collect::<Vec<_>>()
    } else {
        editor_ui
            .text_audio_selected_token
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    };
    if !selected_tokens.is_empty() {
        let accent_index = passage
            .accents
            .iter()
            .position(|accent| accent.token_ids == selected_tokens);
        let mut is_accent = accent_index.is_some();
        if ui
            .checkbox(
                &mut is_accent,
                "Accent de sens pour le mot ou groupe sélectionné",
            )
            .changed()
        {
            let mut updated = passage.clone();
            if is_accent {
                updated.accents.push(TextAccent {
                    token_ids: selected_tokens.clone(),
                    reason: String::new(),
                });
            } else {
                updated
                    .accents
                    .retain(|accent| accent.token_ids != selected_tokens);
            }
            apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
        }
        if let Some(index) = accent_index {
            let mut reason = passage.accents[index].reason.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut reason)
                        .hint_text("Pourquoi accentuer ce mot ou ce groupe ?"),
                )
                .changed()
            {
                let mut updated = passage.clone();
                updated.accents[index].reason = reason;
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
        }
    } else {
        ui.small("Sélectionne un mot ou un groupe pour annoter son accent de sens.");
    }
    let mut intent = passage.intent.clone();
    if ui
        .add(
            egui::TextEdit::multiline(&mut intent)
                .desired_rows(2)
                .hint_text("Intention et sens à faire comprendre"),
        )
        .changed()
    {
        let mut updated = passage.clone();
        updated.intent = intent;
        apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
    }
    let mut notes = passage.placement_notes.clone();
    if ui
        .add(
            egui::TextEdit::multiline(&mut notes)
                .desired_rows(2)
                .hint_text("Placement selon le contexte visuel"),
        )
        .changed()
    {
        let mut updated = passage.clone();
        updated.placement_notes = notes;
        apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
    }
    ui.label(format!(
        "Timing {} · {:.2}–{:.2} s",
        timing_label(passage.timing_source),
        seconds(passage.start_us),
        seconds(passage.end_us)
    ));
    let mut passage_start = seconds(passage.start_us);
    let mut passage_end = seconds(passage.end_us);
    ui.horizontal_wrapped(|ui| {
        ui.label("Début s");
        ui.add(
            egui::DragValue::new(&mut passage_start)
                .speed(0.05)
                .range(0.0..=21_600.0),
        );
        ui.label("Fin s");
        ui.add(
            egui::DragValue::new(&mut passage_end)
                .speed(0.05)
                .range(0.001..=21_600.0),
        );
    });
    if (passage_start - seconds(passage.start_us)).abs() > f64::EPSILON
        || (passage_end - seconds(passage.end_us)).abs() > f64::EPSILON
    {
        let start_us = (passage_start.max(0.0) * 1_000_000.0).round() as i64;
        let end_us = (passage_end.max(0.001) * 1_000_000.0).round() as i64;
        if end_us > start_us {
            let mut updated = passage.clone();
            retime_passage(&mut updated, start_us, end_us);
            apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
        }
    }
    let mut state = passage.review_state;
    egui::ComboBox::from_id_salt("text-audio-review-state")
        .selected_text(state.label())
        .show_ui(ui, |ui| {
            for candidate in [
                PassageReviewState::ToPrepare,
                PassageReviewState::InProgress,
                PassageReviewState::NeedsReview,
                PassageReviewState::Reviewed,
            ] {
                ui.selectable_value(&mut state, candidate, candidate.label());
            }
        });
    if state != passage.review_state {
        apply_edit(
            workspace,
            TextAudioEdit::SetReviewState {
                passage_id: passage.passage_id.clone(),
                state,
            },
        );
    }
    if ui.small_button("Ajouter des mots à temps estimé").clicked() {
        let words = passage.text.split_whitespace().collect::<Vec<_>>();
        let count = words.len().max(1) as i64;
        let span = (passage.end_us - passage.start_us).max(count);
        let mut cursor = passage.start_us;
        let mut updated = passage.clone();
        updated.tokens = words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                let start = passage.start_us + span * index as i64 / count;
                let end = passage.start_us + span * (index as i64 + 1) / count;
                cursor = end;
                TextToken {
                    token_id: uuid::Uuid::new_v4().to_string(),
                    text: (*word).to_owned(),
                    start_us: start,
                    end_us: end.max(start + 1),
                    timing_source: TimingSource::Estimated,
                    group_id: None,
                }
            })
            .collect();
        let _ = cursor;
        updated.review_state = PassageReviewState::NeedsReview;
        apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
    }
    if let Some(token_id) = editor_ui.text_audio_selected_token.clone() {
        if let Some(token) = passage
            .tokens
            .iter()
            .find(|token| token.token_id == token_id)
        {
            ui.separator();
            ui.label(format!(
                "Mot sélectionné · {} · {}",
                token.text,
                timing_label(token.timing_source)
            ));
            let mut group = token.group_id.clone().unwrap_or_default();
            if ui.text_edit_singleline(&mut group).changed() {
                let mut updated = passage.clone();
                if let Some(selected) = updated
                    .tokens
                    .iter_mut()
                    .find(|item| item.token_id == token_id)
                {
                    selected.group_id = (!group.trim().is_empty()).then_some(group);
                }
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
            let mut token_start = seconds(token.start_us);
            let mut token_end = seconds(token.end_us);
            ui.horizontal(|ui| {
                ui.label("Mot début s");
                ui.add(egui::DragValue::new(&mut token_start).speed(0.01));
                ui.label("fin s");
                ui.add(egui::DragValue::new(&mut token_end).speed(0.01));
            });
            if (token_start - seconds(token.start_us)).abs() > f64::EPSILON
                || (token_end - seconds(token.end_us)).abs() > f64::EPSILON
            {
                let lower = passage.start_us as f64 / 1_000_000.0;
                let upper = passage.end_us as f64 / 1_000_000.0;
                token_start = token_start.clamp(lower, upper - 0.000001);
                token_end = token_end.clamp(token_start + 0.000001, upper);
                let mut updated = passage.clone();
                if let Some(selected) = updated
                    .tokens
                    .iter_mut()
                    .find(|item| item.token_id == token_id)
                {
                    selected.start_us = (token_start * 1_000_000.0).round() as i64;
                    selected.end_us = (token_end * 1_000_000.0).round() as i64;
                    selected.timing_source = TimingSource::Imported;
                }
                apply_edit(workspace, TextAudioEdit::UpsertPassage { passage: updated });
            }
        }
    }
}

fn text_motion_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let selected_clip = workspace.composition.selected_clip_id.clone();
    let clip = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected_clip.as_deref().and_then(|id| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == id)
                    .cloned()
            })
        });
    let Some(clip) = clip else {
        ui.label("Sélectionne un clip texte ou crée un titre dans Montage vidéo.");
        return;
    };
    let mut text = clip.text.clone();
    if ui
        .add(
            egui::TextEdit::multiline(&mut text)
                .desired_rows(3)
                .hint_text("Texte affiché"),
        )
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-clip-text");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.text = text;
        }
        workspace.composition.mark_changed();
    }
    let mut font_size = clip.font_size_px;
    if ui
        .add(egui::Slider::new(&mut font_size, 8.0..=240.0).text("Taille px"))
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-font-size");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.font_size_px = font_size;
        }
        workspace.composition.mark_changed();
    }
    let mut treatment = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .text_audio
                .treatments
                .iter()
                .find(|item| item.clip_id == clip.clip_id)
                .cloned()
        })
        .unwrap_or_else(|| {
            let mut treatment = TextTreatment::neutral_for_clip(&clip.clip_id);
            treatment.font_weight = if clip.bold { 700 } else { 400 };
            treatment
        });
    egui::ComboBox::from_id_salt("text-audio-role")
        .selected_text(format!("Rôle · {:?}", treatment.role))
        .show_ui(ui, |ui| {
            for role in [TextRole::Narration, TextRole::Subtitle, TextRole::Graphic] {
                ui.selectable_value(&mut treatment.role, role, format!("{:?}", role));
            }
        });
    ui.horizontal(|ui| {
        ui.label("Police");
        ui.text_edit_singleline(treatment.font_family.get_or_insert_with(String::new));
    });
    ui.add(egui::Slider::new(&mut treatment.font_weight, 100..=900).text("Graisse"));
    ui.add(egui::Slider::new(&mut treatment.line_height, 0.7..=2.2).text("Interligne"));
    ui.add(egui::Slider::new(&mut treatment.letter_spacing_px, -8.0..=24.0).text("Espacement"));
    ui.add(
        egui::Slider::new(&mut treatment.max_width_percent, 20.0..=100.0).text("Largeur du bloc %"),
    );
    let mut wrapped = treatment.wrap;
    if ui
        .checkbox(&mut wrapped, "Retours à la ligne automatiques")
        .changed()
    {
        treatment.wrap = wrapped;
    }
    let mut outlined = treatment.outline.is_some();
    if ui.checkbox(&mut outlined, "Contour du texte").changed() {
        treatment.outline = outlined.then_some(OutlineStyle {
            color_hex: "#101719".into(),
            width_px: 3.0,
        });
    }
    if let Some(outline) = treatment.outline.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur contour");
            ui.text_edit_singleline(&mut outline.color_hex);
        });
        ui.add(egui::Slider::new(&mut outline.width_px, 0.0..=16.0).text("Épaisseur contour"));
    }
    let mut backgrounded = treatment.background.is_some();
    if ui
        .checkbox(&mut backgrounded, "Fond derrière le texte")
        .changed()
    {
        treatment.background = backgrounded.then_some(BackgroundStyle {
            color_hex: "#101719CC".into(),
            padding_x_px: 16.0,
            padding_y_px: 10.0,
            radius_px: 8.0,
        });
    }
    if let Some(background) = treatment.background.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur fond");
            ui.text_edit_singleline(&mut background.color_hex);
        });
        ui.add(
            egui::Slider::new(&mut background.padding_x_px, 0.0..=80.0).text("Marge horizontale"),
        );
        ui.add(egui::Slider::new(&mut background.padding_y_px, 0.0..=80.0).text("Marge verticale"));
        ui.add(egui::Slider::new(&mut background.radius_px, 0.0..=80.0).text("Arrondi fond"));
    }
    let mut framed = treatment.frame.is_some();
    if ui.checkbox(&mut framed, "Cadre attaché au texte").changed() {
        treatment.frame = if framed {
            Some(FrameStyle {
                color_hex: "#FFFFFF".into(),
                width_px: 2.0,
                padding_px: 18.0,
                radius_px: 10.0,
            })
        } else {
            None
        };
    }
    if let Some(frame) = treatment.frame.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur cadre");
            ui.text_edit_singleline(&mut frame.color_hex);
        });
        ui.add(egui::Slider::new(&mut frame.width_px, 0.5..=16.0).text("Trait cadre px"));
        ui.add(egui::Slider::new(&mut frame.padding_px, 0.0..=64.0).text("Marge cadre px"));
        ui.add(egui::Slider::new(&mut frame.radius_px, 0.0..=64.0).text("Arrondi cadre px"));
    }
    let mut shadowed = treatment.shadow.is_some();
    if ui.checkbox(&mut shadowed, "Ombre").changed() {
        treatment.shadow = if shadowed {
            Some(ShadowStyle {
                color_hex: "#000000".into(),
                blur_px: 5.0,
                offset_x_px: 0.0,
                offset_y_px: 2.0,
            })
        } else {
            None
        };
    }
    if let Some(shadow) = treatment.shadow.as_mut() {
        ui.horizontal(|ui| {
            ui.label("Couleur ombre");
            ui.text_edit_singleline(&mut shadow.color_hex);
        });
        ui.add(egui::Slider::new(&mut shadow.blur_px, 0.0..=64.0).text("Flou ombre px"));
        ui.add(egui::Slider::new(&mut shadow.offset_x_px, -64.0..=64.0).text("Décalage ombre X"));
        ui.add(egui::Slider::new(&mut shadow.offset_y_px, -64.0..=64.0).text("Décalage ombre Y"));
    }
    if ui.button("Enregistrer le traitement").clicked() {
        apply_edit(
            workspace,
            TextAudioEdit::SetTreatment {
                treatment: treatment.clone(),
            },
        );
    }

    let mut text_color = clip.color_hex.clone();
    if ui
        .horizontal(|ui| {
            ui.label("Couleur texte");
            ui.text_edit_singleline(&mut text_color)
        })
        .inner
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-color");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.color_hex = text_color;
        }
        workspace.composition.mark_changed();
    }
    let mut x = clip.x_percent;
    let mut y = clip.y_percent;
    let changed_x = ui
        .add(egui::Slider::new(&mut x, 0.0..=100.0).text("Position X %"))
        .changed();
    let changed_y = ui
        .add(egui::Slider::new(&mut y, 0.0..=100.0).text("Position Y %"))
        .changed();
    if changed_x || changed_y {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-position");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.x_percent = x;
            current.y_percent = y;
        }
        workspace.composition.mark_changed();
    }
    let mut alignment = clip.alignment;
    egui::ComboBox::from_id_salt("text-audio-alignment")
        .selected_text(format!("Alignement · {:?}", alignment))
        .show_ui(ui, |ui| {
            for option in [
                crate::editing_studio::TextAlignment::Left,
                crate::editing_studio::TextAlignment::Center,
                crate::editing_studio::TextAlignment::Right,
            ] {
                ui.selectable_value(&mut alignment, option, format!("{:?}", option));
            }
        });
    if alignment != clip.alignment {
        workspace.composition.snapshot_undo();
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .text_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.alignment = alignment;
        }
        workspace.composition.mark_changed();
    }

    ui.separator();
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("text-audio-recipe")
            .selected_text(
                editor_ui
                    .text_audio_recipe
                    .map_or("Recette…".to_owned(), |recipe| format!("{:?}", recipe)),
            )
            .show_ui(ui, |ui| {
                for recipe in TextRecipe::all() {
                    ui.selectable_value(
                        &mut editor_ui.text_audio_recipe,
                        Some(recipe),
                        format!("{:?}", recipe),
                    );
                }
            });
        let mut duration = editor_ui
            .text_audio_recipe_duration_frames
            .unwrap_or(18)
            .clamp(2, 90);
        if ui
            .add(egui::Slider::new(&mut duration, 2..=90).text("Entrée images"))
            .changed()
        {
            editor_ui.text_audio_recipe_duration_frames = Some(duration);
        }
        if ui.button("Appliquer").clicked() {
            if let Some(recipe) = editor_ui.text_audio_recipe {
                let target = match recipe {
                    TextRecipe::WordReveal | TextRecipe::WordEmphasis
                        if editor_ui.text_audio_selected_token.is_some() =>
                    {
                        TextAnimationTarget::Token
                    }
                    TextRecipe::GroupReveal if editor_ui.text_audio_selected_group.is_some() => {
                        TextAnimationTarget::Group
                    }
                    _ => TextAnimationTarget::Block,
                };
                let target_id = match target {
                    TextAnimationTarget::Token => editor_ui.text_audio_selected_token.clone(),
                    TextAnimationTarget::Group => editor_ui.text_audio_selected_group.clone(),
                    TextAnimationTarget::Block => None,
                };
                let fps = workspace.composition.active.as_ref().unwrap().fps_num as f64
                    / workspace
                        .composition
                        .active
                        .as_ref()
                        .unwrap()
                        .fps_den
                        .max(1) as f64;
                let clip_frames =
                    ((clip.duration_us as f64 / 1_000_000.0 * fps).round() as u32).max(2);
                let mut targets = vec![(target, target_id)];
                if let Some(passage) = selected_passage(workspace, editor_ui) {
                    match recipe {
                        TextRecipe::WordReveal | TextRecipe::WordEmphasis
                            if editor_ui.text_audio_selected_token.is_none() =>
                        {
                            let tokens = passage
                                .tokens
                                .iter()
                                .map(|token| token.token_id.clone())
                                .collect::<Vec<_>>();
                            if !tokens.is_empty() {
                                targets = tokens
                                    .into_iter()
                                    .map(|id| (TextAnimationTarget::Token, Some(id)))
                                    .collect();
                            }
                        }
                        TextRecipe::GroupReveal
                            if editor_ui.text_audio_selected_group.is_none() =>
                        {
                            let mut groups = passage
                                .tokens
                                .iter()
                                .filter_map(|token| token.group_id.clone())
                                .collect::<Vec<_>>();
                            groups.sort();
                            groups.dedup();
                            if !groups.is_empty() {
                                targets = groups
                                    .into_iter()
                                    .map(|id| (TextAnimationTarget::Group, Some(id)))
                                    .collect();
                            }
                        }
                        _ => {}
                    }
                }
                let intro = duration.min((clip_frames / 3).max(1));
                let outro = clip_frames
                    .saturating_sub(intro)
                    .max(intro.saturating_add(1));
                let mut animations = Vec::with_capacity(targets.len());
                for (target, target_id) in targets {
                    let mut keys = Vec::new();
                    let push = |keys: &mut Vec<TextAnimationKey>,
                                property,
                                frame,
                                value,
                                interpolation: &str| {
                        keys.push(TextAnimationKey {
                            property,
                            frame,
                            value,
                            interpolation: interpolation.into(),
                        });
                    };
                    match recipe {
                        TextRecipe::Fade => {
                            push(
                                &mut keys,
                                TextAnimationProperty::Opacity,
                                0,
                                0.0,
                                "cubic_bezier",
                            );
                            push(
                                &mut keys,
                                TextAnimationProperty::Opacity,
                                intro,
                                1.0,
                                "cubic_bezier",
                            );
                            if outro < clip_frames {
                                push(
                                    &mut keys,
                                    TextAnimationProperty::Opacity,
                                    outro,
                                    1.0,
                                    "hold",
                                );
                            }
                            push(
                                &mut keys,
                                TextAnimationProperty::Opacity,
                                clip_frames,
                                0.0,
                                "cubic_bezier",
                            );
                        }
                        TextRecipe::Slide => {
                            push(
                                &mut keys,
                                TextAnimationProperty::PositionY,
                                0,
                                -90.0,
                                "cubic_bezier",
                            );
                            push(
                                &mut keys,
                                TextAnimationProperty::PositionY,
                                intro,
                                0.0,
                                "cubic_bezier",
                            );
                            if outro < clip_frames {
                                push(
                                    &mut keys,
                                    TextAnimationProperty::PositionY,
                                    outro,
                                    0.0,
                                    "hold",
                                );
                            }
                            push(
                                &mut keys,
                                TextAnimationProperty::PositionY,
                                clip_frames,
                                90.0,
                                "cubic_bezier",
                            );
                        }
                        TextRecipe::WordEmphasis => {
                            for property in
                                [TextAnimationProperty::ScaleX, TextAnimationProperty::ScaleY]
                            {
                                push(&mut keys, property, 0, 1.0, "cubic_bezier");
                                let peak = (intro / 3).max(1);
                                let recover = intro.max(peak.saturating_add(1));
                                push(&mut keys, property, peak, 1.12, "cubic_bezier");
                                push(&mut keys, property, recover, 1.0, "cubic_bezier");
                                if recover < clip_frames {
                                    push(&mut keys, property, clip_frames, 1.0, "hold");
                                }
                            }
                        }
                        TextRecipe::WordReveal
                        | TextRecipe::GroupReveal
                        | TextRecipe::FrameReveal => {
                            push(
                                &mut keys,
                                TextAnimationProperty::RevealProgress,
                                0,
                                0.0,
                                "cubic_bezier",
                            );
                            push(
                                &mut keys,
                                TextAnimationProperty::RevealProgress,
                                intro,
                                1.0,
                                "cubic_bezier",
                            );
                            if outro < clip_frames {
                                push(
                                    &mut keys,
                                    TextAnimationProperty::RevealProgress,
                                    outro,
                                    1.0,
                                    "hold",
                                );
                            }
                            push(
                                &mut keys,
                                TextAnimationProperty::RevealProgress,
                                clip_frames,
                                0.0,
                                "cubic_bezier",
                            );
                        }
                    }
                    animations.push(TextAnimation {
                        animation_id: uuid::Uuid::new_v4().to_string(),
                        clip_id: clip.clip_id.clone(),
                        target,
                        target_id,
                        recipe: Some(recipe),
                        keys,
                    });
                }
                let mut operations = Vec::new();
                if recipe == TextRecipe::FrameReveal {
                    let mut treatment = workspace
                        .composition
                        .active
                        .as_ref()
                        .unwrap()
                        .text_audio
                        .treatments
                        .iter()
                        .find(|item| item.clip_id == clip.clip_id)
                        .cloned()
                        .unwrap_or_else(|| TextTreatment::neutral_for_clip(&clip.clip_id));
                    treatment.frame.get_or_insert(FrameStyle {
                        color_hex: "#FFFFFF".into(),
                        width_px: 2.0,
                        padding_px: 18.0,
                        radius_px: 10.0,
                    });
                    operations.push(TextAudioEdit::SetTreatment { treatment });
                }
                operations.push(TextAudioEdit::SetAnimations { animations });
                apply_edits(workspace, operations);
            }
        }
    });
    let animations = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio
        .animations
        .iter()
        .filter(|animation| animation.clip_id == clip.clip_id)
        .cloned()
        .collect::<Vec<_>>();
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let last_frame = (clip.duration_us as f64 / 1_000_000.0 * fps)
        .ceil()
        .max(1.0) as u32;
    for animation in animations {
        egui::CollapsingHeader::new(format!(
            "{:?} · {:?} · {} clés",
            animation.recipe,
            animation.target,
            animation.keys.len()
        ))
        .id_salt(format!("text-audio-animation-{}", animation.animation_id))
        .show(ui, |ui| {
            ui.small("Temps relatif au début du clip, exprimé en images.");
            let mut updated = animation.clone();
            let mut changed = false;
            let key_count = updated.keys.len();
            for index in 0..key_count {
                let mut remove_key = false;
                ui.horizontal(|ui| {
                    let key = &mut updated.keys[index];
                    let before_property = key.property;
                    egui::ComboBox::from_id_salt((
                        "animation-property",
                        &updated.animation_id,
                        index,
                    ))
                    .selected_text(format!("{:?}", key.property))
                    .show_ui(ui, |ui| {
                        for property in [
                            TextAnimationProperty::PositionX,
                            TextAnimationProperty::PositionY,
                            TextAnimationProperty::ScaleX,
                            TextAnimationProperty::ScaleY,
                            TextAnimationProperty::RotationDegrees,
                            TextAnimationProperty::Opacity,
                            TextAnimationProperty::RevealProgress,
                        ] {
                            ui.selectable_value(
                                &mut key.property,
                                property,
                                format!("{:?}", property),
                            );
                        }
                    });
                    changed |= key.property != before_property;
                    let before_frame = key.frame;
                    ui.add(
                        egui::DragValue::new(&mut key.frame)
                            .range(0..=last_frame)
                            .prefix("f"),
                    );
                    changed |= key.frame != before_frame;
                    let before_value = key.value;
                    ui.add(egui::DragValue::new(&mut key.value).speed(0.01).prefix("v"));
                    changed |= key.value != before_value;
                    let before_curve = key.interpolation.clone();
                    egui::ComboBox::from_id_salt(("animation-curve", &updated.animation_id, index))
                        .selected_text(&key.interpolation)
                        .show_ui(ui, |ui| {
                            for curve in ["hold", "linear", "cubic_bezier"] {
                                ui.selectable_value(&mut key.interpolation, curve.into(), curve);
                            }
                        });
                    changed |= key.interpolation != before_curve;
                    remove_key = ui
                        .add_enabled(key_count > 1, egui::Button::new("−"))
                        .clicked();
                });
                if remove_key {
                    updated.keys.remove(index);
                    changed = true;
                    break;
                }
            }
            let next_frame = updated
                .keys
                .iter()
                .map(|key| key.frame)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            if ui
                .add_enabled(
                    next_frame <= last_frame,
                    egui::Button::new("Ajouter une clé"),
                )
                .clicked()
            {
                if let Some(mut key) = updated.keys.last().cloned() {
                    key.frame = next_frame;
                    key.interpolation = "linear".into();
                    updated.keys.push(key);
                    changed = true;
                }
            }
            if changed {
                apply_edit(
                    workspace,
                    TextAudioEdit::SetAnimation { animation: updated },
                );
            }
        });
    }
    if let (Some(token_id), Some(passage)) = (
        editor_ui.text_audio_selected_token.as_ref(),
        selected_passage(workspace, editor_ui),
    ) {
        if passage
            .tokens
            .iter()
            .any(|token| token.token_id == *token_id)
        {
            ui.horizontal(|ui| {
                for kind in [TextDecorationKind::Underline, TextDecorationKind::Arrow] {
                    if ui
                        .small_button(if kind == TextDecorationKind::Underline {
                            "Souligner le mot"
                        } else {
                            "Flèche vers le mot"
                        })
                        .clicked()
                    {
                        let decoration = TextDecoration {
                            decoration_id: uuid::Uuid::new_v4().to_string(),
                            clip_id: clip.clip_id.clone(),
                            kind,
                            token_ids: vec![token_id.clone()],
                            color_hex: "#FFD34E".into(),
                            thickness_px: 3.0,
                            offset_px: 5.0,
                        };
                        apply_edit(workspace, TextAudioEdit::SetDecoration { decoration });
                    }
                }
            });
        }
    }
}

fn sound_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let selected = workspace.composition.selected_clip_id.clone();
    let audio_clip = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected.as_deref().and_then(|id| {
                composition
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == id)
                    .cloned()
            })
        });
    let Some(clip) = audio_clip else {
        ui.label("Sélectionne une voix, une musique ou un effet sonore dans la partition.");
        return;
    };
    ui.label(format!("{} · {}", clip.kind.label(), clip.clip_id));
    let mut gain = clip.gain;
    if ui
        .add(egui::Slider::new(&mut gain, 0.0..=2.0).text("Gain"))
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-gain");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .audio_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.gain = gain;
        }
        workspace.composition.mark_changed();
    }
    let mut fade_in = clip.fade_in_us as f64 / 1_000_000.0;
    if ui
        .add(
            egui::Slider::new(
                &mut fade_in,
                0.0..=(clip.duration_us as f64 / 1_000_000.0).max(0.01),
            )
            .text("Fondu entrée s"),
        )
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-fade-in");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .audio_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.fade_in_us = (fade_in * 1_000_000.0).round() as i64;
        }
        workspace.composition.mark_changed();
    }
    let mut fade_out = clip.fade_out_us as f64 / 1_000_000.0;
    if ui
        .add(
            egui::Slider::new(
                &mut fade_out,
                0.0..=(clip.duration_us as f64 / 1_000_000.0).max(0.01),
            )
            .text("Fondu sortie s"),
        )
        .changed()
    {
        workspace
            .composition
            .snapshot_undo_coalesced("text-audio-fade-out");
        if let Some(current) = workspace
            .composition
            .active
            .as_mut()
            .and_then(|composition| {
                composition
                    .audio_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip.clip_id)
            })
        {
            current.fade_out_us = (fade_out * 1_000_000.0).round() as i64;
        }
        workspace.composition.mark_changed();
    }
    let treatment = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .text_audio
                .audio
                .iter()
                .find(|item| item.clip_id == clip.clip_id)
                .cloned()
        })
        .unwrap_or(AudioTreatment {
            clip_id: clip.clip_id.clone(),
            envelope: Vec::new(),
            anchor: None,
            ducking: None,
        });
    if let Some(anchor) = treatment.anchor.as_ref() {
        let anchor_label = match anchor.kind {
            AudioAnchorKind::Passage => "passage",
            AudioAnchorKind::Token => "mot",
            AudioAnchorKind::Time => "temps",
        };
        ui.label(format!("Synchronisé au {anchor_label} sélectionné"));
        let mut offset = anchor.offset_us as f64 / 1_000_000.0;
        if ui
            .add(egui::Slider::new(&mut offset, -30.0..=30.0).text("Décalage après l’ancrage s"))
            .changed()
        {
            let mut updated = treatment.clone();
            if let Some(updated_anchor) = updated.anchor.as_mut() {
                updated_anchor.offset_us = (offset * 1_000_000.0).round() as i64;
            }
            apply_edit(
                workspace,
                TextAudioEdit::SetAudioTreatment { treatment: updated },
            );
        }
    }
    if ui.button("Ajouter un point de gain au curseur").clicked() {
        let mut updated = treatment.clone();
        let effective_start = workspace
            .composition
            .active
            .as_ref()
            .map_or(clip.start_us, |composition| {
                composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
            });
        let last_active_us = effective_start
            .saturating_add(clip.duration_us)
            .saturating_sub(1)
            .max(effective_start);
        updated.envelope.push(GainPoint {
            time_us: workspace
                .composition
                .playhead_us
                .clamp(effective_start, last_active_us),
            gain,
        });
        updated.envelope.sort_by_key(|point| point.time_us);
        apply_edit(
            workspace,
            TextAudioEdit::SetAudioTreatment { treatment: updated },
        );
    }
    if clip.kind == crate::editing_studio::AudioClipKind::Music {
        let mut duck = treatment.ducking.is_some();
        if ui.checkbox(&mut duck, "Atténuer sous la voix").changed() {
            let mut updated = treatment.clone();
            updated.ducking = if duck {
                let voices = workspace
                    .composition
                    .active
                    .as_ref()
                    .unwrap()
                    .audio_clips
                    .iter()
                    .filter(|item| item.kind == crate::editing_studio::AudioClipKind::Voiceover)
                    .map(|item| item.clip_id.clone())
                    .collect::<Vec<_>>();
                Some(DuckingSettings {
                    voice_clip_ids: voices,
                    target_gain: 0.28,
                    attack_us: 120_000,
                    release_us: 300_000,
                })
            } else {
                None
            };
            apply_edit(
                workspace,
                TextAudioEdit::SetAudioTreatment { treatment: updated },
            );
        }
    }
    ui.horizontal(|ui| {
        ui.label("Ancrage");
        let passage = selected_passage(workspace, editor_ui);
        let token_id = editor_ui.text_audio_selected_token.clone();
        let anchor = if let (Some(passage), Some(token_id)) = (&passage, &token_id) {
            Some(AudioAnchor {
                kind: AudioAnchorKind::Token,
                passage_id: Some(passage.passage_id.clone()),
                token_id: Some(token_id.clone()),
                event: None,
                time_us: None,
                offset_us: 0,
            })
        } else if let Some(passage) = passage {
            Some(AudioAnchor {
                kind: AudioAnchorKind::Passage,
                passage_id: Some(passage.passage_id.clone()),
                token_id: None,
                event: None,
                time_us: None,
                offset_us: 0,
            })
        } else {
            Some(AudioAnchor {
                kind: AudioAnchorKind::Time,
                passage_id: None,
                token_id: None,
                event: Some("playhead".into()),
                time_us: Some(workspace.composition.playhead_us),
                offset_us: 0,
            })
        };
        if ui.button("Ancrer l’effet").clicked() {
            let mut updated = treatment.clone();
            updated.anchor = anchor.clone();
            apply_edit(
                workspace,
                TextAudioEdit::SetAudioTreatment { treatment: updated },
            );
        }
    });
}

fn review_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(passage) = selected_passage(workspace, editor_ui) else {
        ui.label("Choisis un passage pour noter sa revue.");
        return;
    };
    let diagnostics = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio_diagnostics()
        .into_iter()
        .filter(|item| {
            item["item_id"] == passage.passage_id
                || passage
                    .tokens
                    .iter()
                    .any(|token| item["item_id"] == token.token_id)
                || passage.linked_clip_ids.iter().any(|clip_id| {
                    item["item_id"].as_str() == Some(clip_id.as_str())
                        || item["clip_ids"].as_array().is_some_and(|ids| {
                            ids.iter().any(|id| id.as_str() == Some(clip_id.as_str()))
                        })
                })
        })
        .collect::<Vec<_>>();
    if diagnostics.is_empty() {
        ui.label("Aucun problème structurel détecté pour ce passage.");
    }
    for diagnostic in diagnostics {
        ui.label(format!(
            "{} · {}",
            diagnostic["severity"].as_str().unwrap_or("note"),
            diagnostic["message"].as_str().unwrap_or("Diagnostic")
        ));
    }
    ui.add(
        egui::TextEdit::multiline(&mut editor_ui.text_audio_review_note)
            .desired_rows(3)
            .hint_text("Observation de revue"),
    );
    let can_record_review = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            composition.revision > 0
                && !workspace.composition.dirty
                && !workspace.composition.saving
        });
    if !can_record_review {
        ui.small("Enregistre d’abord le passage; la revue sera liée à sa révision enregistrée.");
    }
    if ui
        .add_enabled(
            can_record_review,
            egui::Button::new("Ajouter une observation"),
        )
        .clicked()
        && !editor_ui.text_audio_review_note.trim().is_empty()
    {
        let record = ReviewRecord {
            review_id: uuid::Uuid::new_v4().to_string(),
            revision: workspace.composition.active.as_ref().unwrap().revision,
            passage_id: Some(passage.passage_id.clone()),
            author: "user".into(),
            observation: editor_ui.text_audio_review_note.trim().to_owned(),
            issues: Vec::<ReviewIssue>::new(),
        };
        editor_ui.text_audio_review_note.clear();
        apply_edit(workspace, TextAudioEdit::AddReview { record });
    }
    let reviews = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio
        .reviews
        .iter()
        .filter(|record| record.passage_id.as_deref() == Some(passage.passage_id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    for review in reviews {
        ui.small(format!(
            "Rév. {} · {} · {}",
            review.revision, review.author, review.observation
        ));
    }
}

fn timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
) {
    let width = ui.available_width();
    let rect_size = egui::vec2(width, height);
    let (rect, _) = ui.allocate_exact_size(rect_size, egui::Sense::hover());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("text-audio-timeline-panel")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let timeline_viewport_width = ui.available_width();
            let duration = workspace
                .composition
                .active
                .as_ref()
                .map_or(0, |composition| composition.duration_us())
                .max(10_000_000);
            let duration_seconds = duration as f64 / 1_000_000.0;
            let max_zoom = text_audio_timeline_max_zoom(timeline_viewport_width);
            let mut timeline_zoom = editor_ui
                .text_audio_timeline_zoom
                .unwrap_or(1.0)
                .clamp(TEXT_AUDIO_TIMELINE_MIN_ZOOM, max_zoom);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("PARTITION TEMPORELLE")
                        .small()
                        .strong()
                        .color(ACCENT),
                );
                let selected_context = editor_ui
                    .text_audio_selected_passage
                    .as_ref()
                    .map(|id| format!("Passage · {id}"));
                if let Some(context) = selected_context {
                    ui.label(egui::RichText::new(context).small().color(TEXT_MUTED));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(format!(
                        "Curseur · {:.3} s",
                        seconds(workspace.composition.playhead_us)
                    ));
                    let can_zoom = workspace.composition.active.is_some();
                    if ui
                        .add_enabled(
                            can_zoom && timeline_zoom != 1.0,
                            egui::Button::new("Tout ajuster"),
                        )
                        .on_hover_text("Afficher toute la durée à l’échelle ajustée")
                        .clicked()
                    {
                        timeline_zoom = 1.0;
                    }
                    let mut zoom_value = timeline_zoom;
                    ui.spacing_mut().slider_width = 78.0;
                    if ui
                        .add_enabled(
                            can_zoom && max_zoom > TEXT_AUDIO_TIMELINE_MIN_ZOOM,
                            egui::Slider::new(
                                &mut zoom_value,
                                TEXT_AUDIO_TIMELINE_MIN_ZOOM..=max_zoom,
                            )
                            .logarithmic(true)
                            .show_value(false),
                        )
                        .on_hover_text(format!("Zoom de la partition · {:.1}×", timeline_zoom))
                        .changed()
                    {
                        timeline_zoom = zoom_value;
                    }
                    if ui
                        .add_enabled(can_zoom && timeline_zoom < max_zoom, egui::Button::new("+"))
                        .on_hover_text("Augmenter le zoom")
                        .clicked()
                    {
                        timeline_zoom = (timeline_zoom * 1.4).min(max_zoom);
                    }
                    if ui
                        .add_enabled(
                            can_zoom && timeline_zoom > TEXT_AUDIO_TIMELINE_MIN_ZOOM,
                            egui::Button::new("−"),
                        )
                        .on_hover_text("Réduire le zoom")
                        .clicked()
                    {
                        timeline_zoom = (timeline_zoom / 1.4).max(TEXT_AUDIO_TIMELINE_MIN_ZOOM);
                    }
                });
            });
            editor_ui.text_audio_timeline_zoom = Some(timeline_zoom);
            let scale =
                text_audio_timeline_scale(timeline_viewport_width, duration_seconds, timeline_zoom);
            let canvas_width = scale.canvas_width;
            egui::ScrollArea::horizontal()
                .id_salt("text-audio-timeline-horizontal")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let viewport_width = ui.available_width();
                    ui.set_min_width(canvas_width);
                    let rows = [
                        "Passages",
                        "Texte · narration",
                        "Sous-titres",
                        "Texte graphique",
                        "Voix",
                        "Musique",
                        "Effets sonores",
                    ];
                    let (ruler_rect, _) = ui
                        .allocate_exact_size(egui::vec2(canvas_width, 22.0), egui::Sense::hover());
                    let horizontal_scrollbar_height = if canvas_width > viewport_width {
                        ui.spacing().scroll.bar_width
                    } else {
                        0.0
                    };
                    let row_height = ((ui.available_height() - horizontal_scrollbar_height)
                        / rows.len() as f32)
                        .max(13.0);
                    let painter = ui.painter_at(ruler_rect);
                    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, CANVAS);
                    let step = text_audio_timeline_tick_step(scale.pixels_per_second);
                    for second in (0..=(scale.ruler_end_seconds.ceil() as usize)).step_by(step) {
                        let x =
                            ruler_rect.left() + (second as f64 * scale.pixels_per_second) as f32;
                        painter.line_segment(
                            [
                                egui::pos2(x, ruler_rect.top()),
                                egui::pos2(x, ruler_rect.bottom()),
                            ],
                            egui::Stroke::new(1.0, GRID),
                        );
                        painter.text(
                            egui::pos2(x + 4.0, ruler_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{second}s"),
                            ui_font(ctx, TEXT_SMALL),
                            TEXT_MUTED,
                        );
                    }
                    for (index, name) in rows.iter().enumerate() {
                        let (row, row_response) = ui.allocate_exact_size(
                            egui::vec2(canvas_width, row_height),
                            egui::Sense::click_and_drag(),
                        );
                        let row_painter = ui.painter_at(row);
                        row_painter.rect_filled(
                            row,
                            egui::CornerRadius::ZERO,
                            if index % 2 == 0 { CANVAS } else { GUTTER },
                        );
                        row_painter.text(
                            egui::pos2(row.left() + 8.0, row.center().y),
                            egui::Align2::LEFT_CENTER,
                            *name,
                            ui_font(ctx, TEXT_SMALL),
                            TEXT,
                        );
                        if row_response.clicked() || row_response.dragged() {
                            if let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) {
                                let seconds = ((pointer.x - row.left()).max(0.0) as f64
                                    / scale.pixels_per_second)
                                    .clamp(0.0, duration_seconds);
                                set_playhead(workspace, (seconds * 1_000_000.0).round() as i64);
                            }
                        }
                        let item_data = timeline_items(workspace, index);
                        let item_vertical_inset = if row_height < 18.0 { 1.0 } else { 3.0 };
                        for item in item_data {
                            let left = row.left()
                                + (item.start as f64 / 1_000_000.0 * scale.pixels_per_second)
                                    as f32;
                            let right = row.left()
                                + (item.end as f64 / 1_000_000.0 * scale.pixels_per_second) as f32;
                            let item_rect = egui::Rect::from_min_max(
                                egui::pos2(left, row.top() + item_vertical_inset),
                                egui::pos2(
                                    right.max(left + 3.0).min(row.right()),
                                    row.bottom() - item_vertical_inset,
                                ),
                            );
                            row_painter.rect_filled(
                                item_rect,
                                egui::CornerRadius::same(RADIUS_CLIP),
                                item.color,
                            );
                            row_painter.text(
                                item_rect.left_center() + egui::vec2(4.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                &item.label,
                                ui_font(ctx, TEXT_SMALL),
                                TEXT,
                            );
                            let response = ui.interact(
                                item_rect,
                                egui::Id::new((
                                    "text-audio-timeline-item",
                                    index,
                                    item.id.as_str(),
                                )),
                                egui::Sense::click(),
                            );
                            if response.clicked() {
                                if let Some(passage_id) = item.passage_id.clone() {
                                    editor_ui.text_audio_selected_passage = Some(passage_id);
                                    editor_ui.text_audio_selected_token = item.token_id.clone();
                                }
                                if let Some(clip_id) = item.clip_id.clone() {
                                    workspace.composition.select_clip(Some(clip_id));
                                }
                                set_playhead(workspace, item.start);
                            }
                        }
                        let x = row.left()
                            + (workspace.composition.playhead_us as f64 / 1_000_000.0
                                * scale.pixels_per_second) as f32;
                        row_painter.line_segment(
                            [egui::pos2(x, row.top()), egui::pos2(x, row.bottom())],
                            egui::Stroke::new(2.0, PLAYHEAD),
                        );
                    }
                });
        });
}

struct TimelineItem {
    id: String,
    label: String,
    start: i64,
    end: i64,
    color: egui::Color32,
    passage_id: Option<String>,
    token_id: Option<String>,
    clip_id: Option<String>,
}

fn timeline_items(workspace: &StudioWorkspace, row: usize) -> Vec<TimelineItem> {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    match row {
        0 => {
            for passage in &composition.text_audio.passages {
                items.push(TimelineItem {
                    id: passage.passage_id.clone(),
                    label: passage.text.chars().take(26).collect(),
                    start: passage.start_us,
                    end: passage.end_us,
                    color: CLIP_TEXT_BODY,
                    passage_id: Some(passage.passage_id.clone()),
                    token_id: None,
                    clip_id: passage.linked_clip_ids.first().cloned(),
                });
            }
        }
        1..=3 => {
            for clip in &composition.text_clips {
                let role = composition
                    .text_audio
                    .treatments
                    .iter()
                    .find(|treatment| treatment.clip_id == clip.clip_id)
                    .map_or(TextRole::Graphic, |treatment| treatment.role);
                let row_role = match row {
                    1 => TextRole::Narration,
                    2 => TextRole::Subtitle,
                    _ => TextRole::Graphic,
                };
                if role != row_role {
                    continue;
                }
                items.push(TimelineItem {
                    id: clip.clip_id.clone(),
                    label: clip.text.chars().take(28).collect(),
                    start: clip.start_us,
                    end: clip.start_us + clip.duration_us,
                    color: CLIP_VIDEO_BODY,
                    passage_id: composition
                        .text_audio
                        .passages
                        .iter()
                        .find(|passage| passage.linked_clip_ids.contains(&clip.clip_id))
                        .map(|passage| passage.passage_id.clone()),
                    token_id: None,
                    clip_id: Some(clip.clip_id.clone()),
                });
            }
        }
        4..=6 => {
            for clip in &composition.audio_clips {
                let row_match = match row {
                    4 => clip.kind == crate::editing_studio::AudioClipKind::Voiceover,
                    5 => clip.kind == crate::editing_studio::AudioClipKind::Music,
                    _ => clip.kind == crate::editing_studio::AudioClipKind::Effect,
                };
                if row_match {
                    items.push(TimelineItem {
                        id: clip.clip_id.clone(),
                        label: composition
                            .asset(&clip.asset_id)
                            .map(|asset| asset.name.chars().take(22).collect())
                            .unwrap_or_else(|| clip.kind.label().into()),
                        start: composition
                            .effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                        end: composition
                            .effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
                            + clip.duration_us,
                        color: if row == 4 {
                            PARTITION_VOICE_BODY
                        } else if row == 5 {
                            PARTITION_MUSIC_BODY
                        } else {
                            PARTITION_EFFECT_BODY
                        },
                        passage_id: composition
                            .text_audio
                            .audio
                            .iter()
                            .find(|treatment| treatment.clip_id == clip.clip_id)
                            .and_then(|treatment| treatment.anchor.as_ref())
                            .and_then(|anchor| anchor.passage_id.clone()),
                        token_id: composition
                            .text_audio
                            .audio
                            .iter()
                            .find(|treatment| treatment.clip_id == clip.clip_id)
                            .and_then(|treatment| treatment.anchor.as_ref())
                            .and_then(|anchor| anchor.token_id.clone()),
                        clip_id: Some(clip.clip_id.clone()),
                    });
                }
            }
        }
        _ => {}
    }
    items.sort_by_key(|item| item.start);
    items
}

fn apply_edit(workspace: &mut StudioWorkspace, operation: TextAudioEdit) {
    apply_edits(workspace, vec![operation]);
}

fn apply_edits(workspace: &mut StudioWorkspace, operations: Vec<TextAudioEdit>) {
    if workspace.composition.proposal_preview_read_only {
        workspace.composition.reject_proposal_preview_edit();
        return;
    }
    let Some(mut candidate) = workspace.composition.active.clone() else {
        return;
    };
    let result = candidate.apply_text_audio_edits(&operations).map(|_| ());
    match result {
        Ok(()) => {
            let key =
                match operations.first() {
                    None => return,
                    Some(operation) => match operation {
                        TextAudioEdit::SetScript { .. } => "text-audio-script",
                        TextAudioEdit::SetCreativeDirection { .. } => "text-audio-direction",
                        TextAudioEdit::UpsertPassage { .. }
                        | TextAudioEdit::SetReviewState { .. } => "text-audio-passage",
                        TextAudioEdit::SetTreatment { .. }
                        | TextAudioEdit::RemoveTreatment { .. } => "text-audio-treatment",
                        TextAudioEdit::SetDecoration { .. }
                        | TextAudioEdit::RemoveDecoration { .. } => "text-audio-decoration",
                        TextAudioEdit::SetAnimation { .. }
                        | TextAudioEdit::SetAnimations { .. }
                        | TextAudioEdit::RemoveAnimation { .. } => "text-audio-animation",
                        TextAudioEdit::SetAudioTreatment { .. }
                        | TextAudioEdit::RemoveAudioTreatment { .. } => "text-audio-audio",
                        TextAudioEdit::AddTextClip { .. }
                        | TextAudioEdit::UpdateTextClip { .. }
                        | TextAudioEdit::RemoveTextClip { .. } => "text-audio-clip",
                        TextAudioEdit::ApplyMotionTemplate { .. } => "text-audio-motion-template",
                        TextAudioEdit::AddMotionElement { .. }
                        | TextAudioEdit::UpdateMotionElement { .. }
                        | TextAudioEdit::RemoveMotionElement { .. } => "text-audio-motion",
                        TextAudioEdit::AddReview { .. }
                        | TextAudioEdit::ResolveIssue { .. }
                        | TextAudioEdit::DeletePassage { .. } => "text-audio-review",
                    },
                };
            if matches!(operations.first(), Some(TextAudioEdit::ApplyMotionTemplate { .. })) {
                workspace.composition.snapshot_undo();
            } else {
                workspace.composition.snapshot_undo_coalesced(key);
            }
            workspace.composition.active = Some(candidate);
            workspace.composition.mark_changed();
        }
        Err(error) => workspace.composition.error = Some(error),
    }
}

fn retime_passage(passage: &mut TextPassage, start_us: i64, end_us: i64) {
    let previous_start = passage.start_us;
    let previous_span = (passage.end_us - previous_start).max(1) as f64;
    let next_span = (end_us - start_us).max(1) as f64;
    for token in &mut passage.tokens {
        let start = (token.start_us - previous_start) as f64 / previous_span;
        let end = (token.end_us - previous_start) as f64 / previous_span;
        token.start_us = start_us + (start * next_span).round() as i64;
        token.end_us = start_us + (end * next_span).round() as i64;
        token.start_us = token.start_us.clamp(start_us, end_us - 1);
        token.end_us = token.end_us.clamp(token.start_us + 1, end_us);
        token.timing_source = TimingSource::Imported;
    }
    passage.start_us = start_us;
    passage.end_us = end_us;
    passage.timing_source = TimingSource::Imported;
}

fn selected_passage(
    workspace: &StudioWorkspace,
    editor_ui: &EditingStudioUiState,
) -> Option<TextPassage> {
    let composition = workspace.composition.active.as_ref()?;
    editor_ui
        .text_audio_selected_passage
        .as_ref()
        .and_then(|id| {
            composition
                .text_audio
                .passages
                .iter()
                .find(|passage| &passage.passage_id == id)
        })
        .cloned()
}

fn select_passage(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    passage: &TextPassage,
) {
    editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
    editor_ui.text_audio_selected_token = None;
    editor_ui.text_audio_selected_group = None;
    select_linked_clip(workspace, passage);
    set_playhead(workspace, passage.start_us);
}

fn select_linked_clip(workspace: &mut StudioWorkspace, passage: &TextPassage) {
    let clip_id = workspace.composition.active.as_ref().and_then(|composition| {
        passage
            .linked_clip_ids
            .iter()
            .find(|clip_id| composition.clip_exists(clip_id))
            .cloned()
    });
    workspace.composition.select_clip(clip_id);
}

fn set_playhead(workspace: &mut StudioWorkspace, time_us: i64) {
    workspace.composition.set_playhead_us(time_us);
    workspace.current_time_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let _ = workspace
        .player
        .command("seek", Some(workspace.current_time_seconds));
}

fn seconds(time_us: i64) -> f64 {
    time_us as f64 / 1_000_000.0
}
fn timing_label(source: TimingSource) -> &'static str {
    match source {
        TimingSource::Imported => "importé",
        TimingSource::Estimated => "estimé",
    }
}
