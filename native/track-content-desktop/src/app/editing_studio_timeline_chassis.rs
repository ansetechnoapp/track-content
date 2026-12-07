//! Châssis unique partagé par toutes les timelines du Studio de montage (Option A).
//!
//! Fournit la coque invariante — barre d'onglets Chronologie, barre d'outils
//! à trois zones (gauche fixe / îlot contextuel métier / droite fixe), règle
//! `MM:SS.mmm`, largeur d'en-tête gauche unifiée et tête de lecture — tout en
//! laissant chaque vue filtrer et spécialiser le contenu de ses pistes.

use std::path::PathBuf;

use super::app_state::EditingStudioUiState;
use super::editing_studio_composition_ui::chronology_tabs;
use super::editing_studio_render_ui::format_timestamp;
use super::editing_studio_rush_ui::{
    MIN_TIMELINE_ZOOM, TimelineIcon, fit_timeline, new_chronology_button, timeline_icon_button,
    timeline_toggle_icon_button, zoom_at_playhead,
};
use super::editing_studio_theme::*;
use super::egui;
use crate::editing_studio::Workspace as StudioWorkspace;

pub(super) struct UnifiedToolbarConfig<'a> {
    pub id_prefix: &'a str,
    pub show_add_chronology: bool,
    pub pointer_active: bool,
    pub pointer_tooltip: &'a str,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_split: bool,
    pub split_tooltip: &'a str,
    pub can_delete_side: bool,
    pub delete_left_tooltip: &'a str,
    pub delete_right_tooltip: &'a str,
    pub can_delete: bool,
    pub delete_tooltip: &'a str,
    pub can_add_marker: bool,
    pub can_ripple_delete: bool,
    pub snap_enabled: bool,
    pub snap_tooltip: &'a str,
    pub main_track_magnet_available: bool,
    pub main_track_magnet_enabled: bool,
    pub main_track_magnet_tooltip: &'a str,
    pub link_enabled: bool,
    pub link_active: bool,
    pub link_tooltip: &'a str,
    pub mic_enabled: bool,
    pub mic_capturing: bool,
    pub mic_tooltip: &'a str,
    pub zoom_enabled: bool,
    pub zoom_value: f32,
    pub zoom_min: f32,
    pub zoom_max: f32,
    pub can_fit: bool,
    pub fit_tooltip: &'a str,
    pub zoom_tooltip: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum UnifiedToolbarEvent {
    Pointer,
    Undo,
    Redo,
    Split,
    DeleteLeft,
    DeleteRight,
    Delete,
    AddMarker,
    RippleDelete,
    ToggleSnap,
    ToggleMainTrackMagnet,
    ToggleLink,
    ToggleMic,
    ZoomOut,
    ZoomIn,
    ZoomSet(f32),
    Fit,
}

/// Peint la coque externe de la timeline (fond, liseré haut et barre d'onglets
/// Chronologie optionnelle) et retourne le rectangle utile intérieur.
pub(super) fn draw_panel_shell(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    panel_rect: egui::Rect,
    compact: bool,
    show_chronology_tabs: bool,
) -> egui::Rect {
    let panel_painter = ui.painter_at(panel_rect);
    panel_painter.rect_filled(panel_rect, egui::CornerRadius::ZERO, PANEL());
    panel_painter.line_segment(
        [panel_rect.left_top(), panel_rect.right_top()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let margin = if compact { 4.0 } else { 5.0 };
    let mut content_top = panel_rect.top() + margin;
    let has_chronology_tabs =
        show_chronology_tabs && workspace.composition.compositions.len() >= 2;
    if has_chronology_tabs {
        let tabs_top = panel_rect.top() + 4.0;
        panel_painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(panel_rect.left(), panel_rect.top() + 1.0),
                egui::pos2(panel_rect.right(), tabs_top),
            ),
            egui::CornerRadius::ZERO,
            STRIP(),
        );
        let tabs_area = egui::Rect::from_min_max(
            egui::pos2(panel_rect.left(), tabs_top),
            egui::pos2(panel_rect.right(), panel_rect.bottom()),
        );
        let mut tabs_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("studio-timeline-chronology-tabs")
                .max_rect(tabs_area)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        tabs_ui.spacing_mut().item_spacing.y = 0.0;
        tabs_ui.set_clip_rect(ui.clip_rect().intersect(tabs_area));
        let bar_rect = chronology_tabs::chronology_tabs_bar(&mut tabs_ui, ctx, workspace);
        chronology_tabs::chronology_rename_dialog(ctx, &mut workspace.composition);
        #[cfg(test)]
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new("studio-timeline-test-chronology-bar-rect"),
                bar_rect,
            );
            data.insert_temp(egui::Id::new("studio-timeline-test-panel-rect"), panel_rect);
        });
        content_top = bar_rect.bottom() + margin;
    }
    egui::Rect::from_min_max(
        egui::pos2(panel_rect.left() + margin, content_top),
        egui::pos2(
            (panel_rect.right() - margin).max(panel_rect.left() + margin),
            (panel_rect.bottom() - margin).max(content_top),
        ),
    )
}

