use std::{collections::HashSet, time::Duration};

use super::{app_state::EditingStudioUiState, editing_studio_render_ui::format_timestamp, egui};
use crate::editing_studio::{
    AudioClipKind, Composition, CompositionEditorState, TextAlignment, TimelineDragMode,
    Workspace as StudioWorkspace,
};

const PANEL: egui::Color32 = egui::Color32::from_rgb(20, 29, 31);
const PANEL_ALT: egui::Color32 = egui::Color32::from_rgb(25, 35, 37);
const CANVAS: egui::Color32 = egui::Color32::from_rgb(10, 15, 17);
const BORDER: egui::Color32 = super::editing_studio_theme::STUDIO_BORDER;
const ACCENT: egui::Color32 = super::editing_studio_theme::STUDIO_ACCENT;
const TEXT: egui::Color32 = egui::Color32::from_rgb(225, 235, 232);
const MUTED: egui::Color32 = egui::Color32::from_rgb(158, 177, 173);

#[derive(Clone, Copy, PartialEq, Eq)]
enum TimelineTrack {
    Video,
    Text,
    Voiceover,
    Music,
    Effect,
}

impl TimelineTrack {
    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Video => ("V1", "VIDÉO"),
            Self::Text => ("T1", "TEXTE"),
            Self::Voiceover => ("A1", "VOIX OFF"),
            Self::Music => ("A2", "MUSIQUE"),
            Self::Effect => ("A3", "EFFETS"),
        }
    }
}

fn timeline_track_layout(composition: &Composition) -> Vec<TimelineTrack> {
    let mut tracks = vec![
        TimelineTrack::Video,
        TimelineTrack::Text,
        TimelineTrack::Voiceover,
    ];
    if composition
        .audio_clips
        .iter()
        .any(|clip| clip.kind == AudioClipKind::Music)
    {
        tracks.push(TimelineTrack::Music);
    }
    if composition
        .audio_clips
        .iter()
        .any(|clip| clip.kind == AudioClipKind::Effect)
    {
        tracks.push(TimelineTrack::Effect);
    }
    tracks
}

fn track_row(tracks: &[TimelineTrack], track: TimelineTrack) -> usize {
    tracks.iter().position(|item| *item == track).unwrap_or(0)
}

