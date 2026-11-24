use super::super::{
    app_state::EditingStudioUiState, editing_studio_text_audio_ui::set_playhead,
    editing_studio_timeline_cursor::paint_ruler_scrub_indicator,
    editing_studio_theme::*, egui,
};
use super::timeline_clips::draw_audio_clips;
use super::timeline_headers::{HeaderRow, draw_audio_track_header};
use super::timeline_toolbar::draw_timeline_toolbar;
use crate::editing_studio::{AudioClipKind, AudioMeterReadout, Workspace as StudioWorkspace};

// ── Constantes ──────────────────────────────────────────────────────────────

const DEFAULT_ROW_HEIGHT: f32 = 42.0;
const SNAP_THRESHOLD_PX: f32 = 6.0;
/// Position de curseur hors de toute portée de timeline : sert quand l'aimant
/// est éteint, pour qu'il n'accroche rien.
const NO_SNAP_TARGET_US: i64 = i64::MIN / 4;
pub(super) const ZOOM_MIN: f32 = 0.25;
pub(super) const ZOOM_MAX: f32 = 8.0;

// ── Hiérarchie verticale ────────────────────────────────────────────────────
// Barre d’outils, puis règle, puis la piste de référence V1, puis les rangées.
pub(super) const TOOLBAR_HEIGHT: f32 = 32.0;
pub(super) const RULER_HEIGHT: f32 = 24.0;
pub(super) const FRAME_REFERENCE_HEIGHT: f32 = 28.0;
pub(super) const PASSAGE_ROW_HEIGHT: f32 = 32.0;
pub(super) const HEADER_WIDTH: f32 = 224.0;

/// Hauteurs propres aux trois pistes audio au palier de densité normal : la
/// voix a besoin de lire la diction et les silences, la musique doit montrer
/// l’onde et la courbe de ducking.
const VOICE_ROW_HEIGHT: f32 = 64.0;
const MUSIC_ROW_HEIGHT: f32 = 54.0;
const EFFECTS_ROW_HEIGHT: f32 = 46.0;

/// Plancher d'une piste audio réduite : en dessous, l'onde et les poignées
/// ne sont plus visables au clic.
const AUDIO_MIN_ROW_HEIGHT: f32 = 16.0;

/// Hauteur naturelle des quatre rangées au palier de densité normal, hors
/// barre d'outils, règle et référence V1.
pub(super) const AUDIO_ROWS_NATURAL_HEIGHT: f32 =
    PASSAGE_ROW_HEIGHT + VOICE_ROW_HEIGHT + MUSIC_ROW_HEIGHT + EFFECTS_ROW_HEIGHT;

/// Hauteur par défaut du panneau, de la barre d'outils au bas de la dernière
/// rangée, scrollbar horizontale comprise : les pistes s'y montrent telles que
/// conçues, sans écrasement.
pub(super) const AUDIO_PANEL_DEFAULT_HEIGHT: f32 =
    TOOLBAR_HEIGHT + RULER_HEIGHT + FRAME_REFERENCE_HEIGHT + AUDIO_ROWS_NATURAL_HEIGHT + 14.0;

/// Plancher du panneau : le repère des passages garde sa taille et les trois
/// pistes audio descendent au leur.
pub(super) const AUDIO_PANEL_MIN_HEIGHT: f32 = TOOLBAR_HEIGHT
    + RULER_HEIGHT
    + FRAME_REFERENCE_HEIGHT
    + PASSAGE_ROW_HEIGHT
    + AUDIO_MIN_ROW_HEIGHT * 3.0;

/// Distance minimale entre deux libellés de la règle : en dessous, les
/// secondes se marche sur les mots.
const MIN_LABEL_SPACING_PX: f32 = 72.0;

/// Paliers de la règle, du plus serré au plus large.
const RULER_MAJOR_STEPS: [f64; 11] = [
    0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0,
];

/// Une graduation majeure est coupée en cinq, ce qui pose quatre sous-graduations
/// entre deux libellés.
const RULER_MINOR_SUBDIVISIONS: usize = 5;

