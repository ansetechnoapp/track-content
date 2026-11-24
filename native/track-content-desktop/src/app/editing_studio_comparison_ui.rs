use crate::editing_studio::Workspace as StudioWorkspace;
use crate::editing_studio::{MAX_REFERENCE_SLOTS, ReferenceMediaCandidate, ReferenceMediaOrigin};
use std::{io::Cursor, sync::mpsc, time::Duration};

use super::{
    agent_context_share::{ComparisonExampleTarget, ShareSurface, comparison_instant_payload},
    app_state::EditingStudioUiState,
    editing_studio_composition_ui::{embedded_timeline_panel_ui, preview_panel},
    editing_studio_theme::*,
    egui, panel_resize,
};

const TIMELINE_MIN_HEIGHT: f32 = 185.0;
const TIMELINE_MAX_HEIGHT: f32 = 460.0;
const REFERENCE_PANEL_MIN_WIDTH: f32 = 260.0;

pub(super) fn poll_pending_frame_capture(
    editor_ui: &mut EditingStudioUiState,
    ctx: &egui::Context,
) {
    let Some(pending) = editor_ui
        .reference_comparison
        .pending_frame_capture
        .as_ref()
    else {
        return;
    };
    let request_id = pending.request_id.clone();
    let screenshot = ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Screenshot {
                image, user_data, ..
            } if user_data
                .data
                .as_ref()
                .and_then(|data| data.downcast_ref::<String>())
                == Some(&request_id) =>
            {
                Some(image.clone())
            }
            _ => None,
        })
    });
    if let Some(screenshot) = screenshot {
        if let Some(pending) = editor_ui.reference_comparison.pending_frame_capture.take() {
            let result =
                crop_viewport_frame_png(&screenshot, pending.screen_rect, pending.montage_rect);
            let _ = pending.sender.send(result);
        }
        ctx.request_repaint();
    } else if pending.requested_at.elapsed() >= Duration::from_secs(10) {
        if let Some(pending) = editor_ui.reference_comparison.pending_frame_capture.take() {
            let _ = pending.sender.send(Err(
                "La capture native du lecteur Montage n’est pas arrivée à temps.".into(),
            ));
        }
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

fn crop_viewport_frame_png(
    screenshot: &egui::ColorImage,
    screen_rect: egui::Rect,
    montage_rect: egui::Rect,
) -> Result<Vec<u8>, String> {
    let width = u32::try_from(screenshot.size[0])
        .map_err(|_| "La largeur de la capture native est invalide.".to_owned())?;
    let height = u32::try_from(screenshot.size[1])
        .map_err(|_| "La hauteur de la capture native est invalide.".to_owned())?;
    if width == 0 || height == 0 || !screen_rect.is_positive() {
        return Err("La capture native du lecteur Montage est vide.".into());
    }
    let rect = montage_rect.intersect(screen_rect);
    if !rect.is_positive() {
        return Err("L’aperçu Montage est hors de la fenêtre capturée.".into());
    }
    let scale_x = width as f32 / screen_rect.width();
    let scale_y = height as f32 / screen_rect.height();
    let pixel_x = |x: f32| ((x - screen_rect.left()) * scale_x).clamp(0.0, width as f32);
    let pixel_y = |y: f32| ((y - screen_rect.top()) * scale_y).clamp(0.0, height as f32);
    let left = pixel_x(rect.left()).floor() as u32;
    let top = pixel_y(rect.top()).floor() as u32;
    let right = pixel_x(rect.right()).ceil().min(width as f32) as u32;
    let bottom = pixel_y(rect.bottom()).ceil().min(height as f32) as u32;
    let crop_width = right.saturating_sub(left);
    let crop_height = bottom.saturating_sub(top);
    if crop_width == 0 || crop_height == 0 {
        return Err("L’aperçu Montage ne contient aucun pixel capturable.".into());
    }
    let rgba: Vec<u8> = screenshot
        .pixels
        .iter()
        .flat_map(|pixel| pixel.to_array())
        .collect();
    let framebuffer = image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "Les pixels de la capture native sont incomplets.".to_owned())?;
    let cropped =
        image::imageops::crop_imm(&framebuffer, left, top, crop_width, crop_height).to_image();
    let mut output = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(cropped)
        .write_to(&mut output, image::ImageFormat::Png)
        .map_err(|error| format!("Impossible d’encoder l’image Montage : {error}"))?;
    Ok(output.into_inner())
}