pub(super) fn composition_editor_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
) -> Option<egui::Rect> {
    handle_shortcuts(ctx, workspace);
    let compact = ui.available_width() < 1100.0;

    ui.horizontal_wrapped(|ui| {
        let title = if compact {
            "Montage vidéo"
        } else if expanded_timeline {
            "Timeline du montage"
        } else {
            "Montage vidéo"
        };
        ui.heading(egui::RichText::new(title).color(TEXT));
        if !compact && let Some(composition) = &workspace.composition.active {
            ui.label(egui::RichText::new(&composition.name).small().color(MUTED));
        }
        ui.separator();
        ui.add_enabled(
            workspace.composition.active.is_some(),
            egui::Button::new("+ Texte"),
        )
        .clicked()
        .then(|| workspace.composition.add_text_clip());
        ui.menu_button("+ Audio", |ui| {
            for (kind, label) in [
                (AudioClipKind::Voiceover, "Voix off"),
                (AudioClipKind::Music, "Musique"),
                (AudioClipKind::Effect, "Effet sonore"),
            ] {
                if ui.button(label).clicked() {
                    workspace.composition.request_audio_import(kind, ctx);
                    ui.close();
                }
            }
        });
        if ui.button("+ Vidéo…").clicked() {
            workspace.composition.request_video_import(ctx);
        }
        ui.add_enabled(
            workspace.composition.dirty && !workspace.composition.saving,
            egui::Button::new("Enregistrer"),
        )
        .clicked()
        .then(|| workspace.composition.retry_save());
        let can_render = workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| {
                composition.revision > 0
                    && (!composition.video_clips.is_empty() || !composition.text_clips.is_empty())
            })
            && !workspace.composition.dirty
            && !workspace.composition.saving
            && !workspace.composition.loading
            && !workspace.composition.media_import_pending()
            && !workspace.composition_render.running();
        if workspace.composition_render.running() {
            if ui.button("Annuler le rendu").clicked() {
                workspace.cancel_composition_render();
            }
        } else if ui
            .add_enabled(can_render, egui::Button::new("▶ Rendre la vidéo"))
            .on_hover_text("Encoder le montage et l’ajouter à la bibliothèque Rendus")
            .clicked()
        {
            let _ = workspace.start_composition_render();
        }
        let status = if workspace.composition.loading {
            "Chargement…"
        } else if workspace.composition.saving {
            "Sauvegarde…"
        } else if workspace.composition.dirty {
            "Modifications à enregistrer"
        } else if workspace.composition.active.is_some() {
            "Enregistré"
        } else {
            "Aucun montage"
        };
        ui.label(egui::RichText::new(status).small().color(
            if workspace.composition.error.is_some() {
                egui::Color32::from_rgb(237, 145, 122)
            } else {
                MUTED
            },
        ));
    });

    if let Some(render) = &workspace.composition_render.status {
        egui::Frame::new()
            .fill(PANEL_ALT)
            .stroke(egui::Stroke::new(1.0, BORDER))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if render.running {
                        ui.spinner();
                    }
                    ui.label(egui::RichText::new(&render.message).color(TEXT));
                    if let Some(version) = &render.completed_version {
                        ui.label(
                            egui::RichText::new(format!("Version {}", version.version_number))
                                .small()
                                .color(ACCENT),
                        );
                    }
                });
                if render.running {
                    ui.add(egui::ProgressBar::new(render.progress.clamp(0.0, 1.0)).show_percentage());
                }
                if let Some(error) = &render.error {
                    ui.colored_label(egui::Color32::from_rgb(237, 145, 122), error);
                }
                if render.completed_version.is_some() {
                    ui.small("Le fichier vidéo et son reçu restent enregistrés dans le dossier du montage. La version est aussi disponible dans Bibliothèque → Rendus.");
                }
            });
    }

    if let Some(error) = &workspace.composition.error {
        ui.colored_label(egui::Color32::from_rgb(237, 145, 122), error);
        if workspace.composition.dirty
            && !workspace.composition.saving
            && ui.small_button("Réessayer la sauvegarde").clicked()
        {
            workspace.composition.retry_save();
        }
        if workspace.composition.load_failed && ui.small_button("Réessayer le chargement").clicked()
        {
            workspace.composition.retry_load(ctx);
        }
    } else if let Some(notice) = &workspace.composition.notice {
        ui.small(notice);
    }

    if workspace.project_id.is_empty() {
        empty_state(
            ui,
            "Aucun projet actif",
            "Sélectionne un projet dans l’en-tête du Studio pour créer un montage.",
            None,
        );
        return None;
    }
    if workspace.composition.loading {
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement des montages de ce projet…");
        });
        ctx.request_repaint_after(Duration::from_millis(150));
        return None;
    }
    if workspace.composition.active.is_none() {
        let selected_version = workspace.current_version().cloned();
        let mut start_from_selected = false;
        egui::Frame::new()
            .fill(PANEL)
            .stroke(egui::Stroke::new(1.0, BORDER))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(22))
            .show(ui, |ui| {
                ui.set_min_height((ui.available_height() - 12.0).max(280.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(32.0);
                    ui.heading("Crée ton montage vidéo");
                    ui.label("Importe un rush, puis sélectionne, coupe ou supprime ses extraits dans la timeline.");
                    ui.add_space(8.0);
                    ui.label("Le montage et ses médias seront enregistrés dans le projet actif.");
                    ui.add_space(22.0);
                    ui.horizontal(|ui| {
                        if let Some(version) = &selected_version {
                            start_from_selected = ui
                                .add(
                                    egui::Button::new("Créer depuis le rendu sélectionné")
                                        .fill(ACCENT),
                                )
                                .clicked();
                            ui.label(format!(
                                "{} · {} × {} · {}",
                                version.version_number,
                                version.width,
                                version.height,
                                format_timestamp(version.duration_seconds())
                            ));
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("＋ Nouvelle composition vide").clicked() {
                            workspace.composition.create_blank(&workspace.project_id);
                        }
                        if ui.button("＋ Importer une vidéo…").clicked() {
                            workspace.composition.request_video_import(ctx);
                        }
                    });
                    ui.add_space(16.0);
                    if workspace.composition.compositions.is_empty() {
                        ui.label(
                            egui::RichText::new("Aucun montage enregistré dans ce projet.")
                                .small()
                                .color(MUTED),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(
                                "Choisis un montage dans la bibliothèque pour continuer.",
                            )
                            .small()
                            .color(MUTED),
                        );
                    }
                });
            });
        if start_from_selected {
            if let Some(version) = selected_version.as_ref() {
                workspace
                    .composition
                    .create_from_version(&workspace.project_id, version);
            }
        }
        return None;
    }

    if super::editing_studio_rush_ui::preview_expanded(ctx, workspace) {
        super::editing_studio_rush_ui::expanded_preview_controls(ui, ctx, workspace);
        let height = ui.available_height().max(120.0);
        return preview_panel(ui, ctx, workspace, compact, height);
    }

    let total_height = ui.available_height();
    let track_count = workspace
        .composition
        .active
        .as_ref()
        .map(timeline_track_layout)
        .map_or(3, |tracks| tracks.len());
    let compact_minimum = 90.0 + 20.0 * track_count as f32;
    let timeline_height = if expanded_timeline {
        (total_height * if compact { 0.44 } else { 0.42 }).clamp(220.0, 420.0)
    } else {
        (total_height * if compact { 0.32 } else { 0.29 })
            .clamp(if compact { compact_minimum } else { 185.0 }, 285.0)
    }
    .min((total_height - 210.0).max(160.0));
    let content_height = (total_height - timeline_height - 20.0).max(150.0);
    let inner_height = (content_height - if compact { 16.0 } else { 24.0 }).max(120.0);

    let mut preview_rect = None;
    let (content_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), content_height),
        egui::Sense::hover(),
    );
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-bounded-preview-inspector")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    content_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(if compact { 8 } else { 12 }))
        .show(&mut content_ui, |ui| {
            ui.set_min_height(inner_height);
            ui.set_max_height(inner_height);
            if compact {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("MONTAGE")
                            .small()
                            .strong()
                            .color(ACCENT),
                    );
                    composition_selector(ui, &mut workspace.composition);
                });
            }
            let available = egui::vec2(
                ui.available_width(),
                inner_height - if compact { 36.0 } else { 0.0 },
            );
            let left_width = if compact {
                0.0
            } else {
                220.0_f32.min(available.x * 0.2)
            };
            let inspector_width = if compact {
                (available.x * 0.42)
                    .clamp(300.0, 390.0)
                    .min(available.x * 0.48)
            } else {
                (available.x * 0.27)
                    .clamp(330.0, 430.0)
                    .min((available.x - left_width - 260.0).max(260.0))
            };
            let gap = 10.0;
            let preview_width = (available.x
                - left_width
                - inspector_width
                - if compact { gap } else { gap * 2.0 })
            .max(220.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if left_width > 0.0 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_width, available.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| composition_list_panel(ui, &mut workspace.composition),
                    );
                    ui.add_space(gap);
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(preview_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        preview_rect = preview_panel(ui, ctx, workspace, compact, available.y);
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(inspector_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| inspector_panel(ui, ctx, workspace),
                );
            });
        });

    ui.add_space(8.0);
    draw_timeline_panel(
        ui,
        ctx,
        workspace,
        timeline_height,
        expanded_timeline,
        compact,
    );
    let _ = editor_ui;
    preview_rect
        .map(|rect| rect.intersect(content_rect))
        .filter(|rect| rect.is_positive())
}

