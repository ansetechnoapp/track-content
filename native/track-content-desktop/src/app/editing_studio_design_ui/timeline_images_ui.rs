use std::path::PathBuf;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use eframe::egui;

use super::super::app_state::{
    EditingStudioUiState, EditingStudioView, FrameReviewRightTab, TimelineImagesUiState,
};
use super::super::editing_studio_theme::*;
use super::fit_rect;
use crate::editing_studio::{
    DesignStore, REQUIRED_DESIGN_FRAMES_PER_SCENE, TimelineBoardImportItem, TimelineEdit,
    TimelineImageEntry, TimelineImageFilter, TimelineImageSort, TimelineImageSource,
    Workspace as StudioWorkspace, filter_timeline_images, read_image_preview_scaled,
    timeline_image_entries, track_image_summaries,
};

const GRID_ZOOM_MIN: f32 = 0.55;
const GRID_ZOOM_MAX: f32 = 2.6;
const GRID_ZOOM_DEFAULT: f32 = 1.0;
const GRID_BASE_CARD_WIDTH: f32 = 160.0;
const GRID_MIN_CARD_WIDTH: f32 = 82.0;
const GRID_GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct GridLayoutMetrics {
    columns: usize,
    card_width: f32,
    inner_width: f32,
    thumb_height: f32,
}

fn clamp_grid_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() {
        zoom.clamp(GRID_ZOOM_MIN, GRID_ZOOM_MAX)
    } else {
        GRID_ZOOM_DEFAULT
    }
}

fn apply_grid_zoom_factor(current_zoom: f32, factor: f32) -> f32 {
    clamp_grid_zoom(clamp_grid_zoom(current_zoom) * factor)
}

fn compute_grid_layout(available_width: f32, grid_zoom: f32) -> GridLayoutMetrics {
    let zoom = clamp_grid_zoom(grid_zoom);
    let usable_width = (available_width - 14.0).max(GRID_MIN_CARD_WIDTH);
    let target_card_w = (GRID_BASE_CARD_WIDTH * zoom).clamp(GRID_MIN_CARD_WIDTH, usable_width);
    let columns = ((usable_width + GRID_GAP) / (target_card_w + GRID_GAP))
        .floor()
        .max(1.0) as usize;
    let card_width = ((usable_width - GRID_GAP * columns.saturating_sub(1) as f32)
        / columns as f32)
        .max(GRID_MIN_CARD_WIDTH);
    let inner_width = (card_width - 14.0).max(60.0);
    let thumb_height = (inner_width * 9.0 / 16.0).round().max(42.0);
    GridLayoutMetrics {
        columns,
        card_width,
        inner_width,
        thumb_height,
    }
}

fn entry_has_badges(entry: &TimelineImageEntry) -> bool {
    entry.disabled
        || entry.effect_count > 0
        || matches!(
            entry.source,
            TimelineImageSource::ImageClip {
                design_frame_id: Some(_)
            } | TimelineImageSource::SequencerSlot { .. }
        )
}

fn estimated_row_height(thumb_height: f32, inner_width: f32, has_badges: bool) -> f32 {
    let badge_h = if has_badges && inner_width >= 110.0 {
        18.0
    } else {
        0.0
    };
    thumb_height + 4.0 + 16.0 + 16.0 + badge_h + 16.0
}

fn format_us_compact(us: i64) -> String {
    let total_ms = (us.max(0) / 1_000) as u64;
    let minutes = total_ms / 60_000;
    let seconds = (total_ms % 60_000) / 1_000;
    let tenths = (total_ms % 1_000) / 100;
    format!("{minutes:02}:{seconds:02}.{tenths}")
}

fn format_duration_short(us: i64) -> String {
    let secs = us.max(0) as f64 / 1_000_000.0;
    format!("{secs:.1} s")
}

