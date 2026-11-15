use super::super::{
    app_state::EditingStudioUiState,
    editing_studio_text_audio_ui::{apply_edit, set_playhead},
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{
    AudioClipKind, AudioTreatment, TextAudioEdit, Workspace as StudioWorkspace,
};

// ── Constantes ──────────────────────────────────────────────────────────────

const DEFAULT_ROW_HEIGHT: f32 = 42.0;
#[allow(dead_code)]
const MIN_ROW_HEIGHT: f32 = 32.0;
#[allow(dead_code)]
const MAX_ROW_HEIGHT: f32 = 56.0;
const SNAP_THRESHOLD_PX: f32 = 6.0;
const ZOOM_MIN: f32 = 0.25;
const ZOOM_MAX: f32 = 8.0;
const RULER_HEIGHT: f32 = 22.0;
const FRAME_REFERENCE_HEIGHT: f32 = 26.0;
const HEADER_WIDTH: f32 = 120.0;

const ROW_HEIGHT_STEPS: [f32; 3] = [32.0, 42.0, 56.0];
const ROW_HEIGHT_ID: &str = "audio-row-height";
const ROW_MUTED_ID: &str = "audio-row-muted";
const ROW_SOLO_ID: &str = "audio-row-solo";
const ROW_LOCKED_ID: &str = "audio-row-locked";

const ROW_LABELS: [&str; 4] = [
    "Passages (rep\u{00e8}re)",
    "Voix",
    "Musique",
    "Effets sonores",
];

// ── Structures ──────────────────────────────────────────────────────────────

pub(super) struct AudioTimelineItem {
    pub id: String,
    pub label: String,
    pub start_us: i64,
    pub end_us: i64,
    pub color: egui::Color32,
    pub show_anchor_icon: bool,
    pub show_ducking_badge: bool,
    pub asset_id: String,
    pub fade_in_us: i64,
    pub fade_out_us: i64,
    pub is_candidate: bool,
    #[allow(dead_code)]
    pub clip_kind: AudioClipKind,
}

// ── Entrée publique ─────────────────────────────────────────────────────────

pub(super) fn audio_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };

    // ── Zoom ────────────────────────────────────────────────────────────
    let mut zoom = editor_ui
        .text_audio_timeline_zoom
        .unwrap_or(1.0)
        .clamp(ZOOM_MIN, ZOOM_MAX);
    let duration_us = composition.duration_us().max(0);

    // ── Allocation : barre de zoom puis timeline ────────────────────────
    let controls_height = 24.0;
    let (controls_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), controls_height),
        egui::Sense::hover(),
    );
    let timeline_height = (height - controls_height)
        .max(FRAME_REFERENCE_HEIGHT + RULER_HEIGHT + 4.0 * 16.0);
    let (timeline_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), timeline_height),
        egui::Sense::hover(),
    );

    // Fond complet de la timeline pour garantir l'absence de vide noir non rendu
    ui.painter_at(timeline_rect)
        .rect_filled(timeline_rect, egui::CornerRadius::ZERO, PANEL);

    let canvas_left = timeline_rect.left() + HEADER_WIDTH;
    let canvas_width = (timeline_rect.width() - HEADER_WIDTH).max(0.0);
    let canvas_viewport_rect = egui::Rect::from_min_size(
        egui::pos2(canvas_left, timeline_rect.top()),
        egui::vec2(canvas_width, timeline_rect.height()),
    );
    let mut canvas_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-timeline-canvas-viewport")
            .max_rect(canvas_viewport_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    canvas_ui.set_clip_rect(ui.clip_rect().intersect(canvas_viewport_rect));

    let scroll_area_id = canvas_ui.make_persistent_id(egui::Id::new("audio-timeline-horizontal"));
    let current_scroll_x = egui::containers::scroll_area::State::load(ctx, scroll_area_id)
        .map_or(0.0, |state| state.offset.x);
    let mut zoom_scroll_offset = None;
    if ui.rect_contains_pointer(canvas_viewport_rect) {
        let (scroll, zoom_modifier, pointer, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl || input.modifiers.shift,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        let pointer_gesture = scroll != egui::Vec2::ZERO && zoom_modifier;
        let pinch_gesture = (zoom_delta - 1.0).abs() > f32::EPSILON;
        if pointer_gesture || pinch_gesture {
            let scroll_amount = if scroll.y.abs() > f32::EPSILON {
                scroll.y
            } else {
                scroll.x
            };
            let factor = if pinch_gesture {
                zoom_delta
            } else {
                (scroll_amount * 0.01).exp()
            };
            let pointer_x = pointer.map_or(canvas_viewport_rect.left(), |position| {
                position
                    .x
                    .clamp(canvas_viewport_rect.left(), canvas_viewport_rect.right())
            });
            let pointer_offset_x = pointer_x - canvas_viewport_rect.left();
            let old_pixels_per_second = 80.0 * zoom;
            let anchor_seconds =
                (current_scroll_x + pointer_offset_x) as f64 / old_pixels_per_second as f64;
            zoom = (zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
            let new_pixels_per_second = 80.0 * zoom;
            zoom_scroll_offset = Some(
                (anchor_seconds * new_pixels_per_second as f64 - pointer_offset_x as f64).max(0.0)
                    as f32,
            );
            editor_ui.text_audio_timeline_zoom = Some(zoom);
            ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
            ctx.request_repaint();
        }
    }

    // « Ajuster » : toute la durée dans la largeur visible du canvas.
    let canvas_visible_width = (timeline_rect.width() - HEADER_WIDTH).max(1.0);
    let fit_zoom = if duration_us > 0 {
        (canvas_visible_width as f64 / (duration_us as f64 / 1_000_000.0 * 80.0).max(1.0)) as f32
    } else {
        1.0
    };
    draw_zoom_controls(ui, ctx, controls_rect, &mut zoom, fit_zoom, editor_ui);

    // Sans clip temporisé, la règle couvre le viewport au zoom courant au
    // lieu de disparaître avec la durée nulle de la composition.
    let duration_seconds = if duration_us > 0 {
        duration_us as f64 / 1_000_000.0
    } else {
        canvas_visible_width as f64 / (80.0 * zoom as f64)
    };
    let pixels_per_second = 80.0 * zoom;
    let content_width = (duration_seconds * pixels_per_second as f64) as f32;
    let wide = content_width.max(canvas_width);
    let estimated_scrollbar_height = if content_width > canvas_width {
        ui.spacing().scroll.allocated_width()
    } else {
        0.0
    };

    // Les 4 rangées doivent tenir dans la hauteur visible, scrollbar comprise.
    let row_height = get_row_height(ui).min(
        ((timeline_height - FRAME_REFERENCE_HEIGHT - RULER_HEIGHT - estimated_scrollbar_height)
            / 4.0)
            .max(16.0),
    );

    let frame_reference_rect = egui::Rect::from_min_size(
        timeline_rect.min,
        egui::vec2(HEADER_WIDTH, FRAME_REFERENCE_HEIGHT),
    );
    ui.painter_at(frame_reference_rect)
        .rect_filled(frame_reference_rect, egui::CornerRadius::ZERO, PANEL_HEADER);
    ui.painter_at(frame_reference_rect).text(
        egui::pos2(frame_reference_rect.left() + 6.0, frame_reference_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "V1 · Frames",
        ui_font(ctx, TEXT_SMALL),
        ACCENT,
    );

    let canvas_top = timeline_rect.top() + FRAME_REFERENCE_HEIGHT + RULER_HEIGHT;

    // ── Coin supérieur gauche (PANEL_HEADER) ────────────────────────────
    let corner_rect =
        egui::Rect::from_min_size(
            egui::pos2(timeline_rect.left(), timeline_rect.top() + FRAME_REFERENCE_HEIGHT),
            egui::vec2(HEADER_WIDTH, RULER_HEIGHT),
        );
    ui.painter_at(corner_rect)
        .rect_filled(corner_rect, egui::CornerRadius::ZERO, PANEL_HEADER);

    // Contrôle de hauteur de ligne dans le coin
    draw_row_height_control(ui, ctx, corner_rect);

    // ── En-têtes de ligne (colonne gauche) ──────────────────────────────
    // Les en-têtes commencent sous la rangée V1 et la règle.
    // pour s'aligner avec les rangées du canvas.
    let row_states = get_row_states(workspace);

    for (index, name) in ROW_LABELS.iter().enumerate() {
        let row_top = canvas_top + index as f32 * row_height;
        let row_rect = egui::Rect::from_min_size(
            egui::pos2(timeline_rect.left(), row_top),
            egui::vec2(HEADER_WIDTH, row_height),
        );

        let is_muted = row_states[index].muted;
        let is_solo = row_states[index].solo;

        let fill = if is_muted {
            darken_color(if index % 2 == 0 { PANEL } else { GUTTER }, 0.5)
        } else if index % 2 == 0 {
            PANEL
        } else {
            GUTTER
        };

        ui.painter_at(row_rect)
            .rect_filled(row_rect, egui::CornerRadius::ZERO, fill);

        // Bordure gauche accent si solo
        if is_solo {
            ui.painter_at(row_rect).rect_filled(
                egui::Rect::from_min_size(row_rect.min, egui::vec2(3.0, row_height)),
                egui::CornerRadius::ZERO,
                ACCENT,
            );
        }

        // Label de la ligne
        ui.painter_at(row_rect).text(
            egui::pos2(row_rect.left() + 6.0, row_rect.top() + 10.0),
            egui::Align2::LEFT_TOP,
            *name,
            ui_font(ctx, TEXT_SMALL),
            TEXT_MUTED,
        );

        // Boutons Mute / Solo / Lock
        if index > 0 {
            draw_track_controls(ui, ctx, workspace, row_rect, index, &row_states);
        }
    }

    // ── Zone canvas avec scroll horizontal ──────────────────────────────
    // Le viewport commence après les libellés fixes et occupe tout l'espace restant.
    let mut scroll_area = egui::ScrollArea::horizontal()
        .id_salt("audio-timeline-horizontal")
        .min_scrolled_width(0.0)
        .auto_shrink([false, false]);
    if let Some(scroll_offset) = zoom_scroll_offset {
        scroll_area = scroll_area.horizontal_scroll_offset(scroll_offset);
    }
    scroll_area.show_viewport(&mut canvas_ui, |ui, viewport| {
        // Custom-painted content must declare its width so ScrollArea can reach
        // the composition end. Its origin moves with the horizontal offset.
        ui.set_min_width(wide);
        let canvas_left = canvas_viewport_rect.left() - viewport.min.x;

        let frame_row = egui::Rect::from_min_size(
            egui::pos2(canvas_left, timeline_rect.top()),
            egui::vec2(wide, FRAME_REFERENCE_HEIGHT),
        );
        draw_composition_frame_reference(ui, workspace, frame_row, pixels_per_second);

        // ── Règle (ruler) ───────────────────────────────────────────────
        let ruler_rect = egui::Rect::from_min_size(
            egui::pos2(canvas_left, timeline_rect.top() + FRAME_REFERENCE_HEIGHT),
            egui::vec2(wide, RULER_HEIGHT),
        );
        draw_ruler(
            ui,
            ctx,
            ruler_rect,
            timeline_rect,
            pixels_per_second,
            duration_seconds,
            wide,
        );

        // ── Poignée de playhead dans la règle ───────────────────────────
        let playhead_x = ruler_rect.left()
            + (workspace.composition.playhead_us as f64 / 1_000_000.0 * pixels_per_second as f64)
                as f32;

        draw_playhead_handle(
            ui,
            ctx,
            ruler_rect,
            playhead_x,
            workspace,
            pixels_per_second,
        );

        // ── Ligne de playhead verticale ─────────────────────────────────
        if playhead_x >= ruler_rect.left() && playhead_x <= ruler_rect.right() {
            let full_line_rect = egui::Rect::from_min_max(
                egui::pos2(playhead_x - 0.75, frame_row.top()),
                egui::pos2(playhead_x + 0.75, timeline_rect.bottom()),
            );
            ui.painter_at(full_line_rect).rect_filled(
                full_line_rect,
                egui::CornerRadius::ZERO,
                egui::Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 180),
            );
        }

        // ── Lignes du canvas ────────────────────────────────────────────
        let snap_targets = collect_snap_targets(workspace);

        for (index, _name) in ROW_LABELS.iter().enumerate() {
            let row_top = canvas_top + index as f32 * row_height;
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(canvas_left, row_top),
                egui::vec2(wide, row_height),
            );

            let is_muted = row_states[index].muted;
            let is_locked = row_states[index].locked;

            let fill = if is_muted {
                darken_color(if index % 2 == 0 { PANEL } else { GUTTER }, 0.5)
            } else if index % 2 == 0 {
                PANEL
            } else {
                GUTTER
            };

            ui.painter_at(row_rect)
                .rect_filled(row_rect, egui::CornerRadius::ZERO, fill);

            // Ligne séparatrice en bas de chaque rangée
            ui.painter_at(row_rect).line_segment(
                [row_rect.left_bottom(), row_rect.right_bottom()],
                egui::Stroke::new(0.5, SEPARATOR),
            );

            let items = audio_timeline_items(workspace, index);
            let inset = 3.0;

            for item in &items {
                let left = row_rect.left()
                    + (item.start_us as f64 / 1_000_000.0 * pixels_per_second as f64) as f32;
                let right = row_rect.left()
                    + (item.end_us as f64 / 1_000_000.0 * pixels_per_second as f64) as f32;
                let item_rect = egui::Rect::from_min_max(
                    egui::pos2(left.max(row_rect.left()), row_rect.top() + inset),
                    egui::pos2(
                        right.min(row_rect.right()).max(left + 6.0),
                        row_rect.bottom() - inset,
                    ),
                );
                let candidate_color = egui::Color32::from_rgb(202, 145, 55);
                if item.is_candidate {
                    ui.painter_at(item_rect).rect_filled(
                        item_rect,
                        egui::CornerRadius::same(RADIUS_CLIP),
                        egui::Color32::from_rgb(109, 77, 35),
                    );
                }

                // ── Forme d'onde ou bloc coloré ─────────────────────────
                let mut waveform_drawn = false;
                if index >= 1 && !item.asset_id.is_empty() {
                    // Extraire le path sans conserver de borrow sur active
                    let waveform_path = workspace
                        .composition
                        .active
                        .as_ref()
                        .and_then(|c| c.asset(&item.asset_id))
                        .and_then(|a| a.waveform_path.clone());

                    if let Some(ref path) = waveform_path {
                        workspace
                            .composition
                            .request_waveform_preview(&item.asset_id, path, ctx);
                    }

                    if let Some(texture) = workspace.composition.waveform_texture(&item.asset_id) {
                        ui.painter_at(item_rect).image(
                            texture.id(),
                            item_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            if item.is_candidate {
                                egui::Color32::from_rgba_unmultiplied(255, 211, 128, 200)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 153)
                            },
                        );
                        waveform_drawn = true;
                    }
                }

                if !waveform_drawn {
                    ui.painter_at(item_rect).rect_filled(
                        item_rect,
                        egui::CornerRadius::same(RADIUS_CLIP),
                        if item.is_candidate {
                            candidate_color
                        } else {
                            item.color
                        },
                    );
                } else {
                    // Bordure subtile quand la waveform est affichée
                    if !item.is_candidate {
                        ui.painter_at(item_rect).rect_stroke(
                            item_rect,
                            egui::CornerRadius::same(RADIUS_CLIP),
                            egui::Stroke::new(
                                0.5,
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 40),
                            ),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                if item.is_candidate {
                    paint_dotted_border(
                        &ui.painter_at(item_rect),
                        item_rect.shrink(1.0),
                        egui::Stroke::new(1.5, candidate_color),
                    );
                }

                // ── Fondus (fade-in / fade-out) ─────────────────────────
                if index >= 1 {
                    draw_fades(ui, item_rect, item, pixels_per_second);
                }

                // ── Enveloppe ───────────────────────────────────────────
                if index >= 1 {
                    draw_envelope(
                        ui,
                        workspace,
                        item_rect,
                        item,
                        pixels_per_second,
                        row_height,
                    );
                }

                // ── Label du clip ───────────────────────────────────────
                let label_color = if is_muted {
                    egui::Color32::from_rgba_unmultiplied(TEXT.r(), TEXT.g(), TEXT.b(), 100)
                } else {
                    TEXT
                };
                let label_painter = ui.painter_at(item_rect);
                let label_position = egui::pos2(item_rect.left() + 6.0, item_rect.center().y);
                let label_font = ui_font(ctx, TEXT_SMALL);
                if item.is_candidate {
                    let label_galley = label_painter.layout_no_wrap(
                        item.label.clone(),
                        label_font.clone(),
                        label_color,
                    );
                    let label_background = egui::Rect::from_center_size(
                        label_position + egui::vec2(label_galley.size().x * 0.5, 0.0),
                        label_galley.size() + egui::vec2(8.0, 4.0),
                    );
                    label_painter.rect_filled(
                        label_background,
                        egui::CornerRadius::same(2),
                        egui::Color32::from_rgba_unmultiplied(59, 43, 25, 230),
                    );
                }
                label_painter.text(
                    label_position,
                    egui::Align2::LEFT_CENTER,
                    &item.label,
                    label_font,
                    label_color,
                );
                if item.is_candidate && item_rect.width() >= 80.0 {
                    let badge_rect = egui::Rect::from_center_size(
                        egui::pos2(item_rect.right() - 38.0, item_rect.top() + 13.0),
                        egui::vec2(70.0, 15.0),
                    );
                    ui.painter_at(item_rect).rect_filled(
                        badge_rect,
                        egui::CornerRadius::same(3),
                        egui::Color32::from_rgb(72, 52, 27),
                    );
                    ui.painter_at(item_rect).text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "À VALIDER",
                        ui_font(ctx, 9.0),
                        egui::Color32::from_rgb(255, 215, 145),
                    );
                }

                // ── Icône d'ancrage ─────────────────────────────────────
                if item.show_anchor_icon {
                    let icon_pos = egui::pos2(item_rect.right() - 16.0, item_rect.center().y);
                    ui.painter_at(item_rect).text(
                        icon_pos,
                        egui::Align2::LEFT_CENTER,
                        "\u{2693}",
                        ui_font(ctx, TEXT_SMALL),
                        TEXT_MUTED,
                    );
                }

                // ── Badge ducking ───────────────────────────────────────
                if item.show_ducking_badge {
                    let badge_rect = egui::Rect::from_min_size(
                        egui::pos2(item_rect.right() - 38.0, item_rect.top() + 2.0),
                        egui::vec2(24.0, 12.0),
                    );
                    ui.painter_at(item_rect).rect_filled(
                        badge_rect,
                        egui::CornerRadius::same(2),
                        egui::Color32::from_rgb(255, 180, 60),
                    );
                    ui.painter_at(item_rect).text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "DUCK",
                        ui_font(ctx, 9.0),
                        egui::Color32::BLACK,
                    );
                }

                // ── Interaction : sélection et drag ─────────────────────
                // Un clip ancré tire sa position de l'ancre : le déplacer à la main
                // serait sans effet, donc on ne l'autorise pas.
                let clip_id = egui::Id::new(("audio-tl", item.id.as_str()));
                let draggable = index >= 1 && !is_locked && !item.show_anchor_icon;
                let sense = if draggable {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::click()
                };
                let interact = ui.interact(item_rect, clip_id, sense);

                if interact.clicked() {
                    workspace.composition.select_clip(Some(item.id.clone()));
                }
                if item.is_candidate && interact.secondary_clicked() {
                    workspace.composition.select_clip(Some(item.id.clone()));
                }

                if draggable {
                    // Position brute (non aimantée) cumulée pendant le geste, sinon
                    // l'aimantation « retient » le clip et il ne peut plus s'en détacher.
                    let raw_id = egui::Id::new(("audio-tl-raw", item.id.as_str()));
                    if interact.drag_started() {
                        ui.data_mut(|d| d.insert_temp(raw_id, item.start_us as f64));
                    }
                    if interact.dragged() {
                        let delta_us =
                            interact.drag_delta().x as f64 / pixels_per_second as f64 * 1_000_000.0;
                        let raw = ui
                            .data(|d| d.get_temp::<f64>(raw_id))
                            .unwrap_or(item.start_us as f64)
                            + delta_us;
                        ui.data_mut(|d| d.insert_temp(raw_id, raw));
                        let duration = item.end_us - item.start_us;
                        let desired = (raw.round() as i64).max(0);
                        let playhead = workspace.composition.playhead_us;
                        // Aimantation du bord gauche puis du bord droit, hors bords du clip lui-même.
                        let others: Vec<i64> = snap_targets
                            .iter()
                            .copied()
                            .filter(|t| *t != item.start_us && *t != item.end_us)
                            .collect();
                        let left = snap_clip_edge(desired, pixels_per_second, &others, playhead);
                        let right = snap_clip_edge(
                            desired + duration,
                            pixels_per_second,
                            &others,
                            playhead,
                        ) - duration;
                        let snapped = if (left - desired).abs() <= (right - desired).abs()
                            && left != desired
                        {
                            left
                        } else if right != desired {
                            right
                        } else {
                            desired
                        }
                        .max(0);
                        if snapped != item.start_us {
                            workspace
                                .composition
                                .snapshot_undo_coalesced("audio-clip-drag");
                            if let Some(clip) =
                                workspace.composition.active.as_mut().and_then(|c| {
                                    c.audio_clips.iter_mut().find(|c| c.clip_id == item.id)
                                })
                            {
                                clip.start_us = snapped;
                            }
                            workspace.composition.mark_changed();
                        }
                    }
                    if interact.drag_stopped() {
                        ui.data_mut(|d| d.remove_temp::<f64>(raw_id));
                    }
                }
                if item.is_candidate {
                    interact.context_menu(|menu| {
                        if menu.button("Valider la prise").clicked() {
                            workspace.composition.validate_voiceover_candidate(&item.id);
                            menu.close();
                        }
                        if menu.button("Régénérer…").clicked() {
                            super::start_voiceover_regeneration(
                                workspace, editor_ui, &item.id, ctx,
                            );
                            menu.close();
                        }
                        if menu
                            .button(
                                if workspace
                                    .composition
                                    .voiceover_candidate_track_is_soloed(&item.id)
                                {
                                    "Arrêter le solo de la piste Voix"
                                } else {
                                    "Écoute solo de la piste Voix"
                                },
                            )
                            .clicked()
                        {
                            workspace
                                .composition
                                .toggle_temporary_voiceover_solo(&item.id);
                            menu.close();
                        }
                        menu.separator();
                        if menu.button("Rejeter / supprimer").clicked() {
                            workspace.composition.select_clip(Some(item.id.clone()));
                            workspace.composition.remove_selected();
                            menu.close();
                        }
                    });
                }
            }
        }
    });
}

