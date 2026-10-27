use std::{collections::HashSet, time::Duration};

use super::{
    app_state::{
        EditingStudioCompositionPanel, EditingStudioLibraryTab, EditingStudioTimelineSidebar,
        EditingStudioUiState,
    },
    editing_studio_render_ui::format_timestamp,
    egui,
};
use crate::editing_studio::{
    AnimationProperty, AudioClipKind, Composition, CompositionAssetKind, CompositionEditorState,
    CompositionTrack, KeyframeInterpolation, TextAlignment, TimelineDragMode, TimelineEdit,
    Workspace as StudioWorkspace, evaluate_property, frame_to_us, max_keyframe_frame,
    prune_keyframes_for_clip, us_to_frame,
};

#[path = "editing_studio_composition_ui/animation.rs"]
mod animation;

const PANEL: egui::Color32 = egui::Color32::from_rgb(20, 29, 31);
const PANEL_ALT: egui::Color32 = egui::Color32::from_rgb(25, 35, 37);
const CANVAS: egui::Color32 = egui::Color32::from_rgb(10, 15, 17);
const BORDER: egui::Color32 = super::editing_studio_theme::STUDIO_BORDER;
const ACCENT: egui::Color32 = super::editing_studio_theme::STUDIO_ACCENT;
const TEXT: egui::Color32 = egui::Color32::from_rgb(225, 235, 232);
const MUTED: egui::Color32 = egui::Color32::from_rgb(158, 177, 173);
const TIMELINE_BG: egui::Color32 = egui::Color32::from_rgb(38, 38, 38);
const TIMELINE_HEADER: egui::Color32 = egui::Color32::from_rgb(35, 35, 35);
const TIMELINE_ROW: egui::Color32 = egui::Color32::from_rgb(43, 43, 43);
const TIMELINE_ROW_ALT: egui::Color32 = egui::Color32::from_rgb(40, 40, 40);
const TIMELINE_GRID: egui::Color32 = egui::Color32::from_rgb(57, 57, 57);
const TIMELINE_ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 182, 195);
const TIMELINE_CLIP_FILL: egui::Color32 = egui::Color32::from_rgb(48, 63, 65);
const TIMELINE_RESIZE_HANDLE_WIDTH: f32 = 44.0;
const TIMELINE_RESIZE_HANDLE_HEIGHT: f32 = 10.0;
const TIMELINE_RESIZE_HIT_WIDTH: f32 = 96.0;
const TIMELINE_RESIZE_HIT_HEIGHT: f32 = 32.0;

type TimelineTrack = CompositionTrack;

fn timeline_track_layout(composition: &Composition) -> Vec<TimelineTrack> {
    composition.tracks.clone()
}

fn track_row(tracks: &[TimelineTrack], track_id: &str) -> usize {
    tracks
        .iter()
        .position(|track| track.track_id == track_id)
        .unwrap_or(0)
}

fn timeline_visible_sidebars(editor_ui: &EditingStudioUiState, compact: bool) -> (bool, bool) {
    if !compact
        || !editor_ui.timeline_workspace_panel_open
        || !editor_ui.timeline_inspector_panel_open
    {
        return (
            editor_ui.timeline_workspace_panel_open,
            editor_ui.timeline_inspector_panel_open,
        );
    }

    match editor_ui.timeline_last_open_sidebar {
        Some(EditingStudioTimelineSidebar::Inspector) => (false, true),
        Some(EditingStudioTimelineSidebar::Workspace) | None => (true, false),
    }
}

fn timeline_panel_commands(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState, compact: bool) {
    ui.separator();
    for (panel, label, help) in [
        (
            EditingStudioCompositionPanel::Media,
            "Médias",
            "Afficher ou masquer les médias de la composition",
        ),
        (
            EditingStudioCompositionPanel::Sequences,
            "Séquences",
            "Afficher ou masquer la liste des séquences",
        ),
    ] {
        let (workspace_open, _) = timeline_visible_sidebars(editor_ui, compact);
        let selected = workspace_open && editor_ui.timeline_composition_panel == panel;
        let fill = if selected {
            egui::Color32::from_rgb(27, 75, 64)
        } else {
            PANEL_ALT
        };
        let border = if selected { ACCENT } else { BORDER };
        if ui
            .add(
                egui::Button::new(label)
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, border)),
            )
            .on_hover_text(help)
            .clicked()
        {
            if compact {
                if selected {
                    editor_ui.timeline_workspace_panel_open = false;
                    editor_ui.timeline_inspector_panel_open = false;
                    editor_ui.timeline_last_open_sidebar = None;
                } else {
                    editor_ui.timeline_workspace_panel_open = true;
                    editor_ui.timeline_inspector_panel_open = false;
                    editor_ui.timeline_last_open_sidebar =
                        Some(EditingStudioTimelineSidebar::Workspace);
                    editor_ui.timeline_composition_panel = panel;
                }
            } else if selected {
                editor_ui.timeline_workspace_panel_open = false;
                editor_ui.timeline_last_open_sidebar = editor_ui
                    .timeline_inspector_panel_open
                    .then_some(EditingStudioTimelineSidebar::Inspector);
            } else {
                editor_ui.timeline_workspace_panel_open = true;
                editor_ui.timeline_last_open_sidebar =
                    Some(EditingStudioTimelineSidebar::Workspace);
                editor_ui.timeline_composition_panel = panel;
            }
        }
    }

    let (_, inspector_open) = timeline_visible_sidebars(editor_ui, compact);
    let inspector_fill = if inspector_open {
        egui::Color32::from_rgb(27, 75, 64)
    } else {
        PANEL_ALT
    };
    let inspector_border = if inspector_open { ACCENT } else { BORDER };
    if ui
        .add(
            egui::Button::new("Inspecteur")
                .fill(inspector_fill)
                .stroke(egui::Stroke::new(1.0, inspector_border)),
        )
        .on_hover_text("Afficher ou masquer les propriétés de l’élément sélectionné")
        .clicked()
    {
        if compact {
            if inspector_open {
                editor_ui.timeline_workspace_panel_open = false;
                editor_ui.timeline_inspector_panel_open = false;
                editor_ui.timeline_last_open_sidebar = None;
            } else {
                editor_ui.timeline_workspace_panel_open = false;
                editor_ui.timeline_inspector_panel_open = true;
                editor_ui.timeline_last_open_sidebar =
                    Some(EditingStudioTimelineSidebar::Inspector);
            }
        } else if inspector_open {
            editor_ui.timeline_inspector_panel_open = false;
            editor_ui.timeline_last_open_sidebar = editor_ui
                .timeline_workspace_panel_open
                .then_some(EditingStudioTimelineSidebar::Workspace);
        } else {
            editor_ui.timeline_inspector_panel_open = true;
            editor_ui.timeline_last_open_sidebar = Some(EditingStudioTimelineSidebar::Inspector);
        }
    }
}

