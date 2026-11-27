#[path = "editing_studio_design_ui/timeline_images_ui.rs"]
mod timeline_images_ui;

use super::app_state::{
    DesignBoardColumns, EditingStudioUiState, EditingStudioView, FrameReviewRightTab,
};
use crate::editing_studio::Workspace as StudioWorkspace;
use crate::editing_studio::{
    DesignAnchor, DesignAnchorTool, DesignBoard, DesignComment, DesignCommentKind, DesignFrame,
    DesignRevision, DesignScene, REQUIRED_DESIGN_FRAMES_PER_SCENE, timeline_image_entries,
};
use eframe::egui;

use super::editing_studio_theme::*;

fn active_right_tab(
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> FrameReviewRightTab {
    if workspace.video_capture.active {
        editor_ui.frame_review_right_tab = FrameReviewRightTab::VideoCaptures;
        editor_ui.frame_review_tab_project_id = workspace.project_id.clone();
        return FrameReviewRightTab::VideoCaptures;
    }
    if editor_ui.frame_review_tab_project_id != workspace.project_id
        && !workspace.project_id.trim().is_empty()
    {
        let has_board_scenes = workspace
            .design
            .board
            .as_ref()
            .is_some_and(|board| !board.scenes.is_empty());
        if has_board_scenes {
            editor_ui.frame_review_right_tab = FrameReviewRightTab::DesignBoard;
            editor_ui.frame_review_tab_project_id = workspace.project_id.clone();
        } else if workspace.design.board.is_some() || !workspace.design.loading {
            editor_ui.frame_review_right_tab = FrameReviewRightTab::TimelineImages;
            editor_ui.frame_review_tab_project_id = workspace.project_id.clone();
        }
    }
    editor_ui.frame_review_right_tab
}

fn refresh_design_button(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    if ui.small_button("⟳ Actualiser").clicked() {
        workspace.refresh_design(true);
    }
}

fn design_error_controls(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    if workspace.design.draft_save_error.is_none() {
        if let Some(error) = &workspace.design.error {
            ui.colored_label(ERROR(), error);
        }
    }
    if let Some(error) = workspace.design.draft_save_error.clone() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                ERROR(),
                format!("Échec de sauvegarde du brouillon : {error}. Le texte est conservé."),
            );
            if ui.small_button("Réessayer l’enregistrement").clicked() {
                workspace.retry_design_draft_save();
            }
        });
    }
    if workspace.design.mutation_error.is_some() {
        ui.horizontal(|ui| {
            if ui.button("Réessayer l’action de conception").clicked() {
                workspace.retry_design_mutation();
            }
            if ui.small_button("Abandonner").clicked() {
                workspace.dismiss_design_mutation_error();
            }
        });
    }
    if workspace.design_draft_save_pending() || workspace.design_mutation_pending() {
        ui.horizontal(|ui| {
            ui.spinner();
            if workspace.design_draft_save_pending() {
                ui.small("Sauvegarde du brouillon dans le Studio…");
            }
            if workspace.design_mutation_pending() {
                ui.small("Action de conception en cours…");
            }
        });
    }
}

fn revision_label(ui: &mut egui::Ui, revision: Option<&DesignRevision>) {
    if let Some(revision) = revision {
        ui.label(
            egui::RichText::new(format!(
                "{} × {} · v{}",
                revision.width, revision.height, revision.revision_number
            ))
            .small()
            .weak(),
        );
    }
}