/// Dessine la barre d'outils à trois zones : bloc gauche fixe, îlot contextuel
/// métier au centre, et bloc droit fixe (aimant, lier, micro, zoom, ajuster).
pub(super) fn draw_unified_toolbar<T: ?Sized>(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    extra: &mut T,
    config: &UnifiedToolbarConfig<'_>,
    contextual_island: impl FnOnce(&mut egui::Ui, &mut StudioWorkspace, &mut T),
    right_extra: impl FnOnce(&mut egui::Ui, &mut StudioWorkspace, &mut T),
) -> Vec<UnifiedToolbarEvent> {
    let mut events = Vec::new();
    let previous_spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 3.0;
    let mut wrap_right_to_second_row = false;
    let mut right_extra = Some(right_extra);
    ui.horizontal_wrapped(|ui| {
        if config.show_add_chronology {
            new_chronology_button(ui, workspace);
            ui.separator();
        }
        if timeline_toggle_icon_button(
            ui,
            &format!("{}-pointer", config.id_prefix),
            config.pointer_tooltip,
            TimelineIcon::Pointer,
            true,
            config.pointer_active,
            ACCENT(),
        ) {
            events.push(UnifiedToolbarEvent::Pointer);
        }
        ui.separator();
        if timeline_icon_button(
            ui,
            &format!("{}-undo", config.id_prefix),
            "Annuler (Ctrl+Z)",
            TimelineIcon::Undo,
            config.can_undo,
        ) {
            events.push(UnifiedToolbarEvent::Undo);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-redo", config.id_prefix),
            "Rétablir (Ctrl+Y)",
            TimelineIcon::Redo,
            config.can_redo,
        ) {
            events.push(UnifiedToolbarEvent::Redo);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-split", config.id_prefix),
            config.split_tooltip,
            TimelineIcon::Split,
            config.can_split,
        ) {
            events.push(UnifiedToolbarEvent::Split);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-delete-left", config.id_prefix),
            config.delete_left_tooltip,
            TimelineIcon::DeleteLeft,
            config.can_delete_side,
        ) {
            events.push(UnifiedToolbarEvent::DeleteLeft);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-delete-right", config.id_prefix),
            config.delete_right_tooltip,
            TimelineIcon::DeleteRight,
            config.can_delete_side,
        ) {
            events.push(UnifiedToolbarEvent::DeleteRight);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-delete", config.id_prefix),
            config.delete_tooltip,
            TimelineIcon::Delete,
            config.can_delete,
        ) {
            events.push(UnifiedToolbarEvent::Delete);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-add-marker", config.id_prefix),
            "Ajouter un marqueur au curseur de lecture",
            TimelineIcon::Marker,
            config.can_add_marker,
        ) {
            events.push(UnifiedToolbarEvent::AddMarker);
        }
        if timeline_icon_button(
            ui,
            &format!("{}-ripple-delete", config.id_prefix),
            "Supprimer et raccorder les clips suivants",
            TimelineIcon::Ripple,
            config.can_ripple_delete,
        ) {
            events.push(UnifiedToolbarEvent::RippleDelete);
        }

        // Îlot contextuel métier (Texte / Audio / Visuels)
        contextual_island(ui, workspace, extra);

        // Si la largeur restante sur la rangée courante ne suffit pas pour les contrôles droits fixes
        // (~314 pt : Aimant, Aimant principal, Lier, Micro, Zoom −/slider/+, Ajuster + marge),
        // on replie proprement le bloc droit sur une deuxième rangée : dans `horizontal_wrapped()`,
        // `ui.available_width()` reflète la largeur totale de ligne, d'où la mesure explicite
        // `max_rect().right() - cursor().left()`.
        let remaining_on_row = (ui.max_rect().right() - ui.cursor().left()).min(ui.available_width());
        if remaining_on_row < 340.0 {
            wrap_right_to_second_row = true;
        } else {
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
                |ui| {
                    if let Some(extra_fn) = right_extra.take() {
                        draw_toolbar_right_controls(
                            ui,
                            workspace,
                            extra,
                            config,
                            &mut events,
                            extra_fn,
                        );
                    }
                },
            );
        }
    });
    if wrap_right_to_second_row {
        ui.horizontal_wrapped(|ui| {
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
                |ui| {
                    if let Some(extra_fn) = right_extra.take() {
                        draw_toolbar_right_controls(
                            ui,
                            workspace,
                            extra,
                            config,
                            &mut events,
                            extra_fn,
                        );
                    }
                },
            );
        });
    }
    ui.spacing_mut().item_spacing.x = previous_spacing;
    events
}