pub(super) fn comparison_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> Option<egui::Rect> {
    workspace
        .composition
        .ensure_loaded(&workspace.project_id, ctx);
    let assets = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.assets.clone())
        .unwrap_or_default();
    workspace
        .reference_players
        .ensure_catalog_loaded(&workspace.project_id, &assets, ctx);

    ui.spacing_mut().item_spacing = egui::vec2(8.0, 5.0);
    let share_global = group_transport_bar(ui, ctx, workspace, editor_ui);
    editor_ui.reference_comparison.slot_rects = [None; MAX_REFERENCE_SLOTS];

    let total_height = ui.available_height().max(220.0);
    let timeline_max = TIMELINE_MAX_HEIGHT.min((total_height - 210.0).max(TIMELINE_MIN_HEIGHT));
    let timeline_height = workspace
        .timeline_height_override
        .unwrap_or(total_height * 0.36)
        .clamp(TIMELINE_MIN_HEIGHT.min(timeline_max), timeline_max);
    let upper_height = (total_height - timeline_height - panel_resize::SPLITTER_WIDTH).max(120.0);
    let (upper_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), upper_height),
        egui::Sense::hover(),
    );
    let mut upper_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-comparison-upper")
            .max_rect(upper_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    upper_ui.set_clip_rect(ui.clip_rect().intersect(upper_rect));

    let width = upper_rect.width();
    let gap = panel_resize::SPLITTER_WIDTH;
    let usable_width = (width - gap).max(0.0);
    let left_min = (usable_width * 0.30).min(REFERENCE_PANEL_MIN_WIDTH);
    let right_min = (usable_width * 0.30).min(REFERENCE_PANEL_MIN_WIDTH);
    let left_width = (usable_width * editor_ui.reference_comparison.split_ratio.clamp(0.30, 0.70))
        .clamp(left_min, (usable_width - right_min).max(left_min));
    let right_width = (usable_width - left_width).max(0.0);
    let (left_rect, _) =
        upper_ui.allocate_exact_size(egui::vec2(left_width, upper_height), egui::Sense::hover());
    let mut left_ui = upper_ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-comparison-montage")
            .max_rect(left_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    left_ui.set_clip_rect(ui.clip_rect().intersect(left_rect));
    let montage_rect = preview_panel(
        &mut left_ui,
        ctx,
        workspace,
        editor_ui,
        project_title,
        true,
        upper_height,
    );

    let splitter_rect = egui::Rect::from_min_size(
        egui::pos2(left_rect.right(), upper_rect.top()),
        egui::vec2(gap, upper_height),
    );
    if draw_vertical_splitter(&upper_ui, splitter_rect, "comparison-main-splitter") {
        if let Some(pointer) = ctx.input(|input| input.pointer.latest_pos()) {
            editor_ui.reference_comparison.split_ratio =
                ((pointer.x - upper_rect.left()) / usable_width.max(1.0)).clamp(0.30, 0.70);
        }
    }

    let right_rect = egui::Rect::from_min_size(
        egui::pos2(splitter_rect.right(), upper_rect.top()),
        egui::vec2(right_width, upper_height),
    );
    let mut right_ui = upper_ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-comparison-examples")
            .max_rect(right_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    right_ui.set_clip_rect(ui.clip_rect().intersect(right_rect));
    render_reference_grid(
        &mut right_ui,
        ctx,
        workspace,
        editor_ui,
        montage_rect,
        project_title,
    );

    ui.add_space(0.0);
    let splitter_response = ui.allocate_response(
        egui::vec2(ui.available_width(), panel_resize::SPLITTER_WIDTH),
        egui::Sense::drag(),
    );
    ui.painter()
        .rect_filled(splitter_response.rect, 1.0, SEPARATOR());
    let timeline_splitter_dragged = splitter_response.dragged();
    splitter_response.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if timeline_splitter_dragged {
        if let Some(pointer) = ctx.input(|input| input.pointer.latest_pos()) {
            let bottom = ui.clip_rect().bottom();
            workspace.timeline_height_override = Some(
                (bottom - pointer.y).clamp(TIMELINE_MIN_HEIGHT.min(timeline_max), timeline_max),
            );
        }
    }
    let timeline_height = workspace
        .timeline_height_override
        .unwrap_or(timeline_height)
        .clamp(TIMELINE_MIN_HEIGHT.min(timeline_max), timeline_max);
    let reader_timeline = embedded_timeline_panel_ui(
        ui,
        ctx,
        workspace,
        editor_ui,
        timeline_height,
        project_title,
    );
    if share_global {
        start_comparison_share(ctx, workspace, editor_ui, project_title, montage_rect, None);
    }
    montage_rect.or(reader_timeline)
}

fn group_transport_bar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> bool {
    let mut share_global = false;
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("EXEMPLES").strong().color(TEXT_MUTED()));
                for count in 1..=MAX_REFERENCE_SLOTS {
                    if ui
                        .selectable_label(
                            workspace.reference_players.visible_count == count,
                            count.to_string(),
                        )
                        .clicked()
                    {
                        workspace.reference_players.set_visible_count(count);
                        workspace.reference_players.apply_audio_state(
                            &mut workspace.player,
                            editor_ui.reference_comparison.mute_montage_on_example_audio,
                        );
                    }
                }
                if ui.small_button("↻ Médias").clicked() {
                    workspace.reference_players.refresh_catalog();
                    workspace.reference_players.ensure_catalog_loaded(
                        &workspace.project_id,
                        &workspace
                            .composition
                            .active
                            .as_ref()
                            .map(|composition| composition.assets.clone())
                            .unwrap_or_default(),
                        ctx,
                    );
                }
                if workspace.reference_players.catalog_loading {
                    ui.spinner();
                }
                if let Some(error) = workspace.reference_players.catalog_error.as_deref() {
                    ui.label(
                        egui::RichText::new("Catalogue indisponible")
                            .color(ui.visuals().error_fg_color),
                    )
                    .on_hover_text(error);
                }
                ui.separator();
                let mut montage_armed = workspace.reference_players.montage_armed;
                if ui.toggle_value(&mut montage_armed, "Montage").clicked() {
                    workspace.reference_players.montage_armed = montage_armed;
                }
                let mut solo_mutes_montage =
                    editor_ui.reference_comparison.mute_montage_on_example_audio;
                if ui
                    .checkbox(&mut solo_mutes_montage, "Couper Montage en solo")
                    .changed()
                {
                    editor_ui.reference_comparison.mute_montage_on_example_audio =
                        solo_mutes_montage;
                    workspace
                        .reference_players
                        .apply_audio_state(&mut workspace.player, solo_mutes_montage);
                }
                let has_armed = workspace.reference_players.any_armed();
                let group_playing = workspace
                    .reference_players
                    .any_armed_playing(workspace.player.is_playing());
                let play_button = if group_playing {
                    "⏸ Pause sélection"
                } else {
                    "▶ Lire sélection"
                };
                if ui
                    .add_enabled(has_armed, egui::Button::new(play_button))
                    .clicked()
                {
                    let mut montage_playing = workspace.player.is_playing();
                    workspace
                        .reference_players
                        .play_pause_armed(&mut workspace.player, &mut montage_playing);
                }
                if ui
                    .small_button("◀ 1f")
                    .on_hover_text("Reculer d’une image sur chaque lecteur lié")
                    .clicked()
                {
                    step_armed(workspace, -1);
                }
                if ui
                    .small_button("1f ▶")
                    .on_hover_text("Avancer d’une image sur chaque lecteur lié")
                    .clicked()
                {
                    step_armed(workspace, 1);
                }
                let any_loaded = workspace
                    .reference_players
                    .active_slots()
                    .any(|slot| slot.source.is_some());
                let all_playing = workspace
                    .reference_players
                    .active_slots()
                    .any(|slot| slot.playing)
                    || workspace.player.is_playing();
                if ui
                    .add_enabled(
                        any_loaded || workspace.composition.active.is_some(),
                        egui::Button::new(if all_playing {
                            "⏸ Tout pause"
                        } else {
                            "▶ Tout lire"
                        }),
                    )
                    .clicked()
                {
                    let mut montage_playing = workspace.player.is_playing();
                    if all_playing {
                        workspace
                            .reference_players
                            .pause_all(&mut workspace.player, &mut montage_playing);
                    } else {
                        workspace
                            .reference_players
                            .play_all_loaded(&mut workspace.player, &mut montage_playing);
                    }
                }
                ui.separator();
                let can_share = workspace
                    .reference_players
                    .active_slots()
                    .any(|slot| slot.source.is_some());
                if ui
                    .add_enabled(
                        can_share && !editor_ui.context_share.is_busy(),
                        egui::Button::new(
                            egui::RichText::new("📸 Copier comparaison").color(ACCENT()),
                        ),
                    )
                    .on_hover_text(
                        "Copier l’image du montage et celles des exemples chargés pour l’agent",
                    )
                    .clicked()
                {
                    share_global = true;
                }
                if editor_ui.context_share.is_busy() {
                    ui.spinner();
                }
            });
        });
    editor_ui
        .context_share
        .feedback_ui(ui, ctx, &ShareSurface::ComparisonGlobal);
    share_global
}

