//! Unified mouse cursor resolution and visual affordance rendering for all Studio timelines.
//!
//! Provides consistent hover detection (TrimStart, TrimEnd, Body, etc.) and visual feedback
//! (CapCut-style edge highlights, ruler scrub guide lines, DaVinci-style delta pill) across
//! Montage vidéo, Audio, Texte, Visuels du script, and Frame sélectionnée.

use eframe::egui;
use super::editing_studio_theme::*;

/// Sub-zone hovered or interacted with on a clip or timeline element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineHoverZone {
    /// Left edge of the clip (In-point / TrimStart)
    TrimStart,
    /// Right edge of the clip (Out-point / TrimEnd)
    TrimEnd,
    /// Main body of the clip (horizontal/vertical drag)
    Body,
    /// No interactive zone
    None,
}

/// Contextual timeline mode or tool affecting cursor resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineCursorContext {
    /// Standard editing/selection mode
    Normal,
    /// A/B assembly selection mode
    AbAssembly { is_eligible: bool },
    /// Clip linking mode waiting for a target
    LinkPending { is_eligible_target: bool },
    /// Share / range selection mode
    RangeShare,
}

/// Parameters for testing cursor hit on a timeline clip.
#[derive(Clone, Copy, Debug)]
pub struct TimelineClipHitTest {
    pub clip_rect: egui::Rect,
    pub pointer_pos: Option<egui::Pos2>,
    pub handle_max_width: f32,
    pub can_trim_start: bool,
    pub can_trim_end: bool,
    pub is_locked: bool,
    pub is_read_only: bool,
    pub context: TimelineCursorContext,
}

/// Resolves the cursor icon and hover zone for a given clip hit test.
pub fn resolve_clip_cursor(hit_test: TimelineClipHitTest) -> (egui::CursorIcon, TimelineHoverZone) {
    let Some(pos) = hit_test.pointer_pos else {
        return (egui::CursorIcon::Default, TimelineHoverZone::None);
    };

    if !hit_test.clip_rect.contains(pos) {
        return (egui::CursorIcon::Default, TimelineHoverZone::None);
    }

    // Priority 1: Locked or read-only track/composition
    if hit_test.is_locked || hit_test.is_read_only {
        return (egui::CursorIcon::NotAllowed, TimelineHoverZone::Body);
    }

    // Priority 2: Specific active tool / modes
    match hit_test.context {
        TimelineCursorContext::AbAssembly { is_eligible } => {
            return if is_eligible {
                (egui::CursorIcon::PointingHand, TimelineHoverZone::Body)
            } else {
                (egui::CursorIcon::NotAllowed, TimelineHoverZone::Body)
            };
        }
        TimelineCursorContext::LinkPending { is_eligible_target } => {
            return if is_eligible_target {
                (egui::CursorIcon::PointingHand, TimelineHoverZone::Body)
            } else {
                (egui::CursorIcon::NotAllowed, TimelineHoverZone::Body)
            };
        }
        TimelineCursorContext::RangeShare => {
            return (egui::CursorIcon::PointingHand, TimelineHoverZone::Body);
        }
        TimelineCursorContext::Normal => {}
    }

    // Priority 3: Edge trim handles (Trim In / Trim Out)
    let handle_width = hit_test
        .handle_max_width
        .min(hit_test.clip_rect.width() * 0.25)
        .max(3.0);
    let dist_from_left = pos.x - hit_test.clip_rect.left();
    let dist_from_right = hit_test.clip_rect.right() - pos.x;

    if dist_from_left <= handle_width && hit_test.can_trim_start {
        (egui::CursorIcon::ResizeEast, TimelineHoverZone::TrimStart)
    } else if dist_from_right <= handle_width && hit_test.can_trim_end {
        (egui::CursorIcon::ResizeWest, TimelineHoverZone::TrimEnd)
    } else {
        (egui::CursorIcon::Grab, TimelineHoverZone::Body)
    }
}

/// Paints visual trim highlight on the clip edge when hovered (CapCut style).
pub fn paint_clip_trim_feedback(
    painter: &egui::Painter,
    clip_rect: egui::Rect,
    zone: TimelineHoverZone,
    accent_color: egui::Color32,
) {
    let (edge_rect, stroke_line) = match zone {
        TimelineHoverZone::TrimStart => {
            let r = egui::Rect::from_min_size(
                clip_rect.left_top(),
                egui::vec2(4.0, clip_rect.height()),
            );
            (r, [clip_rect.left_top(), clip_rect.left_bottom()])
        }
        TimelineHoverZone::TrimEnd => {
            let r = egui::Rect::from_min_size(
                egui::pos2((clip_rect.right() - 4.0).max(clip_rect.left()), clip_rect.top()),
                egui::vec2(4.0, clip_rect.height()),
            );
            (r, [clip_rect.right_top(), clip_rect.right_bottom()])
        }
        _ => return,
    };

    painter.rect_filled(edge_rect, egui::CornerRadius::same(1), alpha(accent_color, 90));
    painter.line_segment(stroke_line, egui::Stroke::new(2.0, accent_color));
}