fn draw_toolbar_right_controls<T: ?Sized>(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    extra: &mut T,
    config: &UnifiedToolbarConfig<'_>,
    events: &mut Vec<UnifiedToolbarEvent>,
    right_extra: impl FnOnce(&mut egui::Ui, &mut StudioWorkspace, &mut T),
) {
    right_extra(ui, workspace, extra);
    if timeline_icon_button(
        ui,
        &format!("{}-fit", config.id_prefix),
        config.fit_tooltip,
        TimelineIcon::Fit,
        config.can_fit,
    ) {
        events.push(UnifiedToolbarEvent::Fit);
    }
    if timeline_icon_button(
        ui,
        &format!("{}-zoom-in", config.id_prefix),
        "Augmenter le zoom",
        TimelineIcon::ZoomIn,
        config.zoom_enabled && config.zoom_value < config.zoom_max,
    ) {
        events.push(UnifiedToolbarEvent::ZoomIn);
    }
    let mut slider_val = config
        .zoom_value
        .clamp(config.zoom_min, config.zoom_max.max(config.zoom_min));
    ui.spacing_mut().slider_width = 86.0;
    if ui
        .add_enabled(
            config.zoom_enabled && config.zoom_max > config.zoom_min,
            egui::Slider::new(
                &mut slider_val,
                config.zoom_min..=config.zoom_max.max(config.zoom_min),
            )
            .logarithmic(true)
            .show_value(false),
        )
        .on_hover_text(&config.zoom_tooltip)
        .changed()
    {
        events.push(UnifiedToolbarEvent::ZoomSet(slider_val));
    }
    if timeline_icon_button(
        ui,
        &format!("{}-zoom-out", config.id_prefix),
        "Réduire le zoom",
        TimelineIcon::ZoomOut,
        config.zoom_enabled && config.zoom_value > config.zoom_min,
    ) {
        events.push(UnifiedToolbarEvent::ZoomOut);
    }
    ui.separator();
    if timeline_toggle_icon_button(
        ui,
        &format!("{}-link", config.id_prefix),
        config.link_tooltip,
        TimelineIcon::Link,
        config.link_enabled,
        config.link_active,
        ACCENT(),
    ) {
        events.push(UnifiedToolbarEvent::ToggleLink);
    }
    if timeline_toggle_icon_button(
        ui,
        &format!("{}-snap", config.id_prefix),
        config.snap_tooltip,
        TimelineIcon::AutoSnap,
        true,
        config.snap_enabled,
        ACCENT(),
    ) {
        events.push(UnifiedToolbarEvent::ToggleSnap);
    }
    if timeline_toggle_icon_button(
        ui,
        &format!("{}-main-track-magnet", config.id_prefix),
        config.main_track_magnet_tooltip,
        TimelineIcon::MainTrackMagnet,
        config.main_track_magnet_available,
        config.main_track_magnet_enabled,
        ACCENT(),
    ) {
        events.push(UnifiedToolbarEvent::ToggleMainTrackMagnet);
    }
    if timeline_toggle_icon_button(
        ui,
        &format!("{}-microphone", config.id_prefix),
        config.mic_tooltip,
        TimelineIcon::Microphone,
        config.mic_enabled,
        config.mic_capturing,
        egui::Color32::from_rgb(218, 73, 72),
    ) {
        events.push(UnifiedToolbarEvent::ToggleMic);
    }
    ui.separator();
}