// ── Référence visuelle des frames de V1 ────────────────────────────────────

fn draw_composition_frame_reference(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    row: egui::Rect,
    pixels_per_second: f32,
) {
    let painter = ui.painter_at(row);
    painter.rect_filled(row, egui::CornerRadius::ZERO, GUTTER);
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR),
    );
    let frame_items = {
        let board = workspace
            .design
            .board
            .as_ref()
            .filter(|board| board.project_id == workspace.project_id);
        workspace
            .composition
            .active
            .as_ref()
            .map(|composition| {
                composition
                    .image_clips
                    .iter()
                    .filter(|clip| clip.track_id == "track-v1")
                    .map(|clip| {
                        let frame = clip.design_frame_id.as_deref().and_then(|frame_id| {
                            board?
                                .scenes
                                .iter()
                                .flat_map(|scene| &scene.frames)
                                .find(|frame| frame.frame_id == frame_id)
                        });
                        (
                            clip.clip_id.clone(),
                            clip.start_us,
                            clip.duration_us,
                            frame.map(|frame| frame.sequence),
                            frame.map(|frame| frame.current.revision_id.clone()),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    if frame_items.is_empty() {
        painter.text(
            row.center(),
            egui::Align2::CENTER_CENTER,
            "Aucune frame V1 liée",
            ui_font(ui.ctx(), TEXT_TINY),
            TEXT_MUTED,
        );
        return;
    }

    for (clip_id, start_us, duration_us, sequence, revision_id) in frame_items {
        let clip_rect = egui::Rect::from_min_size(
            egui::pos2(
                row.left() + start_us.max(0) as f32 / 1_000_000.0 * pixels_per_second,
                row.top() + 2.0,
            ),
            egui::vec2(
                (duration_us.max(0) as f32 / 1_000_000.0 * pixels_per_second).max(4.0),
                (row.height() - 4.0).max(0.0),
            ),
        );
        if !clip_rect.intersects(ui.clip_rect()) {
            continue;
        }
        painter.rect_filled(clip_rect, egui::CornerRadius::same(3), CLIP_IMAGE_BODY);
        if let Some(revision_id) = &revision_id {
            let key = (revision_id.clone(), 320);
            if !workspace.design.texture_cache.contains_key(&key) {
                workspace.queue_design_texture(revision_id, 320);
            }
            if let Some(texture) = workspace.design.texture_cache.get(&key) {
                let thumbnail_width = clip_rect.width().min(clip_rect.height() * 16.0 / 9.0);
                let thumbnail = egui::Rect::from_min_size(
                    egui::pos2(clip_rect.left() + 2.0, clip_rect.top() + 2.0),
                    egui::vec2(thumbnail_width.max(0.0), (clip_rect.height() - 4.0).max(0.0)),
                );
                painter.image(
                    texture.id(),
                    thumbnail,
                    reference_crop_uv(texture.size(), thumbnail.width() / thumbnail.height().max(1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        let label = sequence.map_or_else(|| "F".to_owned(), |sequence| format!("F{sequence:02}"));
        painter.text(
            egui::pos2(clip_rect.left() + clip_rect.width().min(45.0) + 4.0, clip_rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            ui_font(ui.ctx(), TEXT_TINY),
            TEXT,
        );
        let selected = workspace.composition.is_clip_selected(&clip_id);
        if selected {
            painter.rect_stroke(
                clip_rect,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.2, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        let response = ui.interact(
            clip_rect,
            ui.id().with(("audio-frame-reference", &clip_id)),
            egui::Sense::click(),
        );
        if response.clicked() {
            workspace.composition.select_clip(Some(clip_id));
            super::super::editing_studio_text_audio_ui::set_playhead(workspace, start_us);
            if let Some(revision_id) = revision_id {
                workspace.select_design_revision(&revision_id);
            }
        }
    }
}

fn reference_crop_uv(texture_size: [usize; 2], target_aspect: f32) -> egui::Rect {
    let source_aspect = texture_size[0].max(1) as f32 / texture_size[1].max(1) as f32;
    let target_aspect = target_aspect.max(0.01);
    if source_aspect > target_aspect {
        let inset = (1.0 - target_aspect / source_aspect) * 0.5;
        egui::Rect::from_min_max(egui::pos2(inset, 0.0), egui::pos2(1.0 - inset, 1.0))
    } else {
        let inset = (1.0 - source_aspect / target_aspect) * 0.5;
        egui::Rect::from_min_max(egui::pos2(0.0, inset), egui::pos2(1.0, 1.0 - inset))
    }
}

// ── Construction des items ──────────────────────────────────────────────────

fn audio_timeline_items(workspace: &StudioWorkspace, row: usize) -> Vec<AudioTimelineItem> {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    match row {
        0 => {
            for passage in &composition.text_audio.passages {
                items.push(AudioTimelineItem {
                    id: passage.passage_id.clone(),
                    label: passage.text.chars().take(26).collect(),
                    start_us: passage.start_us,
                    end_us: passage.end_us,
                    color: CLIP_TEXT_BODY,
                    show_anchor_icon: false,
                    show_ducking_badge: false,
                    asset_id: String::new(),
                    fade_in_us: 0,
                    fade_out_us: 0,
                    clip_kind: AudioClipKind::Voiceover,
                    is_candidate: false,
                });
            }
        }
        1..=3 => {
            let target_kind = match row {
                1 => AudioClipKind::Voiceover,
                2 => AudioClipKind::Music,
                _ => AudioClipKind::Effect,
            };
            for clip in &composition.audio_clips {
                if clip.kind != target_kind {
                    continue;
                }
                let treatment = composition
                    .text_audio
                    .audio
                    .iter()
                    .find(|t| t.clip_id == clip.clip_id);
                let has_anchor = treatment.and_then(|t| t.anchor.as_ref()).is_some();
                let has_ducking = treatment.and_then(|t| t.ducking.as_ref()).is_some();
                let color = match clip.kind {
                    AudioClipKind::Voiceover => PARTITION_VOICE_BODY,
                    AudioClipKind::Music => PARTITION_MUSIC_BODY,
                    AudioClipKind::Effect => PARTITION_EFFECT_BODY,
                };
                let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                items.push(AudioTimelineItem {
                    id: clip.clip_id.clone(),
                    label: composition
                        .asset(&clip.asset_id)
                        .map(|a| a.name.chars().take(22).collect())
                        .unwrap_or_else(|| clip.kind.label().into()),
                    start_us: start,
                    end_us: start + clip.duration_us,
                    color,
                    show_anchor_icon: has_anchor,
                    show_ducking_badge: has_ducking,
                    asset_id: clip.asset_id.clone(),
                    fade_in_us: clip.fade_in_us,
                    fade_out_us: clip.fade_out_us,
                    clip_kind: clip.kind,
                    is_candidate: clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status
                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                    }),
                });
            }
        }
        _ => {}
    }
    items.sort_by_key(|item| item.start_us);
    items
}

// ── Contrôles de zoom ───────────────────────────────────────────────────────

fn draw_zoom_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    zoom: &mut f32,
    fit_zoom: f32,
    editor_ui: &mut EditingStudioUiState,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, PANEL);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR),
    );

    let btn_size = egui::vec2(28.0, 18.0);
    let y_center = rect.center().y;
    let mut x = rect.left() + 6.0;

    // Bouton −
    let minus_rect = egui::Rect::from_min_size(egui::pos2(x, y_center - 9.0), btn_size);
    x += btn_size.x + 4.0;
    let minus_resp = ui.allocate_rect(minus_rect, egui::Sense::click());
    let minus_fill = if minus_resp.hovered() {
        HOVER
    } else {
        PANEL_RAISED
    };
    painter.rect_filled(minus_rect, egui::CornerRadius::same(4), minus_fill);
    painter.rect_stroke(
        minus_rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(0.5, SEPARATOR),
        egui::StrokeKind::Inside,
    );
    painter.text(
        minus_rect.center(),
        egui::Align2::CENTER_CENTER,
        "\u{2212}",
        ui_font(ctx, TEXT_SMALL),
        TEXT_MUTED,
    );
    if minus_resp.clicked() {
        *zoom = (*zoom / 1.25).clamp(ZOOM_MIN, ZOOM_MAX);
        editor_ui.text_audio_timeline_zoom = Some(*zoom);
        ctx.request_repaint();
    }

    // Bouton +
    let plus_rect = egui::Rect::from_min_size(egui::pos2(x, y_center - 9.0), btn_size);
    x += btn_size.x + 4.0;
    let plus_resp = ui.allocate_rect(plus_rect, egui::Sense::click());
    let plus_fill = if plus_resp.hovered() {
        HOVER
    } else {
        PANEL_RAISED
    };
    painter.rect_filled(plus_rect, egui::CornerRadius::same(4), plus_fill);
    painter.rect_stroke(
        plus_rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(0.5, SEPARATOR),
        egui::StrokeKind::Inside,
    );
    painter.text(
        plus_rect.center(),
        egui::Align2::CENTER_CENTER,
        "+",
        ui_font(ctx, TEXT_SMALL),
        TEXT_MUTED,
    );
    if plus_resp.clicked() {
        *zoom = (*zoom * 1.25).clamp(ZOOM_MIN, ZOOM_MAX);
        editor_ui.text_audio_timeline_zoom = Some(*zoom);
        ctx.request_repaint();
    }

    // Bouton Ajuster
    let fit_width = 52.0;
    let fit_rect =
        egui::Rect::from_min_size(egui::pos2(x, y_center - 9.0), egui::vec2(fit_width, 18.0));
    let fit_resp = ui.allocate_rect(fit_rect, egui::Sense::click());
    let fit_fill = if fit_resp.hovered() {
        HOVER
    } else {
        PANEL_RAISED
    };
    painter.rect_filled(fit_rect, egui::CornerRadius::same(4), fit_fill);
    painter.rect_stroke(
        fit_rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(0.5, SEPARATOR),
        egui::StrokeKind::Inside,
    );
    painter.text(
        fit_rect.center(),
        egui::Align2::CENTER_CENTER,
        "Ajuster",
        ui_font(ctx, 10.0),
        TEXT_MUTED,
    );
    if fit_resp.clicked() {
        *zoom = fit_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        editor_ui.text_audio_timeline_zoom = Some(*zoom);
        ctx.request_repaint();
    }

    // Indicateur du niveau de zoom
    let zoom_label = format!("{:.0}%", *zoom * 100.0);
    painter.text(
        egui::pos2(fit_rect.right() + 8.0, y_center),
        egui::Align2::LEFT_CENTER,
        zoom_label,
        ui_font(ctx, 10.0),
        TEXT_MUTED,
    );
}

// ── Règle adaptative ────────────────────────────────────────────────────────

fn draw_ruler(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ruler_rect: egui::Rect,
    timeline_rect: egui::Rect,
    pixels_per_second: f32,
    duration_seconds: f64,
    wide: f32,
) {
    let painter = ui.painter_at(ruler_rect);
    let full_ruler = egui::Rect::from_min_max(
        ruler_rect.min,
        egui::pos2(ruler_rect.left() + wide, ruler_rect.bottom()),
    );
    painter.rect_filled(full_ruler, egui::CornerRadius::ZERO, PANEL_HEADER);

    // Gradation adaptative
    let step_seconds: f64 = if pixels_per_second >= 80.0 {
        0.5
    } else if pixels_per_second >= 40.0 {
        1.0
    } else if pixels_per_second >= 16.0 {
        5.0
    } else if pixels_per_second >= 6.0 {
        10.0
    } else {
        30.0
    };

    let max_second = duration_seconds.ceil();
    let mut second = 0.0_f64;
    while second <= max_second {
        let x = ruler_rect.left() + (second * pixels_per_second as f64) as f32;
        if x > ruler_rect.left() + wide {
            break;
        }

        // Ligne de gradulation
        let is_major = (second % (step_seconds * 2.0).max(1.0)).abs() < 0.001;
        let tick_height = if is_major { 8.0 } else { 5.0 };
        painter.line_segment(
            [
                egui::pos2(x, ruler_rect.bottom() - tick_height),
                egui::pos2(x, ruler_rect.bottom()),
            ],
            egui::Stroke::new(if is_major { 1.0 } else { 0.5 }, GRID),
        );

        // Ligne grille verticale légère dans toute la timeline
        painter.line_segment(
            [
                egui::pos2(x, ruler_rect.top()),
                egui::pos2(x, timeline_rect.bottom()),
            ],
            egui::Stroke::new(
                0.5,
                egui::Color32::from_rgba_unmultiplied(GRID.r(), GRID.g(), GRID.b(), 60),
            ),
        );

        // Label au format mm:ss
        if is_major || pixels_per_second >= 40.0 {
            let label = format_mm_ss(second, step_seconds < 1.0);
            painter.text(
                egui::pos2(x + 3.0, ruler_rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                label,
                ui_font(ctx, 10.0),
                TEXT_MUTED,
            );
        }

        second += step_seconds;
    }

    // Ligne supérieure de la règle
    painter.line_segment(
        [
            egui::pos2(ruler_rect.left(), ruler_rect.bottom()),
            egui::pos2(ruler_rect.left() + wide, ruler_rect.bottom()),
        ],
        egui::Stroke::new(0.5, SEPARATOR),
    );
}

// ── Poignée de playhead ─────────────────────────────────────────────────────

fn draw_playhead_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ruler_rect: egui::Rect,
    playhead_x: f32,
    workspace: &mut StudioWorkspace,
    pixels_per_second: f32,
) {
    // Interaction : clic ou glisser sur la règle pour déplacer le playhead.
    // Traitée avant tout retour anticipé : la règle reste cliquable même si le
    // playhead est hors de la zone visible.
    let ruler_id = egui::Id::new("audio-timeline-ruler-drag");
    let ruler_resp = ui.interact(ruler_rect, ruler_id, egui::Sense::click_and_drag());
    if ruler_resp.clicked() || ruler_resp.dragged() {
        if let Some(pos) = ruler_resp.interact_pointer_pos() {
            let time_at_x = ((pos.x - ruler_rect.left()) as f64 / pixels_per_second as f64
                * 1_000_000.0)
                .round() as i64;
            set_playhead(workspace, time_at_x.max(0));
            ctx.request_repaint();
        }
    }

    if playhead_x < ruler_rect.left() || playhead_x > ruler_rect.right() {
        return;
    }

    let handle_half_w = 4.0;
    let handle_h = 10.0;
    let handle_rect = egui::Rect::from_min_max(
        egui::pos2(playhead_x - handle_half_w, ruler_rect.top()),
        egui::pos2(playhead_x + handle_half_w, ruler_rect.top() + handle_h),
    );

    let painter = ui.painter_at(handle_rect);

    // Triangle pointant vers le bas
    let points = vec![
        egui::pos2(handle_rect.left(), handle_rect.top()),
        egui::pos2(handle_rect.right(), handle_rect.top()),
        egui::pos2(playhead_x, handle_rect.bottom()),
    ];
    painter.add(egui::Shape::convex_polygon(
        points,
        ACCENT,
        egui::Stroke::NONE,
    ));
}

// ── Fondus (fade-in / fade-out) ─────────────────────────────────────────────

fn draw_fades(
    ui: &mut egui::Ui,
    item_rect: egui::Rect,
    item: &AudioTimelineItem,
    pixels_per_second: f32,
) {
    let painter = ui.painter_at(item_rect);
    let fade_color = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 80);

    // Fade-in : triangle gauche
    if item.fade_in_us > 0 {
        let fade_w = (item.fade_in_us as f64 / 1_000_000.0 * pixels_per_second as f64) as f32;
        let fade_w = fade_w.min(item_rect.width() * 0.4);
        if fade_w > 1.0 {
            let points = vec![
                egui::pos2(item_rect.left(), item_rect.top()),
                egui::pos2(item_rect.left(), item_rect.bottom()),
                egui::pos2(item_rect.left() + fade_w, item_rect.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(
                points,
                fade_color,
                egui::Stroke::NONE,
            ));
        }
    }

    // Fade-out : triangle droit
    if item.fade_out_us > 0 {
        let fade_w = (item.fade_out_us as f64 / 1_000_000.0 * pixels_per_second as f64) as f32;
        let fade_w = fade_w.min(item_rect.width() * 0.4);
        if fade_w > 1.0 {
            let points = vec![
                egui::pos2(item_rect.right(), item_rect.top()),
                egui::pos2(item_rect.right(), item_rect.bottom()),
                egui::pos2(item_rect.right() - fade_w, item_rect.bottom()),
            ];
            painter.add(egui::Shape::convex_polygon(
                points,
                fade_color,
                egui::Stroke::NONE,
            ));
        }
    }
}

fn paint_dotted_border(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let dash = 4.0;
    let step = 7.0;
    let mut x = rect.left();
    while x < rect.right() {
        let end_x = (x + dash).min(rect.right());
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(end_x, rect.top())],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(x, rect.bottom()),
                egui::pos2(end_x, rect.bottom()),
            ],
            stroke,
        );
        x += step;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        let end_y = (y + dash).min(rect.bottom());
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.left(), end_y)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(rect.right(), y), egui::pos2(rect.right(), end_y)],
            stroke,
        );
        y += step;
    }
}

// ── Enveloppe ───────────────────────────────────────────────────────────────

fn draw_envelope(
    ui: &mut egui::Ui,
    workspace: &StudioWorkspace,
    item_rect: egui::Rect,
    item: &AudioTimelineItem,
    pixels_per_second: f32,
    row_height: f32,
) {
    let treatment = workspace
        .composition
        .active
        .as_ref()
        .and_then(|c| c.text_audio.audio.iter().find(|t| t.clip_id == item.id));

    let Some(treatment) = treatment else {
        return;
    };

    if treatment.envelope.len() < 2 {
        return;
    }

    let painter = ui.painter_at(item_rect);
    let envelope_color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 100);
    let inset = 3.0;

    let mut points: Vec<egui::Pos2> = Vec::new();
    for gp in &treatment.envelope {
        let relative_us = gp.time_us - item.start_us;
        if relative_us < 0 {
            continue;
        }
        let x =
            item_rect.left() + (relative_us as f64 / 1_000_000.0 * pixels_per_second as f64) as f32;
        // Gain 0.0 → bas du clip, 1.0+ → haut
        let normalized_gain = gp.gain.clamp(0.0, 2.0) / 2.0;
        let y = item_rect.bottom() - inset - normalized_gain * (row_height - inset * 2.0);
        let x = x.clamp(item_rect.left(), item_rect.right());
        points.push(egui::pos2(x, y));
    }

    if points.len() >= 2 {
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(1.0, envelope_color),
        ));
    }
}