fn step_armed(workspace: &mut StudioWorkspace, delta_frames: i64) {
    let composition = workspace.composition.active.clone();
    let initial_playhead = workspace.composition.playhead_us;
    let mut stepped_playhead = initial_playhead;
    workspace
        .reference_players
        .step_armed_frames(delta_frames, composition.as_ref(), |delta_us| {
            stepped_playhead = initial_playhead.saturating_add(delta_us).max(0);
        });
    if workspace.reference_players.montage_armed && stepped_playhead != initial_playhead {
        workspace.composition.set_playhead_us(stepped_playhead);
        let _ = workspace
            .player
            .command("seek", Some(stepped_playhead as f64 / 1_000_000.0));
    }
}

fn render_reference_grid(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    montage_rect: Option<egui::Rect>,
    project_title: &str,
) {
    let panel_rect = ui.available_rect_before_wrap();
    let focused = workspace.reference_players.focused_slot;
    let indexes: Vec<usize> = if let Some(index) = focused {
        vec![index]
    } else {
        (0..workspace
            .reference_players
            .visible_count
            .min(MAX_REFERENCE_SLOTS))
            .collect()
    };
    let columns = if focused.is_some() || indexes.len() <= 1 {
        1
    } else if indexes.len() == 2 && panel_rect.width() >= 760.0 {
        2
    } else if indexes.len() >= 3 {
        2
    } else {
        1
    };
    let rows = indexes.len().div_ceil(columns).max(1);
    let gap = 6.0;
    let cell_width = ((panel_rect.width() - gap * (columns - 1) as f32) / columns as f32).max(0.0);
    let cell_height = ((panel_rect.height() - gap * (rows - 1) as f32) / rows as f32).max(0.0);
    for row in 0..rows {
        ui.horizontal(|ui| {
            for column in 0..columns {
                let index = row * columns + column;
                if let Some(slot_index) = indexes.get(index).copied() {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(cell_width, cell_height),
                        egui::Sense::hover(),
                    );
                    let mut card_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("reference-slot", slot_index))
                            .max_rect(rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    card_ui.set_clip_rect(ui.clip_rect().intersect(rect));
                    render_reference_slot_card(
                        &mut card_ui,
                        ctx,
                        workspace,
                        editor_ui,
                        slot_index,
                        montage_rect,
                        cell_height,
                        project_title,
                    );
                } else if indexes.len() == 3 && column == 1 && row == 1 {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(cell_width, cell_height),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rect, 4.0, PANEL());
                    ui.painter().rect_stroke(
                        rect,
                        4.0,
                        egui::Stroke::new(1.0, SEPARATOR()),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Emplacement 4 · passe à 4 lecteurs",
                        egui::FontId::proportional(12.0),
                        TEXT_MUTED(),
                    );
                }
                if column + 1 < columns {
                    ui.add_space(gap);
                }
            }
        });
        if row + 1 < rows {
            ui.add_space(gap);
        }
    }
}