pub(super) fn frame_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
    preview_revision_id: Option<&str>,
) -> Option<egui::Rect> {
    match active_right_tab(workspace, editor_ui) {
        FrameReviewRightTab::VideoCaptures => {
            return super::editing_studio_video_capture_ui::video_capture_preview_ui(
                ui, ctx, workspace, height,
            );
        }
        FrameReviewRightTab::TimelineImages => {
            return timeline_images_ui::timeline_image_preview_ui(
                ui, ctx, workspace, editor_ui, height,
            );
        }
        FrameReviewRightTab::DesignBoard => {}
    }
    workspace.refresh_design(false);
    workspace.design.image_rect = None;
    let selected = preview_revision_id
        .filter(|revision_id| !revision_id.is_empty())
        .unwrap_or(&workspace.design.selected_revision_id)
        .to_owned();
    let revision = find_revision(workspace.design.board.as_ref(), &selected).cloned();

    if ui.available_width() < 760.0 {
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("FRAME DE CONCEPTION").small().strong());
                ui.add_space(8.0);
                revision_label(ui, revision.as_ref());
            });
            ui.add_space(5.0);
            refresh_design_button(ui, workspace);
        });
    } else {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("FRAME DE CONCEPTION").small().strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                refresh_design_button(ui, workspace);
                revision_label(ui, revision.as_ref());
            });
        });
    }
    ui.add_space(5.0);

    let Some(revision) = revision else {
        let (text, detail) = empty_state(workspace.design.board.as_ref(), workspace.design.loading);
        egui::Frame::new()
            .fill(APP_BG())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                let fill = if height > 250.0 { 0.68 } else { 0.53 };
                ui.set_min_height((height * fill).max(80.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    if workspace.design.loading {
                        ui.spinner();
                    }
                    ui.heading(egui::RichText::new(text).color(TEXT()));
                    ui.label(egui::RichText::new(detail).color(TEXT_MUTED()));
                });
            });
        return None;
    };

    if !revision.image_available {
        egui::Frame::new()
            .fill(APP_BG())
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                let fill = if height > 250.0 { 0.68 } else { 0.53 };
                ui.set_min_height((height * fill).max(80.0));
                ui.vertical_centered(|ui| {
                    ui.heading(egui::RichText::new("Image indisponible").color(TEXT()));
                    ui.label(egui::RichText::new("La source enregistrée ne correspond plus à son empreinte. Demande une nouvelle proposition à l’agent.").color(TEXT_MUTED()));
                });
            });
        return None;
    }

    let previous = revision.previous_revision_id.as_deref();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new("APERÇU")
                .small()
                .strong()
                .color(TEXT_MUTED()),
        );
        ui.separator();
        ui.label(format!(
            "{} · v{}",
            scene_frame_title(workspace.design.board.as_ref(), &revision),
            revision.revision_number
        ));
    });
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("−").clicked() {
            workspace.design.zoom = (workspace.design.zoom / 1.2).clamp(0.4, 5.0);
        }
        if ui.small_button("＋").clicked() {
            workspace.design.zoom = (workspace.design.zoom * 1.2).clamp(0.4, 5.0);
        }
        if ui.small_button("Ajuster").clicked() {
            workspace.design.zoom = 1.0;
            workspace.design.pan = egui::Vec2::ZERO;
        }
        if previous.is_some()
            && ui
                .selectable_label(workspace.design.compare, "Comparer")
                .clicked()
        {
            workspace.design.compare = !workspace.design.compare;
        }
        ui.label(format!(
            "{} %",
            (workspace.design.zoom * 100.0).round() as u32
        ));
    });
    ui.add_space(3.0);

    let view_height = (ui.available_height() - 90.0).clamp(120.0, 680.0);
    let (viewport, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(1.0), view_height),
        egui::Sense::click_and_drag(),
    );
    ui.painter()
        .rect_filled(viewport, egui::CornerRadius::same(6), APP_BG());
    ui.painter().rect_stroke(
        viewport,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    let mut image_rect = None;

    if workspace.design.compare
        && let Some(previous_id) = previous
    {
        workspace.queue_design_texture(previous_id, 900);
        workspace.queue_design_texture(&revision.revision_id, 900);
        let previous_texture = workspace
            .design
            .texture_cache
            .get(&(previous_id.to_owned(), 900))
            .cloned();
        let current_texture = workspace
            .design
            .texture_cache
            .get(&(revision.revision_id.clone(), 900))
            .cloned();
        let split = viewport.center().x;
        let left = viewport.left() + 10.0;
        let right = viewport.right() - 10.0;
        let top = viewport.top() + 25.0;
        let bottom = viewport.bottom() - 24.0;
        let half_w = ((right - left) * 0.5 - 8.0).max(1.0);
        let full = egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom));
        let (left_rect, right_rect) = fit_two(&full, half_w, &previous_texture, &current_texture);
        paint_image(ui, &viewport, left_rect, previous_texture.as_ref());
        paint_image(ui, &viewport, right_rect, current_texture.as_ref());
        ui.painter()
            .vline(split, viewport.y_range(), egui::Stroke::new(1.0, SEPARATOR()));
        ui.painter().text(
            egui::pos2(left_rect.left(), viewport.top() + 8.0),
            egui::Align2::LEFT_TOP,
            "AVANT",
            egui::FontId::proportional(10.0),
            TEXT_MUTED(),
        );
        ui.painter().text(
            egui::pos2(right_rect.left(), viewport.top() + 8.0),
            egui::Align2::LEFT_TOP,
            "APRÈS",
            egui::FontId::proportional(10.0),
            ACCENT(),
        );
        ui.painter().text(
            egui::pos2(left_rect.left(), viewport.bottom() - 17.0),
            egui::Align2::LEFT_CENTER,
            format!("v{}", revision.revision_number.saturating_sub(1)),
            egui::FontId::proportional(10.0),
            TEXT_MUTED(),
        );
        ui.painter().text(
            egui::pos2(right_rect.left(), viewport.bottom() - 17.0),
            egui::Align2::LEFT_CENTER,
            format!("v{}", revision.revision_number),
            egui::FontId::proportional(10.0),
            ACCENT(),
        );
        image_rect = Some(right_rect);
    } else {
        workspace.queue_design_texture(&revision.revision_id, 1800);
        let texture = workspace
            .design
            .texture_cache
            .get(&(revision.revision_id.clone(), 1800))
            .cloned();
        if let Some(texture) = &texture {
            let size = texture.size_vec2();
            let fit = fit_rect(viewport.shrink(12.0), size);
            let scaled_size = fit.size() * workspace.design.zoom;
            let rect =
                egui::Rect::from_center_size(fit.center() + workspace.design.pan, scaled_size);
            ui.painter().with_clip_rect(viewport.shrink(1.0)).image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                TEXTURE_TINT(),
            );
            image_rect = Some(rect);
            paint_anchors(ui, workspace, rect);
        } else {
            ui.painter().text(
                viewport.center(),
                egui::Align2::CENTER_CENTER,
                "Chargement de la frame…",
                egui::FontId::proportional(14.0),
                TEXT_MUTED(),
            );
        }
    }
    workspace.design.image_rect = image_rect;

    if let Some(rect) = image_rect {
        let response = response.clone();
        match workspace.design.anchor_tool {
            DesignAnchorTool::Point if response.clicked() => {
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .filter(|pos| rect.contains(*pos))
                {
                    workspace.design.anchor = DesignAnchor::Point {
                        x: ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64,
                        y: ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64,
                    };
                    workspace.design.anchor_tool = DesignAnchorTool::None;
                    workspace.mark_design_draft_changed();
                }
            }
            DesignAnchorTool::Region if response.drag_started() => {
                workspace.design.region_drag_start = response.interact_pointer_pos();
            }
            DesignAnchorTool::Region if response.drag_stopped() => {
                if let (Some(start), Some(end)) = (
                    workspace.design.region_drag_start.take(),
                    response.interact_pointer_pos(),
                ) {
                    let a = egui::pos2(
                        start.x.clamp(rect.left(), rect.right()),
                        start.y.clamp(rect.top(), rect.bottom()),
                    );
                    let b = egui::pos2(
                        end.x.clamp(rect.left(), rect.right()),
                        end.y.clamp(rect.top(), rect.bottom()),
                    );
                    let min = a.min(b);
                    let max = a.max(b);
                    if max.x - min.x >= 4.0 && max.y - min.y >= 4.0 {
                        workspace.design.anchor = DesignAnchor::Region {
                            x: ((min.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64,
                            y: ((min.y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64,
                            width: ((max.x - min.x) / rect.width()).clamp(0.0, 1.0) as f64,
                            height: ((max.y - min.y) / rect.height()).clamp(0.0, 1.0) as f64,
                        };
                        workspace.design.anchor_tool = DesignAnchorTool::None;
                        workspace.mark_design_draft_changed();
                    }
                }
            }
            DesignAnchorTool::None if response.dragged() => {
                workspace.design.pan += ui.input(|input| input.pointer.delta());
            }
            _ => {}
        }
        if response.hovered() {
            let scroll = ctx.input(|input| input.raw_scroll_delta.y);
            if scroll.abs() > 0.0 {
                workspace.design.zoom =
                    (workspace.design.zoom * (1.0 + scroll * 0.001)).clamp(0.4, 5.0);
            }
        }
    }

    ui.add_space(5.0);
    let rationale_max_height = ui.available_height().max(0.0);
    egui::ScrollArea::vertical()
        .id_salt("design-frame-rationale")
        .max_height(rationale_max_height)
        .show(ui, |ui| {
            rationale_block(
                ui,
                "INTENTION",
                &revision.intent,
                "À compléter par l’agent.",
            );
            rationale_block(
                ui,
                "CHOIX VISUELS",
                &revision.visual_rationale,
                "L’agent expliquera pourquoi ces formes, couleurs et cadrages servent l’idée.",
            );
            rationale_block(
                ui,
                "MOUVEMENT & RACCORD",
                &revision.motion_plan,
                "La proposition précisera le mouvement prévu et le raccord avec la scène suivante.",
            );
            if let Some(explanation) = &revision.response_explanation {
                ui.label(
                    egui::RichText::new("MODIFICATIONS DE CETTE VERSION")
                        .small()
                        .strong()
                        .color(ACCENT()),
                );
                ui.label(explanation);
            }
        });
    image_rect
}

fn paint_anchors(ui: &egui::Ui, workspace: &StudioWorkspace, image_rect: egui::Rect) {
    let painter = ui
        .painter()
        .with_clip_rect(image_rect.intersect(ui.clip_rect()));
    for comment in &workspace.design.comments {
        let selected = workspace.design.selected_comment_id.as_deref() == Some(&comment.comment_id);
        let color = if selected { COMMENT_OPEN() } else { TEXTURE_TINT() };
        match comment.anchor {
            DesignAnchor::General => {}
            DesignAnchor::Point { x, y } => {
                let point = egui::pos2(
                    image_rect.left() + image_rect.width() * x as f32,
                    image_rect.top() + image_rect.height() * y as f32,
                );
                painter.circle_filled(point, 8.0, alpha(INPUT_BG(), 170));
                painter.circle_stroke(point, 8.0, egui::Stroke::new(2.0, color));
                painter.text(
                    point,
                    egui::Align2::CENTER_CENTER,
                    "•",
                    egui::FontId::proportional(17.0),
                    color,
                );
            }
            DesignAnchor::Region {
                x,
                y,
                width,
                height,
            } => {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(
                        image_rect.left() + image_rect.width() * x as f32,
                        image_rect.top() + image_rect.height() * y as f32,
                    ),
                    egui::vec2(
                        image_rect.width() * width as f32,
                        image_rect.height() * height as f32,
                    ),
                );
                painter.rect_stroke(
                    rect,
                    egui::CornerRadius::same(2),
                    egui::Stroke::new(2.0, color),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
    if workspace.design.anchor_tool == DesignAnchorTool::Point {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
}

pub(super) fn comments_panel_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    compact_stack: bool,
) {
    if active_right_tab(workspace, editor_ui) == FrameReviewRightTab::TimelineImages {
        timeline_images_ui::timeline_image_details_ui(ui, workspace, editor_ui);
        return;
    }
    workspace.refresh_design(false);
    let selected = workspace.design.selected_revision_id.clone();
    let revision = find_revision(workspace.design.board.as_ref(), &selected).cloned();
    let approval_current = workspace
        .design
        .board
        .as_ref()
        .is_some_and(|board| board.approval_current);
    let show_stack_hint = compact_stack && ui.available_width() >= 640.0;
    ui.horizontal_wrapped(|ui| {
        ui.heading("Commentaires");
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("FACULTATIF")
                .small()
                .strong()
                .color(ACCENT()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(workspace.design.comments.len().to_string()).color(ACCENT()),
            );
            if show_stack_hint {
                ui.small(egui::RichText::new("↓ Planche en dessous").color(TEXT_MUTED()));
            }
        });
    });
    ui.add_space(6.0);
    design_error_controls(ui, workspace);
    let use_columns = ui.available_width() >= 540.0;
    if use_columns {
        let body_size = ui.available_size();
        let left_width = (body_size.x * 0.42)
            .clamp(230.0, 290.0)
            .min((body_size.x - 280.0).max(180.0));
        let right_width = (body_size.x - left_width - 20.0).max(180.0);
        let editor_rows = if body_size.y < 155.0 { 2 } else { 3 };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.allocate_ui_with_layout(
                egui::vec2(left_width, body_size.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    comment_kind_controls(ui, workspace);
                    ui.add_space(7.0);
                    comments_list_and_status_ui(
                        ui,
                        workspace,
                        revision.as_ref(),
                        approval_current,
                        true,
                    );
                },
            );
            ui.separator();
            ui.allocate_ui_with_layout(
                egui::vec2(right_width, body_size.y),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    if body_size.y < 155.0 {
                        egui::ScrollArea::vertical()
                            .id_salt("design-new-comment-compact-form")
                            .auto_shrink([false, false])
                            .max_height(body_size.y)
                            .show(ui, |ui| {
                                ui.set_width(right_width);
                                new_comment_form_ui(ui, workspace, revision.as_ref(), editor_rows);
                            });
                    } else {
                        new_comment_form_ui(ui, workspace, revision.as_ref(), editor_rows);
                    }
                },
            );
        });
    } else {
        let body_width = ui.available_width();
        let body_height = ui.available_height();
        egui::ScrollArea::vertical()
            .id_salt("design-comments-compact-body")
            .auto_shrink([false, false])
            .max_height(body_height)
            .show(ui, |ui| {
                ui.set_width(body_width);
                comment_kind_controls(ui, workspace);
                ui.add_space(7.0);
                comments_list_and_status_ui(
                    ui,
                    workspace,
                    revision.as_ref(),
                    approval_current,
                    false,
                );
                ui.separator();
                new_comment_form_ui(ui, workspace, revision.as_ref(), 4);
            });
    }
}

fn comment_kind_controls(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    ui.horizontal_wrapped(|ui| {
        for (kind, label) in [
            (Some(DesignCommentKind::Correct), "Corriger"),
            (Some(DesignCommentKind::Redo), "Refaire"),
            (Some(DesignCommentKind::Note), "Remarque"),
        ] {
            let active = kind == Some(workspace.design.kind);
            if ui.selectable_label(active, label).clicked() {
                workspace.design.kind = kind.unwrap_or(DesignCommentKind::Correct);
                workspace.mark_design_draft_changed();
            }
        }
    });
}

fn comments_list_and_status_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    revision: Option<&DesignRevision>,
    approval_current: bool,
    scroll_list: bool,
) {
    if scroll_list {
        let list_height = (ui.available_height() - 64.0).max(32.0);
        egui::ScrollArea::vertical()
            .id_salt("design-comments")
            .max_height(list_height)
            .show(ui, |ui| comments_list_ui(ui, workspace, revision));
    } else {
        comments_list_ui(ui, workspace, revision);
    }

    egui::Frame::new()
        .fill(alpha(ACCENT(), 32))
        .stroke(egui::Stroke::new(1.0, alpha(ACCENT(), 96)))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.strong(if approval_current {
                "Aucun retour n’est nécessaire pour continuer."
            } else {
                "Le retour est facultatif."
            });
            ui.small(if approval_current {
                "Les commentaires restent disponibles pour corriger la planche plus tard."
            } else {
                "Valide d’abord la planche; le retour reste facultatif."
            });
        });
}