fn empty_state(ui: &mut egui::Ui, title: &str, detail: &str, action: Option<&str>) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(22))
        .show(ui, |ui| {
            ui.set_min_height((ui.available_height() - 10.0).max(240.0));
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                ui.heading(title);
                ui.add_space(8.0);
                ui.label(detail);
                if let Some(action) = action {
                    ui.add_space(16.0);
                    let _ = ui.button(action);
                }
            });
        });
}

fn composition_selector(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
    let current = editor
        .active
        .as_ref()
        .map(|composition| composition.composition_id.clone())
        .unwrap_or_default();
    egui::ComboBox::from_id_salt("studio-composition-select")
        .selected_text(
            editor
                .active
                .as_ref()
                .map_or("Choisir un montage", |composition| &composition.name),
        )
        .show_ui(ui, |ui| {
            let items = editor.compositions.clone();
            for composition in items {
                let response =
                    ui.selectable_label(current == composition.composition_id, &composition.name);
                if response.clicked() {
                    editor.select_composition(&composition.composition_id);
                }
            }
        });
}

fn composition_list_panel(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
    panel(ui, |ui| {
        ui.label(
            egui::RichText::new("SÉQUENCES")
                .small()
                .strong()
                .color(ACCENT),
        );
        composition_selector(ui, editor);
        ui.separator();
        ui.label(egui::RichText::new("PISTES").small().strong().color(ACCENT));
        ui.add_space(4.0);
        let Some(composition) = &editor.active else {
            ui.label(egui::RichText::new("Aucun montage actif").color(MUTED));
            return;
        };
        let mut clips = Vec::new();
        clips.extend(composition.video_clips.iter().map(|clip| {
            let name = composition
                .asset(&clip.asset_id)
                .map_or("Vidéo", |asset| asset.name.as_str());
            (clip.clip_id.clone(), format!("VIDÉO · {name}"))
        }));
        clips.extend(
            composition
                .text_clips
                .iter()
                .map(|clip| (clip.clip_id.clone(), format!("TEXTE · {}", clip.text))),
        );
        clips.extend(composition.audio_clips.iter().map(|clip| {
            let name = composition
                .asset(&clip.asset_id)
                .map_or("Audio", |asset| asset.name.as_str());
            (
                clip.clip_id.clone(),
                format!("{} · {name}", clip.kind.label()),
            )
        }));
        if clips.is_empty() {
            ui.label(
                egui::RichText::new("Les pistes apparaîtront ici quand tu ajouteras des éléments.")
                    .small()
                    .color(MUTED),
            );
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (clip_id, label) in clips {
                    let selected = editor.selected_clip_id.as_deref() == Some(clip_id.as_str());
                    if ui.selectable_label(selected, label).clicked() {
                        editor.select_clip(Some(clip_id));
                    }
                }
            });
        }
    });
}