// ── Contrôles Mute / Solo / Lock par ligne ──────────────────────────────────

#[derive(Clone, Copy)]
struct RowState {
    muted: bool,
    solo: bool,
    locked: bool,
}

/// État des rangées dérivé des traitements persistés : une rangée est « active »
/// quand elle contient au moins un clip et que tous ses clips ont le drapeau.
fn get_row_states(workspace: &StudioWorkspace) -> [RowState; 4] {
    let mut states = [RowState {
        muted: false,
        solo: false,
        locked: false,
    }; 4];
    let Some(composition) = workspace.composition.active.as_ref() else {
        return states;
    };
    for (i, state) in states.iter_mut().enumerate().skip(1) {
        let kind = match i {
            1 => AudioClipKind::Voiceover,
            2 => AudioClipKind::Music,
            _ => AudioClipKind::Effect,
        };
        let flags: Vec<(bool, bool, bool)> = composition
            .audio_clips
            .iter()
            .filter(|clip| clip.kind == kind)
            .map(|clip| {
                composition
                    .text_audio
                    .audio
                    .iter()
                    .find(|t| t.clip_id == clip.clip_id)
                    .map_or((false, false, false), |t| (t.muted, t.solo, t.locked))
            })
            .collect();
        if flags.is_empty() {
            continue;
        }
        *state = RowState {
            muted: flags.iter().all(|f| f.0),
            solo: flags.iter().all(|f| f.1),
            locked: flags.iter().all(|f| f.2),
        };
    }
    states
}