fn render_reference_slot_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    slot_index: usize,
    montage_rect: Option<egui::Rect>,
    card_height: f32,
    project_title: &str,
) {
    let slot = &workspace.reference_players.slots[slot_index];
    let source = slot.source.clone();
    let source_label = source.as_ref().map(|source| source.label.clone());
    let source_size = source
        .as_ref()
        .map(|source| {
            format!(
                "{}×{} · {} fps",
                source.width,
                source.height,
                frame_rate(source.fps_num, source.fps_den)
            )
        })
        .unwrap_or_else(|| "Aucune vidéo".to_owned());
    let mut selected_source = None;
    let mut import_requested = false;
    let mut focus_toggle = false;
    let mut share_requested = false;
    let mut player_video_rect = None;

    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_min_height((card_height - 1.0).max(120.0));
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Ex {}", slot_index + 1))
                        .strong()
                        .color(ACCENT()),
                );
                if let Some(label) = source_label.as_deref() {
                    ui.label(egui::RichText::new(label).color(TEXT()).size(12.0))
                        .on_hover_text(label);
                } else {
                    ui.label(
                        egui::RichText::new("Aucune source")
                            .color(TEXT_MUTED())
                            .size(12.0),
                    );
                }
                ui.label(
                    egui::RichText::new(source_size.as_str())
                        .color(TEXT_MUTED())
                        .size(10.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if workspace.reference_players.visible_count > 1 {
                        focus_toggle = ui
                            .small_button(
                                if workspace.reference_players.focused_slot == Some(slot_index) {
                                    "⊟ Grille"
                                } else {
                                    "⛶"
                                },
                            )
                            .clicked();
                    }
                    ui.menu_button("Médias ▾", |ui| {
                        if ui.button("＋ Importer une vidéo exemple…").clicked() {
                            import_requested = true;
                            ui.close();
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("Références du projet").strong());
                        let mut project_count = 0;
                        for candidate in
                            workspace
                                .reference_players
                                .catalog
                                .iter()
                                .filter(|candidate| {
                                    candidate.origin
                                        == ReferenceMediaOrigin::ProjectReferencesFolder
                                })
                        {
                            project_count += 1;
                            if ui
                                .selectable_label(
                                    source
                                        .as_ref()
                                        .is_some_and(|current| current.id == candidate.id),
                                    candidate.label.as_str(),
                                )
                                .on_hover_text(candidate.path.display().to_string())
                                .clicked()
                            {
                                selected_source = Some(candidate.clone());
                                ui.close();
                            }
                        }
                        if project_count == 0 {
                            ui.small("Aucune vidéo dans references/");
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("Vidéos du montage").strong());
                        let mut composition_count = 0;
                        for candidate in
                            workspace
                                .reference_players
                                .catalog
                                .iter()
                                .filter(|candidate| {
                                    candidate.origin == ReferenceMediaOrigin::CompositionAssets
                                })
                        {
                            composition_count += 1;
                            if ui
                                .selectable_label(
                                    source
                                        .as_ref()
                                        .is_some_and(|current| current.id == candidate.id),
                                    candidate.label.as_str(),
                                )
                                .on_hover_text(candidate.path.display().to_string())
                                .clicked()
                            {
                                selected_source = Some(candidate.clone());
                                ui.close();
                            }
                        }
                        if composition_count == 0 {
                            ui.small("Aucune vidéo importée au montage");
                        }
                    });
                });
            });

            let available_width = ui.available_width().max(1.0);
            let metadata = source.as_ref();
            let aspect = metadata
                .filter(|source| source.width > 0 && source.height > 0)
                .map(|source| source.width as f32 / source.height as f32)
                .unwrap_or(16.0 / 9.0);
            let control_budget = if card_height < 220.0 { 72.0 } else { 82.0 };
            let video_height = (card_height - control_budget - 62.0 - 12.0)
                .max(54.0)
                .min(available_width / aspect);
            let video_size = egui::vec2(available_width, video_height);
            let (video_rect, video_response) =
                ui.allocate_exact_size(video_size, egui::Sense::click());
            player_video_rect = Some(video_rect);
            ui.painter().rect_filled(video_rect, 3.0, PLAYER_BG());
            if metadata.is_some() {
                workspace.reference_players.slots[slot_index]
                    .player
                    .paint_review(ui.painter(), fit_video_rect(video_rect, aspect));
                let slot = &workspace.reference_players.slots[slot_index];
                if slot.player.composition_media_loading() {
                    let status_rect = egui::Rect::from_min_size(
                        video_rect.left_top() + egui::vec2(6.0, 6.0),
                        egui::vec2(132.0, 18.0),
                    );
                    ui.painter().rect_filled(
                        status_rect,
                        3.0,
                        egui::Color32::from_black_alpha(180),
                    );
                    ui.painter().text(
                        status_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Préparation du lecteur…",
                        egui::FontId::proportional(10.0),
                        egui::Color32::WHITE,
                    );
                }
                if slot.loop_enabled {
                    let text = match (slot.loop_in_us, slot.loop_out_us) {
                        (Some(a), Some(b)) => {
                            format!("A {}  →  B {}", format_time(a), format_time(b))
                        }
                        _ => "Boucle A–B active".to_owned(),
                    };
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            video_rect.left_bottom() + egui::vec2(7.0, -24.0),
                            egui::vec2((video_rect.width() - 14.0).min(240.0), 18.0),
                        ),
                        3.0,
                        egui::Color32::from_black_alpha(170),
                    );
                    ui.painter().text(
                        video_rect.left_bottom() + egui::vec2(13.0, -15.0),
                        egui::Align2::LEFT_CENTER,
                        text,
                        egui::FontId::proportional(10.0),
                        egui::Color32::WHITE,
                    );
                }
            } else {
                ui.painter().text(
                    video_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Charger depuis Médias ou importer une vidéo exemple",
                    egui::FontId::proportional(11.0),
                    TEXT_MUTED(),
                );
                ui.painter().rect_stroke(
                    video_rect,
                    3.0,
                    egui::Stroke::new(1.0, SEPARATOR()),
                    egui::StrokeKind::Inside,
                );
            }
            if video_response.clicked() && source.is_some() {
                let slot = &mut workspace.reference_players.slots[slot_index];
                slot.playing = !slot.playing;
                let _ = slot
                    .player
                    .command(if slot.playing { "play" } else { "pause" }, None);
            }

            if let Some(source) = source.as_ref() {
                render_slot_controls(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    slot_index,
                    source,
                    &mut share_requested,
                );
            } else if let Some(error) = workspace.reference_players.slots[slot_index]
                .error
                .as_deref()
            {
                ui.label(
                    egui::RichText::new(error)
                        .color(ui.visuals().error_fg_color)
                        .size(10.0),
                );
            }
        });

    if let Some(candidate) = selected_source {
        workspace
            .reference_players
            .set_slot_source(slot_index, candidate);
        workspace.reference_players.apply_audio_state(
            &mut workspace.player,
            editor_ui.reference_comparison.mute_montage_on_example_audio,
        );
    }
    if import_requested {
        workspace
            .reference_players
            .request_import_reference_file(slot_index, ctx);
    }
    if focus_toggle {
        let next_focus = if workspace.reference_players.focused_slot == Some(slot_index) {
            None
        } else {
            Some(slot_index)
        };
        workspace.reference_players.set_focused_slot(next_focus);
        workspace.reference_players.apply_audio_state(
            &mut workspace.player,
            editor_ui.reference_comparison.mute_montage_on_example_audio,
        );
    }
    if share_requested {
        start_comparison_share(
            ctx,
            workspace,
            editor_ui,
            project_title,
            montage_rect,
            Some(slot_index),
        );
    }
    editor_ui.reference_comparison.slot_rects[slot_index] = player_video_rect;
}