pub(super) fn sync_and_poll(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let active_comp_id = workspace
        .composition
        .active
        .as_ref()
        .map(|c| c.composition_id.clone())
        .unwrap_or_default();

    let state = &mut editor_ui.timeline_images;
    if state.project_id != workspace.project_id || state.composition_id != active_comp_id {
        let track_still_exists = state.selected_track_id.as_deref().is_some_and(|tid| {
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|c| c.tracks.iter().any(|t| t.track_id == tid))
        });
        state.project_id = workspace.project_id.clone();
        state.composition_id = active_comp_id;
        if !track_still_exists {
            state.selected_track_id = None;
        }
        state.selected_item_key = None;
        state.marker_draft.clear();
        state.show_send_to_board_confirm = false;
        state.preview_key = None;
        state.preview_texture = None;
        state.preview_loading_key = None;
        state.preview_error = None;
        state.preview_rx = None;
    }

    // Poll aperçu haute résolution
    if let Some(rx) = &state.preview_rx {
        match rx.try_recv() {
            Ok((key, result)) => {
                state.preview_rx = None;
                state.preview_loading_key = None;
                if state.preview_key.as_ref() == Some(&key) {
                    match result {
                        Ok(image) => {
                            state.preview_error = None;
                            state.preview_texture = Some(ctx.load_texture(
                                format!("timeline-image-preview-{}", key.0),
                                image,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                        Err(err) => {
                            state.preview_texture = None;
                            state.preview_error = Some(err);
                        }
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                state.preview_rx = None;
                state.preview_loading_key = None;
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(80)),
        }
    }

    // Poll import piste -> Planche de conception
    if let Some(rx) = &state.send_to_board_rx {
        match rx.try_recv() {
            Ok(Ok(notice)) => {
                state.send_to_board_rx = None;
                state.send_to_board_error = None;
                state.send_to_board_notice = Some(notice);
                state.show_send_to_board_confirm = false;
                editor_ui.frame_review_right_tab = FrameReviewRightTab::DesignBoard;
                workspace.refresh_design(true);
                ctx.request_repaint();
            }
            Ok(Err(err)) => {
                state.send_to_board_rx = None;
                state.send_to_board_error = Some(err);
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                state.send_to_board_rx = None;
                state.send_to_board_error =
                    Some("L'import vers la planche de conception s'est interrompu.".into());
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
        }
    }
}

fn current_entries(workspace: &StudioWorkspace) -> Vec<TimelineImageEntry> {
    workspace
        .composition
        .active
        .as_ref()
        .map(timeline_image_entries)
        .unwrap_or_default()
}

fn current_filtered_entries(
    workspace: &StudioWorkspace,
    state: &TimelineImagesUiState,
) -> (Vec<TimelineImageEntry>, Vec<TimelineImageEntry>) {
    let all = current_entries(workspace);
    let filtered = filter_timeline_images(
        &all,
        &TimelineImageFilter {
            track_id: state.selected_track_id.clone(),
            visible_tracks_only: state.visible_tracks_only,
            query: state.search_query.clone(),
            sort: state.sort,
        },
    );
    (all, filtered)
}

fn resolve_selected_entry<'a>(
    workspace: &StudioWorkspace,
    state: &TimelineImagesUiState,
    all: &'a [TimelineImageEntry],
    filtered: &'a [TimelineImageEntry],
) -> Option<&'a TimelineImageEntry> {
    if let Some(key) = state.selected_item_key.as_deref() {
        if let Some(found) = filtered.iter().find(|e| e.item_key == key) {
            return Some(found);
        }
        if let Some(found) = all.iter().find(|e| e.item_key == key) {
            return Some(found);
        }
    }
    if let Some(clip_id) = workspace.composition.selected_clip_id.as_deref()
        && let Some(found) = all.iter().find(|e| e.select_clip_id == clip_id) {
            return Some(found);
        }
    filtered.first()
}

fn queue_highres_preview(
    ctx: &egui::Context,
    state: &mut TimelineImagesUiState,
    entry: &TimelineImageEntry,
) {
    let key = (entry.asset_path.clone(), entry.asset_sha256.clone());
    if state.preview_key.as_ref() == Some(&key)
        && (state.preview_texture.is_some()
            || state.preview_loading_key.as_ref() == Some(&key)
            || state.preview_error.is_some())
    {
        return;
    }
    state.preview_key = Some(key.clone());
    state.preview_texture = None;
    state.preview_error = None;
    state.preview_loading_key = Some(key.clone());
    let path = PathBuf::from(&entry.asset_path);
    let (tx, rx) = mpsc::channel();
    state.preview_rx = Some(rx);
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("studio-timeline-image-hi-res".into())
        .spawn(move || {
            let result = read_image_preview_scaled(&path, 1800);
            let _ = tx.send((key, result));
            ctx.request_repaint();
        })
        .ok();
}

pub(super) fn timeline_images_board_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    sync_and_poll(ctx, workspace, editor_ui);

    let Some(composition) = workspace.composition.active.clone() else {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(
                egui::RichText::new("Aucune chronologie active pour ce projet.")
                    .color(TEXT_MUTED()),
            );
        });
        return;
    };

    let chronology_name = workspace
        .composition
        .chronology_display_name(&composition.composition_id);
    let (all_entries, filtered) = current_filtered_entries(workspace, &editor_ui.timeline_images);
    let summaries = track_image_summaries(&composition, &all_entries);

    // En-tête chronologie + actions piste / pont vers planche
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(chronology_name.clone())
                .strong()
                .size(15.0)
                .color(TEXT()),
        );
        ui.label(
            egui::RichText::new(format!(
                "· {} image(s) affichée(s) / {}",
                filtered.len(),
                all_entries.len()
            ))
            .small()
            .color(TEXT_MUTED()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let can_send = !filtered.is_empty()
                && editor_ui.timeline_images.send_to_board_rx.is_none()
                && !workspace.project_id.trim().is_empty();
            if ui
                .add_enabled(
                    can_send,
                    egui::Button::new("↗ Envoyer vers Planche…"),
                )
                .on_hover_text(
                    "Proposer les images filtrées comme nouvelle scène dans la Planche de conception.",
                )
                .clicked()
            {
                editor_ui.timeline_images.show_send_to_board_confirm =
                    !editor_ui.timeline_images.show_send_to_board_confirm;
            }
            if let Some(track_id) = editor_ui.timeline_images.selected_track_id.as_ref().cloned() {
                ui.menu_button("Piste…", |menu| {
                    if menu.button("Copier la piste").clicked() {
                        workspace.composition.copy_track(&track_id);
                        menu.close();
                    }
                    if menu
                        .add_enabled(
                            !workspace.composition.read_only(),
                            egui::Button::new("Dupliquer la piste"),
                        )
                        .clicked()
                    {
                        workspace.composition.duplicate_track(&track_id);
                        menu.close();
                    }
                    menu.separator();
                    for (dest_id, dest_name) in workspace.composition.transfer_destinations() {
                        if menu
                            .add_enabled(
                                !workspace.composition.read_only(),
                                egui::Button::new(format!("Copier vers « {dest_name} »")),
                            )
                            .clicked()
                        {
                            workspace.composition.transfer_track(
                                &track_id,
                                crate::editing_studio::TrackTransferTarget::ExistingComposition(
                                    dest_id,
                                ),
                                crate::editing_studio::TrackTransferMode::Copy,
                            );
                            menu.close();
                        }
                    }
                    if menu
                        .add_enabled(
                            !workspace.composition.read_only(),
                            egui::Button::new("Copier vers une nouvelle chronologie"),
                        )
                        .clicked()
                    {
                        workspace.composition.transfer_track(
                            &track_id,
                            crate::editing_studio::TrackTransferTarget::NewChronology,
                            crate::editing_studio::TrackTransferMode::Copy,
                        );
                        menu.close();
                    }
                });
            }
        });
    });

    if let Some(err) = &editor_ui.timeline_images.send_to_board_error {
        ui.colored_label(ERROR(), err);
    } else if let Some(notice) = &editor_ui.timeline_images.send_to_board_notice {
        ui.colored_label(ACCENT(), notice);
    }

    if editor_ui.timeline_images.show_send_to_board_confirm {
        let mut unique_shas = std::collections::HashSet::new();
        let unique_count = filtered
            .iter()
            .filter(|e| {
                let key = if e.asset_sha256.is_empty() {
                    e.asset_path.clone()
                } else {
                    e.asset_sha256.to_ascii_lowercase()
                };
                unique_shas.insert(key)
            })
            .count()
            .min(REQUIRED_DESIGN_FRAMES_PER_SCENE);
        let target_label = editor_ui
            .timeline_images
            .selected_track_id
            .as_deref()
            .and_then(|tid| summaries.iter().find(|s| s.track_id == tid))
            .map(|s| s.track_name.clone())
            .unwrap_or_else(|| chronology_name.clone());
        egui::Frame::new()
            .fill(PANEL_RAISED())
            .stroke(egui::Stroke::new(1.0, ACCENT()))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Créer la scène « {target_label} » avec {unique_count} image(s) distincte(s) (max {REQUIRED_DESIGN_FRAMES_PER_SCENE}) ?"
                    ));
                    if unique_count < REQUIRED_DESIGN_FRAMES_PER_SCENE {
                        ui.small(
                            egui::RichText::new(format!(
                                "Note : il en faudra {REQUIRED_DESIGN_FRAMES_PER_SCENE} pour autoriser l'animation."
                            ))
                            .color(WARNING()),
                        );
                    }
                    if ui.button("Confirmer l'envoi").clicked() {
                        let project_id = workspace.project_id.clone();
                        let items: Vec<TimelineBoardImportItem> = filtered
                            .iter()
                            .map(|e| TimelineBoardImportItem {
                                source_path: PathBuf::from(&e.asset_path),
                                sha256: e.asset_sha256.clone(),
                                label: format!("{} · {}", e.track_name, e.asset_name),
                            })
                            .collect();
                        let (tx, rx) = mpsc::channel();
                        editor_ui.timeline_images.send_to_board_rx = Some(rx);
                        editor_ui.timeline_images.send_to_board_error = None;
                        let title = target_label.clone();
                        let ctx = ctx.clone();
                        std::thread::Builder::new()
                            .name("studio-timeline-to-board".into())
                            .spawn(move || {
                                let res = DesignStore::open().and_then(|mut store| {
                                    let scene = store.import_timeline_track_as_scene(
                                        &project_id,
                                        &title,
                                        &items,
                                    )?;
                                    Ok(format!(
                                        "Scène « {} » créée ({} frame(s)) dans la planche.",
                                        scene.title,
                                        scene.frames.len()
                                    ))
                                });
                                let _ = tx.send(res);
                                ctx.request_repaint();
                            })
                            .ok();
                    }
                    if ui.small_button("Annuler").clicked() {
                        editor_ui.timeline_images.show_send_to_board_confirm = false;
                    }
                });
            });
    }

    ui.add_space(4.0);

    // Barre de filtre par piste
    ui.horizontal_wrapped(|ui| {
        let all_selected = editor_ui.timeline_images.selected_track_id.is_none();
        if ui
            .selectable_label(all_selected, format!("Toutes ({})", all_entries.len()))
            .clicked()
        {
            editor_ui.timeline_images.selected_track_id = None;
        }
        for summary in &summaries {
            let selected = editor_ui.timeline_images.selected_track_id.as_deref()
                == Some(summary.track_id.as_str());
            let label = if summary.image_count == 0 && summary.video_clip_count > 0 {
                format!("{} (0 img · {} vid)", summary.track_name, summary.video_clip_count)
            } else {
                format!("{} ({})", summary.track_name, summary.image_count)
            };
            let resp = ui.selectable_label(selected, label);
            if summary.image_count == 0 && summary.video_clip_count > 0 {
                resp.clone().on_hover_text(
                    "Cette piste ne contient que des clips vidéo ; utilise l'onglet Captures vidéo du projet.",
                );
            }
            if resp.clicked() {
                editor_ui.timeline_images.selected_track_id = Some(summary.track_id.clone());
            }
        }
    });

    ui.add_space(3.0);
    editor_ui.timeline_images.grid_zoom = clamp_grid_zoom(editor_ui.timeline_images.grid_zoom);
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut editor_ui.timeline_images.visible_tracks_only,
            "Pistes visibles",
        );
        ui.separator();
        ui.add(
            egui::TextEdit::singleline(&mut editor_ui.timeline_images.search_query)
                .desired_width(140.0)
                .hint_text("Filtrer par nom…"),
        );
        ui.separator();
        for (mode, lbl) in [
            (TimelineImageSort::Chronological, "Chronologique"),
            (TimelineImageSort::ByTrack, "Par piste"),
        ] {
            if ui
                .selectable_label(editor_ui.timeline_images.sort == mode, lbl)
                .clicked()
            {
                editor_ui.timeline_images.sort = mode;
            }
        }
        ui.separator();
        let zoom_controls = ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    editor_ui.timeline_images.grid_zoom > GRID_ZOOM_MIN + 0.01,
                    egui::Button::new("−").small(),
                )
                .on_hover_text("Dézoomer la grille d'images (Ctrl/Maj + molette)")
                .clicked()
            {
                editor_ui.timeline_images.grid_zoom =
                    apply_grid_zoom_factor(editor_ui.timeline_images.grid_zoom, 1.0 / 1.2);
            }
            ui.spacing_mut().slider_width = 74.0;
            let slider_resp = ui
                .add(
                    egui::Slider::new(
                        &mut editor_ui.timeline_images.grid_zoom,
                        GRID_ZOOM_MIN..=GRID_ZOOM_MAX,
                    )
                    .logarithmic(true)
                    .show_value(false),
                )
                .on_hover_text("Glisser ou utiliser la molette pour zoomer / dézoomer la grille");
            if ui
                .add_enabled(
                    editor_ui.timeline_images.grid_zoom < GRID_ZOOM_MAX - 0.01,
                    egui::Button::new("＋").small(),
                )
                .on_hover_text("Zoomer la grille d'images (Ctrl/Maj + molette)")
                .clicked()
            {
                editor_ui.timeline_images.grid_zoom =
                    apply_grid_zoom_factor(editor_ui.timeline_images.grid_zoom, 1.2);
            }
            let zoom_pct = (editor_ui.timeline_images.grid_zoom * 100.0).round() as u32;
            let pct_resp = ui
                .add(
                    egui::Button::new(format!("{zoom_pct} %"))
                        .small(),
                )
                .on_hover_text("Cliquer pour réinitialiser à 100 % · Molette pour ajuster");
            if pct_resp.clicked() {
                editor_ui.timeline_images.grid_zoom = GRID_ZOOM_DEFAULT;
            }
            (slider_resp.hovered(), pct_resp.hovered())
        });
        let hover_zoom_bar = zoom_controls.response.hovered()
            || zoom_controls.inner.0
            || zoom_controls.inner.1;
        if hover_zoom_bar {
            let wheel_y = ctx.input(|input| input.raw_scroll_delta.y);
            if wheel_y.abs() > f32::EPSILON {
                editor_ui.timeline_images.grid_zoom = apply_grid_zoom_factor(
                    editor_ui.timeline_images.grid_zoom,
                    (wheel_y * 0.005).exp(),
                );
                ctx.input_mut(|input| {
                    input.raw_scroll_delta.y = 0.0;
                    input.smooth_scroll_delta.y = 0.0;
                });
                ctx.request_repaint();
            }
        }
        let wheel_toggle = ui
            .selectable_label(
                editor_ui.timeline_images.wheel_zoom_mode,
                "🔍 Molette",
            )
            .on_hover_text(
                "Quand activé, la molette seule dans la grille zoome/dézoome au lieu de défiler (Ctrl/Maj + molette et pincement fonctionnent toujours).",
            );
        if wheel_toggle.clicked() {
            editor_ui.timeline_images.wheel_zoom_mode =
                !editor_ui.timeline_images.wheel_zoom_mode;
        }
    });
    ui.separator();

    if filtered.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            let msg = if all_entries.is_empty() {
                "Aucune image posée dans cette chronologie."
            } else {
                "Aucune image ne correspond à ce filtre de piste ou de recherche."
            };
            ui.label(egui::RichText::new(msg).color(TEXT_MUTED()));
        });
        return;
    }

    let selected_key = resolve_selected_entry(
        workspace,
        &editor_ui.timeline_images,
        &all_entries,
        &filtered,
    )
    .map(|e| e.item_key.clone());

    let grid_viewport = ui.available_rect_before_wrap();
    let mut zoom_scroll_override: Option<f32> = None;
    let (raw_scroll, zoom_modifier, pinch_factor, pointer_pos) = ctx.input(|input| {
        let touch_pinch = input.multi_touch().map(|touch| touch.zoom_delta);
        let event_pinch = input.events.iter().fold(1.0_f32, |acc, event| {
            if let egui::Event::Zoom(factor) = event {
                acc * *factor
            } else {
                acc
            }
        });
        (
            input.raw_scroll_delta,
            input.modifiers.ctrl || input.modifiers.shift,
            touch_pinch.unwrap_or(event_pinch),
            input.pointer.hover_pos(),
        )
    });
    let pointer_in_grid = pointer_pos.is_some_and(|pos| grid_viewport.contains(pos));
    let pinch_gesture = pointer_in_grid && (pinch_factor - 1.0).abs() > f32::EPSILON;
    let scroll_amount = if raw_scroll.y.abs() > f32::EPSILON {
        raw_scroll.y
    } else {
        raw_scroll.x
    };
    let wheel_zoom_gesture = pointer_in_grid
        && (zoom_modifier || editor_ui.timeline_images.wheel_zoom_mode)
        && scroll_amount.abs() > f32::EPSILON;
    if pinch_gesture || wheel_zoom_gesture {
        let old_zoom = editor_ui.timeline_images.grid_zoom;
        let factor = if wheel_zoom_gesture {
            (scroll_amount * 0.006).exp()
        } else {
            pinch_factor
        };
        let new_zoom = apply_grid_zoom_factor(old_zoom, factor);
        let old_scroll_y = editor_ui.timeline_images.grid_scroll_offset_y;
        if (new_zoom - old_zoom).abs() > f32::EPSILON {
            let pointer_rel_y = pointer_pos.map_or(0.0, |pos| {
                (pos.y - grid_viewport.top()).clamp(0.0, grid_viewport.height())
            });
            let old_content_h = editor_ui.timeline_images.grid_content_height;
            if old_content_h > 1.0 {
                let anchor_ratio = ((old_scroll_y + pointer_rel_y) / old_content_h).clamp(0.0, 1.0);
                let new_metrics = compute_grid_layout(grid_viewport.width(), new_zoom);
                let new_rows = filtered.len().div_ceil(new_metrics.columns);
                let approx_row_h =
                    estimated_row_height(new_metrics.thumb_height, new_metrics.inner_width, true)
                        + GRID_GAP;
                let estimated_content_h = new_rows as f32 * approx_row_h;
                zoom_scroll_override =
                    Some((anchor_ratio * estimated_content_h - pointer_rel_y).max(0.0));
            } else {
                zoom_scroll_override = Some(old_scroll_y);
            }
            editor_ui.timeline_images.grid_zoom = new_zoom;
        } else {
            zoom_scroll_override = Some(old_scroll_y);
        }
        ctx.input_mut(|input| {
            input.raw_scroll_delta = egui::Vec2::ZERO;
            input.smooth_scroll_delta = egui::Vec2::ZERO;
        });
        ctx.request_repaint();
    }

    let mut clicked_entry: Option<TimelineImageEntry> = None;
    let mut open_in_montage: Option<TimelineImageEntry> = None;

    let mut scroll_area = egui::ScrollArea::vertical()
        .id_salt(("timeline-images-grid", composition.composition_id.as_str()))
        .auto_shrink([false, false])
        .max_height(ui.available_height());
    if let Some(offset_y) = zoom_scroll_override {
        scroll_area = scroll_area.vertical_scroll_offset(offset_y);
    }

    let scroll_output = scroll_area.show(ui, |ui| {
        let metrics =
            compute_grid_layout(ui.available_width(), editor_ui.timeline_images.grid_zoom);
        ui.spacing_mut().item_spacing = egui::vec2(GRID_GAP, GRID_GAP);

        for chunk in filtered.chunks(metrics.columns) {
            let row_has_badges = metrics.inner_width >= 110.0 && chunk.iter().any(entry_has_badges);
            let row_min_h =
                estimated_row_height(metrics.thumb_height, metrics.inner_width, row_has_badges);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(GRID_GAP, GRID_GAP);
                for entry in chunk {
                    let is_selected = selected_key.as_deref() == Some(entry.item_key.as_str());
                    workspace.composition.request_image_preview(
                        &entry.asset_id,
                        &entry.asset_path,
                        ctx,
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(metrics.card_width, row_min_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            egui::Frame::new()
                                .fill(if is_selected {
                                    alpha(ACCENT(), 42)
                                } else {
                                    PANEL()
                                })
                                .stroke(egui::Stroke::new(
                                    if is_selected { 2.0 } else { 1.0 },
                                    if is_selected { ACCENT() } else { SEPARATOR() },
                                ))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.set_width(metrics.inner_width);
                                    ui.set_max_width(metrics.inner_width);
                                    ui.set_min_height((row_min_h - 12.0).max(40.0));
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(metrics.inner_width, metrics.thumb_height),
                                        egui::Sense::click(),
                                    );
                                    if response.clicked() {
                                        clicked_entry = Some(entry.clone());
                                    }
                                    response.clone().context_menu(|menu| {
                                        if menu.button("Aller à ce timecode").clicked() {
                                            clicked_entry = Some(entry.clone());
                                            menu.close();
                                        }
                                        if menu.button("Ouvrir dans Montage vidéo").clicked() {
                                            open_in_montage = Some(entry.clone());
                                            menu.close();
                                        }
                                    });

                                    ui.painter().rect_filled(
                                        rect,
                                        egui::CornerRadius::same(3),
                                        APP_BG(),
                                    );
                                    if let Some(tex) =
                                        workspace.composition.video_preview_texture(&entry.asset_id)
                                    {
                                        let fit = fit_rect(rect, tex.size_vec2());
                                        ui.painter().image(
                                            tex.id(),
                                            fit,
                                            egui::Rect::from_min_max(
                                                egui::Pos2::ZERO,
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            TEXTURE_TINT(),
                                        );
                                    } else {
                                        ui.painter().text(
                                            rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "…",
                                            egui::FontId::proportional(14.0),
                                            TEXT_MUTED(),
                                        );
                                    }

                                    ui.add_space(4.0);
                                    let name_label = ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&entry.asset_name).small().strong(),
                                        )
                                        .truncate(),
                                    );
                                    if name_label.clicked() {
                                        clicked_entry = Some(entry.clone());
                                    }

                                    if metrics.inner_width >= 135.0 {
                                        let time_text = format!(
                                            "{} · {}",
                                            format_us_compact(entry.start_us),
                                            format_duration_short(entry.duration_us)
                                        );
                                        ui.horizontal(|ui| {
                                            ui.set_width(metrics.inner_width);
                                            ui.set_max_width(metrics.inner_width);
                                            let time_w = (metrics.inner_width * 0.52).min(86.0);
                                            let track_w =
                                                (metrics.inner_width - time_w - 6.0).max(24.0);
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(track_w, 15.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&entry.track_name)
                                                                .small()
                                                                .color(ACCENT()),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(time_w, 15.0),
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(&time_text)
                                                                .small()
                                                                .color(TEXT_MUTED()),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                        });
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(format_us_compact(
                                                    entry.start_us,
                                                ))
                                                .small()
                                                .color(TEXT_MUTED()),
                                            )
                                            .truncate(),
                                        );
                                    }

                                    if row_has_badges && entry_has_badges(entry) {
                                        ui.horizontal(|ui| {
                                            ui.set_width(metrics.inner_width);
                                            ui.set_max_width(metrics.inner_width);
                                            if entry.disabled {
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new("Désactivé")
                                                            .small()
                                                            .color(WARNING()),
                                                    )
                                                    .truncate(),
                                                );
                                            }
                                            if entry.effect_count > 0 {
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(format!(
                                                            "✦ {}",
                                                            entry.effect_count
                                                        ))
                                                        .small()
                                                        .color(TEXT_MUTED()),
                                                    )
                                                    .truncate(),
                                                );
                                            }
                                            match &entry.source {
                                                TimelineImageSource::ImageClip {
                                                    design_frame_id: Some(_),
                                                } => {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new("Frame")
                                                                .small()
                                                                .color(ACCENT()),
                                                        )
                                                        .truncate(),
                                                    );
                                                }
                                                TimelineImageSource::SequencerSlot {
                                                    slot_index,
                                                    ..
                                                } => {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(format!(
                                                                "Seq #{}",
                                                                slot_index + 1
                                                            ))
                                                            .small()
                                                            .color(TEXT_MUTED()),
                                                        )
                                                        .truncate(),
                                                    );
                                                }
                                                _ => {}
                                            }
                                        });
                                    }
                                });
                        },
                    );
                }
            });
        }
    });

    editor_ui.timeline_images.grid_scroll_offset_y = scroll_output.state.offset.y;
    editor_ui.timeline_images.grid_content_height = scroll_output.content_size.y;

    if let Some(entry) = clicked_entry {
        editor_ui.timeline_images.selected_item_key = Some(entry.item_key.clone());
        workspace
            .composition
            .select_clip(Some(entry.select_clip_id.clone()));
        workspace.composition.set_playhead_us(entry.start_us);
        queue_highres_preview(ctx, &mut editor_ui.timeline_images, &entry);
        ctx.request_repaint();
    }
    if let Some(entry) = open_in_montage {
        editor_ui.timeline_images.selected_item_key = Some(entry.item_key);
        workspace
            .composition
            .select_clip(Some(entry.select_clip_id));
        workspace.composition.set_playhead_us(entry.start_us);
        editor_ui.view = EditingStudioView::MontageVideo;
        ctx.request_repaint();
    }
}