fn draw_track_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    row_rect: egui::Rect,
    row_index: usize,
    row_states: &[RowState; 4],
) {
    let btn_size = 16.0;
    let spacing = 2.0;
    let total_w = btn_size * 3.0 + spacing * 2.0;
    let start_x = row_rect.right() - total_w - 4.0;
    let y = row_rect.top() + (row_rect.height() - btn_size) * 0.5;

    let icons = ["\u{1F507}", "\u{1F3A7}", "\u{1F512}"];
    let state_keys = [
        (ROW_MUTED_ID, row_states[row_index].muted),
        (ROW_SOLO_ID, row_states[row_index].solo),
        (ROW_LOCKED_ID, row_states[row_index].locked),
    ];

    for (i, (icon, (key, active))) in icons.iter().zip(state_keys.iter()).enumerate() {
        let bx = start_x + i as f32 * (btn_size + spacing);
        let btn_rect = egui::Rect::from_min_size(egui::pos2(bx, y), egui::vec2(btn_size, btn_size));
        let btn_id = egui::Id::new((key, row_index));
        let resp = ui.interact(btn_rect, btn_id, egui::Sense::click());

        let fill = if *active {
            egui::Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 60)
        } else if resp.hovered() {
            HOVER
        } else {
            egui::Color32::TRANSPARENT
        };

        let painter = ui.painter_at(btn_rect);
        painter.rect_filled(btn_rect, egui::CornerRadius::same(3), fill);

        let text_color = if *active { ACCENT } else { TEXT_MUTED };
        painter.text(
            btn_rect.center(),
            egui::Align2::CENTER_CENTER,
            *icon,
            ui_font(ctx, 9.0),
            text_color,
        );

        if resp.clicked() {
            let new_val = !active;
            let target_kind = match row_index {
                1 => AudioClipKind::Voiceover,
                2 => AudioClipKind::Music,
                3 => AudioClipKind::Effect,
                _ => continue,
            };

            let clip_ids: Vec<String> = workspace
                .composition
                .active
                .as_ref()
                .map(|c| {
                    c.audio_clips
                        .iter()
                        .filter(|cl| cl.kind == target_kind)
                        .map(|cl| cl.clip_id.clone())
                        .collect()
                })
                .unwrap_or_default();

            for clip_id in &clip_ids {
                let treatment = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|c| {
                        c.text_audio
                            .audio
                            .iter()
                            .find(|t| t.clip_id == *clip_id)
                            .cloned()
                    })
                    .unwrap_or_else(|| AudioTreatment {
                        clip_id: clip_id.clone(),
                        envelope: Vec::new(),
                        anchor: None,
                        ducking: None,
                        muted: false,
                        solo: false,
                        locked: false,
                    });

                let mut updated = treatment;
                match i {
                    0 => updated.muted = new_val,
                    1 => updated.solo = new_val,
                    2 => updated.locked = new_val,
                    _ => {}
                }
                apply_edit(
                    workspace,
                    TextAudioEdit::SetAudioTreatment { treatment: updated },
                );
            }
            ctx.request_repaint();
        }
    }
}