pub(super) fn composition_editor_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
) -> Option<egui::Rect> {
    handle_shortcuts(ctx, workspace);
    let compact = ui.available_width() < 920.0;
    let preview_expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);

    ui.horizontal_wrapped(|ui| {
        let title = if expanded_timeline {
            "Timeline de composition"
        } else {
            "Montage vidéo"
        };
        ui.heading(egui::RichText::new(title).color(TEXT));
        if !compact && let Some(composition) = &workspace.composition.active {
            ui.label(egui::RichText::new(&composition.name).small().color(MUTED));
        }
        ui.separator();
        if workspace.composition.active.is_none() || preview_expanded {
            let text_enabled = workspace.composition.active.is_some();
            super::editing_studio_rush_ui::add_clip_menu(ui, workspace, text_enabled);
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
                    && (!composition.video_clips.is_empty()
                        || !composition.image_clips.is_empty()
                        || !composition.text_clips.is_empty())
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
        if expanded_timeline && workspace.composition.active.is_some() && !preview_expanded {
            timeline_panel_commands(ui, editor_ui, compact);
        }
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

    if preview_expanded {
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
    let automatic_timeline_height = if expanded_timeline {
        (total_height * 0.46).clamp(220.0, 450.0)
    } else {
        (total_height * 0.34).clamp(if compact { compact_minimum } else { 205.0 }, 320.0)
    };
    let maximum_height = (if expanded_timeline {
        450.0_f32
    } else {
        320.0_f32
    })
    .min((total_height - 210.0).max(160.0));
    let minimum_height = (if expanded_timeline {
        220.0
    } else if compact {
        compact_minimum
    } else {
        205.0
    })
    .min(maximum_height);
    let timeline_height = workspace
        .timeline_height_override
        .unwrap_or(automatic_timeline_height)
        .clamp(minimum_height, maximum_height);
    let content_height = (total_height - timeline_height - 20.0).max(150.0);
    let inner_height = (content_height - if compact { 16.0 } else { 24.0 }).max(120.0);
    let (timeline_workspace_open, timeline_inspector_open) =
        timeline_visible_sidebars(editor_ui, compact);
    let compact_timeline_sidebar =
        compact && expanded_timeline && (timeline_workspace_open || timeline_inspector_open);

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
                    if !expanded_timeline && ui.small_button("Médias").clicked() {
                        editor_ui.library_tab = EditingStudioLibraryTab::Assets;
                        editor_ui.library_drawer_open = true;
                    }
                });
            }
            let available = egui::vec2(
                ui.available_width(),
                inner_height - if compact { 36.0 } else { 0.0 },
            );
            let left_width = if compact {
                if expanded_timeline && timeline_workspace_open {
                    available.x
                } else {
                    0.0
                }
            } else if expanded_timeline {
                if timeline_workspace_open {
                    (available.x * 0.30).clamp(260.0, 560.0)
                } else {
                    0.0
                }
            } else {
                (available.x * 0.30).clamp(260.0, 560.0)
            };
            let inspector_width = if compact && expanded_timeline {
                if timeline_inspector_open {
                    available.x
                } else {
                    0.0
                }
            } else if compact {
                (available.x * 0.42)
                    .clamp(280.0, 390.0)
                    .min(available.x * 0.48)
            } else if expanded_timeline {
                if timeline_inspector_open {
                    (available.x * 0.28)
                        .clamp(300.0, 520.0)
                        .min((available.x - left_width - 320.0).max(260.0))
                } else {
                    0.0
                }
            } else {
                (available.x * 0.28)
                    .clamp(300.0, 520.0)
                    .min((available.x - left_width - 320.0).max(260.0))
            };
            let gap = 10.0;
            let preview_width = if compact_timeline_sidebar {
                0.0
            } else {
                let visible_gaps = if compact {
                    if expanded_timeline { 0.0 } else { gap }
                } else {
                    (if left_width > 0.0 { gap } else { 0.0 })
                        + if inspector_width > 0.0 { gap } else { 0.0 }
                };
                (available.x - left_width - inspector_width - visible_gaps).max(220.0)
            };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if left_width > 0.0 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_width, available.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            composition_workspace_panel(
                                ui,
                                ctx,
                                workspace,
                                editor_ui,
                                expanded_timeline,
                            )
                        },
                    );
                    if preview_width > 0.0 || inspector_width > 0.0 {
                        ui.add_space(gap);
                    }
                }
                if preview_width > 0.0 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(preview_width, available.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            preview_rect = preview_panel(ui, ctx, workspace, compact, available.y);
                        },
                    );
                    if inspector_width > 0.0 {
                        ui.add_space(gap);
                    }
                }
                if inspector_width > 0.0 {
                    ui.allocate_ui_with_layout(
                        egui::vec2(inspector_width, available.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| inspector_panel(ui, ctx, workspace, expanded_timeline),
                    );
                }
            });
        });

    ui.add_space(8.0);
    let timeline_panel_rect = draw_timeline_panel(
        ui,
        ctx,
        workspace,
        timeline_height,
        expanded_timeline,
        compact,
    );
    if !ctx.wants_keyboard_input() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        workspace.composition.cancel_timeline_drag();
        egui::DragAndDrop::clear_payload(ctx);
        ctx.request_repaint();
    }
    if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
        egui::DragAndDrop::clear_payload(ctx);
    }
    if let Some(panel_rect) = timeline_panel_rect {
        timeline_resize_handle(
            ui,
            ctx,
            workspace,
            content_rect,
            panel_rect,
            timeline_height,
            minimum_height,
            maximum_height,
        );
    }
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

fn composition_workspace_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
) {
    let panel_height = ui.available_height();
    egui::Frame::new()
        .fill(PANEL_ALT)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_height((panel_height - 20.0).max(0.0));
            ui.label(
                egui::RichText::new("MONTAGE")
                    .small()
                    .strong()
                    .color(ACCENT),
            );
            composition_selector(ui, &mut workspace.composition);
            ui.add_space(6.0);
            if !expanded_timeline {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let tab_width = ((ui.available_width() - 6.0) / 2.0).max(0.0);
                    for (tab, label) in [
                        (EditingStudioCompositionPanel::Sequences, "Séquences"),
                        (EditingStudioCompositionPanel::Media, "Médias"),
                    ] {
                        let selected = editor_ui.composition_panel == tab;
                        let response = ui.add_sized(
                            egui::vec2(tab_width, 30.0),
                            egui::Button::selectable(selected, label),
                        );
                        if response.clicked() {
                            editor_ui.composition_panel = tab;
                        }
                    }
                });
            }
            ui.separator();
            let panel = if expanded_timeline {
                editor_ui.timeline_composition_panel
            } else {
                editor_ui.composition_panel
            };
            match panel {
                EditingStudioCompositionPanel::Sequences => {
                    composition_sequence_list(ui, &mut workspace.composition)
                }
                EditingStudioCompositionPanel::Media => composition_assets_panel_ui(
                    ui,
                    ctx,
                    &mut workspace.composition,
                    if expanded_timeline {
                        "studio-timeline-media-list"
                    } else {
                        "studio-composition-media-list"
                    },
                ),
            }
        });
}