pub(super) fn timeline_image_preview_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
) -> Option<egui::Rect> {
    sync_and_poll(ctx, workspace, editor_ui);
    let (all, filtered) = current_filtered_entries(workspace, &editor_ui.timeline_images);
    let selected =
        resolve_selected_entry(workspace, &editor_ui.timeline_images, &all, &filtered).cloned();

    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("IMAGE DE TIMELINE").small().strong());
        if let Some(entry) = &selected {
            ui.label(
                egui::RichText::new(format!(
                    "{} · {} · {} × {}",
                    entry.track_name,
                    format_us_compact(entry.start_us),
                    entry.width,
                    entry.height
                ))
                .small()
                .color(TEXT_MUTED()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Ouvrir dans Montage vidéo").clicked() {
                    workspace
                        .composition
                        .select_clip(Some(entry.select_clip_id.clone()));
                    workspace.composition.set_playhead_us(entry.start_us);
                    editor_ui.view = EditingStudioView::MontageVideo;
                }
            });
        }
    });
    ui.add_space(4.0);

    let Some(entry) = selected else {
        egui::Frame::new()
            .fill(APP_BG())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                ui.set_min_height((height * 0.55).max(100.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.heading(egui::RichText::new("Aucune image sélectionnée").color(TEXT()));
                    ui.label(
                        egui::RichText::new(
                            "Choisis une image dans la grille à droite ou sur la timeline.",
                        )
                        .color(TEXT_MUTED()),
                    );
                });
            });
        return None;
    };

    queue_highres_preview(ctx, &mut editor_ui.timeline_images, &entry);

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
        ui.label(format!(
            "{} %",
            (workspace.design.zoom * 100.0).round() as u32
        ));
        ui.separator();
        ui.label(egui::RichText::new(&entry.asset_name).small());
    });
    ui.add_space(3.0);

    let view_height = (ui.available_height() - 10.0).clamp(120.0, 680.0);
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
    if let Some(texture) = editor_ui.timeline_images.preview_texture.as_ref() {
        let fit = fit_rect(viewport.shrink(10.0), texture.size_vec2());
        let scaled = fit.size() * workspace.design.zoom;
        let rect = egui::Rect::from_center_size(fit.center() + workspace.design.pan, scaled);
        ui.painter().with_clip_rect(viewport.shrink(1.0)).image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            TEXTURE_TINT(),
        );
        image_rect = Some(rect);
    } else if let Some(err) = &editor_ui.timeline_images.preview_error {
        ui.painter().text(
            viewport.center(),
            egui::Align2::CENTER_CENTER,
            err,
            egui::FontId::proportional(12.0),
            ERROR(),
        );
    } else {
        ui.painter().text(
            viewport.center(),
            egui::Align2::CENTER_CENTER,
            "Chargement de l'image…",
            egui::FontId::proportional(13.0),
            TEXT_MUTED(),
        );
    }

    if response.dragged() {
        workspace.design.pan += ui.input(|input| input.pointer.delta());
    }
    if response.hovered() {
        let scroll = ctx.input(|input| input.raw_scroll_delta.y);
        if scroll.abs() > 0.0 {
            workspace.design.zoom =
                (workspace.design.zoom * (1.0 + scroll * 0.001)).clamp(0.4, 5.0);
        }
    }
    image_rect
}