fn comments_list_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    revision: Option<&DesignRevision>,
) {
    if workspace.design.comments.is_empty() {
        ui.label(if revision.is_some() {
            "Aucune remarque sur cette version."
        } else {
            "Ouvre une frame pour voir ses remarques."
        });
    }
    let comments = workspace.design.comments.clone();
    for comment in comments {
        comment_card(ui, workspace, &comment);
    }
}

fn new_comment_form_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    revision: Option<&DesignRevision>,
    editor_rows: usize,
) {
    ui.label(
        egui::RichText::new("NOUVELLE REMARQUE · VERSION CIBLÉE")
            .small()
            .strong()
            .color(TEXT_MUTED()),
    );
    if let Some(revision) = revision {
        ui.small(format!(
            "v{} · {}",
            revision.revision_number,
            scene_frame_title(workspace.design.board.as_ref(), revision)
        ));
    } else if workspace.video_capture.active {
        if let Some(idx) = workspace.video_capture.selected_frame_index {
            if let Some(frame) = workspace.video_capture.frames.get(idx) {
                ui.small(format!(
                    "{} · Frame #{}",
                    frame.timecode_str, frame.frame_number
                ));
            }
        }
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .selectable_label(
                matches!(workspace.design.anchor, DesignAnchor::General),
                "Texte",
            )
            .clicked()
        {
            workspace.design.anchor = DesignAnchor::General;
            workspace.design.anchor_tool = DesignAnchorTool::None;
            workspace.mark_design_draft_changed();
        }
        if ui
            .selectable_label(
                matches!(workspace.design.anchor, DesignAnchor::Point { .. })
                    || workspace.design.anchor_tool == DesignAnchorTool::Point,
                "Point",
            )
            .clicked()
        {
            workspace.design.anchor_tool = DesignAnchorTool::Point;
        }
        if ui
            .selectable_label(
                matches!(workspace.design.anchor, DesignAnchor::Region { .. })
                    || workspace.design.anchor_tool == DesignAnchorTool::Region,
                "Zone",
            )
            .clicked()
        {
            workspace.design.anchor_tool = DesignAnchorTool::Region;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(match workspace.design.anchor_tool {
                DesignAnchorTool::Point => "Clique l’image",
                DesignAnchorTool::Region => "Glisse sur l’image",
                DesignAnchorTool::None => anchor_label(&workspace.design.anchor),
            });
        });
    });
    let edit = ui.add_enabled(
        !workspace.design_mutation_locked(),
        egui::TextEdit::multiline(&mut workspace.design.draft_text)
            .desired_width(ui.available_width())
            .desired_rows(editor_rows)
            .hint_text("Décris précisément ce qui fonctionne ou ce qui doit changer…"),
    );
    if edit.changed() {
        workspace.mark_design_draft_changed();
    }
    ui.horizontal(|ui| {
        if workspace.design.draft_save_error.is_some() {
            ui.small("Brouillon non sauvegardé · texte conservé");
        } else if workspace.design.draft_dirty {
            if workspace.design_draft_save_pending() {
                ui.small("Sauvegarde du brouillon en cours…");
            } else {
                ui.small("Brouillon à sauvegarder…");
            }
        } else {
            ui.small("Brouillon sauvegardé sur cet ordinateur");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let enabled = (!workspace.design.selected_revision_id.is_empty()
                || (workspace.video_capture.active
                    && workspace.video_capture.selected_frame_index.is_some()))
                && !workspace.design.draft_text.trim().is_empty()
                && !workspace.design.draft_dirty
                && !workspace.design_mutation_locked();
            if ui
                .add_enabled(enabled, egui::Button::new("Publier le retour"))
                .clicked()
            {
                if workspace.video_capture.active {
                    if let Some(idx) = workspace.video_capture.selected_frame_index {
                        if let Some(frame) = workspace.video_capture.frames.get_mut(idx) {
                            frame.has_comment = true;
                        }
                    }
                    workspace.video_capture.status =
                        Some("Remarque enregistrée sur la capture vidéo.".into());
                    workspace.design.draft_text.clear();
                } else {
                    workspace.publish_design_comment_async();
                }
            }
        });
    });
    ui.add_space(5.0);
}