fn composition_sequence_list(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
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
        (
            clip.clip_id.clone(),
            format!("VIDÉO · {name}"),
            clip.duration_us,
        )
    }));
    clips.extend(composition.image_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Image", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("IMAGE · {name}"),
            clip.duration_us,
        )
    }));
    clips.extend(composition.text_clips.iter().map(|clip| {
        (
            clip.clip_id.clone(),
            format!("TEXTE · {}", clip.text),
            clip.duration_us,
        )
    }));
    clips.extend(composition.audio_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Audio", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("{} · {name}", clip.kind.label()),
            clip.duration_us,
        )
    }));
    if clips.is_empty() {
        ui.label(
            egui::RichText::new("Les pistes apparaîtront ici quand tu ajouteras des éléments.")
                .small()
                .color(MUTED),
        );
    } else {
        egui::ScrollArea::vertical()
            .id_salt("studio-composition-sequence-list")
            .show(ui, |ui| {
                for (clip_id, label, duration_us) in clips {
                    let selected = editor.selected_clip_id.as_deref() == Some(clip_id.as_str());
                    if ui
                        .selectable_label(
                            selected,
                            format!("{label}\n{:.3} s", duration_us.max(0) as f64 / 1_000_000.0),
                        )
                        .clicked()
                    {
                        editor.select_clip(Some(clip_id));
                    }
                }
            });
    }
}

pub(super) fn composition_assets_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new("MÉDIAS DE LA COMPOSITION")
                .small()
                .strong()
                .color(ACCENT),
        );
        ui.menu_button("＋ Importer", |ui| {
            if ui.button("Image fixe…").clicked() {
                editor.request_image_import(ctx);
                ui.close();
            }
            if ui.button("Vidéo source…").clicked() {
                editor.request_video_import(ctx);
                ui.close();
            }
            for (kind, label) in [
                (AudioClipKind::Voiceover, "Voix off…"),
                (AudioClipKind::Music, "Musique…"),
                (AudioClipKind::Effect, "Effet sonore…"),
            ] {
                if ui.button(label).clicked() {
                    editor.request_audio_import(kind, ctx);
                    ui.close();
                }
            }
        });
    });
    ui.separator();
    ui.add_space(6.0);

    let assets = editor
        .active
        .as_ref()
        .map(|composition| composition.assets.clone());
    let Some(assets) = assets else {
        ui.strong("Choisis ou crée un montage pour gérer ses médias");
        ui.add_space(5.0);
        ui.label("L’import créera un montage dans le projet courant si nécessaire.");
        return;
    };
    if assets.is_empty() {
        ui.strong("Aucun média importé dans ce montage");
        ui.add_space(5.0);
        ui.label("Les sources ajoutées seront copiées dans le projet actif.");
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt(list_id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for asset in assets {
                match asset.kind {
                    CompositionAssetKind::Image => {
                        editor.request_image_preview(&asset.asset_id, &asset.path, ctx)
                    }
                    CompositionAssetKind::Video => {
                        editor.request_video_preview(&asset.asset_id, &asset.path, 0, ctx)
                    }
                    CompositionAssetKind::Audio => {
                        if let Some(path) = asset.waveform_path.as_deref() {
                            editor.request_waveform_preview(&asset.asset_id, path, ctx);
                        }
                    }
                }
                let texture = match asset.kind {
                    CompositionAssetKind::Image => {
                        editor.video_preview_texture(&asset.asset_id).cloned()
                    }
                    CompositionAssetKind::Video => {
                        editor.video_preview_texture(&asset.asset_id).cloned()
                    }
                    CompositionAssetKind::Audio => {
                        editor.waveform_texture(&asset.asset_id).cloned()
                    }
                };
                let card = egui::Frame::new()
                    .fill(PANEL)
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (thumbnail_rect, _) = ui
                                .allocate_exact_size(egui::vec2(72.0, 56.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                thumbnail_rect,
                                egui::CornerRadius::same(3),
                                CANVAS,
                            );
                            if let Some(texture) = &texture {
                                let size = texture.size_vec2();
                                let scale = (thumbnail_rect.width() / size.x.max(1.0))
                                    .min(thumbnail_rect.height() / size.y.max(1.0));
                                let image_rect = egui::Rect::from_center_size(
                                    thumbnail_rect.center(),
                                    size * scale,
                                );
                                ui.painter().image(
                                    texture.id(),
                                    image_rect,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    egui::Color32::WHITE,
                                );
                            } else {
                                let placeholder = match asset.kind {
                                    CompositionAssetKind::Image => "IMAGE",
                                    CompositionAssetKind::Video => "VIDÉO",
                                    CompositionAssetKind::Audio => "AUDIO",
                                };
                                ui.painter().text(
                                    thumbnail_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    placeholder,
                                    egui::FontId::proportional(9.0),
                                    MUTED,
                                );
                            }
                            ui.add_space(3.0);
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                ui.add(egui::Label::new(&asset.name).truncate());
                                let details = match asset.kind {
                                    CompositionAssetKind::Image => {
                                        format!("IMAGE · {} × {} px", asset.width, asset.height)
                                    }
                                    CompositionAssetKind::Video => format!(
                                        "VIDÉO · {:.3} s",
                                        asset.duration_us.max(0) as f64 / 1_000_000.0
                                    ),
                                    CompositionAssetKind::Audio => format!(
                                        "AUDIO · {:.3} s",
                                        asset.duration_us.max(0) as f64 / 1_000_000.0
                                    ),
                                };
                                ui.small(details);
                            });
                        });
                    });
                let drag_response = ui.interact(
                    card.response.rect,
                    egui::Id::new(("studio-media-asset-drag", list_id, asset.asset_id.as_str())),
                    egui::Sense::click_and_drag(),
                );
                if drag_response.drag_started() {
                    egui::DragAndDrop::set_payload(ctx, asset.asset_id.clone());
                }
                drag_response
                    .on_hover_cursor(egui::CursorIcon::Grab)
                    .on_hover_text("Glisser ce média sur une piste pour y créer un clip");
                ui.add_space(5.0);
            }
        });
}

pub(super) fn preview_panel(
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
                        || !composition.image_clips.is_empty()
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

pub(super) fn transport_controls(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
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
            workspace.is_playing = !workspace.is_playing;
        }
        if ui.button("⏹").clicked() {
            let _ = workspace.player.command("stop", None);
            workspace.is_playing = false;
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

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    composition_layers: bool,
) {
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
                } else if composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Image)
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
            .show(ui, |ui| {
                match clip_kind {
                    Some(InspectorKind::Text) => edit_selected_text(ui, workspace),
                    Some(InspectorKind::Audio) => edit_selected_audio(ui, ctx, workspace),
                    Some(InspectorKind::Video) => {
                        super::editing_studio_rush_ui::video_inspector(ui, workspace)
                    }
                    Some(InspectorKind::Image) => edit_selected_image(ui, ctx, workspace),
                    None => {
                        ui.label(
                            "Sélectionne un élément dans la piste pour régler ses propriétés.",
                        );
                        ui.add_space(8.0);
                        if let Some(composition) = &workspace.composition.active {
                            let media_count = composition
                                .video_clips
                                .iter()
                                .map(|clip| clip.asset_id.as_str())
                                .chain(
                                    composition
                                        .image_clips
                                        .iter()
                                        .map(|clip| clip.asset_id.as_str()),
                                )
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
                                    + composition.image_clips.len()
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
                }
                if composition_layers {
                    if let Some(clip_id) = selected.as_deref() {
                        let pruned =
                            workspace
                                .composition
                                .active
                                .as_mut()
                                .is_some_and(|composition| {
                                    let before = composition.keyframes.clone();
                                    prune_keyframes_for_clip(composition, clip_id);
                                    composition.keyframes != before
                                });
                        if pruned {
                            workspace.composition.mark_changed();
                        }
                    }
                    animation::inspector_controls(ui, ctx, workspace);
                }
            });
    });
}