pub(super) const ROW_HEIGHT_STEPS: [f32; 3] = [32.0, 42.0, 56.0];
const ROW_HEIGHT_ID: &str = "audio-row-height";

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
    pub asset_id: String,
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
        let panel_height = height.max(
            RULER_HEIGHT + FRAME_REFERENCE_HEIGHT + PASSAGE_ROW_HEIGHT + AUDIO_MIN_ROW_HEIGHT * 3.0,
        );
        let (timeline_rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), panel_height),
            egui::Sense::hover(),
        );
        super::super::editing_studio_empty_timeline_ui::paint_empty_timeline(
            ui,
            timeline_rect,
            HEADER_WIDTH,
            Some("V1 · Frames"),
            &[
                super::super::editing_studio_empty_timeline_ui::EmptyTimelineTrack {
                    label: "Passages (repère)",
                    accent: CLIP_TEXT_HEAD(),
                    height_weight: PASSAGE_ROW_HEIGHT,
                },
                super::super::editing_studio_empty_timeline_ui::EmptyTimelineTrack {
                    label: "Voix",
                    accent: AUDIO_TRACK_VOICE_ACCENT(),
                    height_weight: VOICE_ROW_HEIGHT,
                },
                super::super::editing_studio_empty_timeline_ui::EmptyTimelineTrack {
                    label: "Musique",
                    accent: AUDIO_TRACK_MUSIC_ACCENT(),
                    height_weight: MUSIC_ROW_HEIGHT,
                },
                super::super::editing_studio_empty_timeline_ui::EmptyTimelineTrack {
                    label: "Effets sonores",
                    accent: AUDIO_TRACK_EFFECT_ACCENT(),
                    height_weight: EFFECTS_ROW_HEIGHT,
                },
            ],
            80.0,
        );
        return;
    };

    // ── Zoom ────────────────────────────────────────────────────────────
    let mut zoom = editor_ui
        .text_audio_timeline_zoom
        .unwrap_or(1.0)
        .clamp(ZOOM_MIN, ZOOM_MAX);
    let duration_us = composition.duration_us().max(0);

    // ── Allocation : barre d'outils puis timeline ───────────────────────
    let controls_height = TOOLBAR_HEIGHT;
    let (controls_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), controls_height),
        egui::Sense::hover(),
    );
    let timeline_height =
        (height - controls_height).max(RULER_HEIGHT + FRAME_REFERENCE_HEIGHT + 4.0 * 16.0);
    let (timeline_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), timeline_height),
        egui::Sense::hover(),
    );

    // Fond complet de la timeline pour garantir l'absence de vide noir non rendu
    ui.painter_at(timeline_rect)
        .rect_filled(timeline_rect, egui::CornerRadius::ZERO, PANEL());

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
    draw_timeline_toolbar(ui, ctx, controls_rect, workspace, editor_ui, fit_zoom);
    // Le zoom lu par la règle et les clips est celui que la barre vient d'écrire.
    zoom = editor_ui
        .text_audio_timeline_zoom
        .unwrap_or(zoom)
        .clamp(ZOOM_MIN, ZOOM_MAX);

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
    let natural_heights = row_heights_at(get_row_height(ui));
    let available_rows_height =
        (timeline_height - RULER_HEIGHT - FRAME_REFERENCE_HEIGHT - estimated_scrollbar_height)
            .max(PASSAGE_ROW_HEIGHT + AUDIO_MIN_ROW_HEIGHT * 3.0);
    let row_heights = fit_row_heights(natural_heights, available_rows_height);

    // Ordre vertical : règle, puis V1 · Frames, puis les rangées audio.
    let canvas_top = timeline_rect.top() + RULER_HEIGHT + FRAME_REFERENCE_HEIGHT;
    let row_tops = absolute_row_tops(canvas_top, &row_heights);

    // ── Coin supérieur gauche : au-dessus de la règle ───────────────────
    let corner_rect =
        egui::Rect::from_min_size(timeline_rect.min, egui::vec2(HEADER_WIDTH, RULER_HEIGHT));
    ui.painter_at(corner_rect)
        .rect_filled(corner_rect, egui::CornerRadius::ZERO, PANEL_HEADER());

    // ── Piste de référence visuelle, sous la règle ──────────────────────
    let frame_reference_rect = egui::Rect::from_min_size(
        egui::pos2(timeline_rect.left(), timeline_rect.top() + RULER_HEIGHT),
        egui::vec2(HEADER_WIDTH, FRAME_REFERENCE_HEIGHT),
    );
    ui.painter_at(frame_reference_rect).rect_filled(
        frame_reference_rect,
        egui::CornerRadius::ZERO,
        PANEL_HEADER(),
    );
    ui.painter_at(frame_reference_rect).text(
        egui::pos2(
            frame_reference_rect.left() + 6.0,
            frame_reference_rect.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        "V1 \u{00b7} Frames",
        ui_font(ctx, TEXT_SMALL),
        ACCENT(),
    );

    // ── En-têtes de ligne (colonne gauche) ──────────────────────────────
    // Les en-têtes commencent sous la règle et la rangée V1, à l'aplomb des
    // rangées du canvas.
    let row_states = get_row_states(workspace);
    let meter = match workspace.player.meter_readout() {
        AudioMeterReadout::Measured(snapshot) => Some(snapshot),
        AudioMeterReadout::Unavailable => None,
    };

    for (index, name) in ROW_LABELS.iter().enumerate() {
        let row_rect = egui::Rect::from_min_size(
            egui::pos2(timeline_rect.left(), row_tops[index]),
            egui::vec2(HEADER_WIDTH, row_heights[index]),
        );
        let row = HeaderRow {
            rect: row_rect,
            index,
            label: name,
            clip_count: audio_timeline_items(workspace, index).len(),
            muted: row_states[index].muted,
            solo: row_states[index].solo,
            locked: row_states[index].locked,
            meter: meter.as_ref(),
        };
        draw_audio_track_header(ui, ctx, workspace, editor_ui, &row);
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

        // ── Règle (ruler) ───────────────────────────────────────────────
        // La règle occupe le premier bandeau : plus rien n'est peint au-dessus
        // de ses graduations.
        let ruler_rect = egui::Rect::from_min_size(
            egui::pos2(canvas_left, timeline_rect.top()),
            egui::vec2(wide, RULER_HEIGHT),
        );
        // `viewport.min.x` est le décalage de ce frame, celui que le zoom vient
        // d’imposer compris ; l’état relu avant la boucle a un frame de retard et
        // ferait nager les libellés de la règle pendant un défilement.
        let scroll_x = viewport.min.x.max(0.0) as f64;
        let visible_start_sec = scroll_x / pixels_per_second as f64;
        let visible_end_sec = (scroll_x + canvas_visible_width as f64) / pixels_per_second as f64;
        draw_ruler(
            ui,
            ctx,
            ruler_rect,
            timeline_rect,
            pixels_per_second,
            duration_seconds,
            wide,
            visible_start_sec,
            visible_end_sec,
        );

        let frame_row = egui::Rect::from_min_size(
            egui::pos2(canvas_left, timeline_rect.top() + RULER_HEIGHT),
            egui::vec2(wide, FRAME_REFERENCE_HEIGHT),
        );
        draw_composition_frame_reference(ui, workspace, frame_row, pixels_per_second);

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

        // ── Lignes du canvas ────────────────────────────────────────────
        // Aimant désactivé : ni cible de bord, ni curseur de lecture accrochés.
        let snap_enabled = editor_ui.audio_timeline_snap_enabled.unwrap_or(true);
        let snap_targets = if snap_enabled {
            collect_snap_targets(workspace)
        } else {
            Vec::new()
        };
        let snap_playhead = if snap_enabled {
            workspace.composition.playhead_us
        } else {
            NO_SNAP_TARGET_US
        };

        for (index, _name) in ROW_LABELS.iter().enumerate() {
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(canvas_left, row_tops[index]),
                egui::vec2(wide, row_heights[index]),
            );

            let is_muted = row_states[index].muted;
            let is_locked = row_states[index].locked;

            let fill = if is_muted {
                darken_color(if index % 2 == 0 { PANEL() } else { GUTTER() }, 0.5)
            } else if index % 2 == 0 {
                PANEL()
            } else {
                GUTTER()
            };

            ui.painter_at(row_rect)
                .rect_filled(row_rect, egui::CornerRadius::ZERO, fill);

            // Ligne séparatrice en bas de chaque rangée
            ui.painter_at(row_rect).line_segment(
                [row_rect.left_bottom(), row_rect.right_bottom()],
                egui::Stroke::new(0.5, SEPARATOR()),
            );

            let items = audio_timeline_items(workspace, index);
            draw_audio_clips(
                ui,
                ctx,
                workspace,
                editor_ui,
                row_rect,
                index,
                is_muted,
                is_locked,
                &items,
                pixels_per_second,
                &snap_targets,
                snap_playhead,
            );
        }

        // ── Ligne de playhead verticale ─────────────────────────────────
        // Peinte après toutes les rangées : sans ce ordre, le fond d'une piste
        // ou d'un clip effaçait la tête de lecture.
        if playhead_x >= ruler_rect.left() && playhead_x <= ruler_rect.right() {
            let full_line_rect = egui::Rect::from_min_max(
                egui::pos2(playhead_x - 0.75, frame_row.top()),
                egui::pos2(playhead_x + 0.75, timeline_rect.bottom()),
            );
            ui.painter_at(full_line_rect).rect_filled(
                full_line_rect,
                egui::CornerRadius::ZERO,
                egui::Color32::from_rgba_unmultiplied(ACCENT().r(), ACCENT().g(), ACCENT().b(), 180),
            );
        }
        if let Some(pointer_pos) = ctx
            .input(|input| input.pointer.hover_pos())
            .filter(|pointer_pos| ruler_rect.contains(*pointer_pos))
        {
            let current_playhead_x = ruler_rect.left()
                + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                    * pixels_per_second as f64) as f32;
            if (pointer_pos.x - current_playhead_x).abs() > 6.0 {
                let time_seconds =
                    (pointer_pos.x - ruler_rect.left()).max(0.0) as f64
                        / pixels_per_second.max(0.1) as f64;
                paint_ruler_scrub_indicator(
                    ui,
                    &ui.painter(),
                    ruler_rect,
                    timeline_rect,
                    pointer_pos,
                    time_seconds,
                );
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
    painter.rect_filled(row, egui::CornerRadius::ZERO, GUTTER());
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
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
            TEXT_MUTED(),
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
        painter.rect_filled(clip_rect, egui::CornerRadius::same(3), CLIP_IMAGE_BODY());
        if let Some(revision_id) = &revision_id {
            let key = (revision_id.clone(), 320);
            if !workspace.design.texture_cache.contains_key(&key) {
                workspace.queue_design_texture(revision_id, 320);
            }
            if let Some(texture) = workspace.design.texture_cache.get(&key) {
                let thumbnail_width = clip_rect.width().min(clip_rect.height() * 16.0 / 9.0);
                let thumbnail = egui::Rect::from_min_size(
                    egui::pos2(clip_rect.left() + 2.0, clip_rect.top() + 2.0),
                    egui::vec2(
                        thumbnail_width.max(0.0),
                        (clip_rect.height() - 4.0).max(0.0),
                    ),
                );
                painter.image(
                    texture.id(),
                    thumbnail,
                    reference_crop_uv(
                        texture.size(),
                        thumbnail.width() / thumbnail.height().max(1.0),
                    ),
                    egui::Color32::WHITE,
                );
            }
        }
        let label = sequence.map_or_else(|| "F".to_owned(), |sequence| format!("F{sequence:02}"));
        painter.text(
            egui::pos2(
                clip_rect.left() + clip_rect.width().min(45.0) + 4.0,
                clip_rect.center().y,
            ),
            egui::Align2::LEFT_CENTER,
            label,
            ui_font(ui.ctx(), TEXT_TINY),
            TEXT(),
        );
        let selected = workspace.composition.is_clip_selected(&clip_id);
        if selected {
            painter.rect_stroke(
                clip_rect,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.2, ACCENT()),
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
                    color: CLIP_TEXT_BODY(),
                    show_anchor_icon: false,
                    asset_id: String::new(),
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
                let color = match clip.kind {
                    AudioClipKind::Voiceover => PARTITION_VOICE_BODY(),
                    AudioClipKind::Music => PARTITION_MUSIC_BODY(),
                    AudioClipKind::Effect => PARTITION_EFFECT_BODY(),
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
                    asset_id: clip.asset_id.clone(),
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

// ── Règle adaptative ────────────────────────────────────────────────────────

fn draw_ruler(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ruler_rect: egui::Rect,
    timeline_rect: egui::Rect,
    pixels_per_second: f32,
    duration_seconds: f64,
    wide: f32,
    visible_start_sec: f64,
    visible_end_sec: f64,
) {
    let painter = ui.painter_at(ruler_rect);
    let full_ruler = egui::Rect::from_min_max(
        ruler_rect.min,
        egui::pos2(ruler_rect.left() + wide, ruler_rect.bottom()),
    );
    painter.rect_filled(full_ruler, egui::CornerRadius::ZERO, PANEL_HEADER());

    // Le palier retenu garantit un espacement d'au moins MIN_LABEL_SPACING_PX :
    // à 80 px/s la règle passe d'une graduation par seconde à une par deux
    // secondes plutôt que d'empiler des libellés illisibles.
    let major_step_seconds = RULER_MAJOR_STEPS
        .into_iter()
        .find(|step| step * pixels_per_second as f64 >= f64::from(MIN_LABEL_SPACING_PX))
        .unwrap_or(RULER_MAJOR_STEPS[RULER_MAJOR_STEPS.len() - 1]);
    let minor_step_seconds = major_step_seconds / RULER_MINOR_SUBDIVISIONS as f64;

    // Grille verticale des pistes : le painter de la règle est découpé à sa
    // propre bande, les lignes longues ont donc besoin du leur.
    let grid_rect = egui::Rect::from_min_max(
        egui::pos2(ruler_rect.left(), ruler_rect.bottom()),
        egui::pos2(ruler_rect.left() + wide, timeline_rect.bottom()),
    );
    let grid_painter = ui.painter_at(grid_rect);

    // Culling : seules les graduations du viewport sont peintes, y compris la
    // majeure qui précède le bord gauche pour que l'échelle reste lisible en
    // sortie de champ.
    let last_second = duration_seconds.max(visible_end_sec);
    let first_major =
        (visible_start_sec / major_step_seconds).floor().max(0.0) * major_step_seconds;
    let mut second = first_major;
    while second <= last_second {
        let x = ruler_rect.left() + (second * pixels_per_second as f64) as f32;
        if x >= ruler_rect.left() + wide {
            break;
        }

        painter.line_segment(
            [
                egui::pos2(x, ruler_rect.bottom() - 9.0),
                egui::pos2(x, ruler_rect.bottom()),
            ],
            egui::Stroke::new(1.0, GRID()),
        );
        grid_painter.line_segment(
            [
                egui::pos2(x, grid_rect.top()),
                egui::pos2(x, grid_rect.bottom()),
            ],
            egui::Stroke::new(
                0.5,
                egui::Color32::from_rgba_unmultiplied(GRID().r(), GRID().g(), GRID().b(), 60),
            ),
        );
        painter.text(
            egui::pos2(x + 3.0, ruler_rect.top() + 4.0),
            egui::Align2::LEFT_TOP,
            format_mm_ss(second, major_step_seconds < 1.0),
            ui_font(ctx, 10.0),
            TEXT_MUTED(),
        );

        // Sous-graduations, sans texte : elles donnent le rythme sans parler.
        for subdivision in 1..RULER_MINOR_SUBDIVISIONS {
            let minor_second = second + subdivision as f64 * minor_step_seconds;
            if minor_second > last_second {
                break;
            }
            let minor_x = ruler_rect.left() + (minor_second * pixels_per_second as f64) as f32;
            painter.line_segment(
                [
                    egui::pos2(minor_x, ruler_rect.bottom() - 4.0),
                    egui::pos2(minor_x, ruler_rect.bottom()),
                ],
                egui::Stroke::new(0.5, GRID()),
            );
        }

        second += major_step_seconds;
    }

    // Ligne supérieure de la règle
    painter.line_segment(
        [
            egui::pos2(ruler_rect.left(), ruler_rect.bottom()),
            egui::pos2(ruler_rect.left() + wide, ruler_rect.bottom()),
        ],
        egui::Stroke::new(0.5, SEPARATOR()),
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
    if let Some(pointer_pos) = ruler_resp.hover_pos() {
        let over_playhead = (pointer_pos.x - playhead_x).abs() <= 6.0;
        ruler_resp.clone().on_hover_cursor(if ruler_resp.dragged() {
            egui::CursorIcon::Grabbing
        } else if over_playhead {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::PointingHand
        });
    }
    if ruler_resp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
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
        ACCENT(),
        egui::Stroke::NONE,
    ));
}

// ── Fondus (fade-in / fade-out) ─────────────────────────────────────────────

pub(super) fn paint_dotted_border(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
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

// ── Contrôles Mute / Solo / Lock par ligne ──────────────────────────────────

#[derive(Clone, Copy)]
pub(super) struct RowState {
    pub(super) muted: bool,
    pub(super) solo: bool,
    pub(super) locked: bool,
}

/// État des rangées dérivé des traitements persistés : une rangée est « active »
/// quand elle contient au moins un clip et que tous ses clips ont le drapeau.
pub(super) fn get_row_states(workspace: &StudioWorkspace) -> [RowState; 4] {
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

// ── Contrôle de hauteur de ligne ────────────────────────────────────────────

pub(super) fn get_row_height(ui: &mut egui::Ui) -> f32 {
    ui.data(|d| {
        d.get_temp::<f32>(egui::Id::new(ROW_HEIGHT_ID))
            .unwrap_or(DEFAULT_ROW_HEIGHT)
    })
}

/// Palier de densité choisi par la barre d'outils ; les hauteurs des rangées en
/// découlent par `row_heights_at`.
pub(super) fn set_row_height(ui: &mut egui::Ui, height: f32) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new(ROW_HEIGHT_ID), height));
}

/// Hauteurs des quatre rangées au palier de densité courant. La rangée des
/// passages garde sa hauteur fixe, elle ne montre qu'un repère ; les trois
/// pistes audio prennent une hauteur proportionnelle à leur rôle.
fn row_heights_at(density: f32) -> [f32; 4] {
    let scale = density / DEFAULT_ROW_HEIGHT;
    [
        PASSAGE_ROW_HEIGHT,
        VOICE_ROW_HEIGHT * scale,
        MUSIC_ROW_HEIGHT * scale,
        EFFECTS_ROW_HEIGHT * scale,
    ]
}

/// Haut absolu de chaque rangée, en empilant les hauteurs depuis le `y` du
/// premier bandeau audio : les pistes n'ont plus la même taille.
fn absolute_row_tops(canvas_top: f32, heights: &[f32; 4]) -> [f32; 4] {
    let mut tops = [canvas_top; 4];
    for index in 1..heights.len() {
        tops[index] = tops[index - 1] + heights[index - 1];
    }
    tops
}

/// Ramène les hauteurs naturelles dans la place disponible. La rangée des
/// passages est un repère, elle reste à sa taille ; ce sont les trois pistes
/// audio qui se partagent le reste, à parts proportionnelles et au plancher.
fn fit_row_heights(natural: [f32; 4], available: f32) -> [f32; 4] {
    let audio_natural = natural[1] + natural[2] + natural[3];
    let audio_available = (available - natural[0]).max(AUDIO_MIN_ROW_HEIGHT * 3.0);
    let shrink = (audio_available / audio_natural).min(1.0);
    [
        natural[0],
        (natural[1] * shrink).max(AUDIO_MIN_ROW_HEIGHT),
        (natural[2] * shrink).max(AUDIO_MIN_ROW_HEIGHT),
        (natural[3] * shrink).max(AUDIO_MIN_ROW_HEIGHT),
    ]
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

pub(super) fn snap_clip_edge(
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