fn preview_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    compact: bool,
    height_budget: f32,
) -> Option<egui::Rect> {
    let mut preview_rect = None;
    panel_with_margin(ui, if compact { 6 } else { 10 }, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("APERÇU DU MONTAGE")
                    .small()
                    .strong()
                    .color(ACCENT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);
                if ui
                    .small_button(if expanded { "Réduire" } else { "Agrandir" })
                    .clicked()
                {
                    super::editing_studio_rush_ui::set_preview_expanded(ctx, workspace, !expanded);
                }
                if let Some(composition) = &workspace.composition.active {
                    ui.small(format!("{} × {}", composition.width, composition.height));
                }
            });
        });
        ui.add_space(6.0);
        let preview_height = (height_budget - 88.0).max(32.0);
        let available_width = ui.available_width();
        let composition_has_content =
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| {
                    !composition.video_clips.is_empty()
                        || !composition.text_clips.is_empty()
                        || !composition.audio_clips.is_empty()
                });
        if composition_has_content {
            let aspect = workspace
                .composition
                .active
                .as_ref()
                .map(|composition| composition.width as f32 / composition.height.max(1) as f32)
                .unwrap_or(16.0 / 9.0);
            let width = available_width.min(preview_height * aspect).max(1.0);
            let height = (width / aspect).min(preview_height);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(available_width, height), egui::Sense::hover());
            let video_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(width, height));
            ui.painter()
                .rect_filled(video_rect, egui::CornerRadius::same(4), CANVAS);
            preview_rect = Some(video_rect);
            if workspace.player.composition_media_loading() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Préparation des médias…");
                });
            } else if let Some(error) = workspace
                .player
                .error()
                .or(workspace.player_error.as_deref())
            {
                ui.colored_label(egui::Color32::from_rgb(237, 145, 122), error);
            }
        } else {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(available_width, preview_height),
                egui::Sense::hover(),
            );
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), CANVAS);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Ajoute une vidéo pour démarrer l’aperçu",
                egui::FontId::proportional(14.0),
                MUTED,
            );
        }
        ui.add_space(6.0);
        transport_controls(ui, ctx, workspace);
    });
    preview_rect
}

fn transport_controls(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.duration_us());
    let duration_seconds = duration_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        if ui
            .button(if workspace.is_playing { "⏸" } else { "▶" })
            .clicked()
        {
            let command = if workspace.is_playing {
                "pause"
            } else {
                "play"
            };
            let _ = workspace.player.command(command, None);
            workspace.is_playing = !workspace.is_playing;
        }
        if ui.button("⏹").clicked() {
            let _ = workspace.player.command("stop", None);
            workspace.composition.set_playhead_us(0);
            workspace.current_time_seconds = 0.0;
        }
        let mut seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
        let slider_width = (ui.available_width() - 150.0).max(80.0);
        let response = ui.add_sized(
            egui::vec2(slider_width, 20.0),
            egui::Slider::new(&mut seconds, 0.0..=duration_seconds.max(0.01)).show_value(false),
        );
        if response.changed() {
            let playhead_us = (seconds * 1_000_000.0).round() as i64;
            workspace.composition.set_playhead_us(playhead_us);
            workspace.current_time_seconds = seconds;
            let _ = workspace.player.command("seek", Some(seconds));
        }
        ui.small(format!(
            "{} / {}",
            format_timestamp(seconds),
            format_timestamp(duration_seconds)
        ));
    });
    if workspace.is_playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