#[derive(Clone, Copy)]
enum InspectorKind {
    Text,
    Audio,
    Video,
    Image,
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

fn edit_selected_image(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(egui::RichText::new("IMAGE FIXE").small().strong());
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(MUTED));
        ui.small(format!("{} × {} px", asset.width, asset.height));
        workspace
            .composition
            .request_image_preview(&asset.asset_id, &asset.path, ctx);
        if let Some(texture) = workspace.composition.video_preview_texture(&asset.asset_id) {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x.max(1.0)).min(180.0 / size.y.max(1.0));
            ui.add(egui::Image::new((texture.id(), size * scale)));
        }
    }
    ui.add_space(8.0);
    let mut changed = false;
    changed |= time_field(ui, "Position", &mut clip.start_us);
    changed |= time_field(ui, "Durée", &mut clip.duration_us);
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
            .snapshot_undo_coalesced(&format!("image:{clip_id}"));
        if let Some(active) = &mut workspace.composition.active
            && let Some(stored) = active
                .image_clips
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

fn timeline_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    content_rect: egui::Rect,
    panel_rect: egui::Rect,
    timeline_height: f32,
    minimum_height: f32,
    maximum_height: f32,
) {
    let gap_height = (panel_rect.top() - content_rect.bottom()).max(0.0);
    if gap_height <= 0.0 {
        return;
    }
    let center = egui::pos2(
        panel_rect.center().x,
        (content_rect.bottom() + panel_rect.top()) * 0.5,
    );
    let hit_rect = egui::Rect::from_center_size(
        center,
        egui::vec2(
            panel_rect.width().min(TIMELINE_RESIZE_HIT_WIDTH),
            TIMELINE_RESIZE_HIT_HEIGHT,
        ),
    );
    let response = ui
        .interact(
            hit_rect,
            ui.id().with("studio-timeline-resize-handle"),
            egui::Sense::drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            "Redimensionner la hauteur de la timeline",
        )
    });
    let response = response
        .on_hover_text("Glisser vers le haut agrandit la timeline; vers le bas, la réduit.");

    let thumb_rect = egui::Rect::from_center_size(
        center,
        egui::vec2(TIMELINE_RESIZE_HANDLE_WIDTH, TIMELINE_RESIZE_HANDLE_HEIGHT),
    );

    let drag_height = response.dragged().then(|| {
        let delta_y = ctx.input(|input| input.pointer.delta().y);
        (timeline_height - delta_y).clamp(minimum_height, maximum_height)
    });
    if let Some(height) = drag_height {
        if (height - timeline_height).abs() > f32::EPSILON {
            workspace.timeline_height_override = Some(height);
            ctx.request_repaint();
        }
    }

    let active = response.hovered() || response.dragged();
    let border_color = if active {
        TIMELINE_ACCENT
    } else {
        TIMELINE_GRID
    };
    let grip_color = if active {
        egui::Color32::from_rgb(151, 211, 210)
    } else {
        egui::Color32::from_rgb(141, 165, 161)
    };
    let painter = ui.painter();
    painter.rect_filled(thumb_rect, egui::CornerRadius::same(4), TIMELINE_HEADER);
    painter.rect_stroke(
        thumb_rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );
    for offset in [-2.0, 2.0] {
        painter.line_segment(
            [
                egui::pos2(thumb_rect.center().x - 10.0, thumb_rect.center().y + offset),
                egui::pos2(thumb_rect.center().x + 10.0, thumb_rect.center().y + offset),
            ],
            egui::Stroke::new(1.2, grip_color),
        );
    }
}

fn draw_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    height: f32,
    expanded: bool,
    compact: bool,
) -> Option<egui::Rect> {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return None;
    };
    let duration_us = composition.duration_us();
    let max_duration_seconds = (duration_us as f64 / 1_000_000.0).max(10.0);
    let track_layout = timeline_track_layout(composition);
    super::editing_studio_rush_ui::normalize_view(workspace, max_duration_seconds);
    let (panel_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let panel_painter = ui.painter_at(panel_rect);
    panel_painter.rect_filled(panel_rect, egui::CornerRadius::ZERO, TIMELINE_BG);
    panel_painter.rect_stroke(
        panel_rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(54, 54, 54)),
        egui::StrokeKind::Inside,
    );
    let margin = if compact { 4.0 } else { 5.0 };
    let content_rect = panel_rect.shrink(margin);
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-timeline-panel")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    let panel_top = panel_ui.cursor().min.y;
    super::editing_studio_rush_ui::toolbar(
        &mut panel_ui,
        workspace,
        max_duration_seconds,
        true,
        super::TrackContentApp::ffmpeg_executable(),
        expanded,
    );
    let _controls_height = panel_ui.cursor().min.y - panel_top;
    let ruler_height = 26.0;
    let maximum_row_height = match (expanded, compact) {
        (true, false) => 88.0,
        (true, true) => 58.0,
        (false, false) => 64.0,
        (false, true) => 48.0,
    };
    let (ruler_slot_rect, ruler_response) = panel_ui.allocate_exact_size(
        egui::vec2(panel_ui.available_width(), ruler_height),
        egui::Sense::click_and_drag(),
    );
    let can_create_track = track_layout.len() < crate::editing_studio::MAX_COMPOSITION_TRACKS;
    let create_track_drop_active = can_create_track
        && egui::DragAndDrop::payload::<String>(ctx).is_some_and(|asset_id| {
            workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| composition.asset(asset_id.as_str()))
                .is_some()
        });
    let rows_viewport_height = (panel_ui.available_height() - 28.0).max(22.0);
    let row_count = track_layout.len() + usize::from(create_track_drop_active);
    let row_height =
        (rows_viewport_height / row_count.max(1) as f32).clamp(22.0, maximum_row_height);
    let rows_content_height = row_height * row_count as f32;
    let tracks_scrollable = rows_content_height > rows_viewport_height + 1.0;
    let scroll_output = egui::ScrollArea::vertical()
        .id_salt("studio-timeline-track-rows")
        .max_height(rows_viewport_height)
        .stick_to_bottom(true)
        .show(&mut panel_ui, |rows_ui| {
            let (rect, background_response) = rows_ui.allocate_exact_size(
                egui::vec2(rows_ui.available_width(), rows_content_height),
                egui::Sense::click_and_drag(),
            );
            paint_timeline(
                rows_ui,
                ctx,
                workspace,
                rect,
                &background_response,
                max_duration_seconds,
                0.0,
                row_height,
                &track_layout,
                create_track_drop_active,
                tracks_scrollable,
                expanded,
            );
            if create_track_drop_active
                && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
                && rows_ui.clip_rect().contains(position)
                && position.x
                    >= timeline_time_scale(rect, workspace, max_duration_seconds).timeline_left
                && position.y >= rows_ui.clip_rect().bottom() - 30.0
            {
                let row_top = rect.top() + row_height * track_layout.len() as f32;
                let new_track_row = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), row_top),
                    egui::pos2(rect.right(), row_top + row_height),
                );
                rows_ui.scroll_to_rect(new_track_row, Some(egui::Align::BOTTOM));
                ctx.request_repaint();
            }
        });
    let ruler_rect = egui::Rect::from_min_max(
        ruler_slot_rect.left_top(),
        egui::pos2(scroll_output.inner_rect.right(), ruler_slot_rect.bottom()),
    );
    paint_timeline_ruler(
        ui,
        ctx,
        workspace,
        ruler_rect,
        &ruler_response,
        max_duration_seconds,
    );
    panel_ui.add_space(3.0);
    super::editing_studio_rush_ui::navigation(&mut panel_ui, workspace, max_duration_seconds);
    Some(panel_rect)
}

