use super::super::editing_studio_composition_ui::{timeline_track_layout, track_controls};
use super::super::editing_studio_theme::{
    CANVAS, ERROR, GRID, HOVER, PANEL, ROW_SELECTED, RULER_HEIGHT as THEME_RULER_HEIGHT, SEPARATOR,
    TEXT, TEXT_DISABLED, TEXT_ICON, TEXT_MUTED, track_hidden_row_tint,
};
use super::egui;
use super::ScriptVisualsUiState;
use crate::editing_studio::{
    AudioClipKind, CompositionTrack, ScriptVisualDocument, TimelineEdit,
    Workspace as StudioWorkspace,
};

pub(super) const RULER_HEIGHT: f32 = THEME_RULER_HEIGHT;
pub(super) const UNIFIED_TRACK_HEIGHT: f32 = 38.0;
pub(super) const COLLAPSED_PREP_HEIGHT: f32 = UNIFIED_TRACK_HEIGHT;
pub(super) const ROW_SCRIPT_HEIGHT: f32 = UNIFIED_TRACK_HEIGHT;
pub(super) const ROW_WAVEFORM_HEIGHT: f32 = UNIFIED_TRACK_HEIGHT;
pub(super) const ROW_VISUALS_HEIGHT: f32 = UNIFIED_TRACK_HEIGHT;
pub(super) const ROW_COMPOSITION_HEIGHT: f32 = 56.0;
pub(super) const MONTAGE_BANNER_HEIGHT: f32 = 0.0;
pub(super) const MONTAGE_TRACK_HEIGHT: f32 = UNIFIED_TRACK_HEIGHT;

const MIN_SCRIPT_HEIGHT: f32 = 26.0;
const MIN_WAVEFORM_HEIGHT: f32 = 22.0;
const MIN_VISUALS_HEIGHT: f32 = 36.0;
const MIN_COMPOSITION_HEIGHT: f32 = UNIFIED_TRACK_HEIGHT;

