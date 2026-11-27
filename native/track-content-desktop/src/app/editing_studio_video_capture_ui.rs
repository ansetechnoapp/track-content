use std::path::{Path, PathBuf};

use eframe::egui;

use crate::editing_studio::{
    DesignAnchor, DesignAnchorTool, VideoCaptureMode, Workspace as StudioWorkspace,
};

use super::editing_studio_theme::*;

pub(super) fn ensure_frame_texture(
    ctx: &egui::Context,
    path: &Path,
    textures: &mut std::collections::HashMap<String, egui::TextureHandle>,
) -> Option<egui::TextureHandle> {
    let key = path.to_string_lossy().into_owned();
    if let Some(handle) = textures.get(&key) {
        return Some(handle.clone());
    }
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let size = [img.width() as usize, img.height() as usize];
    let rgba = img.to_rgba8();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let handle = ctx.load_texture(&key, color_image, egui::TextureOptions::LINEAR);
    textures.insert(key, handle.clone());
    Some(handle)
}

pub(super) fn discover_project_videos(workspace: &StudioWorkspace) -> Vec<(String, PathBuf)> {
    let mut videos = Vec::new();

    // 1. Médias vidéo de la composition
    if let Some(comp) = &workspace.composition.active {
        for asset in &comp.assets {
            let path = PathBuf::from(&asset.path);
            let is_video = asset.kind == crate::editing_studio::CompositionAssetKind::Video
                || path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("mp4")
                        || ext.eq_ignore_ascii_case("mov")
                        || ext.eq_ignore_ascii_case("webm")
                });
            if is_video && path.is_file() {
                let label = format!("{} (Médias)", asset.name);
                videos.push((label, path));
            }
        }
    }

    // 2. Rendus présentés pour le projet
    for render in &workspace.renders {
        if let Some(version) = &render.latest_version {
            let path = PathBuf::from(&version.storage_path);
            if path.is_file() {
                let label = format!("{} v{} (Rendu)", render.name, version.version_number);
                videos.push((label, path));
            }
        }
    }

    videos
}