fn inspector_panel(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let selected = workspace.composition.selected_clip_id.clone();
    let clip_kind = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected.as_deref().and_then(|selected| {
                if composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Text)
                } else if composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Audio)
                } else if composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Video)
                } else {
                    None
                }
            })
        });
    panel(ui, |ui| {
        ui.label(
            egui::RichText::new("INSPECTEUR")
                .small()
                .strong()
                .color(ACCENT),
        );
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("studio-composition-inspector")
            .auto_shrink([false, false])
            .show(ui, |ui| match clip_kind {
                Some(InspectorKind::Text) => edit_selected_text(ui, workspace),
                Some(InspectorKind::Audio) => edit_selected_audio(ui, ctx, workspace),
                Some(InspectorKind::Video) => {
                    super::editing_studio_rush_ui::video_inspector(ui, workspace)
                }
                None => {
                    ui.label("Sélectionne un élément dans la piste pour régler ses propriétés.");
                    ui.add_space(8.0);
                    if let Some(composition) = &workspace.composition.active {
                        let media_count = composition
                            .video_clips
                            .iter()
                            .map(|clip| clip.asset_id.as_str())
                            .chain(
                                composition
                                    .audio_clips
                                    .iter()
                                    .map(|clip| clip.asset_id.as_str()),
                            )
                            .collect::<HashSet<_>>()
                            .len();
                        ui.small(format!(
                            "{} médias utilisés · {} éléments",
                            media_count,
                            composition.video_clips.len()
                                + composition.text_clips.len()
                                + composition.audio_clips.len()
                        ));
                        ui.small(format!(
                            "{} × {} · {} i/s",
                            composition.width,
                            composition.height,
                            composition.fps_num / composition.fps_den.max(1)
                        ));
                    }
                }
            });
    });
}

#[derive(Clone, Copy)]
enum InspectorKind {
    Text,
    Audio,
    Video,
}

fn edit_selected_text(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(mut clip) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
        })
    else {
        return;
    };
    ui.label(egui::RichText::new("TEXTE À L’ÉCRAN").small().strong());
    ui.add_space(6.0);
    let mut changed = false;
    ui.label("Texte");
    changed |= ui
        .add(
            egui::TextEdit::multiline(&mut clip.text)
                .desired_rows(3)
                .hint_text("Saisis le texte à afficher…"),
        )
        .changed();
    ui.add_space(6.0);
    changed |= time_field(ui, "Début", &mut clip.start_us);
    changed |= time_field(ui, "Durée", &mut clip.duration_us);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Taille");
        changed |= ui
            .add(
                egui::DragValue::new(&mut clip.font_size_px)
                    .range(8.0..=512.0)
                    .speed(1.0)
                    .suffix(" px"),
            )
            .changed();
    });
    ui.horizontal(|ui| {
        ui.label("Couleur");
        let rgb = crate::editing_studio::parse_color(&clip.color_hex).unwrap_or([255, 255, 255]);
        let mut color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        if ui.color_edit_button_srgba(&mut color).changed() {
            clip.color_hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Alignement");
        for (alignment, label) in [
            (TextAlignment::Left, "Gauche"),
            (TextAlignment::Center, "Centre"),
            (TextAlignment::Right, "Droite"),
        ] {
            if ui
                .selectable_label(clip.alignment == alignment, label)
                .clicked()
            {
                clip.alignment = alignment;
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Position");
        changed |= ui
            .add(
                egui::DragValue::new(&mut clip.x_percent)
                    .range(0.0..=100.0)
                    .speed(0.5)
                    .suffix(" % X"),
            )
            .changed();
        changed |= ui
            .add(
                egui::DragValue::new(&mut clip.y_percent)
                    .range(0.0..=100.0)
                    .speed(0.5)
                    .suffix(" % Y"),
            )
            .changed();
    });
    changed |= ui.checkbox(&mut clip.bold, "Gras").changed();
    if changed {
        clip.start_us = clip.start_us.clamp(
            0,
            crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(1),
        );
        clip.duration_us = clip.duration_us.clamp(
            1,
            crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.start_us),
        );
        workspace
            .composition
            .snapshot_undo_coalesced(&format!("text:{clip_id}"));
        if let Some(active) = &mut workspace.composition.active
            && let Some(stored) = active
                .text_clips
                .iter_mut()
                .find(|item| item.clip_id == clip_id)
        {
            *stored = clip;
        }
        workspace.composition.mark_changed();
    }
}

fn edit_selected_audio(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(
        egui::RichText::new(clip.kind.label().to_uppercase())
            .small()
            .strong(),
    );
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(MUTED));
        if let Some(path) = &asset.waveform_path {
            if let Some(texture) = workspace.composition.waveform_texture(&asset.asset_id) {
                ui.add(egui::Image::new((
                    texture.id(),
                    egui::vec2(ui.available_width(), 64.0),
                )));
            } else {
                workspace
                    .composition
                    .request_waveform_preview(&asset.asset_id, path, ctx);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Calcul de la forme d’onde…");
                });
            }
        }
    }
    ui.add_space(6.0);
    let mut changed = false;
    changed |= time_field(ui, "Position", &mut clip.start_us);
    changed |= time_field(ui, "Début source", &mut clip.source_in_us);
    changed |= time_field(ui, "Durée", &mut clip.duration_us);
    ui.horizontal(|ui| {
        ui.label("Volume");
        changed |= ui
            .add(egui::Slider::new(&mut clip.gain, 0.0..=4.0).show_value(true))
            .changed();
    });
    changed |= time_field(ui, "Fondu d’entrée", &mut clip.fade_in_us);
    changed |= time_field(ui, "Fondu de sortie", &mut clip.fade_out_us);
    ui.add_space(8.0);
    ui.label("Texte de narration associé");
    changed |= ui
        .add(
            egui::TextEdit::multiline(&mut clip.narration_text)
                .desired_rows(3)
                .hint_text("Texte prononcé dans ce segment…"),
        )
        .changed();
    if changed {
        if let Some(asset) = &asset {
            clip.source_in_us = clip
                .source_in_us
                .clamp(0, asset.duration_us.saturating_sub(1));
            clip.duration_us = clip
                .duration_us
                .clamp(1, asset.duration_us.saturating_sub(clip.source_in_us));
        }
        clip.start_us = clip.start_us.clamp(
            0,
            crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.duration_us),
        );
        clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
        clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
        workspace
            .composition
            .snapshot_undo_coalesced(&format!("audio:{clip_id}"));
        if let Some(active) = &mut workspace.composition.active
            && let Some(stored) = active
                .audio_clips
                .iter_mut()
                .find(|item| item.clip_id == clip_id)
        {
            *stored = clip;
        }
        workspace.composition.mark_changed();
    }
}