/// Helper prêt à l'emploi pour les vues opérant sur `workspace.composition`
/// (socle complet, Texte et Audio) : barre commune + îlot contextuel optionnel.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_composition_toolbar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    duration: f64,
    ffmpeg_executable: Result<PathBuf, String>,
    id_prefix: &str,
    contextual_island: impl FnOnce(&mut egui::Ui, &mut StudioWorkspace, &mut EditingStudioUiState),
    right_extra: impl FnOnce(&mut egui::Ui, &mut StudioWorkspace, &mut EditingStudioUiState),
) {
    let can_zoom = workspace.composition.active.is_some();
    let can_delete = workspace.composition.can_delete_selected();
    let link_pending = workspace.composition.link_pending();
    let selected_on_main_track = workspace.composition.selected_clip_is_on_main_track();
    let selected_track_locked = workspace.composition.selected_clip_track_is_locked();
    let main_track_ripple =
        workspace.composition.main_track_magnet_enabled() && selected_on_main_track;
    let delete_tooltip = if main_track_ripple {
        "Supprimer · l’aimant raccorde uniquement la piste principale"
    } else if selected_track_locked {
        "Supprimer le clip sélectionné, même si sa piste est verrouillée"
    } else {
        "Supprimer en laissant un espace"
    };
    let max_zoom = workspace
        .composition
        .active
        .as_ref()
        .map_or(1.0, |composition| {
            let fps = composition.fps_num as f64 / composition.fps_den.max(1) as f64;
            let min_span = (8.0 / fps.max(1.0)).max(0.1).min(duration);
            (duration / min_span).max(1.0) as f32
        });
    let broll_active = editor_ui.broll_assembly.active;
    let pointer_tooltip = if link_pending {
        "Revenir à Sélection et annuler la liaison en attente"
    } else if broll_active {
        "Revenir à Sélection et fermer le mode B-roll (Échap)"
    } else {
        "Outil Sélection actif"
    };
    let linked_selection = workspace.composition.selected_clip_is_linked();
    let link_tooltip = if link_pending {
        "Annuler la sélection du second clip"
    } else if linked_selection {
        "Délier le clip sélectionné"
    } else {
        "Sélectionner un clip puis choisir un second clip à lier"
    };
    let snap_enabled = workspace.composition.snap_enabled();
    let recording = workspace.composition.recording_active();
    let microphone_enabled = workspace.composition.can_toggle_voiceover_recording()
        && (recording || ffmpeg_executable.as_ref().is_ok());
    let microphone_tooltip = if recording {
        "Arrêter l’enregistrement et ajouter la voix off au curseur de départ"
    } else {
        "Enregistrer une voix off depuis le curseur de lecture"
    };

    let config = UnifiedToolbarConfig {
        id_prefix,
        show_add_chronology: true,
        pointer_active: !link_pending && !broll_active,
        pointer_tooltip,
        can_undo: workspace.composition.can_undo(),
        can_redo: workspace.composition.can_redo(),
        can_split: workspace.composition.can_split_selected(),
        split_tooltip: "Couper au curseur (Ctrl+B)",
        can_delete_side: workspace.composition.can_delete_selected_side(),
        delete_left_tooltip: if main_track_ripple {
            "Supprimer à gauche du curseur · l’aimant du montage principal raccorde sa piste"
        } else {
            "Supprimer à gauche du curseur sans déplacer les autres clips"
        },
        delete_right_tooltip: if main_track_ripple {
            "Supprimer à droite du curseur · l’aimant du montage principal raccorde sa piste"
        } else {
            "Supprimer à droite du curseur sans déplacer les autres clips"
        },
        can_delete,
        delete_tooltip,
        can_add_marker: workspace.composition.can_add_timeline_marker(),
        can_ripple_delete: can_delete,
        snap_enabled,
        snap_tooltip: if snap_enabled {
            "Auto Snapping activé · alignement aux bords des clips et au curseur"
        } else {
            "Activer Auto Snapping · alignement aux bords des clips et au curseur"
        },
        main_track_magnet_available: workspace.composition.active.is_some(),
        main_track_magnet_enabled: workspace.composition.main_track_magnet_enabled(),
        main_track_magnet_tooltip: if workspace.composition.main_track_magnet_enabled() {
            "Aimant du montage principal activé · raccorde cette piste si elle est déverrouillée"
        } else {
            "Activer l’aimant du montage principal · les suppressions raccorderont cette piste"
        },
        link_enabled: workspace.composition.can_toggle_link_selected(),
        link_active: link_pending || linked_selection,
        link_tooltip,
        mic_enabled: microphone_enabled,
        mic_capturing: workspace.composition.recording_is_capturing(),
        mic_tooltip: microphone_tooltip,
        zoom_enabled: can_zoom,
        zoom_value: workspace.timeline_zoom,
        zoom_min: MIN_TIMELINE_ZOOM,
        zoom_max: max_zoom,
        can_fit: can_zoom
            && (workspace.timeline_zoom != 1.0 || workspace.timeline_start_seconds > 0.0),
        fit_tooltip: "Ajuster toute la durée à l’écran",
        zoom_tooltip: format!("Zoom timeline · {:.1}×", workspace.timeline_zoom),
    };

    let events = draw_unified_toolbar(
        ui,
        workspace,
        editor_ui,
        &config,
        contextual_island,
        right_extra,
    );
    for event in events {
        match event {
            UnifiedToolbarEvent::Pointer => {
                workspace.composition.cancel_pending_link();
                if editor_ui.broll_assembly.active {
                    editor_ui.broll_assembly.reset();
                }
            }
            UnifiedToolbarEvent::Undo => {
                workspace.composition.undo();
                ctx.request_repaint();
            }
            UnifiedToolbarEvent::Redo => {
                workspace.composition.redo();
                ctx.request_repaint();
            }
            UnifiedToolbarEvent::Split => {
                workspace.composition.split_selected();
            }
            UnifiedToolbarEvent::DeleteLeft => {
                workspace.composition.delete_left_of_playhead();
            }
            UnifiedToolbarEvent::DeleteRight => {
                workspace.composition.delete_right_of_playhead();
            }
            UnifiedToolbarEvent::Delete => {
                workspace.composition.remove_selected();
            }
            UnifiedToolbarEvent::AddMarker => {
                workspace.composition.add_timeline_marker();
            }
            UnifiedToolbarEvent::RippleDelete => {
                workspace.composition.remove_selected_with_ripple(true);
            }
            UnifiedToolbarEvent::ToggleSnap => {
                let enabled = workspace.composition.toggle_snap();
                workspace.composition.notice = Some(if enabled {
                    "Auto Snapping activé.".into()
                } else {
                    "Auto Snapping désactivé.".into()
                });
            }
            UnifiedToolbarEvent::ToggleMainTrackMagnet => {
                let enabled = workspace.composition.toggle_main_track_magnet();
                workspace.composition.notice = Some(if enabled {
                    "Aimant du montage principal activé.".into()
                } else {
                    "Aimant du montage principal désactivé.".into()
                });
            }
            UnifiedToolbarEvent::ToggleLink => {
                workspace.composition.toggle_link_selected();
            }
            UnifiedToolbarEvent::ToggleMic => {
                workspace
                    .composition
                    .toggle_voiceover_recording(ffmpeg_executable.clone(), ui.ctx());
            }
            UnifiedToolbarEvent::ZoomOut => {
                zoom_at_playhead(workspace, 1.0 / 1.4, duration);
            }
            UnifiedToolbarEvent::ZoomIn => {
                zoom_at_playhead(workspace, 1.4, duration);
            }
            UnifiedToolbarEvent::ZoomSet(zoom_value) => {
                zoom_at_playhead(
                    workspace,
                    zoom_value / workspace.timeline_zoom.max(MIN_TIMELINE_ZOOM),
                    duration,
                );
            }
            UnifiedToolbarEvent::Fit => {
                fit_timeline(workspace);
            }
        }
    }
}