fn comment_card(ui: &mut egui::Ui, workspace: &mut StudioWorkspace, comment: &DesignComment) {
    let selected = workspace.design.selected_comment_id.as_deref() == Some(&comment.comment_id);
    egui::Frame::new()
        .fill(if selected { PANEL_RAISED() } else { PANEL() })
        .stroke(egui::Stroke::new(
            1.0,
            if selected { ACCENT() } else { SEPARATOR() },
        ))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(selected, status_label(&comment.status))
                    .clicked()
                {
                    workspace.design.selected_comment_id = Some(comment.comment_id.clone());
                    workspace.design.anchor = comment.anchor.clone();
                }
                ui.label(kind_label(comment.kind));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(anchor_label(&comment.anchor));
                });
            });
            ui.label(&comment.body);
            if comment.status == "to_verify" {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !workspace.design_mutation_locked(),
                            egui::Button::new("✓ Accepter la correction"),
                        )
                        .clicked()
                    {
                        workspace.accept_design_correction_async(
                            &comment.comment_id,
                            &comment.revision_id,
                            comment.revision,
                        );
                    }
                    if ui
                        .add_enabled(
                            !workspace.design_mutation_locked(),
                            egui::Button::new("Demander une nouvelle correction"),
                        )
                        .clicked()
                    {
                        if workspace.design.rework_comment_id.as_deref()
                            != Some(&comment.comment_id)
                        {
                            workspace.design.rework_comment_id = Some(comment.comment_id.clone());
                            workspace.design.rework_text.clear();
                        }
                    }
                });
                if workspace.design.rework_comment_id.as_deref() == Some(&comment.comment_id) {
                    let response = ui.add_enabled(
                        !workspace.design_mutation_locked(),
                        egui::TextEdit::multiline(&mut workspace.design.rework_text)
                            .desired_rows(2)
                            .hint_text("Précise ce qui reste à modifier sur cette image…"),
                    );
                    if response.changed() {
                        workspace.mark_design_rework_changed();
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !workspace.design_mutation_locked(),
                                egui::Button::new("Annuler"),
                            )
                            .clicked()
                        {
                            workspace.design.rework_comment_id = None;
                            workspace.design.rework_text.clear();
                        }
                        let ready = !workspace.design.rework_text.trim().is_empty();
                        if ui
                            .add_enabled(
                                ready && !workspace.design_mutation_locked(),
                                egui::Button::new("Publier la nouvelle correction"),
                            )
                            .clicked()
                        {
                            workspace.request_design_rework_async(
                                &comment.comment_id,
                                &comment.revision_id,
                                comment.revision,
                                &comment.body,
                            );
                        }
                    });
                }
            } else if comment.kind == DesignCommentKind::Note && comment.status == "open" {
                if ui
                    .add_enabled(
                        !workspace.design_mutation_locked(),
                        egui::Button::new("Résoudre la remarque"),
                    )
                    .clicked()
                {
                    workspace.resolve_design_comment_async(
                        &comment.comment_id,
                        &comment.revision_id,
                        comment.revision,
                    );
                }
            }
        });
    ui.add_space(4.0);
}