fn time_field(ui: &mut egui::Ui, label: &str, value_us: &mut i64) -> bool {
    let mut seconds = *value_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        ui.label(label);
        let changed = ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .range(if label == "Durée" { 0.001 } else { 0.0 }..=21_600.0)
                    .speed(0.05)
                    .suffix(" s"),
            )
            .changed();
        if changed {
            *value_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
        }
        changed
    })
    .inner
}

fn draw_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
    expanded: bool,
    compact: bool,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let duration_us = composition.duration_us();
    let max_duration_seconds = (duration_us as f64 / 1_000_000.0).max(10.0);
    let track_layout = timeline_track_layout(composition);
    super::editing_studio_rush_ui::normalize_view(workspace, max_duration_seconds);
    panel_with_margin(ui, if compact { 6 } else { 8 }, |ui| {
        let panel_top = ui.cursor().min.y;
        super::editing_studio_rush_ui::toolbar(ui, workspace, max_duration_seconds);
        let controls_height = ui.cursor().min.y - panel_top;
        let ruler_height = 26.0;
        let maximum_row_height = if expanded || compact { 50.0 } else { 32.0 };
        let row_height = ((height - controls_height - 70.0 - ruler_height)
            / track_layout.len().max(1) as f32)
            .clamp(16.0, maximum_row_height);
        let available_height = ruler_height + row_height * track_layout.len() as f32;
        let (rect, background_response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), available_height),
            egui::Sense::click_and_drag(),
        );
        paint_timeline(
            ui,
            ctx,
            workspace,
            rect,
            &background_response,
            max_duration_seconds,
            ruler_height,
            row_height,
            &track_layout,
        );
        super::editing_studio_rush_ui::navigation(ui, workspace, max_duration_seconds);
        if !compact {
            ui.horizontal(|ui| {
                ui.small("Déplace un clip pour changer sa position; fais glisser ses bords pour ajuster sa durée.");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small("V = vidéo · T = texte · A = audio");
                });
            });
        }
    });
}