pub(super) fn timeline_image_details_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let (all, filtered) = current_filtered_entries(workspace, &editor_ui.timeline_images);
    let selected =
        resolve_selected_entry(workspace, &editor_ui.timeline_images, &all, &filtered).cloned();

    ui.heading("Repères & infos");
    let Some(entry) = selected else {
        ui.label(
            egui::RichText::new("Sélectionne une image de la timeline pour voir ses repères.")
                .color(TEXT_MUTED()),
        );
        return;
    };

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.small(format!("Piste : {}", entry.track_name));
        ui.separator();
        ui.small(format!(
            "Plage : {} → {} ({})",
            format_us_compact(entry.start_us),
            format_us_compact(entry.end_us()),
            format_duration_short(entry.duration_us)
        ));
    });
    ui.small(egui::RichText::new(&entry.asset_path).color(TEXT_MUTED()));
    ui.separator();

    let markers: Vec<_> = workspace
        .composition
        .active
        .as_ref()
        .map(|comp| {
            comp.timeline_markers
                .iter()
                .filter(|m| m.time_us >= entry.start_us && m.time_us <= entry.end_us())
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    if markers.is_empty() {
        ui.small(
            egui::RichText::new("Aucun marqueur de timeline sur cette image.").color(TEXT_MUTED()),
        );
    } else {
        for marker in &markers {
            ui.horizontal(|ui| {
                ui.small(egui::RichText::new(format_us_compact(marker.time_us)).color(ACCENT()));
                ui.label(&marker.label);
            });
        }
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut editor_ui.timeline_images.marker_draft)
                .desired_width((ui.available_width() - 140.0).max(120.0))
                .hint_text("Ajouter un marqueur sur la timeline…"),
        );
        let can_add = workspace.composition.can_add_timeline_marker()
            && !editor_ui.timeline_images.marker_draft.trim().is_empty();
        if ui
            .add_enabled(can_add, egui::Button::new("+ Marqueur"))
            .clicked()
        {
            let label = editor_ui.timeline_images.marker_draft.trim().to_owned();
            if workspace.composition.apply_edit(TimelineEdit::AddMarker {
                marker_id: uuid::Uuid::new_v4().to_string(),
                time_us: entry.start_us,
                label,
            }) {
                editor_ui.timeline_images.marker_draft.clear();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{Composition, CompositionAsset, CompositionAssetKind, ImageClip};

    fn board_test_workspace(image_count: usize) -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "projet-zoom-test".into();
        let mut composition = Composition::blank("projet-zoom-test", "Chronologie 01");
        let track_id = composition.tracks[0].track_id.clone();
        for idx in 0..image_count {
            let asset_id = format!("img-{idx}");
            composition.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Image,
                name: format!("pixabay-montagne-{idx:03}.jpg"),
                path: format!("C:/medias/pixabay-montagne-{idx:03}.jpg"),
                sha256: format!("sha-{idx}"),
                duration_us: 0,
                width: 1280,
                height: 853,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            });
            composition.image_clips.push(ImageClip {
                clip_id: format!("clip-{idx}"),
                asset_id,
                track_id: track_id.clone(),
                start_us: (idx as i64) * 500_000,
                duration_us: 500_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        workspace.composition.active = Some(composition);
        workspace
    }

    fn run_board_frame(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(880.0, 560.0));
        let raw_input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            modifiers,
            ..Default::default()
        };
        let _ = ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                timeline_images_board_ui(ui, ctx, workspace, editor_ui);
            });
        });
    }

    #[test]
    fn grid_layout_zoom_scales_columns_and_card_dimensions() {
        let normal = compute_grid_layout(860.0, 1.0);
        let zoomed_in = compute_grid_layout(860.0, 2.0);
        let zoomed_out = compute_grid_layout(860.0, 0.55);

        assert!(zoomed_in.columns < normal.columns);
        assert!(zoomed_in.card_width > normal.card_width);
        assert!(zoomed_out.columns > normal.columns);
        assert!(zoomed_out.card_width < normal.card_width);
    }

    #[test]
    fn grid_zoom_clamps_within_bounds() {
        assert_eq!(apply_grid_zoom_factor(1.0, 100.0), GRID_ZOOM_MAX);
        assert_eq!(apply_grid_zoom_factor(1.0, 0.01), GRID_ZOOM_MIN);
        assert_eq!(clamp_grid_zoom(f32::NAN), GRID_ZOOM_DEFAULT);
    }

    #[test]
    fn mouse_wheel_with_ctrl_or_shift_and_pinch_zoom_timeline_images_grid() {
        let ctx = egui::Context::default();
        let mut workspace = board_test_workspace(24);
        let mut editor_ui = EditingStudioUiState::default();
        let grid_top_pos = egui::pos2(440.0, 96.0);
        let grid_pos = egui::pos2(440.0, 320.0);

        // Premier passage pour établir la géométrie du panneau.
        run_board_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            vec![egui::Event::PointerMoved(grid_pos)],
            egui::Modifiers::NONE,
        );
        assert_eq!(editor_ui.timeline_images.grid_zoom, 1.0);

        // Molette simple (mode défilement par défaut) => défile sans zoomer.
        run_board_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            vec![
                egui::Event::PointerMoved(grid_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -80.0),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        assert_eq!(editor_ui.timeline_images.grid_zoom, 1.0);
        assert!(
            editor_ui.timeline_images.grid_scroll_offset_y > 0.0,
            "plain wheel must keep scrolling the grid vertically"
        );

        // Réinitialise la position tout en haut pour isoler l'absence de scroll parasite sous Ctrl+molette.
        editor_ui.timeline_images.grid_scroll_offset_y = 0.0;
        let mut reset_ctx = egui::Context::default();
        let mut workspace = board_test_workspace(24);
        editor_ui = EditingStudioUiState::default();
        run_board_frame(
            &reset_ctx,
            &mut workspace,
            &mut editor_ui,
            vec![egui::Event::PointerMoved(grid_top_pos)],
            egui::Modifiers::NONE,
        );

        // Ctrl + molette vers le haut => zoom avant sans scroller la liste vers le haut/bas.
        let ctrl = egui::Modifiers {
            ctrl: true,
            ..Default::default()
        };
        run_board_frame(
            &reset_ctx,
            &mut workspace,
            &mut editor_ui,
            vec![
                egui::Event::PointerMoved(grid_top_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 80.0),
                    modifiers: ctrl,
                },
            ],
            ctrl,
        );
        let zoomed = editor_ui.timeline_images.grid_zoom;
        assert!(
            zoomed > 1.0,
            "expected Ctrl+wheel up to zoom in, got {zoomed}"
        );
        assert!(
            editor_ui.timeline_images.grid_scroll_offset_y < 15.0,
            "Ctrl+wheel zoom near top must not scroll the grid significantly, got {}",
            editor_ui.timeline_images.grid_scroll_offset_y
        );

        // Maj + molette (delta horizontal comme sous Windows/winit) => dézoom.
        let shift = egui::Modifiers {
            shift: true,
            ..Default::default()
        };
        run_board_frame(
            &reset_ctx,
            &mut workspace,
            &mut editor_ui,
            vec![
                egui::Event::PointerMoved(grid_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(-160.0, 0.0),
                    modifiers: shift,
                },
            ],
            shift,
        );
        let dezoomed = editor_ui.timeline_images.grid_zoom;
        assert!(
            dezoomed < zoomed,
            "expected Shift+wheel down to zoom out from {zoomed}, got {dezoomed}"
        );

        // Pincement trackpad => zoom avant.
        run_board_frame(
            &reset_ctx,
            &mut workspace,
            &mut editor_ui,
            vec![egui::Event::PointerMoved(grid_pos), egui::Event::Zoom(1.35)],
            egui::Modifiers::NONE,
        );
        assert!(editor_ui.timeline_images.grid_zoom > dezoomed);

        // Mode « 🔍 Molette » activé : la molette seule (sans clavier) zoome directement.
        let before_wheel_mode = editor_ui.timeline_images.grid_zoom;
        editor_ui.timeline_images.wheel_zoom_mode = true;
        run_board_frame(
            &reset_ctx,
            &mut workspace,
            &mut editor_ui,
            vec![
                egui::Event::PointerMoved(grid_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -90.0),
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            egui::Modifiers::NONE,
        );
        assert!(
            editor_ui.timeline_images.grid_zoom < before_wheel_mode,
            "expected plain wheel in wheel_zoom_mode to zoom out"
        );
        let _ = &mut reset_ctx;
    }
}