pub(super) fn board_strip_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    height: f32,
    view: &mut EditingStudioView,
    board_open: &mut bool,
    columns: &mut DesignBoardColumns,
    board_selection_revision_id: &mut Option<String>,
) {
    workspace.refresh_design(false);
    let board_snapshot = workspace.design.board.clone();
    ui.horizontal(|ui| {
        if let Some(board) = &board_snapshot {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(&board.project_title)
                        .strong()
                        .color(TEXT()),
                );
                ui.label(
                    egui::RichText::new(format!("PLANCHE · RÉVISION {}", board.revision))
                        .small()
                        .color(TEXT_MUTED()),
                );
            });
        } else if workspace.design.loading {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spinner();
                ui.label("Chargement de la planche…");
            });
        }
    });
    if let Some(board) = &board_snapshot {
        ui.horizontal_wrapped(|ui| {
            if board.approval_current {
                ui.label(
                    egui::RichText::new(format!("Planche validée · révision {}", board.revision))
                        .strong()
                        .color(ACCENT()),
                );
            } else {
                let button = ui.add_enabled(
                    board.can_approve && !workspace.design_mutation_locked(),
                    egui::Button::new("Valider la planche et autoriser l’animation"),
                );
                if button.clicked() {
                    workspace.approve_design_board_async(board.revision);
                }
                button.on_hover_text(
                    board
                        .block_reason
                        .as_deref()
                        .unwrap_or("Valider les images courantes de toutes les scènes."),
                );
            }
            if ui.button("Actualiser la planche").clicked() {
                workspace.refresh_design(true);
            }
            ui.label(
                egui::RichText::new(format!(
                    "{REQUIRED_DESIGN_FRAMES_PER_SCENE} frames distinctes par scène"
                ))
                .strong()
                .color(ACCENT()),
            )
            .on_hover_text(
                "Les versions d’une même frame ne comptent pas séparément. Chaque scène doit utiliser une fois les rangs 1 à 12.",
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (option, label, tooltip) in [
                    (
                        DesignBoardColumns::Twelve,
                        "12",
                        "Jusqu’à douze cartes par ligne, selon la largeur disponible.",
                    ),
                    (
                        DesignBoardColumns::Six,
                        "6",
                        "Jusqu’à six cartes par ligne, selon la largeur disponible.",
                    ),
                    (DesignBoardColumns::Five, "5", "Jusqu’à cinq cartes par ligne."),
                    (DesignBoardColumns::Four, "4", "Jusqu’à quatre cartes par ligne."),
                    (DesignBoardColumns::Three, "3", "Jusqu’à trois cartes par ligne."),
                    (DesignBoardColumns::Two, "2", "Jusqu’à deux cartes par ligne."),
                    (
                        DesignBoardColumns::One,
                        "1",
                        "Une carte horizontale par ligne.",
                    ),
                ] {
                    ui.selectable_value(columns, option, label)
                        .on_hover_text(tooltip);
                }
                ui.label(egui::RichText::new("Cartes par ligne").color(TEXT_MUTED()));
            });
        });
    }
    if let Some(board) = &board_snapshot {
        ui.horizontal(|ui| {
            if board.approval_current {
                ui.colored_label(ACCENT(), "✓ Validée pour cette révision");
            } else if let Some(reason) = &board.block_reason {
                ui.colored_label(WARNING(), reason);
            } else {
                ui.label(
                    egui::RichText::new(format!(
                        "{} scènes · proposition à vérifier",
                        board.scenes.len()
                    ))
                    .color(TEXT_MUTED()),
                );
            }
            if workspace.design.loading {
                ui.spinner();
            }
        });
    }
    design_error_controls(ui, workspace);
    let Some(board) = board_snapshot else {
        let label = if workspace.design.loading {
            "La planche se charge…"
        } else {
            "Aucune frame de conception pour ce projet"
        };
        ui.add_space(8.0);
        ui.vertical_centered(|ui| ui.label(egui::RichText::new(label).color(TEXT_MUTED())));
        return;
    };
    if board.scenes.is_empty() {
        ui.add_space(7.0);
        ui.label(
            egui::RichText::new(
                "Préparation en cours · l’agent doit d’abord proposer les scènes de la planche.",
            )
            .color(TEXT_MUTED()),
        );
        return;
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("editing-studio-design-board-scroll")
        .auto_shrink([false, false])
        .max_height((height - 108.0).max(120.0))
        .show(ui, |ui| {
            for scene in &board.scenes {
                scene_lane(
                    ui,
                    workspace,
                    scene,
                    view,
                    board_open,
                    board_selection_revision_id,
                    *columns,
                    true,
                    None,
                );
                ui.add_space(10.0);
            }
        });
}