fn render_slot_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    slot_index: usize,
    source: &ReferenceMediaCandidate,
    share_requested: &mut bool,
) {
    let last_frame_us = crate::editing_studio::last_frame_timestamp_us(
        source.duration_us,
        source.fps_num,
        source.fps_den,
    );
    let duration_s = last_frame_us as f64 / 1_000_000.0;
    let playhead_s = (workspace.reference_players.slots[slot_index]
        .playhead_us
        .max(0) as f64)
        / 1_000_000.0;
    let mut seek_s = playhead_s.clamp(0.0, duration_s);
    let scrub = ui.add_sized(
        egui::vec2(ui.available_width(), 18.0),
        egui::Slider::new(&mut seek_s, 0.0..=duration_s).show_value(false),
    );
    if scrub.changed() {
        let slot = &mut workspace.reference_players.slots[slot_index];
        slot.playhead_us = ((seek_s * 1_000_000.0).round() as i64).clamp(0, last_frame_us);
        let _ = slot.player.command("seek", Some(seek_s));
    }
    ui.horizontal_wrapped(|ui| {
        let slot = &workspace.reference_players.slots[slot_index];
        let mut playing = slot.playing;
        if ui.small_button(if playing { "⏸" } else { "▶" }).clicked() {
            playing = !playing;
            let slot = &mut workspace.reference_players.slots[slot_index];
            slot.playing = playing;
            let _ = slot
                .player
                .command(if playing { "play" } else { "pause" }, None);
        }
        if ui.small_button("◀1f").clicked() {
            step_slot(workspace, slot_index, -1);
        }
        if ui.small_button("1f▶").clicked() {
            step_slot(workspace, slot_index, 1);
        }
        let linked = workspace.reference_players.slots[slot_index].armed_for_group;
        let mut next_linked = linked;
        if ui.toggle_value(&mut next_linked, "Lier").clicked() {
            workspace.reference_players.slots[slot_index].armed_for_group = next_linked;
        }
        let muted = workspace.reference_players.slots[slot_index].muted;
        if ui
            .small_button(if muted { "🔇" } else { "🔊" })
            .on_hover_text(if muted {
                "Écouter cet exemple en solo"
            } else {
                "Couper l’exemple"
            })
            .clicked()
        {
            workspace
                .reference_players
                .toggle_slot_audio_solo(slot_index);
            workspace.reference_players.apply_audio_state(
                &mut workspace.player,
                editor_ui.reference_comparison.mute_montage_on_example_audio,
            );
        }
        if ui
            .small_button("[A")
            .on_hover_text("Poser le début du passage repéré")
            .clicked()
        {
            let slot = &mut workspace.reference_players.slots[slot_index];
            slot.loop_in_us = Some(slot.playhead_us);
            if slot.loop_out_us.is_some_and(|out| out <= slot.playhead_us) {
                slot.loop_enabled = false;
            }
        }
        if ui
            .small_button("B]")
            .on_hover_text("Poser la fin du passage repéré")
            .clicked()
        {
            let slot = &mut workspace.reference_players.slots[slot_index];
            slot.loop_out_us = Some(slot.playhead_us);
            if slot
                .loop_in_us
                .is_some_and(|start| start >= slot.playhead_us)
            {
                slot.loop_enabled = false;
            }
        }
        let loop_valid = {
            let slot = &workspace.reference_players.slots[slot_index];
            matches!((slot.loop_in_us, slot.loop_out_us), (Some(a), Some(b)) if b > a)
        };
        if ui
            .add_enabled(
                loop_valid,
                egui::Button::new("🔁")
                    .selected(workspace.reference_players.slots[slot_index].loop_enabled),
            )
            .clicked()
        {
            let slot = &mut workspace.reference_players.slots[slot_index];
            slot.loop_enabled = !slot.loop_enabled;
        }
        if ui
            .add_enabled(
                !editor_ui.context_share.is_busy(),
                egui::Button::new("📸 Copier"),
            )
            .on_hover_text("Copier le montage avec cet exemple")
            .clicked()
        {
            *share_requested = true;
        }
        let slot = &workspace.reference_players.slots[slot_index];
        ui.label(
            egui::RichText::new(format!(
                "{} / {}",
                format_time(slot.playhead_us),
                format_time(source.duration_us)
            ))
            .color(TEXT_MUTED())
            .size(10.0),
        );
    });
    if let Some(error) = workspace.reference_players.slots[slot_index]
        .error
        .as_deref()
    {
        ui.label(
            egui::RichText::new(error)
                .color(ui.visuals().error_fg_color)
                .size(10.0),
        );
    }
    let _ = ctx;
}