/// Calcule le pas majeur unifié de la règle (`~76 pt` minimum entre deux libellés).
pub(super) fn unified_major_step(span_seconds: f64, viewport_width: f32, fps: f64) -> f64 {
    let desired_step = span_seconds * 76.0 / viewport_width.max(1.0) as f64;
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
        14400.0,
        28800.0,
        57600.0,
    ]
    .into_iter()
    .filter(|step| *step >= desired_step)
    .min_by(f64::total_cmp)
    .unwrap_or_else(|| {
        let magnitude = 10.0_f64.powf(desired_step.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|factor| factor * magnitude)
            .find(|step| *step >= desired_step)
            .unwrap_or(desired_step)
    })
}

/// Peint les graduations `MM:SS.mmm` et la grille verticale continue pour
/// une règle alignée sur `origin_x` à l'échelle `pixels_per_second`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_unified_ruler_ticks(
    ui: &egui::Ui,
    ctx: &egui::Context,
    ruler_rect: egui::Rect,
    grid_bottom: Option<f32>,
    origin_x: f32,
    pixels_per_second: f64,
    visible_start_sec: f64,
    visible_end_sec: f64,
    fps: f64,
) {
    let painter = ui.painter_at(ruler_rect);
    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, CANVAS());
    painter.line_segment(
        [ruler_rect.left_bottom(), ruler_rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
    );
    let effective_span = (ruler_rect.width() as f64 / pixels_per_second.max(0.01))
        .max(visible_end_sec - visible_start_sec.max(0.0))
        .max(0.1);
    let major_step = unified_major_step(effective_span, ruler_rect.width(), fps);
    let first_tick = (visible_start_sec.max(0.0) / major_step).floor() as i64;
    let tick_end = visible_end_sec.max(visible_start_sec.max(0.0) + effective_span);
    let tick_count = ((tick_end - visible_start_sec.max(0.0)) / major_step)
        .ceil()
        .max(1.0) as i64;
    let grid_painter = grid_bottom.map(|bottom| {
        ui.painter_at(egui::Rect::from_min_max(
            egui::pos2(ruler_rect.left(), ruler_rect.bottom()),
            egui::pos2(ruler_rect.right(), bottom),
        ))
    });
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < 0.0 {
            continue;
        }
        let x = origin_x + (time * pixels_per_second) as f32;
        if x < ruler_rect.left() - 2.0 || x > ruler_rect.right() + 2.0 {
            continue;
        }
        painter.line_segment(
            [
                egui::pos2(x, ruler_rect.top()),
                egui::pos2(x, (ruler_rect.top() + 8.0).min(ruler_rect.bottom())),
            ],
            egui::Stroke::new(1.0, TEXT_DISABLED()),
        );
        if let (Some(gp), Some(bottom)) = (&grid_painter, grid_bottom) {
            gp.line_segment(
                [
                    egui::pos2(x, ruler_rect.bottom()),
                    egui::pos2(x, bottom),
                ],
                egui::Stroke::new(
                    0.5,
                    egui::Color32::from_rgba_unmultiplied(GRID().r(), GRID().g(), GRID().b(), 72),
                ),
            );
        }
        painter.text(
            egui::pos2(x + 4.0, ruler_rect.top() + 4.0),
            egui::Align2::LEFT_TOP,
            format_timestamp(time),
            mono_font(ctx, TEXT_MONO),
            TEXT_MUTED(),
        );
    }
}