// ── Contrôle de hauteur de ligne ────────────────────────────────────────────

fn get_row_height(ui: &mut egui::Ui) -> f32 {
    ui.data(|d| {
        d.get_temp::<f32>(egui::Id::new(ROW_HEIGHT_ID))
            .unwrap_or(DEFAULT_ROW_HEIGHT)
    })
}

fn draw_row_height_control(ui: &mut egui::Ui, ctx: &egui::Context, corner_rect: egui::Rect) {
    let btn_size = 14.0;
    let btn_rect = egui::Rect::from_min_max(
        egui::pos2(
            corner_rect.right() - btn_size - 4.0,
            corner_rect.center().y - btn_size * 0.5,
        ),
        egui::pos2(
            corner_rect.right() - 4.0,
            corner_rect.center().y + btn_size * 0.5,
        ),
    );
    let btn_id = egui::Id::new("audio-row-height-cycle");
    let resp = ui.interact(btn_rect, btn_id, egui::Sense::click());

    let painter = ui.painter_at(btn_rect);
    if resp.hovered() {
        painter.rect_filled(btn_rect, egui::CornerRadius::same(3), HOVER);
    }

    // Dessiner trois lignes horizontales d'épaisseurs différentes (icône)
    let cx = btn_rect.center().x;
    let cy = btn_rect.center().y;
    let line_color = if resp.hovered() { TEXT } else { TEXT_MUTED };
    painter.line_segment(
        [
            egui::pos2(cx - 4.0, cy - 3.0),
            egui::pos2(cx + 4.0, cy - 3.0),
        ],
        egui::Stroke::new(1.0, line_color),
    );
    painter.line_segment(
        [egui::pos2(cx - 4.0, cy), egui::pos2(cx + 4.0, cy)],
        egui::Stroke::new(1.5, line_color),
    );
    painter.line_segment(
        [
            egui::pos2(cx - 4.0, cy + 3.0),
            egui::pos2(cx + 4.0, cy + 3.0),
        ],
        egui::Stroke::new(2.0, line_color),
    );

    if resp.clicked() {
        let current = get_row_height(ui);
        let next = ROW_HEIGHT_STEPS
            .iter()
            .find(|&&h| (h - current).abs() > 1.0)
            .copied()
            .unwrap_or(ROW_HEIGHT_STEPS[0]);
        ui.data_mut(|d| {
            d.insert_temp(egui::Id::new(ROW_HEIGHT_ID), next);
        });
        ctx.request_repaint();
    }
}