pub(super) fn video_capture_board_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
) {
    let videos = discover_project_videos(workspace);

    // Initialisation automatique de la première vidéo disponible
    if workspace.video_capture.selected_video_path.is_none() && !videos.is_empty() {
        let (first_name, first_path) = &videos[0];
        workspace.video_capture.selected_video_path = Some(first_path.clone());
        workspace.video_capture.selected_video_name = Some(first_name.clone());
        if let Ok(summary) =
            crate::editing_studio::video_capture::list_project_video_captures(
                &workspace.project_id,
                first_path,
            )
        {
            workspace.video_capture.total_cache_bytes = summary.total_cache_bytes;
            workspace.video_capture.frames = summary.frames;
            if !workspace.video_capture.frames.is_empty() {
                workspace.video_capture.selected_frame_index = Some(0);
            }
        }
    }

    // Barre de configuration de la vidéo et du mode
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new("VIDÉO :")
                .small()
                .strong()
                .color(TEXT_MUTED()),
        );
        let selected_name = workspace
            .video_capture
            .selected_video_name
            .as_deref()
            .unwrap_or("Aucune vidéo liée au projet");

        egui::ComboBox::from_id_salt("video_capture_picker")
            .selected_text(egui::RichText::new(selected_name).strong())
            .width(260.0)
            .show_ui(ui, |ui| {
                for (name, path) in &videos {
                    let is_selected = workspace
                        .video_capture
                        .selected_video_path
                        .as_ref()
                        .is_some_and(|p| p == path);
                    if ui.selectable_label(is_selected, name).clicked() {
                        workspace.video_capture.selected_video_name = Some(name.clone());
                        workspace.video_capture.selected_video_path = Some(path.clone());
                        if let Ok(summary) =
                            crate::editing_studio::video_capture::list_project_video_captures(
                                &workspace.project_id,
                                path,
                            )
                        {
                            workspace.video_capture.total_cache_bytes = summary.total_cache_bytes;
                            workspace.video_capture.frames = summary.frames;
                            workspace.video_capture.selected_frame_index =
                                (!workspace.video_capture.frames.is_empty()).then_some(0);
                        }
                    }
                }
            });

        ui.separator();
        ui.label(
            egui::RichText::new("ALGO :")
                .small()
                .strong()
                .color(TEXT_MUTED()),
        );
        for (m, lbl) in [
            (VideoCaptureMode::Intelligent, "Intelligent (anti-flou)"),
            (VideoCaptureMode::EverySecond, "1 s fixe"),
        ] {
            if ui
                .selectable_label(workspace.video_capture.mode == m, lbl)
                .clicked()
            {
                workspace.video_capture.mode = m;
            }
        }
    });

    ui.add_space(4.0);

    // Barre d'actions & gestion du stockage (Purge)
    ui.horizontal_wrapped(|ui| {
        let can_extract = workspace.video_capture.selected_video_path.is_some()
            && !workspace.video_capture.is_extracting;
        let extract_btn = ui.add_enabled(can_extract, egui::Button::new("⟳ Extraire les frames"));
        if extract_btn.clicked() {
            if let Some(video_path) = workspace.video_capture.selected_video_path.clone() {
                workspace.video_capture.is_extracting = true;
                workspace.video_capture.error = None;
                workspace.video_capture.status = Some("Extraction des captures en cours…".into());

                match crate::editing_studio::video_capture::extract_project_video_frames(
                    &workspace.project_id,
                    &video_path,
                    workspace.video_capture.mode,
                ) {
                    Ok(summary) => {
                        workspace.video_capture.is_extracting = false;
                        workspace.video_capture.total_cache_bytes = summary.total_cache_bytes;
                        workspace.video_capture.status =
                            Some(format!("{} captures extraites avec succès.", summary.frames.len()));
                        workspace.video_capture.frames = summary.frames;
                        if !workspace.video_capture.frames.is_empty() {
                            workspace.video_capture.selected_frame_index = Some(0);
                        }
                    }
                    Err(err) => {
                        workspace.video_capture.is_extracting = false;
                        workspace.video_capture.error = Some(err);
                        workspace.video_capture.status = None;
                    }
                }
            }
        }

        if workspace.video_capture.is_extracting {
            ui.spinner();
            ui.small("Extraction FFmpeg en cours…");
        }

        let mb = workspace.video_capture.total_cache_bytes as f64 / (1024.0 * 1024.0);
        ui.label(
            egui::RichText::new(format!(
                "Stockage : {} frames · {:.1} Mo",
                workspace.video_capture.frames.len(),
                mb
            ))
            .small()
            .color(TEXT_MUTED()),
        );

        let can_purge = workspace.video_capture.total_cache_bytes > 0
            || !workspace.video_capture.frames.is_empty();
        let purge_btn = ui.add_enabled(
            can_purge,
            egui::Button::new(
                egui::RichText::new(format!("🧹 Vider les captures ({:.1} Mo)", mb))
                    .color(egui::Color32::from_rgb(255, 155, 155)),
            ),
        );
        if purge_btn.clicked() {
            if let Some(video_path) = &workspace.video_capture.selected_video_path {
                let kept_hashes: Vec<String> = workspace
                    .video_capture
                    .frames
                    .iter()
                    .filter(|f| f.has_comment)
                    .map(|f| f.sha256.clone())
                    .collect();
                if let Ok(summary) =
                    crate::editing_studio::video_capture::purge_project_video_captures(
                        &workspace.project_id,
                        video_path,
                        &kept_hashes,
                    )
                {
                    workspace.video_capture.total_cache_bytes = summary.remaining_cache_bytes;
                    if let Ok(reloaded) =
                        crate::editing_studio::video_capture::list_project_video_captures(
                            &workspace.project_id,
                            video_path,
                        )
                    {
                        workspace.video_capture.frames = reloaded.frames;
                        workspace.video_capture.selected_frame_index =
                            if workspace.video_capture.frames.is_empty() {
                                None
                            } else {
                                Some(0)
                            };
                    }
                    workspace.video_capture.status =
                        Some("Cache des captures vidé (frames commentées conservées).".into());
                }
            }
        }
    });

    if let Some(err) = &workspace.video_capture.error {
        ui.colored_label(ERROR(), err);
    } else if let Some(stat) = &workspace.video_capture.status {
        ui.colored_label(ACCENT(), stat);
    }

    ui.separator();

    // Grille des frames extraites
    if workspace.video_capture.frames.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Aucune capture pour cette vidéo.")
                    .strong()
                    .color(TEXT()),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(
                    "Cliquez sur 'Extraire les frames' pour analyser chaque seconde de la vidéo.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
        });
        return;
    }

    let selected_idx = workspace.video_capture.selected_frame_index;
    let card_w = 142.0f32;
    let thumb_h = (card_w * 9.0 / 16.0).clamp(60.0, 100.0);

    egui::ScrollArea::vertical()
        .id_salt("video_capture_grid_scroll")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            let frames_count = workspace.video_capture.frames.len();
            let mut clicked_idx = None;

            ui.horizontal_wrapped(|ui| {
                for i in 0..frames_count {
                    let frame = &workspace.video_capture.frames[i];
                    let is_selected = selected_idx == Some(i);

                    egui::Frame::new()
                        .fill(if is_selected {
                            alpha(ACCENT(), 45)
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
                            ui.set_width(card_w);
                            // Miniature
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(card_w, thumb_h),
                                egui::Sense::click(),
                            );
                            if response.clicked() {
                                clicked_idx = Some(i);
                            }

                            if let Some(texture) = ensure_frame_texture(
                                ctx,
                                &frame.file_path,
                                &mut workspace.preview_textures,
                            ) {
                                ui.painter().image(
                                    texture.id(),
                                    rect,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    egui::Color32::WHITE,
                                );
                            } else {
                                ui.painter()
                                    .rect_filled(rect, egui::CornerRadius::same(3), APP_BG());
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Chargement…",
                                    egui::FontId::proportional(10.0),
                                    TEXT_MUTED(),
                                );
                            }

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let label =
                                    format!("{} · #{}", frame.timecode_str, frame.frame_number);
                                if ui
                                    .selectable_label(
                                        is_selected,
                                        egui::RichText::new(label).small(),
                                    )
                                    .clicked()
                                {
                                    clicked_idx = Some(i);
                                }
                            });
                            if frame.has_comment {
                                ui.colored_label(ACCENT(), "● 1 remarque");
                            }
                        });
                }
            });

            if let Some(idx) = clicked_idx {
                workspace.video_capture.selected_frame_index = Some(idx);
                ctx.request_repaint();
            }
        });
}