pub(super) fn is_preparation_expanded(
    state: &ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) -> bool {
    state.preparation_drawer_override.unwrap_or_else(|| {
        !document.passages.is_empty()
            || !document.placements.is_empty()
            || document.voice_reference.is_some()
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScriptVisualsRowHeights {
    pub(super) expanded: bool,
    pub(super) collapsed_banner: f32,
    pub(super) script: f32,
    pub(super) waveform: f32,
    pub(super) visuals: f32,
    pub(super) composition: f32,
}

impl ScriptVisualsRowHeights {
    pub(super) fn natural() -> Self {
        Self {
            expanded: true,
            collapsed_banner: 0.0,
            script: ROW_SCRIPT_HEIGHT,
            waveform: ROW_WAVEFORM_HEIGHT,
            visuals: ROW_VISUALS_HEIGHT,
            composition: ROW_COMPOSITION_HEIGHT,
        }
    }

    #[cfg(test)]
    pub(super) fn top_total(self) -> f32 {
        if self.expanded {
            self.script + self.waveform + self.visuals
        } else {
            self.collapsed_banner
        }
    }

    #[cfg(test)]
    pub(super) fn total(self) -> f32 {
        self.top_total() + self.composition
    }

    /// Adapte proportionnellement les pistes de préparation et réserve l'espace
    /// des pistes réelles du montage actif.
    #[cfg(test)]
    pub(super) fn fit(available_rows_height: f32) -> Self {
        Self::fit_with_expanded(available_rows_height, true)
    }

    pub(super) fn fit_with_expanded(available_rows_height: f32, expanded: bool) -> Self {
        let min_montage_area = MONTAGE_BANNER_HEIGHT + MIN_COMPOSITION_HEIGHT;
        if !expanded {
            let available = available_rows_height.max(COLLAPSED_PREP_HEIGHT + min_montage_area);
            let composition = (available - COLLAPSED_PREP_HEIGHT).max(min_montage_area);
            return Self {
                expanded: false,
                collapsed_banner: COLLAPSED_PREP_HEIGHT,
                script: 0.0,
                waveform: 0.0,
                visuals: 0.0,
                composition,
            };
        }
        let natural = Self::natural();
        let top_natural = natural.script + natural.waveform + natural.visuals;
        let top_min = MIN_SCRIPT_HEIGHT + MIN_WAVEFORM_HEIGHT + MIN_VISUALS_HEIGHT;
        let available = available_rows_height.max(top_min + min_montage_area);
        let top_budget = (available - min_montage_area).max(top_min);
        let (script, waveform, visuals) = if top_budget >= top_natural {
            (ROW_SCRIPT_HEIGHT, ROW_WAVEFORM_HEIGHT, ROW_VISUALS_HEIGHT)
        } else {
            let ratio = (top_budget - top_min) / (top_natural - top_min).max(1.0);
            let script =
                (MIN_SCRIPT_HEIGHT + (ROW_SCRIPT_HEIGHT - MIN_SCRIPT_HEIGHT) * ratio).floor();
            let waveform =
                (MIN_WAVEFORM_HEIGHT + (ROW_WAVEFORM_HEIGHT - MIN_WAVEFORM_HEIGHT) * ratio).floor();
            let visuals = (top_budget - script - waveform).max(MIN_VISUALS_HEIGHT);
            (script, waveform, visuals)
        };
        let composition = (available - script - waveform - visuals).max(min_montage_area);
        Self {
            expanded: true,
            collapsed_banner: 0.0,
            script,
            waveform,
            visuals,
            composition,
        }
    }
}

/// Retourne la piste de la composition qui porte l'audio de référence (Voix off
/// prioritaire, sinon première piste audio).
pub(super) fn voice_backing_track(workspace: &StudioWorkspace) -> Option<CompositionTrack> {
    let composition = workspace.composition.active.as_ref()?;
    let target_track_id = composition
        .audio_clips
        .iter()
        .filter(|clip| !composition.clip_is_disabled(&clip.clip_id))
        .find(|clip| clip.kind == AudioClipKind::Voiceover)
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| !composition.clip_is_disabled(&clip.clip_id))
        })
        .map(|clip| clip.track_id.as_str())?;
    composition
        .tracks
        .iter()
        .find(|track| track.track_id == target_track_id)
        .cloned()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_track_headers(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    available_rows_height: f32,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, CANVAS());
    painter.line_segment(
        [rect.right_top(), rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    // Coin supérieur gauche aligné avec la règle unifiée.
    let ruler_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), RULER_HEIGHT));
    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, CANVAS());
    painter.line_segment(
        [ruler_rect.left_bottom(), ruler_rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
    );

    let rows_area_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), ruler_rect.bottom()),
        egui::vec2(rect.width(), available_rows_height.max(1.0)),
    );
    let mut rows_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("script-visuals-unified-headers-container")
            .max_rect(rows_area_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    rows_ui.set_clip_rect(ui.clip_rect().intersect(rows_area_rect));

    let tracks_snapshot = workspace
        .composition
        .active
        .as_ref()
        .map(timeline_track_layout)
        .unwrap_or_default();
    let selected_track_id = workspace.composition.selected_track_id.clone();

    egui::ScrollArea::vertical()
        .id_salt("script-visuals-unified-track-headers")
        .max_height(available_rows_height.max(1.0))
        .vertical_scroll_offset(state.timeline_vertical_scroll)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false])
        .show(&mut rows_ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.set_min_width(rect.width());

            if !row_heights.expanded {
                draw_collapsed_header_row(ui, rect.width(), row_heights.collapsed_banner, state, document);
            } else {
                draw_script_header_row(ui, ctx, rect.width(), row_heights.script, state, document);
                draw_waveform_header_row(
                    ui,
                    ctx,
                    rect.width(),
                    row_heights.waveform,
                    state,
                    document,
                    workspace,
                );
                draw_research_header_row(
                    ui,
                    ctx,
                    rect.width(),
                    row_heights.visuals,
                    state,
                    document,
                    workspace,
                );
            }

            if workspace.composition.active.is_none() {
                let (row_rect, _) = ui.allocate_exact_size(
                    egui::vec2(rect.width(), MONTAGE_TRACK_HEIGHT),
                    egui::Sense::hover(),
                );
                let row_painter = ui.painter_at(row_rect);
                row_painter.rect_filled(row_rect, egui::CornerRadius::ZERO, CANVAS());
                row_painter.line_segment(
                    [row_rect.left_bottom(), row_rect.right_bottom()],
                    egui::Stroke::new(1.0, GRID()),
                );
                row_painter.line_segment(
                    [row_rect.right_top(), row_rect.right_bottom()],
                    egui::Stroke::new(1.0, SEPARATOR()),
                );
                row_painter.text(
                    egui::pos2(row_rect.left() + 12.0, row_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Aucune chronologie active",
                    egui::FontId::proportional(10.0),
                    TEXT_MUTED(),
                );
                return;
            }

            for track in &tracks_snapshot {
                let (row_rect, _) = ui.allocate_exact_size(
                    egui::vec2(rect.width(), MONTAGE_TRACK_HEIGHT),
                    egui::Sense::hover(),
                );
                let is_selected = selected_track_id.as_deref() == Some(track.track_id.as_str());
                let row_visible = workspace
                    .composition
                    .active
                    .as_ref()
                    .map_or(track.visible, |comp| {
                        comp.timeline_row_effective_visible(&track.track_id)
                    });
                let row_painter = ui.painter_at(row_rect);
                row_painter.rect_filled(
                    row_rect,
                    egui::CornerRadius::ZERO,
                    if is_selected { ROW_SELECTED() } else { CANVAS() },
                );
                if !row_visible {
                    row_painter.rect_filled(
                        row_rect,
                        egui::CornerRadius::ZERO,
                        track_hidden_row_tint(),
                    );
                }
                row_painter.line_segment(
                    [row_rect.left_bottom(), row_rect.right_bottom()],
                    egui::Stroke::new(1.0, GRID()),
                );
                row_painter.line_segment(
                    [row_rect.right_top(), row_rect.right_bottom()],
                    egui::Stroke::new(1.0, SEPARATOR()),
                );
                let label_rect = egui::Rect::from_min_max(
                    egui::pos2(row_rect.left() + 104.0, row_rect.top()),
                    egui::pos2(
                        (row_rect.right() - 4.0).max(row_rect.left() + 104.0),
                        row_rect.bottom(),
                    ),
                );
                let displayed_name = track.name.as_str();
                row_painter.with_clip_rect(label_rect).text(
                    egui::pos2(row_rect.left() + 104.0, row_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    displayed_name,
                    egui::FontId::proportional(11.0),
                    if row_visible { TEXT() } else { TEXT_MUTED() },
                );
                let track_resp = ui
                    .interact(
                        label_rect,
                        egui::Id::new(("script-visuals-montage-track-select", track.track_id.as_str())),
                        egui::Sense::click(),
                    )
                    .on_hover_text(format!(
                        "{displayed_name} · sélectionne cette piste pour y déposer des clips · clic droit ou ⋮ pour les actions"
                    ));
                if track_resp.clicked() {
                    workspace.composition.select_track(&track.track_id);
                }
                track_controls::interact(
                    ui,
                    ctx,
                    workspace,
                    track,
                    row_rect.left(),
                    row_rect.top(),
                    MONTAGE_TRACK_HEIGHT,
                    false,
                    false,
                    displayed_name,
                    Some(&track_resp),
                );
            }
        });
}