// ── Snapping ────────────────────────────────────────────────────────────────

fn collect_snap_targets(workspace: &StudioWorkspace) -> Vec<i64> {
    let mut targets = Vec::new();
    let Some(composition) = workspace.composition.active.as_ref() else {
        return targets;
    };

    // Limites des passages
    for passage in &composition.text_audio.passages {
        targets.push(passage.start_us);
        targets.push(passage.end_us);
    }

    // Limites des clips audio
    for clip in &composition.audio_clips {
        let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
        targets.push(start);
        targets.push(start + clip.duration_us);
    }

    targets.sort();
    targets.dedup();
    targets
}

fn snap_clip_edge(
    desired_us: i64,
    pixels_per_second: f32,
    targets: &[i64],
    playhead_us: i64,
) -> i64 {
    let threshold_us =
        (SNAP_THRESHOLD_PX as f64 / pixels_per_second as f64 * 1_000_000.0).round() as i64;

    let mut best = desired_us;
    let mut best_dist = threshold_us;

    // Snapper sur le playhead
    let ph_dist = (desired_us - playhead_us).abs();
    if ph_dist <= best_dist {
        best = playhead_us;
        best_dist = ph_dist;
    }

    // Snapper sur les cibles — garder la plus proche
    for &target in targets {
        let dist = (desired_us - target).abs();
        if dist < best_dist {
            best = target;
            best_dist = dist;
        }
    }
    best
}