#[derive(Clone, Copy)]
struct TimelineTimeScale {
    timeline_left: f32,
    timeline_right: f32,
    timeline_width: f32,
    start: f64,
    end: f64,
    span: f64,
    px_per_second: f64,
}

fn timeline_time_scale(
    rect: egui::Rect,
    workspace: &StudioWorkspace,
    duration_seconds: f64,
) -> TimelineTimeScale {
    let label_width = (rect.width() * 0.085).clamp(148.0, 170.0);
    let timeline_left = rect.left() + label_width;
    let timeline_right = rect.right() - 2.0;
    let timeline_width = (timeline_right - timeline_left).max(1.0);
    let span = (duration_seconds / workspace.timeline_zoom.max(0.1) as f64)
        .clamp(0.1, duration_seconds.max(0.1));
    let start = workspace
        .timeline_start_seconds
        .clamp(0.0, (duration_seconds - span).max(0.0));
    let end = (start + span).min(duration_seconds);
    TimelineTimeScale {
        timeline_left,
        timeline_right,
        timeline_width,
        start,
        end,
        span,
        px_per_second: timeline_width as f64 / span.max(0.1),
    }
}

fn timeline_major_step(span: f64, timeline_width: f32, fps: f64) -> f64 {
    let desired_step = span * 76.0 / timeline_width.max(1.0) as f64;
    [
        1.0 / fps.max(1.0),
        2.0 / fps.max(1.0),
        5.0 / fps.max(1.0),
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
    .unwrap_or(7200.0)
}

fn paint_timeline_ruler(
    ui: &egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    response: &egui::Response,
    duration_seconds: f64,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, TIMELINE_HEADER);
    let scale = timeline_time_scale(rect, workspace, duration_seconds);
    painter.line_segment(
        [
            egui::pos2(scale.timeline_left, rect.top()),
            egui::pos2(scale.timeline_left, rect.bottom()),
        ],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(61, 61, 61)),
    );
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let major_step = timeline_major_step(scale.span, scale.timeline_width, fps);
    let first_tick = (scale.start / major_step).floor() as i64;
    let tick_count = ((scale.end - scale.start) / major_step).ceil().max(1.0) as i64;
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < scale.start || time > scale.end {
            continue;
        }
        let x = scale.timeline_left + ((time - scale.start) * scale.px_per_second) as f32;
        painter.line_segment(
            [
                egui::pos2(x, rect.top()),
                egui::pos2(x, (rect.top() + 8.0).min(rect.bottom())),
            ],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(92, 92, 92)),
        );
        painter.text(
            egui::pos2(x + 4.0, rect.top() + 4.0),
            egui::Align2::LEFT_TOP,
            format_timestamp(time),
            egui::FontId::monospace(9.0),
            egui::Color32::from_rgb(140, 140, 140),
        );
    }

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= scale.start && playhead_seconds <= scale.end {
        let x =
            scale.timeline_left + ((playhead_seconds - scale.start) * scale.px_per_second) as f32;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(245, 245, 245)),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x - 4.0, rect.top()),
                egui::pos2(x + 4.0, (rect.top() + 8.0).min(rect.bottom())),
            ),
            egui::CornerRadius::same(1),
            egui::Color32::from_rgb(245, 245, 245),
        );
    }
    if (response.clicked() || response.dragged())
        && let Some(position) = response.interact_pointer_pos()
        && position.x >= scale.timeline_left
        && position.x <= scale.timeline_right
    {
        let seconds = scale.start + (position.x - scale.timeline_left) as f64 / scale.px_per_second;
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
                let ratio = position.map_or(0.5, |position| {
                    ((position.x - scale.timeline_left) / scale.timeline_width).clamp(0.0, 1.0)
                }) as f64;
                let anchor = scale.start + ratio * scale.span;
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
                workspace.timeline_start_seconds = (scale.start
                    - delta as f64 / scale.px_per_second)
                    .clamp(0.0, (duration_seconds - scale.span).max(0.0));
            }
            ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
            ctx.request_repaint();
        }
    }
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
    create_track_drop_active: bool,
    tracks_scrollable: bool,
    composition_layers: bool,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, TIMELINE_BG);
    let scale = timeline_time_scale(rect, workspace, duration_seconds);
    let TimelineTimeScale {
        timeline_left,
        timeline_right,
        timeline_width,
        start,
        end,
        span,
        px_per_second,
    } = scale;
    let dragged_asset_id = egui::DragAndDrop::payload::<String>(ctx);
    let dragged_media_asset = dragged_asset_id.as_ref().is_some_and(|asset_id| {
        workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| composition.asset(asset_id.as_str()).is_some())
    });
    let drop_row = if workspace.composition.timeline_drag_active() || dragged_asset_id.is_some() {
        ctx.input(|input| input.pointer.hover_pos())
            .and_then(|position| {
                if !ui.clip_rect().contains(position)
                    || position.x < timeline_left
                    || position.y < rect.top() + ruler_height
                    || position.y >= rect.bottom()
                {
                    return None;
                }
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
                (row < track_layout.len()
                    || (create_track_drop_active
                        && dragged_media_asset
                        && row == track_layout.len()))
                .then_some(row)
            })
    } else {
        None
    };

    for (index, track) in track_layout.iter().enumerate() {
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), row_top),
            egui::pos2(timeline_right, row_top + row_height),
        );
        let is_selected =
            workspace.composition.selected_track_id.as_deref() == Some(track.track_id.as_str());
        painter.rect_filled(
            row_rect,
            egui::CornerRadius::ZERO,
            if is_selected {
                egui::Color32::from_rgb(47, 56, 57)
            } else if index % 2 == 0 {
                TIMELINE_ROW
            } else {
                TIMELINE_ROW_ALT
            },
        );
        if drop_row == Some(index) {
            painter.rect_filled(
                row_rect,
                egui::CornerRadius::ZERO,
                egui::Color32::from_rgba_unmultiplied(0, 182, 195, 38),
            );
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, TIMELINE_ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        painter.line_segment(
            [row_rect.left_bottom(), row_rect.right_bottom()],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(57, 57, 57)),
        );
        paint_track_controls(&painter, rect.left(), row_top, row_height);
        let displayed_name = if composition_layers {
            track
                .name
                .strip_prefix("Piste ")
                .filter(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or_else(|| track.name.clone(), |suffix| format!("Calque {suffix}"))
        } else {
            track.name.clone()
        };
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left - 4.0, row_top + row_height),
            ))
            .text(
                egui::pos2(rect.left() + 104.0, row_top + row_height * 0.5),
                egui::Align2::LEFT_CENTER,
                &displayed_name,
                egui::FontId::proportional(9.0),
                egui::Color32::from_rgb(199, 209, 207),
            );
        let track_response = ui.interact(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), row_top),
                egui::pos2(timeline_left, row_top + row_height),
            ),
            egui::Id::new(("studio-track-controls", track.track_id.as_str())),
            egui::Sense::click(),
        );
        if track_response.clicked() {
            workspace.composition.select_track(&track.track_id);
        }
        track_response.on_hover_text(format!(
            "{} · sélectionne ce {} pour y ajouter les prochains clips",
            displayed_name,
            if composition_layers {
                "calque"
            } else {
                "piste"
            }
        ));
    }
    if create_track_drop_active {
        let index = track_layout.len();
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), row_top),
            egui::pos2(timeline_right, row_top + row_height),
        );
        painter.rect_filled(row_rect, egui::CornerRadius::ZERO, TIMELINE_ROW_ALT);
        if drop_row == Some(index) {
            painter.rect_filled(
                row_rect,
                egui::CornerRadius::ZERO,
                egui::Color32::from_rgba_unmultiplied(0, 182, 195, 38),
            );
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, TIMELINE_ACCENT),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, egui::Color32::from_rgb(64, 78, 79)),
                egui::StrokeKind::Inside,
            );
        }
        paint_track_controls(&painter, rect.left(), row_top, row_height);
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left - 4.0, row_top + row_height),
            ))
            .text(
                egui::pos2(rect.left() + 104.0, row_top + row_height * 0.5),
                egui::Align2::LEFT_CENTER,
                if composition_layers {
                    format!("Calque {}", index + 1)
                } else {
                    format!("Piste {}", index + 1)
                },
                egui::FontId::proportional(9.0),
                if drop_row == Some(index) { TEXT } else { MUTED },
            );
        painter.line_segment(
            [row_rect.left_bottom(), row_rect.right_bottom()],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(57, 57, 57)),
        );
    }
    painter.line_segment(
        [
            egui::pos2(timeline_left, rect.top()),
            egui::pos2(timeline_left, rect.bottom()),
        ],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(61, 61, 61)),
    );

    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let major_step = timeline_major_step(span, timeline_width, fps);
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
            egui::Stroke::new(1.0, TIMELINE_GRID),
        );
    }

    let clips = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            let mut clips = Vec::new();
            clips.extend(composition.video_clips.iter().map(|clip| {
                let asset = composition.asset(&clip.asset_id);
                let fps = asset.map_or(fps, |asset| {
                    asset.fps_num as f64 / asset.fps_den.max(1) as f64
                });
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: asset.map_or_else(|| "Vidéo".to_owned(), |asset| asset.name.clone()),
                    kind_label: "VIDÉO",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: TIMELINE_CLIP_FILL,
                    kind: TimelineClipKind::Video,
                    media: asset.map(|asset| TimelineClipMedia::Video {
                        asset_id: asset.asset_id.clone(),
                        path: asset.path.clone(),
                        frame_index: ((clip.source_in_us.max(0) as f64 / 1_000_000.0)
                            * fps.max(1.0))
                        .round() as u64,
                    }),
                }
            }));
            clips.extend(composition.image_clips.iter().map(|clip| {
                let asset = composition.asset(&clip.asset_id);
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: asset.map_or_else(|| "Image".to_owned(), |asset| asset.name.clone()),
                    kind_label: "IMAGE",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: egui::Color32::from_rgb(74, 57, 99),
                    kind: TimelineClipKind::Image,
                    media: asset.map(|asset| TimelineClipMedia::Image {
                        asset_id: asset.asset_id.clone(),
                        path: asset.path.clone(),
                    }),
                }
            }));
            clips.extend(composition.text_clips.iter().map(|clip| TimelineClip {
                id: clip.clip_id.clone(),
                label: clip.text.clone(),
                kind_label: "TEXTE",
                start_us: clip.start_us,
                duration_us: clip.duration_us,
                row: track_row(track_layout, &clip.track_id),
                fill: egui::Color32::from_rgb(31, 91, 68),
                kind: TimelineClipKind::Text,
                media: None,
            }));
            clips.extend(composition.audio_clips.iter().map(|clip| {
                let asset = composition.asset(&clip.asset_id);
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: asset.map_or_else(|| "Audio".to_owned(), |asset| asset.name.clone()),
                    kind_label: "AUDIO",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: egui::Color32::from_rgb(50, 70, 86),
                    kind: TimelineClipKind::Audio,
                    media: asset.map(|asset| TimelineClipMedia::Audio {
                        asset_id: asset.asset_id.clone(),
                        waveform_path: asset.waveform_path.clone(),
                    }),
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
        let right = (timeline_left + ((clip_end.min(end) - start) * px_per_second) as f32)
            .min(timeline_right);
        let top = rect.top() + ruler_height + row_height * clip.row as f32 + 3.0;
        let clip_rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
        );
        let id = egui::Id::new(("studio-composition-clip", clip.id.as_str()));
        let response = ui.interact(clip_rect, id, egui::Sense::click_and_drag());
        let selected = workspace.composition.selected_clip_id.as_deref() == Some(clip.id.as_str());
        painter.rect_filled(clip_rect, egui::CornerRadius::same(2), clip.fill);
        painter.rect_stroke(
            clip_rect,
            egui::CornerRadius::same(2),
            egui::Stroke::new(
                1.0,
                if selected {
                    TIMELINE_ACCENT
                } else {
                    egui::Color32::from_rgb(66, 89, 91)
                },
            ),
            egui::StrokeKind::Inside,
        );

        let header_height = (clip_rect.height() * 0.27).clamp(11.0, 15.0);
        let header_rect = egui::Rect::from_min_max(
            clip_rect.left_top(),
            egui::pos2(clip_rect.right(), clip_rect.top() + header_height),
        );
        let header_fill = if selected {
            egui::Color32::from_rgb(0, 132, 146)
        } else if matches!(clip.kind, TimelineClipKind::Text) {
            egui::Color32::from_rgb(20, 105, 77)
        } else if matches!(clip.kind, TimelineClipKind::Image) {
            egui::Color32::from_rgb(93, 68, 125)
        } else {
            egui::Color32::from_rgb(0, 111, 123)
        };
        painter.rect_filled(header_rect, egui::CornerRadius::ZERO, header_fill);

        let texture = match &clip.media {
            Some(TimelineClipMedia::Video {
                asset_id,
                path,
                frame_index,
            }) => {
                let preview_id = format!("{asset_id}:{frame_index}");
                workspace
                    .composition
                    .request_video_preview(&preview_id, path, *frame_index, ctx);
                workspace
                    .composition
                    .video_preview_texture(&preview_id)
                    .cloned()
            }
            Some(TimelineClipMedia::Image { asset_id, path }) => {
                workspace
                    .composition
                    .request_image_preview(asset_id, path, ctx);
                workspace
                    .composition
                    .video_preview_texture(asset_id)
                    .cloned()
            }
            Some(TimelineClipMedia::Audio {
                asset_id,
                waveform_path: Some(path),
            }) => {
                workspace
                    .composition
                    .request_waveform_preview(asset_id, path, ctx);
                workspace.composition.waveform_texture(asset_id).cloned()
            }
            _ => None,
        };
        let inner_rect = egui::Rect::from_min_max(
            egui::pos2(clip_rect.left() + 1.0, header_rect.bottom()),
            egui::pos2(
                clip_rect.right() - 1.0,
                clip_rect.bottom()
                    - if matches!(clip.kind, TimelineClipKind::Video) {
                        5.0
                    } else {
                        1.0
                    },
            ),
        );
        painter.rect_filled(inner_rect, egui::CornerRadius::ZERO, clip.fill);
        if let Some(texture) = texture {
            match clip.kind {
                TimelineClipKind::Video | TimelineClipKind::Image => {
                    let tile_width = 72.0;
                    let mut x = inner_rect.left();
                    while x < inner_rect.right() {
                        let tile = egui::Rect::from_min_max(
                            egui::pos2(x, inner_rect.top()),
                            egui::pos2(
                                (x + tile_width).min(inner_rect.right()),
                                inner_rect.bottom(),
                            ),
                        );
                        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                        painter.image(texture.id(), tile, uv, egui::Color32::WHITE);
                        x += tile_width;
                    }
                }
                TimelineClipKind::Audio => {
                    painter.image(
                        texture.id(),
                        inner_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        egui::Color32::from_rgb(101, 193, 204),
                    );
                }
                TimelineClipKind::Text => {}
            }
        }
        if matches!(clip.kind, TimelineClipKind::Video) {
            let stripe = egui::Rect::from_min_max(
                egui::pos2(clip_rect.left() + 1.0, clip_rect.bottom() - 5.0),
                egui::pos2(clip_rect.right() - 1.0, clip_rect.bottom() - 1.0),
            );
            painter.rect_filled(stripe, egui::CornerRadius::ZERO, TIMELINE_ACCENT);
            let mut x = stripe.left() + 2.0;
            while x < stripe.right() - 1.0 {
                let height = 1.5 + ((x * 7.0).round() as i32 % 4).unsigned_abs() as f32;
                painter.line_segment(
                    [
                        egui::pos2(x, stripe.bottom()),
                        egui::pos2(x, stripe.bottom() - height),
                    ],
                    egui::Stroke::new(0.7, egui::Color32::from_rgb(129, 235, 238)),
                );
                x += 4.0;
            }
        }
        if composition_layers {
            animation::paint_keyframe_markers(
                ui,
                ctx,
                workspace,
                &clip,
                clip_rect,
                timeline_left,
                start,
                px_per_second,
            );
        }
        painter.with_clip_rect(header_rect).text(
            header_rect.left_center() + egui::vec2(5.0, 0.0),
            egui::Align2::LEFT_CENTER,
            format!("{} · {}", clip.kind_label, clip.label),
            egui::FontId::proportional(9.0),
            egui::Color32::from_rgb(231, 248, 249),
        );
        if response.clicked() {
            if let Some(track) = track_layout.get(clip.row) {
                workspace.composition.select_track(&track.track_id);
            }
            workspace.composition.select_timeline_clip(&clip.id);
            if let Some(position) = response.interact_pointer_pos() {
                super::editing_studio_rush_ui::seek(
                    workspace,
                    start + (position.x - timeline_left) as f64 / px_per_second,
                );
            }
        }
        let mut hover_text = format!(
            "{} · {} · {:.3}–{:.3} s\nGlisser le centre verticalement ou horizontalement : déplacer · les bords : rogner",
            clip.kind_label, clip.label, clip_start, clip_end
        );
        if let Some(group) = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| composition.linked_clip_group(&clip.id))
        {
            hover_text.push_str(&format!(
                "\nClip lié · {} membres dans le groupe",
                group.len()
            ));
        }
        if let Some(TimelineClipMedia::Video {
            asset_id,
            frame_index,
            ..
        }) = &clip.media
        {
            let preview_id = format!("{asset_id}:{frame_index}");
            if let Some(error) = workspace.composition.video_preview_error(&preview_id) {
                hover_text.push_str("\nVignette indisponible : ");
                hover_text.push_str(error);
            }
        }
        response.clone().on_hover_text(hover_text);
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
        if (response.dragged() || response.drag_stopped())
            && let Some(total_drag_delta) = response.total_drag_delta()
        {
            let delta_us = (total_drag_delta.x as f64 / px_per_second * 1_000_000.0).round() as i64;
            let target_track_id = response.interact_pointer_pos().and_then(|position| {
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor();
                if row < 0.0 {
                    None
                } else {
                    track_layout
                        .get(row as usize)
                        .map(|track| track.track_id.as_str())
                }
            });
            let snap_tolerance_us = (8_000_000.0 / px_per_second.max(0.1)).round() as i64;
            let snap_enabled = workspace.composition.snap_enabled();
            let drag_playhead_us = workspace.composition.playhead_us;
            workspace.composition.update_timeline_drag_with_snap(
                delta_us,
                target_track_id,
                snap_enabled,
                snap_tolerance_us,
                drag_playhead_us,
            );
            ctx.request_repaint();
        }
        if response.drag_stopped() {
            workspace.composition.finish_timeline_drag();
        }
    }

    if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(asset_id) =
            egui::DragAndDrop::payload::<String>(ctx).map(|payload| payload.clone())
    {
        let drop_position = ctx.input(|input| input.pointer.interact_pos());
        if let Some(position) = drop_position.filter(|position| ui.clip_rect().contains(*position))
            && position.x >= timeline_left
            && position.y >= rect.top()
        {
            let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            let dropped = if let Some(track) = track_layout.get(row) {
                workspace.composition.drop_asset_on_track(
                    asset_id.as_str(),
                    &track.track_id,
                    requested_start_us,
                )
            } else if create_track_drop_active && row == track_layout.len() && dragged_media_asset {
                workspace
                    .composition
                    .drop_asset_on_new_track(asset_id.as_str(), requested_start_us)
            } else {
                false
            };
            if dropped
                && let Some(new_duration_us) = workspace
                    .composition
                    .active
                    .as_ref()
                    .map(Composition::duration_us)
                && new_duration_us as f64 / 1_000_000.0 > duration_seconds
            {
                let new_duration_seconds = new_duration_us as f64 / 1_000_000.0;
                let desired_zoom = new_duration_seconds / span.max(0.1);
                let zoom_factor = desired_zoom / workspace.timeline_zoom.max(1.0) as f64;
                let ratio = ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0) as f64;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    zoom_factor as f32,
                    new_duration_seconds,
                    seconds,
                    ratio,
                );
            }
        }
    }

    if let Some(asset_id) = egui::DragAndDrop::payload::<String>(ctx)
        && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
        && ui.clip_rect().contains(position)
        && position.x >= timeline_left
        && position.y >= rect.top()
    {
        let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
        let asset = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| composition.asset(asset_id.as_str()).cloned());
        let target_track_id = track_layout.get(row).map(|track| track.track_id.as_str());
        let is_new_track_row =
            create_track_drop_active && dragged_media_asset && row == track_layout.len();
        if let Some(asset) = asset
            && (target_track_id.is_some() || is_new_track_row)
        {
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            if let Some((ghost_start_us, ghost_duration_us)) = workspace
                .composition
                .preview_asset_drop(asset_id.as_str(), target_track_id, requested_start_us)
            {
                let ghost_start = ghost_start_us as f64 / 1_000_000.0;
                let ghost_end =
                    (ghost_start_us.saturating_add(ghost_duration_us)) as f64 / 1_000_000.0;
                let left =
                    timeline_left + ((ghost_start.max(start) - start) * px_per_second) as f32;
                let right = (timeline_left + ((ghost_end.min(end) - start) * px_per_second) as f32)
                    .min(timeline_right);
                let top = rect.top() + ruler_height + row_height * row as f32 + 3.0;
                let ghost_rect = egui::Rect::from_min_max(
                    egui::pos2(left, top),
                    egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
                );
                let (fill, label) = match asset.kind {
                    CompositionAssetKind::Image => (
                        egui::Color32::from_rgba_unmultiplied(151, 108, 199, 125),
                        format!("IMAGE · {}", asset.name),
                    ),
                    CompositionAssetKind::Video => (
                        egui::Color32::from_rgba_unmultiplied(0, 170, 185, 125),
                        format!("VIDÉO · {}", asset.name),
                    ),
                    CompositionAssetKind::Audio => (
                        egui::Color32::from_rgba_unmultiplied(73, 116, 151, 125),
                        format!("AUDIO · {}", asset.name),
                    ),
                };
                painter.rect_filled(ghost_rect, egui::CornerRadius::same(2), fill);
                painter.rect_stroke(
                    ghost_rect,
                    egui::CornerRadius::same(2),
                    egui::Stroke::new(1.2, TIMELINE_ACCENT),
                    egui::StrokeKind::Inside,
                );
                painter.with_clip_rect(ghost_rect).text(
                    ghost_rect.left_center() + egui::vec2(5.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(9.0),
                    egui::Color32::WHITE,
                );
            }
        }
    }

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= start && playhead_seconds <= end {
        let x = timeline_left + ((playhead_seconds - start) * px_per_second) as f32;
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 1.0),
                egui::pos2(x, rect.bottom()),
            ],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(245, 245, 245)),
        );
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
                let ratio = position.map_or(0.5, |position| {
                    ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0)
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
                ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                ctx.request_repaint();
            } else if tracks_scrollable {
                if scroll.x.abs() > f32::EPSILON {
                    workspace.timeline_start_seconds = (start - scroll.x as f64 / px_per_second)
                        .clamp(0.0, (duration_seconds - span).max(0.0));
                    ctx.input_mut(|input| input.smooth_scroll_delta.x = 0.0);
                    ctx.request_repaint();
                }
            } else {
                let delta = if scroll.x.abs() > scroll.y.abs() {
                    scroll.x
                } else {
                    scroll.y
                };
                workspace.timeline_start_seconds = (start - delta as f64 / px_per_second)
                    .clamp(0.0, (duration_seconds - span).max(0.0));
                ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                ctx.request_repaint();
            }
        }
    }
}