fn draw_collapsed_header_row(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    let (row_rect, resp) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let painter = ui.painter_at(row_rect);
    painter.rect_filled(
        row_rect,
        egui::CornerRadius::ZERO,
        if resp.hovered() { HOVER() } else { CANVAS() },
    );
    painter.line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );
    painter.line_segment(
        [row_rect.right_top(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    painter.text(
        egui::pos2(row_rect.left() + 12.0, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!(
            "▸ Préparation · {}/{} · Déplier",
            document.passages.len(),
            document.placements.len()
        ),
        egui::FontId::proportional(11.0),
        TEXT(),
    );
    if resp
        .on_hover_text("Déplier Script / Passages, Voix · Waveform et Visuels · Recherche")
        .clicked()
    {
        state.preparation_drawer_override = Some(true);
    }
}

fn draw_script_header_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    width: f32,
    height: f32,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    let (row_rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(row_rect);
    painter.rect_filled(row_rect, egui::CornerRadius::ZERO, CANVAS());
    if !state.script_track_visible {
        painter.rect_filled(row_rect, egui::CornerRadius::ZERO, track_hidden_row_tint());
    }
    painter.line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );
    painter.line_segment(
        [row_rect.right_top(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    let center_y = row_rect.center().y;
    let lock_resp = rail_button(ui, "script-visuals-script-lock", row_rect.left() + 34.0, center_y)
        .on_hover_text(if state.script_track_locked {
            "Déverrouiller la piste « Script / Passages »"
        } else {
            "Verrouiller la piste « Script / Passages »"
        });
    let eye_resp = rail_button(ui, "script-visuals-script-eye", row_rect.left() + 53.0, center_y)
        .on_hover_text(if state.script_track_visible {
            "Masquer les passages sur la timeline"
        } else {
            "Afficher les passages sur la timeline"
        });
    let menu_resp = rail_button(ui, "script-visuals-script-menu", row_rect.left() + 92.0, center_y)
        .on_hover_text("Actions de la piste « Script / Passages »");
    let menu_open = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&menu_resp));

    track_controls::paint_icons(
        ui.painter(),
        row_rect.left(),
        row_rect.top(),
        height,
        state.script_track_locked,
        state.script_track_visible,
        false,
        true,
        false,
        TEXT_ICON(),
        menu_open || menu_resp.hovered(),
    );

    if lock_resp.clicked() {
        state.script_track_locked = !state.script_track_locked;
    } else if eye_resp.clicked() {
        state.script_track_visible = !state.script_track_visible;
    }

    let label_rect = egui::Rect::from_min_max(
        egui::pos2(row_rect.left() + 104.0, row_rect.top()),
        egui::pos2(
            (row_rect.right() - 4.0).max(row_rect.left() + 104.0),
            row_rect.bottom(),
        ),
    );
    painter.with_clip_rect(label_rect).text(
        egui::pos2(row_rect.left() + 104.0, center_y),
        egui::Align2::LEFT_CENTER,
        "Script / Passages",
        egui::FontId::proportional(11.0),
        if state.script_track_visible {
            TEXT()
        } else {
            TEXT_MUTED()
        },
    );

    let scope = if document.source.is_some() {
        "Doc Visuels"
    } else {
        "Doc projet"
    };
    let row_resp = ui
        .interact(
            label_rect,
            egui::Id::new("script-visuals-script-track-row"),
            egui::Sense::click(),
        )
        .on_hover_text(format!(
            "Script / Passages · {} passage(s) · {scope} · clic droit ou ⋮ pour les actions",
            document.passages.len()
        ));

    let mut collapse = false;
    let mut toggle_lock = false;
    let mut toggle_vis = false;
    let mut show_menu = |menu: &mut egui::Ui| {
        menu.set_min_width(240.0);
        menu.spacing_mut().item_spacing.y = 4.0;
        menu.spacing_mut().interact_size.y = 28.0;
        menu.label(
            egui::RichText::new("Actions de la piste · Script / Passages")
                .strong()
                .color(TEXT()),
        );
        menu.separator();
        if menu
            .button(if state.script_track_locked {
                "Déverrouiller la piste"
            } else {
                "Verrouiller la piste"
            })
            .clicked()
        {
            toggle_lock = true;
            menu.close();
        }
        if menu
            .button(if state.script_track_visible {
                "Masquer les passages"
            } else {
                "Afficher les passages"
            })
            .clicked()
        {
            toggle_vis = true;
            menu.close();
        }
        menu.separator();
        if menu.button("Replier les pistes de préparation").clicked() {
            collapse = true;
            menu.close();
        }
    };
    egui::Popup::menu(&menu_resp)
        .align(egui::RectAlign::BOTTOM_START)
        .width(240.0)
        .frame(popup_frame())
        .show(&mut show_menu);
    let _ = row_resp.context_menu(&mut show_menu);
    if toggle_lock {
        state.script_track_locked = !state.script_track_locked;
    }
    if toggle_vis {
        state.script_track_visible = !state.script_track_visible;
    }
    if collapse {
        state.preparation_drawer_override = Some(false);
    }
}

fn draw_waveform_header_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    width: f32,
    height: f32,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
) {
    let (row_rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let backing_track = voice_backing_track(workspace);
    let locked = backing_track
        .as_ref()
        .map_or(state.voice_track_locked, |t| t.locked || state.voice_track_locked);
    let muted = backing_track
        .as_ref()
        .map_or(state.voice_track_muted, |t| t.muted || state.voice_track_muted);
    let is_selected = backing_track.as_ref().is_some_and(|t| {
        workspace.composition.selected_track_id.as_deref() == Some(t.track_id.as_str())
    });

    let painter = ui.painter_at(row_rect);
    painter.rect_filled(
        row_rect,
        egui::CornerRadius::ZERO,
        if is_selected { ROW_SELECTED() } else { CANVAS() },
    );
    if muted {
        painter.rect_filled(row_rect, egui::CornerRadius::ZERO, track_hidden_row_tint());
    }
    painter.line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );
    painter.line_segment(
        [row_rect.right_top(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    let center_y = row_rect.center().y;
    let lock_resp = rail_button(ui, "script-visuals-voice-lock", row_rect.left() + 34.0, center_y)
        .on_hover_text(if locked {
            "Déverrouiller la piste « Voix · Waveform »"
        } else {
            "Verrouiller la piste « Voix · Waveform »"
        });
    let speaker_resp =
        rail_button(ui, "script-visuals-voice-mute", row_rect.left() + 73.0, center_y)
            .on_hover_text(if muted {
                "Activer le son de la piste « Voix · Waveform »"
            } else {
                "Couper le son de la piste « Voix · Waveform »"
            });
    let menu_resp = rail_button(ui, "script-visuals-voice-menu", row_rect.left() + 92.0, center_y)
        .on_hover_text("Actions de la piste « Voix · Waveform »");
    let menu_open = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&menu_resp));

    track_controls::paint_icons(
        ui.painter(),
        row_rect.left(),
        row_rect.top(),
        height,
        locked,
        true,
        muted,
        false,
        true,
        TEXT_ICON(),
        menu_open || menu_resp.hovered(),
    );

    let mut toggle_lock = lock_resp.clicked();
    let mut toggle_mute = speaker_resp.clicked();

    let label_rect = egui::Rect::from_min_max(
        egui::pos2(row_rect.left() + 104.0, row_rect.top()),
        egui::pos2(
            (row_rect.right() - 4.0).max(row_rect.left() + 104.0),
            row_rect.bottom(),
        ),
    );
    painter.with_clip_rect(label_rect).text(
        egui::pos2(row_rect.left() + 104.0, center_y),
        egui::Align2::LEFT_CENTER,
        "Voix · Waveform",
        egui::FontId::proportional(11.0),
        if muted { TEXT_MUTED() } else { TEXT() },
    );

    let voice_subtitle = document.voice_reference.as_ref().map_or_else(
        || "Repère audio / silences".to_owned(),
        |voice| voice.label.clone(),
    );
    let row_resp = ui
        .interact(
            label_rect,
            egui::Id::new("script-visuals-voice-track-row"),
            egui::Sense::click(),
        )
        .on_hover_text(format!(
            "Voix · Waveform · {voice_subtitle} · clic droit ou ⋮ pour les actions"
        ));
    if row_resp.clicked()
        && let Some(track) = backing_track.as_ref()
    {
        workspace.composition.select_track(&track.track_id);
    }

    let mut collapse = false;
    let mut select_backing = false;
    let mut show_menu = |menu: &mut egui::Ui| {
        menu.set_min_width(240.0);
        menu.spacing_mut().item_spacing.y = 4.0;
        menu.spacing_mut().interact_size.y = 28.0;
        menu.label(
            egui::RichText::new("Actions de la piste · Voix · Waveform")
                .strong()
                .color(TEXT()),
        );
        menu.separator();
        if let Some(track) = backing_track.as_ref()
            && menu
                .button(format!("Sélectionner « {} » dans le montage", track.name))
                .clicked()
        {
            select_backing = true;
            menu.close();
        }
        if menu
            .button(if locked {
                "Déverrouiller la piste"
            } else {
                "Verrouiller la piste"
            })
            .clicked()
        {
            toggle_lock = true;
            menu.close();
        }
        if menu
            .button(if muted {
                "Activer le son"
            } else {
                "Couper le son"
            })
            .clicked()
        {
            toggle_mute = true;
            menu.close();
        }
        menu.separator();
        if menu.button("Replier les pistes de préparation").clicked() {
            collapse = true;
            menu.close();
        }
    };
    egui::Popup::menu(&menu_resp)
        .align(egui::RectAlign::BOTTOM_START)
        .width(240.0)
        .frame(popup_frame())
        .show(&mut show_menu);
    let _ = row_resp.context_menu(&mut show_menu);

    if select_backing && let Some(track) = backing_track.as_ref() {
        workspace.composition.select_track(&track.track_id);
    }
    if toggle_lock {
        let next_locked = !locked;
        state.voice_track_locked = next_locked;
        if let Some(track) = backing_track.as_ref() {
            workspace.composition.apply_edit(TimelineEdit::SetTrackState {
                track_id: track.track_id.clone(),
                locked: next_locked,
                visible: track.visible,
                muted: track.muted,
            });
        }
    }
    if toggle_mute {
        let next_muted = !muted;
        state.voice_track_muted = next_muted;
        if let Some(track) = backing_track.as_ref() {
            workspace.composition.apply_edit(TimelineEdit::SetTrackState {
                track_id: track.track_id.clone(),
                locked: track.locked,
                visible: track.visible,
                muted: next_muted,
            });
        }
    }
    if collapse {
        state.preparation_drawer_override = Some(false);
    }
}

fn draw_research_header_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    width: f32,
    height: f32,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
) {
    let (row_rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(row_rect);
    painter.rect_filled(row_rect, egui::CornerRadius::ZERO, CANVAS());
    if !state.research_track_visible {
        painter.rect_filled(row_rect, egui::CornerRadius::ZERO, track_hidden_row_tint());
    }
    painter.line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );
    painter.line_segment(
        [row_rect.right_top(), row_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    let center_y = row_rect.center().y;
    let lock_resp =
        rail_button(ui, "script-visuals-research-lock", row_rect.left() + 34.0, center_y)
            .on_hover_text(if state.research_track_locked {
                "Déverrouiller la piste « Visuels · Recherche »"
            } else {
                "Verrouiller la piste « Visuels · Recherche »"
            });
    let eye_resp =
        rail_button(ui, "script-visuals-research-eye", row_rect.left() + 53.0, center_y)
            .on_hover_text(if state.research_track_visible {
                "Masquer les placements sur « Visuels · Recherche »"
            } else {
                "Afficher les placements sur « Visuels · Recherche »"
            });
    let menu_resp = rail_button(
        ui,
        "script-visuals-research-track-menu",
        row_rect.left() + 92.0,
        center_y,
    )
    .on_hover_text("Actions de la piste « Visuels · Recherche »");
    let menu_open = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&menu_resp));

    track_controls::paint_icons(
        ui.painter(),
        row_rect.left(),
        row_rect.top(),
        height,
        state.research_track_locked,
        state.research_track_visible,
        false,
        true,
        false,
        TEXT_ICON(),
        menu_open || menu_resp.hovered(),
    );

    if lock_resp.clicked() {
        state.research_track_locked = !state.research_track_locked;
    } else if eye_resp.clicked() {
        state.research_track_visible = !state.research_track_visible;
    }

    let unillustrated = document
        .passages
        .iter()
        .filter(|p| p.start_us.is_some())
        .filter(|p| {
            !document.placements.iter().any(|pl| {
                pl.review_state != crate::editing_studio::ScriptVisualPlacementReviewState::Reserved
                    && pl.passage_ids.contains(&p.passage_id)
            })
        })
        .count();

    let label_rect = egui::Rect::from_min_max(
        egui::pos2(row_rect.left() + 104.0, row_rect.top()),
        egui::pos2(
            (row_rect.right() - 4.0).max(row_rect.left() + 104.0),
            row_rect.bottom(),
        ),
    );
    painter.with_clip_rect(label_rect).text(
        egui::pos2(row_rect.left() + 104.0, center_y),
        egui::Align2::LEFT_CENTER,
        "Visuels · Recherche",
        egui::FontId::proportional(11.0),
        if state.research_track_visible {
            TEXT()
        } else {
            TEXT_MUTED()
        },
    );

    let row_resp = ui
        .interact(
            label_rect,
            egui::Id::new("script-visuals-research-track-row"),
            egui::Sense::click(),
        )
        .on_hover_text(format!(
            "Visuels · Recherche · {} placé(s) · {} à illustrer · glisser un média depuis la galerie · clic droit ou ⋮",
            document.placements.len(),
            unillustrated
        ));

    let mut research_action = None;
    egui::Popup::menu(&menu_resp)
        .align(egui::RectAlign::BOTTOM_START)
        .width(260.0)
        .frame(popup_frame())
        .show(|menu| {
            research_action = research_track_action_menu(menu, state, document, workspace);
        });
    let _ = row_resp.context_menu(|menu| {
        if let Some(act) = research_track_action_menu(menu, state, document, workspace) {
            research_action = Some(act);
        }
    });
    if let Some(action) = research_action {
        let project_id = document.project_id.clone();
        match action {
            ResearchTrackAction::Copy => super::copy_research_track(state, document),
            ResearchTrackAction::PasteMerge => super::paste_research_track(state, document),
            ResearchTrackAction::Transfer(target_cid, move_mode) => {
                super::transfer_research_track_to_chronology(
                    &project_id,
                    state,
                    document,
                    workspace,
                    target_cid,
                    move_mode,
                    ctx,
                );
            }
            ResearchTrackAction::CollapsePrep => {
                state.preparation_drawer_override = Some(false);
            }
            ResearchTrackAction::ClearPlacements => {
                super::clear_research_placements(state, document);
            }
        }
    }
}

fn rail_button(ui: &mut egui::Ui, id: &'static str, x: f32, y: f32) -> egui::Response {
    ui.interact(
        egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(18.0, 24.0)),
        egui::Id::new(id),
        egui::Sense::click(),
    )
}

fn popup_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(8))
}

