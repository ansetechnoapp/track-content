use super::egui;
use super::{ScriptVisualsUiState, TEXT_MUTED, mark_dirty};
use crate::editing_studio::{ScriptVisualDocument, Workspace as StudioWorkspace};

const STRIP: egui::Color32 = egui::Color32::from_rgb(21, 25, 34);
const SEPARATOR: egui::Color32 = egui::Color32::from_rgb(52, 62, 80);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(37, 203, 213);
const MIN_SCALE: f32 = 0.01;
const MAX_SCALE: f32 = 360.0;

pub(super) fn draw_timeline_toolbar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    timeline_end_us: i64,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, STRIP);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR),
    );

    let width = rect.width();
    let playhead_us = workspace.composition.playhead_us.max(0);

    // Zone gauche.
    let compact = width < 900.0;
    let left_rect = if compact {
        egui::Rect::from_min_size(rect.min, egui::vec2(width, rect.height() * 0.5))
    } else {
        egui::Rect::from_min_size(rect.min, egui::vec2(width * 0.6, rect.height()))
    };
    let mut left = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(left_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    left.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
    left.add_space(6.0);

    let mono = egui::FontId::monospace(11.0);
    left.label(
        egui::RichText::new(format_timecode_us(playhead_us))
            .font(mono.clone())
            .color(ACCENT),
    );
    left.label(
        egui::RichText::new(format!("/ {}", format_timecode_us(timeline_end_us)))
            .font(mono)
            .color(TEXT_MUTED),
    );
    vsep(&mut left);

    // Play/Pause.
    let play_label = if workspace.is_playing { "⏸ Pause" } else { "▶ Lire" };
    if left.button(play_label).clicked() {
        workspace.is_playing = !workspace.is_playing;
        ctx.request_repaint();
    }
    vsep(&mut left);

    // Undo/Redo.
    if left
        .add_enabled(workspace.composition.can_undo(), egui::Button::new("↶"))
        .clicked()
    {
        workspace.composition.undo();
        ctx.request_repaint();
    }
    if left
        .add_enabled(workspace.composition.can_redo(), egui::Button::new("↷"))
        .clicked()
    {
        workspace.composition.redo();
        ctx.request_repaint();
    }
    vsep(&mut left);

    // Scinder.
    let can_split = state.selected_placement_id.is_some();
    if left.add_enabled(can_split, egui::Button::new("✂ Scinder")).clicked() {
        split_selected_placement(document, state, playhead_us);
    }
    // Aimant.
    let snap_label = if state.timeline_snapping { "🧲 Aimant" } else { "🧲 Aimant" };
    let snap_btn = left.add(egui::Button::new(snap_label));
    if snap_btn.clicked() {
        state.timeline_snapping = !state.timeline_snapping;
        ctx.request_repaint();
    }
    if state.timeline_snapping {
        // highlight via background not easily; leave as is
    }
    // Supprimer.
    if left.button("🗑").clicked() && state.selected_placement_id.is_some() {
        if let Some(id) = state.selected_placement_id.take() {
            document.placements.retain(|p| p.placement_id != id);
            state.selected_candidate_id = None;
            mark_dirty(state);
        }
    }

    // Zone droite : zoom, transfert, pip.
    let right_rect = if compact {
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + rect.height() * 0.5),
            egui::vec2(width, rect.height() * 0.5),
        )
    } else {
        egui::Rect::from_min_size(
            egui::pos2(rect.right() - width * 0.4, rect.top()),
            egui::vec2(width * 0.4, rect.height()),
        )
    };
    let mut right = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
    right.add_space(6.0);

    // PiP toggle.
    let pip_label = if state.timeline_pip_open { "⧉ Aperçu (PiP)" } else { "⧉ Aperçu (PiP)" };
    if right.button(pip_label).clicked() {
        state.timeline_pip_open = !state.timeline_pip_open;
        ctx.request_repaint();
    }

    // Transfert.
    super::render_global_transfer_controls(&mut right, state, document, ctx);

    // Zoom.
    if right.small_button("Tout voir").clicked() {
        let avail = 800.0; // approximate
        state.timeline_pixels_per_second =
            ((avail - 220.0 - 20.0) / (timeline_end_us.max(10_000_000) as f32 / 1_000_000.0))
                .clamp(MIN_SCALE, MAX_SCALE);
        ctx.request_repaint();
    }
    if right.small_button("＋").clicked() {
        state.timeline_pixels_per_second =
            (state.timeline_pixels_per_second * 1.25).clamp(MIN_SCALE, MAX_SCALE);
        ctx.request_repaint();
    }
    if right.small_button("−").clicked() {
        state.timeline_pixels_per_second =
            (state.timeline_pixels_per_second / 1.25).clamp(MIN_SCALE, MAX_SCALE);
        ctx.request_repaint();
    }
    right.add_sized(
        [if compact { 96.0 } else { 140.0 }, 18.0],
        egui::Slider::new(&mut state.timeline_pixels_per_second, MIN_SCALE..=MAX_SCALE)
            .logarithmic(true)
            .show_value(false),
    );
    right.label(
        egui::RichText::new(format!("{:.0}%", state.timeline_pixels_per_second / 0.72 * 100.0))
            .size(10.0)
            .color(TEXT_MUTED),
    );
}

fn vsep(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 18.0), egui::Sense::hover());
    ui.painter().line_segment(
        [egui::pos2(rect.center().x, rect.top()), egui::pos2(rect.center().x, rect.bottom())],
        egui::Stroke::new(1.0, SEPARATOR),
    );
}

fn split_selected_placement(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    playhead_us: i64,
) {
    let Some(id) = state.selected_placement_id.clone() else {
        return;
    };
    let Some(idx) = document.placements.iter().position(|p| p.placement_id == id) else {
        return;
    };
    let placement = document.placements[idx].clone();
    if playhead_us <= placement.start_us || playhead_us >= placement.end_us {
        return;
    }
    // Split into two.
    let first_end = playhead_us;
    let second_start = playhead_us;
    let duration = placement.end_us - placement.start_us;
    let first_duration = first_end - placement.start_us;
    let second_duration = placement.end_us - second_start;
    let source_split = placement.source_in_us + first_duration;
    document.placements[idx].end_us = first_end;
    let mut second = placement.clone();
    second.placement_id = uuid::Uuid::new_v4().to_string();
    second.start_us = second_start;
    second.end_us = placement.start_us + duration; // keep original end? adjust
    second.end_us = placement.end_us;
    second.source_in_us = source_split;
    // Actually set correctly:
    second.start_us = second_start;
    second.end_us = placement.end_us;
    second.source_in_us = source_split;
    let _ = (first_duration, second_duration);
    document.placements.push(second);
    state.selected_placement_id = Some(document.placements.last().unwrap().placement_id.clone());
    mark_dirty(state);
}

fn format_timecode_us(time_us: i64) -> String {
    let total_seconds = (time_us.max(0) / 1_000_000) as u64;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    let frames = ((time_us.max(0) % 1_000_000) * 30 / 1_000_000) as u64;
    format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}")
}