pub(super) fn board_inline_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let tab = active_right_tab(workspace, editor_ui);
    let timeline_count = workspace
        .composition
        .active
        .as_ref()
        .map(|comp| timeline_image_entries(comp).len())
        .unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(
                tab == FrameReviewRightTab::TimelineImages,
                format!("Images de la timeline ({timeline_count})"),
            )
            .clicked()
        {
            workspace.video_capture.active = false;
            editor_ui.frame_review_right_tab = FrameReviewRightTab::TimelineImages;
            editor_ui.frame_review_tab_project_id = workspace.project_id.clone();
        }
        if ui
            .selectable_label(
                tab == FrameReviewRightTab::DesignBoard,
                "Planche de conception (12 frames)",
            )
            .clicked()
        {
            workspace.video_capture.active = false;
            editor_ui.frame_review_right_tab = FrameReviewRightTab::DesignBoard;
            editor_ui.frame_review_tab_project_id = workspace.project_id.clone();
        }
        if ui
            .selectable_label(
                tab == FrameReviewRightTab::VideoCaptures,
                "Captures vidéo du projet",
            )
            .clicked()
        {
            workspace.video_capture.active = true;
            editor_ui.frame_review_right_tab = FrameReviewRightTab::VideoCaptures;
            editor_ui.frame_review_tab_project_id = workspace.project_id.clone();
        }
    });
    ui.add_space(4.0);

    match active_right_tab(workspace, editor_ui) {
        FrameReviewRightTab::TimelineImages => {
            let ctx = ui.ctx().clone();
            timeline_images_ui::timeline_images_board_ui(ui, &ctx, workspace, editor_ui);
            return;
        }
        FrameReviewRightTab::VideoCaptures => {
            let ctx = ui.ctx().clone();
            super::editing_studio_video_capture_ui::video_capture_board_ui(ui, &ctx, workspace);
            return;
        }
        FrameReviewRightTab::DesignBoard => {}
    }
    let view = &mut editor_ui.view;
    let board_open = &mut editor_ui.design_board_open;
    let columns = &mut editor_ui.design_board_columns;
    let reveal_revision_id = &mut editor_ui.design_timeline.reveal_revision_id;
    let board_selection_revision_id = &mut editor_ui.design_timeline.board_selection_revision_id;

    let board_snapshot = workspace.design.board.clone();
    ui.set_min_width(ui.available_width());
    ui.horizontal(|ui| {
        let title = if ui.available_width() < 250.0 {
            "Planche"
        } else {
            "Frames de conception"
        };
        ui.label(egui::RichText::new(title).strong().size(15.0).color(TEXT()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let expand = ui.small_button("⛶ Agrandir");
            if expand.clicked() {
                *board_open = true;
            }
            expand.on_hover_text("Agrandir la planche de conception");
        });
    });
    if let Some(board) = &board_snapshot {
        ui.label(
            egui::RichText::new(&board.project_title)
                .small()
                .strong()
                .color(TEXT_MUTED()),
        );
        ui.horizontal_wrapped(|ui| {
            if board.approval_current {
                ui.colored_label(ACCENT(), format!("✓ Validée · r{}", board.revision));
            } else if let Some(reason) = &board.block_reason {
                ui.colored_label(WARNING(), reason);
            } else {
                ui.colored_label(WARNING(), format!("À vérifier · r{}", board.revision));
            }
            ui.add_space(6.0);
            let frame_count: usize = board.scenes.iter().map(|scene| scene.frames.len()).sum();
            ui.label(
                egui::RichText::new(format!("{frame_count} frames"))
                    .small()
                    .color(TEXT_MUTED()),
            );
            if workspace.design.loading {
                ui.spinner();
            }
        });
    } else if workspace.design.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(egui::RichText::new("Chargement de la planche…").color(TEXT_MUTED()));
        });
    }
    ui.separator();

    let Some(board) = board_snapshot else {
        let label = if workspace.design.loading {
            "La planche se charge…"
        } else {
            "Aucune frame de conception pour ce projet"
        };
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new(label).color(TEXT_MUTED()));
        });
        return;
    };
    if board.scenes.is_empty() {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("Les scènes de la planche sont en préparation.").color(TEXT_MUTED()),
        );
        return;
    }

    let reveal_target = reveal_revision_id
        .as_deref()
        .filter(|revision_id| {
            board.scenes.iter().any(|scene| {
                scene.frames.iter().any(|frame| {
                    frame.revisions.iter().any(|revision| revision.revision_id == *revision_id)
                })
            })
        })
        .map(str::to_owned);
    egui::ScrollArea::vertical()
        .id_salt(("editing-studio-design-board-inline-scroll", workspace.project_id.clone()))
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            for scene in &board.scenes {
                scene_lane(
                    ui,
                    workspace,
                    scene,
                    view,
                    board_open,
                    board_selection_revision_id,
                    *columns,
                    false,
                    reveal_target.as_deref(),
                );
                ui.add_space(8.0);
            }
        });
    if reveal_revision_id.is_some() {
        *reveal_revision_id = None;
    }
}

fn scene_lane(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    scene: &DesignScene,
    view: &mut EditingStudioView,
    board_open: &mut bool,
    board_selection_revision_id: &mut Option<String>,
    requested_columns: DesignBoardColumns,
    close_board_on_selection: bool,
    reveal_revision_id: Option<&str>,
) {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("SCÈNE {:02}", scene.sequence))
                        .small()
                        .strong()
                        .color(ACCENT()),
                );
                ui.separator();
                ui.heading(egui::RichText::new(&scene.title).color(TEXT()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count_label = if scene.state == "preparing" && scene.frames.is_empty() {
                        format!(
                            "En préparation · 0 / {REQUIRED_DESIGN_FRAMES_PER_SCENE} frames"
                        )
                    } else {
                        format!(
                            "{} / {REQUIRED_DESIGN_FRAMES_PER_SCENE} frames",
                            scene.frames.len()
                        )
                    };
                    let count_color = if scene.has_required_frame_set() {
                        ACCENT()
                    } else {
                        WARNING()
                    };
                    ui.colored_label(count_color, egui::RichText::new(count_label).small())
                        .on_hover_text(
                            "Chaque scène doit avoir douze images distinctes, rangées de 1 à 12. Les versions d’une frame ne comptent pas séparément.",
                        );
                });
            });
            ui.add_space(8.0);
            if scene.frames.is_empty() {
                egui::Frame::new()
                    .fill(PANEL())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                    .corner_radius(egui::CornerRadius::same(7))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_width((ui.available_width() - 24.0).max(260.0));
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Image en préparation").strong().color(TEXT()));
                            ui.label(egui::RichText::new("L’animation reste bloquée tant que la planche n’est pas validée.").small().color(TEXT_MUTED()));
                        });
                    });
            } else {
                let gap = 8.0;
                let row_layout_slack = 24.0;
                let available_width = ui.available_width().max(1.0);
                let fit_columns = ((available_width - row_layout_slack + gap)
                    / (142.0 + gap))
                    .floor()
                    .max(1.0) as usize;
                let columns = requested_columns.count().min(fit_columns).max(1);
                let horizontal_layout = requested_columns == DesignBoardColumns::One
                    && (close_board_on_selection || available_width >= 400.0);
                let card_width = if columns == 1 {
                    available_width
                } else {
                    (available_width
                        - gap * columns.saturating_sub(1) as f32
                        - row_layout_slack)
                        / columns as f32
                };
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                ui.horizontal_wrapped(|ui| {
                    for frame in &scene.frames {
                        let frame_rect = frame_card(
                            ui,
                            workspace,
                            frame,
                            &scene.title,
                            view,
                            board_open,
                            card_width,
                            horizontal_layout,
                            close_board_on_selection,
                            board_selection_revision_id,
                        );
                        if reveal_revision_id.is_some_and(|revision_id| {
                            frame.revisions.iter().any(|revision| revision.revision_id == revision_id)
                        }) && !ui.clip_rect().contains_rect(frame_rect)
                        {
                            ui.scroll_to_rect(frame_rect, Some(egui::Align::Center));
                        }
                    }
                });
            }
        });
}

