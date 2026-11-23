use super::egui;
use super::{ScriptVisualsUiState, TEXT_MUTED};
use crate::editing_studio::Workspace as StudioWorkspace;

pub(super) const PIP_WIDTH: f32 = 216.0;

pub(super) fn draw_pip_preview(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
) {
    if !state.timeline_pip_open {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, egui::Color32::from_rgb(18, 22, 30));
    painter.line_segment(
        [rect.left_top(), rect.left_bottom()],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(52, 62, 80)),
    );

    // En-tête.
    let header = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 24.0));
    painter.text(
        egui::pos2(header.left() + 8.0, header.center().y),
        egui::Align2::LEFT_CENTER,
        "Aperçu Vidéo (PiP)",
        egui::FontId::proportional(11.0),
        egui::Color32::WHITE,
    );
    let collapse_rect = egui::Rect::from_min_size(
        egui::pos2(header.right() - 70.0, header.top() + 4.0),
        egui::vec2(62.0, 16.0),
    );
    let collapse_resp = ui.interact(collapse_rect, egui::Id::new("pip-collapse"), egui::Sense::click());
    painter.rect_filled(collapse_rect, 4.0, egui::Color32::from_rgb(38, 46, 58));
    painter.text(
        collapse_rect.center(),
        egui::Align2::CENTER_CENTER,
        "⇲ Replier",
        egui::FontId::proportional(9.0),
        TEXT_MUTED,
    );
    if collapse_resp.clicked() {
        state.timeline_pip_open = false;
        ctx.request_repaint();
    }

    // Zone vidéo 16:9.
    let video_top = header.bottom() + 6.0;
    let video_height = 112.0;
    let video_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, video_top),
        egui::vec2(rect.width() - 16.0, video_height),
    );
    painter.rect_filled(video_rect, 4.0, egui::Color32::from_rgb(10, 13, 18));
    if let Some(composition) = workspace.composition.active.as_ref() {
        let aspect = composition.width.max(1) as f32 / composition.height.max(1) as f32;
        let avail_w = video_rect.width();
        let avail_h = video_rect.height();
        let (vw, vh) = if avail_w / avail_h > aspect {
            (avail_h * aspect, avail_h)
        } else {
            (avail_w, avail_w / aspect)
        };
        let video_area = egui::Rect::from_center_size(video_rect.center(), egui::vec2(vw, vh));
        let playhead_us = workspace.composition.playhead_us;
        let solo_track_id = workspace.composition.temporary_solo_track_id();
        workspace.player.paint_composition(
            &ui.painter_at(video_area),
            video_area,
            composition,
            playhead_us,
            solo_track_id,
        );
    }
    painter.rect_stroke(
        video_rect,
        4.0,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(52, 62, 80)),
        egui::StrokeKind::Inside,
    );
    // Timecode en surimpression.
    let tc = format_timecode_us(workspace.composition.playhead_us.max(0));
    painter.text(
        egui::pos2(video_rect.right() - 6.0, video_rect.bottom() - 6.0),
        egui::Align2::RIGHT_BOTTOM,
        tc,
        egui::FontId::monospace(9.0),
        egui::Color32::from_rgb(250, 202, 72),
    );

    // Métadonnées.
    let mut meta_y = video_rect.bottom() + 8.0;
    for line in [
        "Moteur : Composition SSOT",
        "Format : 1080p · 30 fps",
        "Transport : Synchronisé",
    ] {
        painter.text(
            egui::pos2(rect.left() + 8.0, meta_y),
            egui::Align2::LEFT_TOP,
            line,
            egui::FontId::proportional(9.0),
            TEXT_MUTED,
        );
        meta_y += 14.0;
    }

    // Bouton plein écran.
    let fs_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.bottom() - 28.0),
        egui::vec2(rect.width() - 16.0, 22.0),
    );
    let fs_resp = ui.interact(fs_rect, egui::Id::new("pip-fullscreen"), egui::Sense::click());
    painter.rect_filled(fs_rect, 4.0, egui::Color32::from_rgb(38, 46, 58));
    painter.text(
        fs_rect.center(),
        egui::Align2::CENTER_CENTER,
        "Plein écran ⤢",
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );
    if fs_resp.clicked() {
        ctx.request_repaint();
    }
}

fn format_timecode_us(time_us: i64) -> String {
    let total_seconds = (time_us.max(0) / 1_000_000) as u64;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    let frames = ((time_us.max(0) % 1_000_000) * 30 / 1_000_000) as u64;
    format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}")
}