pub(super) fn video_capture_preview_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
) -> Option<egui::Rect> {
    let selected_idx = workspace.video_capture.selected_frame_index;
    let frames_len = workspace.video_capture.frames.len();

    let Some(idx) = selected_idx.filter(|&i| i < frames_len) else {
        egui::Frame::new()
            .fill(APP_BG())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                ui.set_min_height((height * 0.53).max(120.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.heading(
                        egui::RichText::new("Sélectionnez une frame de capture").color(TEXT()),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Choisissez une capture vidéo dans la liste au centre.",
                        )
                        .color(TEXT_MUTED()),
                    );
                });
            });
        return None;
    };

    let frame = workspace.video_capture.frames[idx].clone();

    // En-tête
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("FRAME DE CONCEPTION · CAPTURE VIDÉO")
                .small()
                .strong(),
        );
        ui.label(
            egui::RichText::new(format!(
                "{} · Frame #{}",
                frame.timecode_str, frame.frame_number
            ))
            .small()
            .color(ACCENT()),
        );
    });

    ui.add_space(4.0);

    // Commandes d'ajustement pas à pas & zoom
    ui.horizontal_wrapped(|ui| {
        let prev_enabled = idx > 0;
        if ui
            .add_enabled(prev_enabled, egui::Button::new("‹ −1 img"))
            .on_hover_text("Image précédente")
            .clicked()
        {
            workspace.video_capture.selected_frame_index = Some(idx.saturating_sub(1));
        }

        let next_enabled = idx + 1 < frames_len;
        if ui
            .add_enabled(next_enabled, egui::Button::new("＋1 img ›"))
            .on_hover_text("Image suivante")
            .clicked()
        {
            workspace.video_capture.selected_frame_index = Some(idx + 1);
        }

        ui.separator();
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
    });

    ui.add_space(4.0);

    // Canvas d'affichage de la frame avec gestion des clics pour l'ancrage Point / Zone
    let view_height = (ui.available_height() - 120.0).clamp(200.0, 680.0);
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

    if let Some(texture) =
        ensure_frame_texture(ctx, &frame.file_path, &mut workspace.preview_textures)
    {
        let size = texture.size_vec2();
        let fit = super::editing_studio_design_ui::fit_rect(viewport.shrink(12.0), size);
        let scaled_size = fit.size() * workspace.design.zoom;
        let rect = egui::Rect::from_center_size(fit.center() + workspace.design.pan, scaled_size);

        ui.painter().with_clip_rect(viewport.shrink(1.0)).image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            TEXTURE_TINT(),
        );
        image_rect = Some(rect);

        // Dessin des ancrages spatiaux actifs
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        match &workspace.design.anchor {
            DesignAnchor::Point { x, y } => {
                let point = egui::pos2(
                    rect.left() + rect.width() * *x as f32,
                    rect.top() + rect.height() * *y as f32,
                );
                painter.circle_filled(point, 8.0, alpha(INPUT_BG(), 170));
                painter.circle_stroke(point, 8.0, egui::Stroke::new(2.0, ACCENT()));
                painter.text(
                    point,
                    egui::Align2::CENTER_CENTER,
                    "•",
                    egui::FontId::proportional(17.0),
                    ACCENT(),
                );
            }
            DesignAnchor::Region {
                x,
                y,
                width,
                height,
            } => {
                let r = egui::Rect::from_min_size(
                    egui::pos2(
                        rect.left() + rect.width() * *x as f32,
                        rect.top() + rect.height() * *y as f32,
                    ),
                    egui::vec2(rect.width() * *width as f32, rect.height() * *height as f32),
                );
                painter.rect_stroke(
                    r,
                    egui::CornerRadius::same(2),
                    egui::Stroke::new(2.0, ACCENT()),
                    egui::StrokeKind::Inside,
                );
            }
            DesignAnchor::General => {}
        }
    } else {
        ui.painter().text(
            viewport.center(),
            egui::Align2::CENTER_CENTER,
            "Chargement de la frame…",
            egui::FontId::proportional(14.0),
            TEXT_MUTED(),
        );
    }

    workspace.design.image_rect = image_rect;

    // Gestion de l'interaction de pointage
    if let Some(rect) = image_rect {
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
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.small(format!(
            "Source : {}",
            workspace
                .video_capture
                .selected_video_name
                .as_deref()
                .unwrap_or("vidéo")
        ));
        ui.separator();
        ui.small(format!(
            "Taille fichier : {:.1} Ko",
            frame.file_size_bytes as f64 / 1024.0
        ));
        ui.separator();
        ui.small("Capture éphémère · Purgeable sans perte de commentaire");
    });

    image_rect
}