fn step_slot(workspace: &mut StudioWorkspace, slot_index: usize, delta: i64) {
    let Some(slot) = workspace.reference_players.slots.get_mut(slot_index) else {
        return;
    };
    let Some(source) = slot.source.as_ref() else {
        return;
    };
    let den = source.fps_den.max(1) as i128;
    let num = source.fps_num.max(1) as i128;
    let step = (1_000_000_i128 * den / num).max(1) as i64;
    let max_time_us = crate::editing_studio::last_frame_timestamp_us(
        source.duration_us,
        source.fps_num,
        source.fps_den,
    );
    slot.playhead_us = slot
        .playhead_us
        .saturating_add(step.saturating_mul(delta))
        .clamp(0, max_time_us);
    let _ = slot
        .player
        .command("seek", Some(slot.playhead_us as f64 / 1_000_000.0));
}

fn start_comparison_share(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    montage_rect: Option<egui::Rect>,
    only_slot: Option<usize>,
) {
    if editor_ui.context_share.is_busy()
        || editor_ui
            .reference_comparison
            .pending_frame_capture
            .is_some()
    {
        return;
    }
    let Some(composition) = workspace.composition.active.as_ref() else {
        editor_ui.context_share.report_error(
            ShareSurface::ComparisonGlobal,
            "Aucun montage actif ne permet de créer la comparaison.".to_owned(),
        );
        return;
    };
    let Some(montage_rect) = montage_rect.filter(|rect| rect.is_positive()) else {
        editor_ui.context_share.report_error(
            ShareSurface::ComparisonGlobal,
            "L’aperçu Montage n’est pas visible et ne peut pas être capturé.".into(),
        );
        return;
    };
    let any_armed = workspace
        .reference_players
        .active_slots()
        .any(|slot| slot.armed_for_group && slot.source.is_some());
    let targets: Vec<ComparisonExampleTarget> = workspace
        .reference_players
        .active_slots()
        .filter(|slot| {
            slot.source.is_some()
                && match only_slot {
                    Some(index) => slot.slot_index == index,
                    None => !any_armed || slot.armed_for_group,
                }
        })
        .filter_map(|slot| {
            let source = slot.source.as_ref()?;
            Some(ComparisonExampleTarget {
                slot_number: slot.slot_index + 1,
                label: source.label.clone(),
                path: source.path.clone(),
                sha256: source.sha256.clone(),
                timestamp_us: slot.playhead_us.clamp(
                    0,
                    crate::editing_studio::last_frame_timestamp_us(
                        source.duration_us,
                        source.fps_num,
                        source.fps_den,
                    ),
                ),
                duration_us: source.duration_us,
                width: source.width,
                height: source.height,
                fps_num: source.fps_num,
                fps_den: source.fps_den,
                loop_range_us: if slot.loop_enabled {
                    slot.loop_in_us.zip(slot.loop_out_us)
                } else {
                    None
                },
            })
        })
        .collect();
    if targets.is_empty() {
        editor_ui.context_share.report_error(
            ShareSurface::ComparisonGlobal,
            "Charge au moins une vidéo exemple avant de partager la comparaison.".to_owned(),
        );
        return;
    }
    let timestamp_us = workspace.composition.playhead_us;
    let (sender, receiver) = mpsc::channel();
    let payload = comparison_instant_payload(
        project_title,
        composition,
        workspace.composition.edit_revision(),
        workspace.composition.dirty,
        timestamp_us,
        receiver,
        &targets,
    );
    match payload.and_then(|payload| {
        editor_ui
            .context_share
            .start(ShareSurface::ComparisonGlobal, payload)
    }) {
        Ok(()) => {
            let request_id = uuid::Uuid::new_v4().to_string();
            editor_ui.reference_comparison.pending_frame_capture =
                Some(super::app_state::PendingReferenceComparisonCapture {
                    request_id: request_id.clone(),
                    montage_rect,
                    screen_rect: ctx.content_rect(),
                    requested_at: std::time::Instant::now(),
                    sender,
                });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                request_id,
            )));
            ctx.request_repaint();
        }
        Err(error) => editor_ui
            .context_share
            .report_error(ShareSurface::ComparisonGlobal, error),
    }
}

