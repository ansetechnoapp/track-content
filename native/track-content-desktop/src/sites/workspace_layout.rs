pub(super) const COLUMN_GAP: f32 = 10.0;
pub(super) const TWO_COLUMN_MIN_WIDTH: f32 = 700.0;
const FAVORITES_COLUMN_RATIO: f32 = 0.38;
const FAVORITES_COLUMN_MAX_WIDTH: f32 = 360.0;

pub(super) fn column_widths(available_width: f32) -> Option<(f32, f32)> {
    if !available_width.is_finite() || available_width < TWO_COLUMN_MIN_WIDTH {
        return None;
    }

    let row_width = (available_width - COLUMN_GAP).max(0.0);
    let favorites_width = (row_width * FAVORITES_COLUMN_RATIO)
        .clamp(250.0, FAVORITES_COLUMN_MAX_WIDTH.min(row_width));
    Some((favorites_width, (row_width - favorites_width).max(0.0)))
}