fn paint_track_controls(painter: &egui::Painter, left: f32, top: f32, row_height: f32) {
    let y = top + row_height * 0.5;
    let color = egui::Color32::from_rgb(154, 154, 154);
    let stroke = egui::Stroke::new(1.1, color);
    for (index, width) in [13.0, 10.0, 7.0].into_iter().enumerate() {
        let y_offset = index as f32 * 4.0 - 4.0;
        painter.line_segment(
            [
                egui::pos2(left + 7.0, y + y_offset),
                egui::pos2(left + 7.0 + width, y + y_offset),
            ],
            stroke,
        );
    }
    let lock_x = left + 34.0;
    painter.rect_stroke(
        egui::Rect::from_min_max(
            egui::pos2(lock_x - 4.0, y - 1.0),
            egui::pos2(lock_x + 4.0, y + 5.0),
        ),
        egui::CornerRadius::same(1),
        stroke,
        egui::StrokeKind::Inside,
    );
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(lock_x - 2.5, y - 1.0),
            egui::pos2(lock_x - 2.5, y - 4.0),
            egui::pos2(lock_x, y - 6.0),
            egui::pos2(lock_x + 2.5, y - 4.0),
            egui::pos2(lock_x + 2.5, y - 1.0),
        ],
        stroke,
    ));
    let eye_x = left + 53.0;
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(eye_x - 6.0, y),
            egui::pos2(eye_x - 3.0, y - 3.0),
            egui::pos2(eye_x, y - 4.0),
            egui::pos2(eye_x + 3.0, y - 3.0),
            egui::pos2(eye_x + 6.0, y),
            egui::pos2(eye_x + 3.0, y + 3.0),
            egui::pos2(eye_x, y + 4.0),
            egui::pos2(eye_x - 3.0, y + 3.0),
            egui::pos2(eye_x - 6.0, y),
        ],
        stroke,
    ));
    painter.circle_stroke(egui::pos2(eye_x, y), 1.5, stroke);
    let speaker_x = left + 73.0;
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(speaker_x - 5.0, y - 2.0),
            egui::pos2(speaker_x - 2.0, y - 2.0),
            egui::pos2(speaker_x + 2.0, y - 5.0),
            egui::pos2(speaker_x + 2.0, y + 5.0),
            egui::pos2(speaker_x - 2.0, y + 2.0),
            egui::pos2(speaker_x - 5.0, y + 2.0),
        ],
        color,
        egui::Stroke::NONE,
    ));
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(speaker_x + 4.0, y - 3.0),
            egui::pos2(speaker_x + 6.0, y),
            egui::pos2(speaker_x + 4.0, y + 3.0),
        ],
        stroke,
    ));
    for offset in [-3.0, 0.0, 3.0] {
        painter.circle_filled(egui::pos2(left + 92.0, y + offset), 1.0, color);
    }
}

struct TimelineClip {
    id: String,
    label: String,
    kind_label: &'static str,
    start_us: i64,
    duration_us: i64,
    row: usize,
    fill: egui::Color32,
    kind: TimelineClipKind,
    media: Option<TimelineClipMedia>,
}

#[derive(Clone, Copy)]
enum TimelineClipKind {
    Video,
    Image,
    Text,
    Audio,
}

#[derive(Clone)]
enum TimelineClipMedia {
    Video {
        asset_id: String,
        path: String,
        frame_index: u64,
    },
    Image {
        asset_id: String,
        path: String,
    },
    Audio {
        asset_id: String,
        waveform_path: Option<String>,
    },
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