/// Peint la poignée unifiée et le trait vertical de tête de lecture.
pub(super) fn paint_unified_playhead(
    painter: &egui::Painter,
    ruler_rect: egui::Rect,
    bottom_y: f32,
    x: f32,
) {
    if x < ruler_rect.left() - 8.0 || x > ruler_rect.right() + 8.0 {
        return;
    }
    let handle_top = ruler_rect.top() + 2.0;
    let handle_mid = ruler_rect.top() + 10.0;
    let handle_tip = ruler_rect.top() + 16.0;
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(x - 5.0, handle_top),
            egui::pos2(x + 5.0, handle_top),
            egui::pos2(x + 5.0, handle_mid),
            egui::pos2(x, handle_tip),
            egui::pos2(x - 5.0, handle_mid),
        ],
        PLAYHEAD_HANDLE(),
        egui::Stroke::NONE,
    ));
    painter.line_segment(
        [egui::pos2(x, handle_tip), egui::pos2(x, bottom_y)],
        egui::Stroke::new(1.2, PLAYHEAD_HANDLE()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::Composition;

    fn collect_text_rects(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        let mut out = Vec::new();
        fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(t) => {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    out.push((t.galley.text().to_owned(), rect));
                }
                egui::epaint::Shape::Vec(items) => {
                    for item in items {
                        walk(item, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn unified_header_width_switches_between_wide_and_compact() {
        assert_eq!(unified_header_width(1920.0), UNIFIED_HEADER_WIDTH_WIDE);
        assert_eq!(unified_header_width(1280.0), UNIFIED_HEADER_WIDTH_WIDE);
        assert_eq!(unified_header_width(1180.0), UNIFIED_HEADER_WIDTH_WIDE);
        assert_eq!(unified_header_width(1179.0), UNIFIED_HEADER_WIDTH_COMPACT);
        assert_eq!(unified_header_width(980.0), UNIFIED_HEADER_WIDTH_COMPACT);
    }

    #[test]
    fn unified_panel_shell_draws_chronology_tabs_above_content() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let comp_a = Composition::blank("project-a", "Chronologie 01");
        let comp_b = Composition::blank("project-a", "Chronologie 02");
        workspace.composition.active = Some(comp_a.clone());
        workspace.composition.compositions = vec![comp_a, comp_b];

        let panel_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 260.0));
        let mut inner_rect = egui::Rect::NOTHING;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(panel_rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        inner_rect = draw_panel_shell(ui, ctx, &mut workspace, panel_rect, false, true);
                    });
            },
        );
        let texts = collect_text_rects(&output);
        let tab_1 = texts
            .iter()
            .find(|(t, _)| t.contains("Chronologie 01"))
            .map(|(_, r)| *r)
            .expect("Chronologie 01 tab should render");
        let tab_2 = texts
            .iter()
            .find(|(t, _)| t.contains("Chronologie 02"))
            .map(|(_, r)| *r)
            .expect("Chronologie 02 tab should render");
        assert!(tab_1.right() < tab_2.left());
        assert!(inner_rect.top() > tab_1.bottom());
    }

    #[test]
    fn unified_toolbar_places_contextual_island_without_overlapping_right_controls() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let comp = Composition::blank("project-a", "Chronologie 01");
        workspace.composition.active = Some(comp);

        let bar_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 40.0));
        let config = UnifiedToolbarConfig {
            id_prefix: "test-toolbar",
            show_add_chronology: true,
            pointer_active: true,
            pointer_tooltip: "Sélection",
            can_undo: false,
            can_redo: false,
            can_split: false,
            split_tooltip: "Couper",
            can_delete_side: false,
            delete_left_tooltip: "Gauche",
            delete_right_tooltip: "Droite",
            can_delete: false,
            delete_tooltip: "Supprimer",
            can_add_marker: true,
            can_ripple_delete: false,
            snap_enabled: true,
            snap_tooltip: "Aimant",
            main_track_magnet_available: true,
            main_track_magnet_enabled: false,
            main_track_magnet_tooltip: "Montage principal",
            link_enabled: false,
            link_active: false,
            link_tooltip: "Lier",
            mic_enabled: false,
            mic_capturing: false,
            mic_tooltip: "Micro",
            zoom_enabled: true,
            zoom_value: 1.0,
            zoom_min: 0.1,
            zoom_max: 64.0,
            can_fit: true,
            fit_tooltip: "Ajuster",
            zoom_tooltip: "Zoom".into(),
        };

        let mut island_rect = egui::Rect::NOTHING;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(bar_rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let _ = draw_unified_toolbar(
                            ui,
                            &mut workspace,
                            &mut (),
                            &config,
                            |ui, _, _| {
                                ui.separator();
                                island_rect = ui.button("+ Passage").rect;
                            },
                            |_, _, _| {},
                        );
                    });
            },
        );

        let texts = collect_text_rects(&output);
        let plus_passage = texts
            .iter()
            .find(|(t, _)| t == "+ Passage")
            .map(|(_, r)| *r)
            .expect("+ Passage contextual island should render");
        assert!(plus_passage.left() > 240.0);
        assert!(plus_passage.right() < 900.0);
        assert!(island_rect.is_positive());
    }

    #[test]
    fn unified_toolbar_wraps_right_controls_to_second_row_when_compact() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        workspace.composition.active = Some(Composition::blank("project-a", "Chronologie 01"));

        let bar_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 96.0));
        let config = UnifiedToolbarConfig {
            id_prefix: "test-toolbar-compact",
            show_add_chronology: true,
            pointer_active: true,
            pointer_tooltip: "Sélection",
            can_undo: false,
            can_redo: false,
            can_split: false,
            split_tooltip: "Couper",
            can_delete_side: false,
            delete_left_tooltip: "Gauche",
            delete_right_tooltip: "Droite",
            can_delete: false,
            delete_tooltip: "Supprimer",
            can_add_marker: true,
            can_ripple_delete: false,
            snap_enabled: true,
            snap_tooltip: "Aimant",
            main_track_magnet_available: true,
            main_track_magnet_enabled: false,
            main_track_magnet_tooltip: "Montage principal",
            link_enabled: false,
            link_active: false,
            link_tooltip: "Lier",
            mic_enabled: false,
            mic_capturing: false,
            mic_tooltip: "Micro",
            zoom_enabled: true,
            zoom_value: 1.0,
            zoom_min: 0.1,
            zoom_max: 64.0,
            can_fit: true,
            fit_tooltip: "Ajuster",
            zoom_tooltip: "Zoom".into(),
        };

        let mut island_rect = egui::Rect::NOTHING;
        let mut used_height = 0.0_f32;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(bar_rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let resp = ui.vertical(|ui| {
                            let _ = draw_unified_toolbar(
                                ui,
                                &mut workspace,
                                &mut (),
                                &config,
                                |ui, _, _| {
                                    ui.separator();
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(380.0, 22.0),
                                        egui::Sense::hover(),
                                    );
                                    island_rect = rect;
                                },
                                |_, _, _| {},
                            );
                        });
                        used_height = resp.response.rect.height();
                    });
            },
        );

        assert!(island_rect.is_positive());
        assert!(
            used_height > 44.0,
            "right controls should wrap onto a second row when remaining space < 340 pt (height={used_height})"
        );
    }
}