enum ResearchTrackAction {
    Copy,
    PasteMerge,
    Transfer(Option<String>, bool),
    CollapsePrep,
    ClearPlacements,
}

fn research_track_action_menu(
    menu: &mut egui::Ui,
    state: &ScriptVisualsUiState,
    document: &ScriptVisualDocument,
    workspace: &StudioWorkspace,
) -> Option<ResearchTrackAction> {
    let mut action = None;
    menu.set_min_width(260.0);
    menu.set_max_width(260.0);
    menu.spacing_mut().item_spacing.y = 4.0;
    menu.spacing_mut().interact_size.y = 28.0;
    menu.label(
        egui::RichText::new("Actions de la piste · Visuels · Recherche")
            .strong()
            .color(TEXT()),
    );
    menu.separator();
    let has_content = !document.candidates.is_empty() || !document.placements.is_empty();
    if menu
        .add_enabled(
            has_content,
            egui::Button::new(egui::RichText::new("Copier la piste Visuels · Recherche").color(
                if has_content { TEXT() } else { TEXT_DISABLED() },
            )),
        )
        .clicked()
    {
        action = Some(ResearchTrackAction::Copy);
        menu.close();
    }
    let has_clipboard = state.research_clipboard.is_some();
    if menu
        .add_enabled(
            has_clipboard,
            egui::Button::new(egui::RichText::new("Coller la recherche copiée (fusionner)").color(
                if has_clipboard { TEXT() } else { TEXT_DISABLED() },
            )),
        )
        .clicked()
    {
        action = Some(ResearchTrackAction::PasteMerge);
        menu.close();
    }
    let destinations = workspace.composition.transfer_destinations();
    menu.menu_button("Transférer vers une chronologie…", |sub| {
        sub.set_min_width(260.0);
        for (composition_id, name) in &destinations {
            sub.label(egui::RichText::new(name).strong().color(TEXT()));
            if sub
                .add_enabled(has_content, egui::Button::new("Copier la recherche ici"))
                .clicked()
            {
                action = Some(ResearchTrackAction::Transfer(
                    Some(composition_id.clone()),
                    false,
                ));
                sub.close();
            }
            if sub
                .add_enabled(has_content, egui::Button::new("Déplacer la recherche ici"))
                .clicked()
            {
                action = Some(ResearchTrackAction::Transfer(
                    Some(composition_id.clone()),
                    true,
                ));
                sub.close();
            }
            sub.separator();
        }
        sub.label(
            egui::RichText::new("Nouvelle chronologie")
                .strong()
                .color(TEXT()),
        );
        if sub
            .add_enabled(
                has_content,
                egui::Button::new("Copier vers une nouvelle chronologie"),
            )
            .clicked()
        {
            action = Some(ResearchTrackAction::Transfer(None, false));
            sub.close();
        }
        if sub
            .add_enabled(
                has_content,
                egui::Button::new("Déplacer vers une nouvelle chronologie"),
            )
            .clicked()
        {
            action = Some(ResearchTrackAction::Transfer(None, true));
            sub.close();
        }
    });
    if menu.button("Replier les pistes de préparation").clicked() {
        action = Some(ResearchTrackAction::CollapsePrep);
        menu.close();
    }
    menu.separator();
    let has_placements = !document.placements.is_empty();
    if menu
        .add_enabled(
            has_placements && !state.research_track_locked,
            egui::Button::new(
                egui::RichText::new("Effacer les placements de cette piste").color(
                    if has_placements && !state.research_track_locked {
                        ERROR()
                    } else {
                        TEXT_DISABLED()
                    },
                ),
            ),
        )
        .clicked()
    {
        action = Some(ResearchTrackAction::ClearPlacements);
        menu.close();
    }
    action
}

// Expose ruler height for tracks module.
pub(super) const fn ruler_height() -> f32 {
    RULER_HEIGHT
}
