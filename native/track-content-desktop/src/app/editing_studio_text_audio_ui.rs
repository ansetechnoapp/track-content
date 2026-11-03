use std::time::Duration;

use super::{
    app_state::{EditingStudioUiState, TextAudioCompactPanel},
    egui,
};
use crate::editing_studio::{
    AudioAnchor, AudioAnchorKind, AudioTreatment, BackgroundStyle, DuckingSettings, FrameStyle,
    GainPoint, OutlineStyle, PassageReviewState, ReviewIssue, ReviewRecord, ShadowStyle,
    TextAccent, TextAnimation, TextAnimationKey, TextAnimationProperty, TextAnimationTarget,
    TextAudioEdit, TextDecoration, TextDecorationKind, TextPassage, TextRecipe, TextRole,
    TextToken, TextTreatment, TimingSource, Workspace as StudioWorkspace,
};

use super::editing_studio_theme::*;

const TEXT_AUDIO_TIMELINE_MIN_HEIGHT: f32 = 248.0;

pub(super) fn text_audio_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> Option<egui::Rect> {
    if editor_ui.text_audio_ui_project_id != workspace.project_id {
        editor_ui
            .text_audio_ui_project_id
            .clone_from(&workspace.project_id);
        editor_ui.text_audio_selected_passage = None;
        editor_ui.text_audio_selected_token = None;
        editor_ui.text_audio_selected_group = None;
        editor_ui.text_audio_compact_panel = None;
        editor_ui.text_audio_review_note.clear();
    }
    #[cfg(feature = "gui-diagnostics")]
    if std::env::var("TRACK_GUI_SNAPSHOT_SURFACE").as_deref()
        == Ok("editing-studio-text-audio-compact")
    {
        editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Inspector);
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
                super::editing_studio_composition_ui::composition_selector(
                    ui,
                    &mut workspace.composition,
                );
            } else if let Some(composition) = &workspace.composition.active {
                ui.label(
                    egui::RichText::new(&composition.name)
                        .small()
                        .color(TEXT_MUTED),
                );
            }
            if ui
                .add_enabled(
                    workspace.composition.can_undo(),
                    egui::Button::new("Annuler"),
                )
                .clicked()
            {
                workspace.composition.undo();
            }
            if ui
                .add_enabled(
                    workspace.composition.can_redo(),
                    egui::Button::new("Rétablir"),
                )
                .clicked()
            {
                workspace.composition.redo();
            }
            ui.add_enabled(
                workspace.composition.dirty && !workspace.composition.saving,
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
                super::editing_studio_ui::studio_action_bar(
                    ui, workspace, editor_ui, ctx, true, false,
                );
            }
        });
        #[cfg(windows)]
        if !editor_ui.design_board_open && separate_common_toolbar {
            ui.horizontal_wrapped(|ui| {
                let action_row_width = ui.available_width();
                ui.set_width(action_row_width);
                super::editing_studio_ui::studio_action_bar(
                    ui, workspace, editor_ui, ctx, true, true,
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
    let side_width = if compact {
        body_width.min(330.0)
    } else {
        body_width * 0.20
    };
    let inspector_width = if compact {
        side_width
    } else {
        body_width * 0.28
    };
    let script_width = if script_visible {
        side_width + 14.0
    } else {
        0.0
    };
    let inspector_width_with_gap = if inspector_visible {
        inspector_width + 14.0
    } else {
        0.0
    };
    let center_min_width = 360.0;
    let side_width_with_gaps = script_width + inspector_width_with_gap;
    let columns_fit =
        side_width_with_gaps == 0.0 || body_width >= side_width_with_gaps + center_min_width;
    let center_width = if side_width_with_gaps == 0.0 {
        body_width
    } else {
        (body_width - side_width_with_gaps).max(center_min_width)
    };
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
                script_panel(&mut selected_panel, ctx, workspace, editor_ui);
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
                egui::Rect::from_min_size(body.cursor().min, egui::vec2(side_width, body_height));
            let mut child = body.new_child(
                egui::UiBuilder::new()
                    .id_salt("text-audio-script")
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            script_panel(&mut child, ctx, workspace, editor_ui);
            body.advance_cursor_after_rect(rect);
            body.add_space(8.0);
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
            body.add_space(8.0);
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
                    |ui| script_panel(ui, ctx, workspace, editor_ui),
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
            if library_tab_available {
                script_panel_header(ui, editor_ui);
            } else {
                ui.label(
                    egui::RichText::new("SCRIPT SOURCE")
                        .small()
                        .strong()
                        .color(ACCENT),
                );
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("text-audio-script-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    script_panel_contents(ui, ctx, workspace, editor_ui);
                });
        });
}

fn script_panel_header(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState) {
    let tab_bar = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let active = ui.label(
            egui::RichText::new("SCRIPT SOURCE")
                .small()
                .strong()
                .color(ACCENT),
        );
        let selected = editor_ui.library_drawer_open;
        let response = ui
            .add_sized(
                egui::vec2(96.0, 20.0),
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
        let clicked = response.clicked();
        (active.rect, response.rect, selected, clicked)
    });
    let (active_rect, tab_rect, selected, clicked) = tab_bar.inner;
    let underline_y = tab_bar.response.rect.bottom() - 1.0;
    ui.painter().line_segment(
        [
            egui::pos2(active_rect.left(), underline_y),
            egui::pos2(active_rect.right(), underline_y),
        ],
        egui::Stroke::new(2.0, ACCENT),
    );
    if selected {
        ui.painter().line_segment(
            [
                egui::pos2(tab_rect.left(), underline_y),
                egui::pos2(tab_rect.right(), underline_y),
            ],
            egui::Stroke::new(2.0, ACCENT),
        );
    }
    ui.painter().line_segment(
        [
            egui::pos2(tab_bar.response.rect.left(), tab_bar.response.rect.bottom()),
            egui::pos2(ui.max_rect().right(), tab_bar.response.rect.bottom()),
        ],
        egui::Stroke::new(1.0, SEPARATOR),
    );
    if clicked {
        editor_ui.library_drawer_open = !selected;
    }
}

fn script_panel_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let mut script = composition.text_audio.script.clone();
    let response = ui.add_sized(
        egui::vec2(
            ui.available_width(),
            (ui.available_height() * 0.42).clamp(100.0, 260.0),
        ),
        egui::TextEdit::multiline(&mut script)
            .desired_rows(7)
            .hint_text("Colle ici le texte à comprendre et mettre en scène…"),
    );
    if response.changed() {
        apply_edit(workspace, TextAudioEdit::SetScript { text: script });
    }
    ui.horizontal(|ui| {
        ui.strong("Passages");
        if ui.small_button("＋ Passage").clicked() {
            let composition = workspace.composition.active.as_ref().unwrap();
            let start_us = workspace.composition.playhead_us.max(0);
            let duration = composition.duration_us();
            let end_us = if duration > start_us {
                (start_us + 4_000_000).min(duration)
            } else {
                start_us + 4_000_000
            };
            let text = composition.text_audio.script.trim().to_owned();
            if !text.is_empty() {
                let passage = TextPassage {
                    passage_id: uuid::Uuid::new_v4().to_string(),
                    text,
                    script_start_char: None,
                    script_end_char: None,
                    start_us,
                    end_us: end_us.max(start_us + 1),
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
                editor_ui.text_audio_selected_passage = Some(id);
                editor_ui.text_audio_selected_token = None;
            }
        }
    });
    let passages = workspace
        .composition
        .active
        .as_ref()
        .unwrap()
        .text_audio
        .passages
        .clone();
    for passage in passages {
        let selected =
            editor_ui.text_audio_selected_passage.as_deref() == Some(&passage.passage_id);
        let label = format!(
            "{}  ·  {}",
            passage.review_state.label(),
            passage.text.chars().take(54).collect::<String>()
        );
        if ui.selectable_label(selected, label).clicked() {
            select_passage(workspace, editor_ui, &passage);
        }
        ui.small(format!(
            "{}–{} s · timing {}",
            seconds(passage.start_us),
            seconds(passage.end_us),
            timing_label(passage.timing_source)
        ));
        for token in &passage.tokens {
            let group = token
                .group_id
                .as_deref()
                .map(|group| format!(" · groupe {group}"))
                .unwrap_or_default();
            if ui
                .small_button(format!(
                    "{}{}  {}–{} s",
                    token.text,
                    group,
                    seconds(token.start_us),
                    seconds(token.end_us)
                ))
                .clicked()
            {
                editor_ui.text_audio_selected_passage = Some(passage.passage_id.clone());
                editor_ui.text_audio_selected_token = Some(token.token_id.clone());
                editor_ui.text_audio_selected_group = None;
                set_playhead(workspace, token.start_us);
                if let Some(clip) = passage.linked_clip_ids.first() {
                    workspace.composition.select_clip(Some(clip.clone()));
                }
            }
        }
        let mut groups = passage
            .tokens
            .iter()
            .filter_map(|token| token.group_id.clone())
            .collect::<Vec<_>>();
        groups.sort();
        groups.dedup();
        for group in groups {
            let count = passage
                .tokens
                .iter()
                .filter(|token| token.group_id.as_deref() == Some(group.as_str()))
                .count();
            if ui
                .small_button(format!("Groupe {group} · {count} mots"))
                .clicked()
            {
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
            }
        }
        ui.separator();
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
    let _ = ctx;
}

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    panel(ui, "text-audio-inspector-scroll", "INSPECTEUR", |ui| {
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
            ui.horizontal(|ui| {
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
                });
            });
            let duration = workspace
                .composition
                .active
                .as_ref()
                .map_or(0, |composition| composition.duration_us())
                .max(10_000_000);
            let span = duration as f64 / 1_000_000.0;
            let canvas_width = (span * 78.0).clamp(width as f64, 8_000.0) as f32;
            egui::ScrollArea::horizontal()
                .id_salt("text-audio-timeline-horizontal")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_width(canvas_width);
                    let row_height = if height < 230.0 { 18.0 } else { 24.0 };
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
                    let painter = ui.painter_at(ruler_rect);
                    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, CANVAS);
                    let step = if span > 90.0 { 10 } else { 5 };
                    for second in (0..=(span.ceil() as usize)).step_by(step) {
                        let x =
                            ruler_rect.left() + second as f32 * canvas_width / span.max(1.0) as f32;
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
                                let fraction =
                                    ((pointer.x - row.left()) / row.width()).clamp(0.0, 1.0) as f64;
                                set_playhead(
                                    workspace,
                                    (fraction * duration as f64).round() as i64,
                                );
                            }
                        }
                        let item_data = timeline_items(workspace, index);
                        for item in item_data {
                            let left =
                                row.left() + item.start as f32 / duration as f32 * canvas_width;
                            let right =
                                row.left() + item.end as f32 / duration as f32 * canvas_width;
                            let item_rect = egui::Rect::from_min_max(
                                egui::pos2(left, row.top() + 3.0),
                                egui::pos2(
                                    right.max(left + 3.0).min(row.right()),
                                    row.bottom() - 3.0,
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
                            + workspace.composition.playhead_us as f32 / duration as f32
                                * canvas_width;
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
                        TextAudioEdit::AddMotionElement { .. }
                        | TextAudioEdit::UpdateMotionElement { .. }
                        | TextAudioEdit::RemoveMotionElement { .. } => "text-audio-motion",
                        TextAudioEdit::AddReview { .. }
                        | TextAudioEdit::ResolveIssue { .. }
                        | TextAudioEdit::DeletePassage { .. } => "text-audio-review",
                    },
                };
            workspace.composition.snapshot_undo_coalesced(key);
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
    if let Some(clip_id) = passage.linked_clip_ids.first() {
        workspace.composition.select_clip(Some(clip_id.clone()));
    }
    set_playhead(workspace, passage.start_us);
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