fn frame_card(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    frame: &DesignFrame,
    scene_title: &str,
    view: &mut EditingStudioView,
    board_open: &mut bool,
    card_width: f32,
    horizontal_layout: bool,
    close_board_on_selection: bool,
    board_selection_revision_id: &mut Option<String>,
) -> egui::Rect {
    let selected = frame
        .revisions
        .iter()
        .any(|revision| revision.revision_id == workspace.design.selected_revision_id);
    let current = &frame.current;
    workspace.queue_design_texture(&current.revision_id, 320);
    let texture = workspace
        .design
        .texture_cache
        .get(&(current.revision_id.clone(), 320))
        .cloned();
    let one_per_row = horizontal_layout;
    let inner_card_width = (card_width - 14.0).max(100.0);
    let thumb_width = if one_per_row {
        (card_width * 0.31)
            .clamp(210.0, 390.0)
            .min(inner_card_width)
    } else {
        inner_card_width
    };
    let thumb_height = (thumb_width * 9.0 / 16.0).clamp(58.0, 220.0);
    let card_height = if one_per_row {
        thumb_height + 28.0
    } else {
        thumb_height
            + if card_width < 190.0 { 118.0 } else { 100.0 }
            + if frame.revisions.len() > 1 { 22.0 } else { 0.0 }
    };
    let response = ui.allocate_ui_with_layout(
        egui::vec2(card_width, card_height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(if selected { alpha(ACCENT(), 41) } else { PANEL() })
                .stroke(egui::Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected { ACCENT() } else { SEPARATOR() },
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(7))
                .show(ui, |ui| {
                    ui.set_min_width(inner_card_width);
                    let select_revision =
                        |workspace: &mut StudioWorkspace,
                         view: &mut EditingStudioView,
                         board_open: &mut bool,
                         board_selection_revision_id: &mut Option<String>| {
                            workspace.select_design_revision(&current.revision_id);
                            if workspace.design.selected_revision_id != current.revision_id {
                                return;
                            }
                            *board_selection_revision_id = Some(current.revision_id.clone());
                            *view = EditingStudioView::FrameReview;
                            if close_board_on_selection {
                                *board_open = false;
                            }
                        };
                    let draw_thumbnail = |ui: &mut egui::Ui, size: egui::Vec2| {
                        let (thumb, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        ui.painter()
                            .rect_filled(thumb, egui::CornerRadius::same(4), APP_BG());
                        if let Some(texture) = &texture {
                            let image = fit_rect(thumb.shrink(2.0), texture.size_vec2());
                            ui.painter().image(
                                texture.id(),
                                image,
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                TEXTURE_TINT(),
                            );
                        } else if !current.image_available {
                            ui.painter().text(
                                thumb.center(),
                                egui::Align2::CENTER_CENTER,
                                "Image indisponible",
                                egui::FontId::proportional(10.0),
                                TEXT_MUTED(),
                            );
                        } else {
                            ui.painter().text(
                                thumb.center(),
                                egui::Align2::CENTER_CENTER,
                                "Frame en chargement…",
                                egui::FontId::proportional(10.0),
                                TEXT_MUTED(),
                            );
                        }
                        response
                    };
                    if one_per_row {
                        ui.horizontal_top(|ui| {
                            let response =
                                draw_thumbnail(ui, egui::vec2(thumb_width, thumb_height));
                            if response.clicked() {
                                select_revision(
                                    workspace,
                                    view,
                                    board_open,
                                    board_selection_revision_id,
                                );
                            }
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} · v{}",
                                            frame.sequence, current.revision_number
                                        ))
                                        .strong()
                                        .color(TEXT()),
                                    );
                                    ui.label(
                                        egui::RichText::new(status_label(&frame_status(frame)))
                                            .small()
                                            .color(ACCENT()),
                                    );
                                });
                                ui.label(egui::RichText::new(scene_title).strong().color(TEXT()));
                                ui.label(
                                    egui::RichText::new(short_rationale(&current.visual_rationale))
                                        .small()
                                        .color(TEXT_MUTED()),
                                );
                                draw_frame_versions(
                                    ui,
                                    frame,
                                    workspace,
                                    view,
                                    board_open,
                                    close_board_on_selection,
                                    board_selection_revision_id,
                                );
                            });
                        });
                    } else {
                        let response =
                            draw_thumbnail(ui, egui::vec2(inner_card_width, thumb_height));
                        if response.clicked() {
                            select_revision(
                                workspace,
                                view,
                                board_open,
                                board_selection_revision_id,
                            );
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} · v{}",
                                    frame.sequence, current.revision_number
                                ))
                                .strong()
                                .color(TEXT()),
                            );
                            if card_width >= 190.0 {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(status_label(&frame_status(frame)))
                                                .small()
                                                .color(ACCENT()),
                                        );
                                    },
                                );
                            }
                        });
                        if card_width < 190.0 {
                            ui.label(
                                egui::RichText::new(status_label(&frame_status(frame)))
                                    .small()
                                    .color(ACCENT()),
                            );
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                scene_title,
                                short_rationale(&current.visual_rationale)
                            ))
                            .small()
                            .color(TEXT_MUTED()),
                        );
                        draw_frame_versions(
                            ui,
                            frame,
                            workspace,
                            view,
                            board_open,
                            close_board_on_selection,
                            board_selection_revision_id,
                        );
                    }
                });
        },
    );
    response.response.rect
}