/// Paints the ruler ghost guide line and floating timecode badge when hovering the ruler (CapCut style).
pub fn paint_ruler_scrub_indicator(
    ui: &egui::Ui,
    painter: &egui::Painter,
    ruler_rect: egui::Rect,
    timeline_bounds_rect: egui::Rect,
    pointer_pos: egui::Pos2,
    time_seconds: f64,
) {
    if !ruler_rect.contains(pointer_pos) {
        return;
    }

    let x = pointer_pos.x;
    // Vertical ghost guide line from top of ruler to bottom of timeline content
    painter.line_segment(
        [egui::pos2(x, ruler_rect.top()), egui::pos2(x, timeline_bounds_rect.bottom())],
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(70)),
    );

    // Floating timecode badge centered on ruler
    let time_text = format_timestamp_short(time_seconds);
    let font = mono_font(ui.ctx(), TEXT_MONO);
    let galley = painter.layout_no_wrap(time_text, font, egui::Color32::WHITE);
    let badge_rect = egui::Rect::from_center_size(
        egui::pos2(x, ruler_rect.top() + 6.0),
        galley.size() + egui::vec2(6.0, 2.0),
    );
    painter.rect_filled(badge_rect, egui::CornerRadius::same(2), egui::Color32::from_black_alpha(200));
    painter.galley(badge_rect.min + egui::vec2(3.0, 1.0), galley, egui::Color32::WHITE);
}

/// Paints a floating delta pill near the pointer when dragging or trimming a clip (DaVinci style).
pub fn paint_drag_delta_badge(
    painter: &egui::Painter,
    pointer_pos: egui::Pos2,
    delta_seconds: f64,
    has_collision: bool,
) {
    let sign = if delta_seconds >= 0.0 { "+" } else { "" };
    let text = format!("Δ {sign}{:.3}s", delta_seconds);
    let badge_pos = pointer_pos + egui::vec2(14.0, -18.0);
    let (bg, stroke) = if has_collision {
        (egui::Color32::from_rgb(180, 40, 40), egui::Color32::from_rgb(255, 100, 100))
    } else {
        (egui::Color32::from_black_alpha(220), ACCENT())
    };
    let font = egui::FontId::monospace(10.0);
    let galley = painter.layout_no_wrap(text, font, egui::Color32::WHITE);
    let rect = egui::Rect::from_min_size(badge_pos, galley.size() + egui::vec2(8.0, 4.0));
    painter.rect_filled(rect, egui::CornerRadius::same(3), bg);
    painter.rect_stroke(rect, egui::CornerRadius::same(3), egui::Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    painter.galley(rect.min + egui::vec2(4.0, 2.0), galley, egui::Color32::WHITE);
}

fn format_timestamp_short(seconds: f64) -> String {
    let s = seconds.max(0.0);
    let mins = (s / 60.0).floor() as u32;
    let rem_s = s % 60.0;
    format!("{mins:02}:{rem_s:05.2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_clip_cursor_detects_trim_edges() {
        let clip_rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(200.0, 40.0));

        // Left edge: TrimStart -> ResizeEast
        let (cursor, zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(104.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        assert_eq!(cursor, egui::CursorIcon::ResizeEast);
        assert_eq!(zone, TimelineHoverZone::TrimStart);

        // Right edge: TrimEnd -> ResizeWest
        let (cursor, zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(296.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        assert_eq!(cursor, egui::CursorIcon::ResizeWest);
        assert_eq!(zone, TimelineHoverZone::TrimEnd);

        // Center body: Body -> Grab
        let (cursor, zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(200.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        assert_eq!(cursor, egui::CursorIcon::Grab);
        assert_eq!(zone, TimelineHoverZone::Body);
    }

    #[test]
    fn resolve_clip_cursor_respects_lock_and_readonly() {
        let clip_rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(200.0, 40.0));

        // Locked
        let (cursor, zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(104.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: true,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        assert_eq!(cursor, egui::CursorIcon::NotAllowed);
        assert_eq!(zone, TimelineHoverZone::Body);

        // Read-only
        let (cursor, zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(200.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: true,
            context: TimelineCursorContext::Normal,
        });
        assert_eq!(cursor, egui::CursorIcon::NotAllowed);
        assert_eq!(zone, TimelineHoverZone::Body);
    }

    #[test]
    fn resolve_clip_cursor_respects_ab_and_link_modes() {
        let clip_rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(200.0, 40.0));

        // AB eligible -> PointingHand
        let (cursor, _) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(150.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: false,
            context: TimelineCursorContext::AbAssembly { is_eligible: true },
        });
        assert_eq!(cursor, egui::CursorIcon::PointingHand);

        // AB ineligible -> NotAllowed
        let (cursor, _) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: Some(egui::pos2(150.0, 60.0)),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: false,
            context: TimelineCursorContext::AbAssembly { is_eligible: false },
        });
        assert_eq!(cursor, egui::CursorIcon::NotAllowed);
    }
}