// ── Utilitaires ─────────────────────────────────────────────────────────────

fn format_mm_ss(total_seconds: f64, with_tenths: bool) -> String {
    if with_tenths {
        let tenths = (total_seconds * 10.0).round() as i64;
        let (minutes, rest) = (tenths / 600, tenths % 600);
        return format!("{minutes:02}:{:02}.{}", rest / 10, rest % 10);
    }
    let total = total_seconds.round() as i64;
    let minutes = total / 60;
    let secs = total % 60;
    format!("{minutes:02}:{secs:02}")
}

fn darken_color(color: egui::Color32, factor: f32) -> egui::Color32 {
    egui::Color32::from_rgb(
        (color.r() as f32 * factor) as u8,
        (color.g() as f32 * factor) as u8,
        (color.b() as f32 * factor) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_prefers_nearest_target_within_threshold() {
        // 80 px/s : 6 px = 75 ms
        let targets = [1_000_000, 1_050_000];
        assert_eq!(
            snap_clip_edge(1_040_000, 80.0, &targets, -10_000_000),
            1_050_000
        );
    }

    #[test]
    fn snap_ignores_far_targets() {
        let targets = [5_000_000];
        assert_eq!(
            snap_clip_edge(1_000_000, 80.0, &targets, -10_000_000),
            1_000_000
        );
    }

    #[test]
    fn snap_to_playhead() {
        assert_eq!(snap_clip_edge(2_030_000, 80.0, &[], 2_000_000), 2_000_000);
    }

    #[test]
    fn ruler_labels_show_tenths_only_when_requested() {
        assert_eq!(format_mm_ss(0.5, true), "00:00.5");
        assert_eq!(format_mm_ss(1.0, true), "00:01.0");
        assert_eq!(format_mm_ss(65.0, false), "01:05");
        // Deux graduations voisines ne doivent plus produire le même libellé.
        assert_ne!(format_mm_ss(0.5, true), format_mm_ss(1.0, true));
    }
}