fn draw_frame_versions(
    ui: &mut egui::Ui,
    frame: &DesignFrame,
    workspace: &mut StudioWorkspace,
    view: &mut EditingStudioView,
    board_open: &mut bool,
    close_board_on_selection: bool,
    board_selection_revision_id: &mut Option<String>,
) {
    if frame.revisions.len() <= 1 {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.small("Versions");
        for revision in &frame.revisions {
            let response = ui.small_button(format!("v{}", revision.revision_number));
            if response.clicked() {
                workspace.select_design_revision(&revision.revision_id);
                if workspace.design.selected_revision_id == revision.revision_id {
                    *board_selection_revision_id = Some(revision.revision_id.clone());
                    *view = EditingStudioView::FrameReview;
                    if close_board_on_selection {
                        *board_open = false;
                    }
                }
            }
            if response.hovered() {
                ctx_tooltip(response, &revision.response_explanation);
            }
        }
    });
}

fn ctx_tooltip(response: egui::Response, text: &Option<String>) {
    if let Some(text) = text {
        response.on_hover_text(text);
    }
}

fn frame_status(frame: &DesignFrame) -> String {
    if frame.corrections_to_verify > 0 {
        return "À vérifier".into();
    }
    if frame.working_corrections > 0 {
        return "En cours".into();
    }
    if frame.pending_corrections > 0 {
        return "Correction demandée".into();
    }
    if frame.current.decision_status == "accepted" {
        return "Validée".into();
    }
    "Proposition à vérifier".into()
}

fn find_revision<'a>(
    board: Option<&'a DesignBoard>,
    revision_id: &str,
) -> Option<&'a DesignRevision> {
    board?
        .scenes
        .iter()
        .flat_map(|scene| &scene.frames)
        .flat_map(|frame| &frame.revisions)
        .find(|revision| revision.revision_id == revision_id)
}

fn scene_frame_title(board: Option<&DesignBoard>, revision: &DesignRevision) -> String {
    board
        .and_then(|board| {
            board.scenes.iter().find(|scene| {
                scene
                    .frames
                    .iter()
                    .any(|frame| frame.frame_id == revision.frame_id)
            })
        })
        .map(|scene| format!("{} · scène {}", scene.title, scene.sequence))
        .unwrap_or_else(|| "Frame de conception".into())
}

fn empty_state(board: Option<&DesignBoard>, loading: bool) -> (&'static str, &'static str) {
    if loading {
        (
            "Préparation de la frame…",
            "L’image et sa justification seront présentées ici.",
        )
    } else if board.is_some_and(|board| !board.scenes.is_empty()) {
        (
            "Images en préparation",
            "Les scènes sont définies; l’agent n’a pas encore remis de frame.",
        )
    } else {
        (
            "Aucune image de conception",
            "La planche apparaîtra ici quand l’agent aura présenté ses premières images.",
        )
    }
}

fn rationale_block(ui: &mut egui::Ui, heading: &str, text: &str, fallback: &str) {
    ui.label(egui::RichText::new(heading).small().strong().color(ACCENT()));
    ui.label(if text.trim().is_empty() {
        fallback
    } else {
        text
    });
    ui.add_space(4.0);
}

pub(super) fn fit_rect(bounds: egui::Rect, size: egui::Vec2) -> egui::Rect {
    let safe_size = size.max(egui::vec2(1.0, 1.0));
    let scale = (bounds.width() / safe_size.x)
        .min(bounds.height() / safe_size.y)
        .max(0.0);
    egui::Rect::from_center_size(bounds.center(), safe_size * scale)
}

fn fit_two(
    bounds: &egui::Rect,
    half_width: f32,
    left: &Option<egui::TextureHandle>,
    right: &Option<egui::TextureHandle>,
) -> (egui::Rect, egui::Rect) {
    let left_bounds =
        egui::Rect::from_min_size(bounds.min, egui::vec2(half_width, bounds.height()));
    let right_bounds = egui::Rect::from_min_size(
        egui::pos2(bounds.center().x + 8.0, bounds.top()),
        egui::vec2(half_width, bounds.height()),
    );
    let left_rect = left
        .as_ref()
        .map(|texture| fit_rect(left_bounds, texture.size_vec2()))
        .unwrap_or(left_bounds);
    let right_rect = right
        .as_ref()
        .map(|texture| fit_rect(right_bounds, texture.size_vec2()))
        .unwrap_or(right_bounds);
    (left_rect, right_rect)
}

fn paint_image(
    ui: &egui::Ui,
    viewport: &egui::Rect,
    image_rect: egui::Rect,
    texture: Option<&egui::TextureHandle>,
) {
    if let Some(texture) = texture {
        ui.painter().with_clip_rect(*viewport).image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            TEXTURE_TINT(),
        );
    } else {
        ui.painter().text(
            image_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Chargement…",
            egui::FontId::proportional(12.0),
            TEXT_MUTED(),
        );
    }
}

fn short_rationale(rationale: &str) -> String {
    let text = rationale.trim();
    if text.is_empty() {
        return "Justification en préparation".into();
    }
    let mut chars = text.chars();
    let short: String = chars.by_ref().take(83).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}

fn status_label(status: &str) -> &'static str {
    match status {
        "pending" => "En attente de prise en charge",
        "in_progress" => "En cours",
        "to_verify" => "À vérifier",
        "resolved" => "Résolu",
        "blocked" => "Bloqué",
        "accepted" => "Validée",
        _ => "Ouvert",
    }
}

fn kind_label(kind: DesignCommentKind) -> &'static str {
    match kind {
        DesignCommentKind::Correct => "Corriger",
        DesignCommentKind::Redo => "Refaire",
        DesignCommentKind::Note => "Remarque",
    }
}

fn anchor_label(anchor: &DesignAnchor) -> &'static str {
    match anchor {
        DesignAnchor::General => "Image entière",
        DesignAnchor::Point { .. } => "Point",
        DesignAnchor::Region { .. } => "Zone",
    }
}