fn draw_vertical_splitter(ui: &egui::Ui, rect: egui::Rect, salt: &'static str) -> bool {
    let response = ui.interact(rect, ui.id().with(salt), egui::Sense::drag());
    ui.painter().rect_filled(rect.shrink(1.0), 1.0, SEPARATOR());
    response
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .dragged()
}

fn fit_video_rect(container: egui::Rect, aspect: f32) -> egui::Rect {
    let aspect = if aspect.is_finite() && aspect > 0.01 {
        aspect
    } else {
        16.0 / 9.0
    };
    let mut size = container.size();
    if size.x / size.y.max(1.0) > aspect {
        size.x = size.y * aspect;
    } else {
        size.y = size.x / aspect;
    }
    egui::Rect::from_center_size(container.center(), size)
}

fn frame_rate(num: u32, den: u32) -> String {
    if den == 0 {
        "—".to_owned()
    } else {
        format!("{:.2}", num as f64 / den as f64)
    }
}

fn format_time(timestamp_us: i64) -> String {
    let millis = timestamp_us.max(0) / 1_000;
    let seconds = millis / 1_000;
    format!(
        "{:02}:{:02}.{:03}",
        seconds / 60,
        seconds % 60,
        millis % 1_000
    )
}

#[cfg(test)]
mod tests {
    use super::crop_viewport_frame_png;
    use eframe::egui::{Color32, ColorImage, Pos2, Rect};

    #[test]
    fn montage_screenshot_crop_contains_only_the_requested_viewport_region() {
        let screenshot = ColorImage {
            size: [4, 4],
            source_size: eframe::egui::vec2(4.0, 4.0),
            pixels: (0_u8..16)
                .map(|index| Color32::from_rgba_unmultiplied(index * 10, 0, 0, 255))
                .collect(),
        };
        let screen = Rect::from_min_max(Pos2::ZERO, Pos2::new(4.0, 4.0));
        let montage = Rect::from_min_max(Pos2::new(1.0, 1.0), Pos2::new(3.0, 3.0));

        let bytes = crop_viewport_frame_png(&screenshot, screen, montage).unwrap();
        let cropped = image::load_from_memory(&bytes).unwrap().to_rgba8();

        assert_eq!(cropped.dimensions(), (2, 2));
        assert_eq!(cropped.get_pixel(0, 0).0[0], 50);
        assert_eq!(cropped.get_pixel(1, 0).0[0], 60);
        assert_eq!(cropped.get_pixel(0, 1).0[0], 90);
        assert_eq!(cropped.get_pixel(1, 1).0[0], 100);
    }
}