fn paint_timeline(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    background_response: &egui::Response,
    duration_seconds: f64,
    ruler_height: f32,
    row_height: f32,
    track_layout: &[TimelineTrack],
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(4), CANVAS);
    let label_width = (rect.width() * 0.105).clamp(102.0, 160.0);
    let timeline_left = rect.left() + label_width;
    let timeline_width = (rect.right() - timeline_left - 4.0).max(1.0);
    let span = (duration_seconds / workspace.timeline_zoom.max(0.1) as f64)
        .clamp(0.1, duration_seconds.max(0.1));
    let start = workspace
        .timeline_start_seconds
        .clamp(0.0, (duration_seconds - span).max(0.0));
    let end = (start + span).min(duration_seconds);
    let px_per_second = timeline_width as f64 / span.max(0.1);
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(label_width, rect.height())),
        egui::CornerRadius::same(4),
        PANEL,
    );
    for track in 0..track_layout.len() {
        let y = rect.top() + ruler_height + row_height * track as f32;
        painter.hline(
            timeline_left..=rect.right(),
            y,
            egui::Stroke::new(1.0, BORDER),
        );
    }
    for (index, track) in track_layout.iter().enumerate() {
        let (code, label) = track.label();
        let y = rect.top() + ruler_height + row_height * index as f32 + row_height * 0.5;
        painter.text(
            egui::pos2(rect.left() + 9.0, y),
            egui::Align2::LEFT_CENTER,
            code,
            egui::FontId::monospace(10.0),
            ACCENT,
        );
        painter.text(
            egui::pos2(rect.left() + 37.0, y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(9.0),
            MUTED,
        );
    }

    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |c| c.fps_num as f64 / c.fps_den.max(1) as f64);
    let desired_step = span * 76.0 / timeline_width.max(1.0) as f64;
    let major_step = [
        1.0 / fps,
        2.0 / fps,
        5.0 / fps,
        0.1,
        0.25,
        0.5,
        1.0,
        2.0,
        5.0,
        10.0,
        15.0,
        30.0,
        60.0,
        120.0,
        300.0,
        600.0,
        900.0,
        1800.0,
        3600.0,
        7200.0,
    ]
    .into_iter()
    .filter(|step| *step >= desired_step)
    .min_by(f64::total_cmp)
    .unwrap_or(7200.0);
    let first_tick = (start / major_step).floor() as i64;
    let tick_count = ((end - start) / major_step).ceil().max(1.0) as i64;
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < start || time > end {
            continue;
        }
        let x = timeline_left + ((time - start) * px_per_second) as f32;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(45, 58, 61)),
        );
        painter.text(
            egui::pos2(x + 3.0, rect.top() + 3.0),
            egui::Align2::LEFT_TOP,
            format_timestamp(time),
            egui::FontId::monospace(9.0),
            MUTED,
        );
    }

    let clips = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            let mut clips = Vec::new();
            clips.extend(composition.video_clips.iter().map(|clip| {
                let name = composition
                    .asset(&clip.asset_id)
                    .map_or("Vidéo", |asset| asset.name.as_str());
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: name.to_owned(),
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, TimelineTrack::Video),
                    fill: egui::Color32::from_rgb(43, 74, 91),
                }
            }));
            clips.extend(composition.text_clips.iter().map(|clip| TimelineClip {
                id: clip.clip_id.clone(),
                label: clip.text.clone(),
                start_us: clip.start_us,
                duration_us: clip.duration_us,
                row: track_row(track_layout, TimelineTrack::Text),
                fill: egui::Color32::from_rgb(24, 103, 78),
            }));
            clips.extend(composition.audio_clips.iter().map(|clip| {
                let name = composition
                    .asset(&clip.asset_id)
                    .map_or("Audio", |asset| asset.name.as_str());
                let track = match clip.kind {
                    AudioClipKind::Voiceover => TimelineTrack::Voiceover,
                    AudioClipKind::Music => TimelineTrack::Music,
                    AudioClipKind::Effect => TimelineTrack::Effect,
                };
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: name.to_owned(),
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, track),
                    fill: egui::Color32::from_rgb(78, 59, 113),
                }
            }));
            clips
        })
        .unwrap_or_default();
    for clip in clips {
        let clip_start = clip.start_us as f64 / 1_000_000.0;
        let clip_end = (clip.start_us.saturating_add(clip.duration_us)) as f64 / 1_000_000.0;
        if clip_end < start || clip_start > end {
            continue;
        }
        let left = timeline_left + ((clip_start.max(start) - start) * px_per_second) as f32;
        let right = timeline_left + ((clip_end.min(end) - start) * px_per_second) as f32;
        let top = rect.top() + ruler_height + row_height * clip.row as f32 + 3.0;
        let clip_rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
        );
        let id = egui::Id::new(("studio-composition-clip", clip.id.as_str()));
        let response = ui.interact(clip_rect, id, egui::Sense::click_and_drag());
        let selected = workspace.composition.selected_clip_id.as_deref() == Some(clip.id.as_str());
        painter.rect_filled(
            clip_rect,
            egui::CornerRadius::same(3),
            if selected {
                Color32::from_rgb(31, 108, 83)
            } else {
                clip.fill
            },
        );
        painter.rect_stroke(
            clip_rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.0, if selected { ACCENT } else { BORDER }),
            egui::StrokeKind::Inside,
        );
        let clip_painter = painter.with_clip_rect(clip_rect);
        clip_painter.text(
            clip_rect.left_center() + egui::vec2(7.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &clip.label,
            egui::FontId::proportional(10.0),
            TEXT,
        );
        if response.clicked() {
            workspace.composition.select_clip(Some(clip.id.clone()));
            if let Some(position) = response.interact_pointer_pos() {
                super::editing_studio_rush_ui::seek(
                    workspace,
                    start + (position.x - timeline_left) as f64 / px_per_second,
                );
            }
        }
        response.clone().on_hover_text(format!(
            "{} · {:.3}–{:.3} s\nGlisser le centre : déplacer · les bords : rogner",
            clip.label, clip_start, clip_end
        ));
        if response.drag_started() {
            let mode = response
                .interact_pointer_pos()
                .map_or(TimelineDragMode::Move, |position| {
                    if clip_start >= start
                        && position.x - clip_rect.left() <= 8.0_f32.min(clip_rect.width() * 0.25)
                    {
                        TimelineDragMode::TrimStart
                    } else if clip_end <= end
                        && clip_rect.right() - position.x <= 8.0_f32.min(clip_rect.width() * 0.25)
                    {
                        TimelineDragMode::TrimEnd
                    } else {
                        TimelineDragMode::Move
                    }
                });
            workspace.composition.begin_timeline_drag(&clip.id, mode);
        }
        if response.dragged() {
            let delta_us =
                (response.drag_delta().x as f64 / px_per_second * 1_000_000.0).round() as i64;
            workspace.composition.update_timeline_drag(delta_us);
            ctx.request_repaint();
        }
        if response.drag_stopped() {
            workspace.composition.finish_timeline_drag();
        }
    }

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= start && playhead_seconds <= end {
        let x = timeline_left + ((playhead_seconds - start) * px_per_second) as f32;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(2.0, ACCENT),
        );
        painter.circle_filled(egui::pos2(x, rect.top() + 4.0), 4.0, ACCENT);
    }
    if (background_response.clicked() || background_response.dragged())
        && let Some(position) = background_response.interact_pointer_pos()
        && position.x >= timeline_left
    {
        let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
        super::editing_studio_rush_ui::seek(workspace, seconds);
    }
    if ui.rect_contains_pointer(rect) {
        let (scroll, ctrl, position, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        if scroll != egui::Vec2::ZERO || (zoom_delta - 1.0).abs() > f32::EPSILON {
            if ctrl || (zoom_delta - 1.0).abs() > f32::EPSILON {
                let ratio = position.map_or(0.5, |p| {
                    ((p.x - timeline_left) / timeline_width).clamp(0.0, 1.0)
                }) as f64;
                let anchor = start + ratio * span;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    if (zoom_delta - 1.0).abs() > f32::EPSILON {
                        zoom_delta
                    } else {
                        (scroll.y * 0.01).exp()
                    },
                    duration_seconds,
                    anchor,
                    ratio,
                );
            } else {
                let delta = if scroll.x.abs() > scroll.y.abs() {
                    scroll.x
                } else {
                    scroll.y
                };
                workspace.timeline_start_seconds = (start - delta as f64 / px_per_second)
                    .clamp(0.0, (duration_seconds - span).max(0.0));
            }
            ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
            ctx.request_repaint();
        }
    }
}

struct TimelineClip {
    id: String,
    label: String,
    start_us: i64,
    duration_us: i64,
    row: usize,
    fill: egui::Color32,
}

fn handle_shortcuts(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let (space, delete, undo, redo) = ctx.input(|input| {
        (
            input.key_pressed(egui::Key::Space),
            input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
            input.modifiers.command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
            input.modifiers.command
                && (input.key_pressed(egui::Key::Y)
                    || (input.key_pressed(egui::Key::Z) && input.modifiers.shift)),
        )
    });
    if space {
        let command = if workspace.is_playing {
            "pause"
        } else {
            "play"
        };
        let _ = workspace.player.command(command, None);
        workspace.is_playing = !workspace.is_playing;
    }
    if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::B)) {
        workspace.composition.split_selected();
    }
    if delete {
        workspace.composition.remove_selected();
    }
    if undo {
        workspace.composition.undo();
    }
    if redo {
        workspace.composition.redo();
    }
}

fn panel(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    panel_with_margin(ui, 10, add_contents);
}

fn panel_with_margin(ui: &mut egui::Ui, margin: i8, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL_ALT)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(margin))
        .show(ui, add_contents);
}

use egui::Color32;
