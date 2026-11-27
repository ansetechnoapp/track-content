//! Peintre natif egui pour le DSL déclaratif `VectorRig v1` et les widgets HTML paramétrés.

use eframe::egui;

use crate::editing_studio::vector_rig::{HtmlWidgetSpec, VectorRigElement, VectorRigSpec};
use crate::editing_studio::{TextClipBoxStyle, parse_color};

const DARK_SURFACE: egui::Color32 = egui::Color32::from_rgb(10, 12, 16);

fn resolve_color(
    token: Option<&str>,
    accent: egui::Color32,
    surface: egui::Color32,
    border: egui::Color32,
    fallback: egui::Color32,
) -> Option<egui::Color32> {
    let raw = token?.trim();
    match raw {
        "none" => None,
        "accent" => Some(accent),
        "surface" => Some(surface),
        "border" => Some(border),
        "text" | "secondary" => Some(egui::Color32::from_rgb(242, 244, 247)),
        hex => parse_color(hex)
            .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
            .or(Some(fallback)),
    }
}

fn fade(color: egui::Color32, alpha: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (f32::from(color.a()) * alpha.clamp(0.0, 1.0)) as u8,
    )
}

fn blend(from: egui::Color32, to: egui::Color32, amount: f32) -> egui::Color32 {
    let amount = amount.clamp(0.0, 1.0);
    let channel = |start: u8, end: u8| {
        (f32::from(start) + (f32::from(end) - f32::from(start)) * amount).round() as u8
    };
    egui::Color32::from_rgba_unmultiplied(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
        channel(from.a(), to.a()),
    )
}

fn ease_out(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn map_x(rect: egui::Rect, pct: f32) -> f32 {
    rect.left() + rect.width() * (pct / 100.0)
}

fn map_y(rect: egui::Rect, pct: f32) -> f32 {
    rect.top() + rect.height() * (pct / 100.0)
}

fn rounded_rect_polygon(rect: egui::Rect, radius: f32, rotation_degrees: f32) -> Vec<egui::Pos2> {
    let center = rect.center();
    let half = rect.size() * 0.5;
    let radius = radius.clamp(0.0, half.x.min(half.y));
    let angle = rotation_degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let mut points = Vec::with_capacity(20);

    for (corner_x, corner_y, start_angle) in [
        (
            half.x - radius,
            -half.y + radius,
            -std::f32::consts::FRAC_PI_2,
        ),
        (half.x - radius, half.y - radius, 0.0),
        (
            -half.x + radius,
            half.y - radius,
            std::f32::consts::FRAC_PI_2,
        ),
        (-half.x + radius, -half.y + radius, std::f32::consts::PI),
    ] {
        for step in 0..=4 {
            let theta = start_angle + std::f32::consts::FRAC_PI_2 * step as f32 / 4.0;
            let local_x = corner_x + radius * theta.cos();
            let local_y = corner_y + radius * theta.sin();
            points.push(egui::pos2(
                center.x + local_x * cos - local_y * sin,
                center.y + local_x * sin + local_y * cos,
            ));
        }
    }
    points
}

pub fn paint_vector_rig(
    painter: &egui::Painter,
    rect: egui::Rect,
    rig: &VectorRigSpec,
    style: &TextClipBoxStyle,
    accent: egui::Color32,
    progress: f32,
    intro: f32,
) {
    if !rect.is_finite() || rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let scale = ((rect.width() * rect.height()).sqrt() / 200.0).clamp(0.35, 3.0);
    let surface = style
        .background_color_hex
        .as_deref()
        .and_then(parse_color)
        .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
        .unwrap_or(DARK_SURFACE);
    let border = style
        .border_color_hex
        .as_deref()
        .and_then(parse_color)
        .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
        .unwrap_or(accent);

    for element in &rig.elements {
        match element {
            VectorRigElement::Rect {
                x,
                y,
                w,
                h,
                rx,
                fill,
                stroke,
                stroke_width,
                alpha,
            } => {
                let a = alpha.evaluate(progress, intro);
                let x0 = map_x(rect, x.evaluate(progress, intro));
                let y0 = map_y(rect, y.evaluate(progress, intro));
                let rw = rect.width() * (w.evaluate(progress, intro) / 100.0).max(0.0);
                let rh = rect.height() * (h.evaluate(progress, intro) / 100.0).max(0.0);
                let r = egui::Rect::from_min_size(egui::pos2(x0, y0), egui::vec2(rw, rh));
                let radius = egui::CornerRadius::same((*rx * scale).clamp(0.0, 255.0) as u8);
                if let Some(fill_col) =
                    resolve_color(fill.as_deref(), accent, surface, border, surface)
                {
                    painter.rect_filled(r, radius, fade(fill_col, a));
                }
                if let Some(stroke_col) =
                    resolve_color(stroke.as_deref(), accent, surface, border, border)
                    && *stroke_width > 0.0
                {
                    painter.rect_stroke(
                        r,
                        radius,
                        egui::Stroke::new((*stroke_width * scale).max(0.6), fade(stroke_col, a)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            VectorRigElement::Circle {
                cx,
                cy,
                r,
                fill,
                stroke,
                stroke_width,
                alpha,
            } => {
                let a = alpha.evaluate(progress, intro);
                let center = egui::pos2(
                    map_x(rect, cx.evaluate(progress, intro)),
                    map_y(rect, cy.evaluate(progress, intro)),
                );
                let radius = rect.width().min(rect.height())
                    * (r.evaluate(progress, intro) / 100.0).max(0.0);
                if let Some(fill_col) =
                    resolve_color(fill.as_deref(), accent, surface, border, accent)
                {
                    painter.circle_filled(center, radius, fade(fill_col, a));
                }
                if let Some(stroke_col) =
                    resolve_color(stroke.as_deref(), accent, surface, border, border)
                    && *stroke_width > 0.0
                {
                    painter.circle_stroke(
                        center,
                        radius,
                        egui::Stroke::new((*stroke_width * scale).max(0.6), fade(stroke_col, a)),
                    );
                }
            }
            VectorRigElement::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
                alpha,
            } => {
                let a = alpha.evaluate(progress, intro);
                let p1 = egui::pos2(
                    map_x(rect, x1.evaluate(progress, intro)),
                    map_y(rect, y1.evaluate(progress, intro)),
                );
                let p2 = egui::pos2(
                    map_x(rect, x2.evaluate(progress, intro)),
                    map_y(rect, y2.evaluate(progress, intro)),
                );
                if let Some(stroke_col) =
                    resolve_color(stroke.as_deref(), accent, surface, border, border)
                {
                    painter.line_segment(
                        [p1, p2],
                        egui::Stroke::new((*stroke_width * scale).max(0.6), fade(stroke_col, a)),
                    );
                }
            }
            VectorRigElement::Grid {
                x,
                y,
                w,
                h,
                cols,
                rows,
                gap,
                rx,
                fill,
                wave_fill,
                center_fill,
                settle_fill,
                active_fill,
                active_col,
                active_row,
                center_band_size,
                wave_scale_min,
                wave_rotation_degrees,
                wave_phase_offset,
                settle_start,
                settle_end,
                skip_intro,
                wave_speed,
            } => {
                let cols_f = f32::from((*cols).max(1));
                let rows_f = f32::from((*rows).max(1));
                let gx = map_x(rect, *x);
                let gy = map_y(rect, *y);
                let gw = rect.width() * (*w / 100.0);
                let gh = rect.height() * (*h / 100.0);
                let cell_w = (gw - *gap * (cols_f - 1.0) * rect.width() / 100.0) / cols_f;
                let cell_h = (gh - *gap * (rows_f - 1.0) * rect.height() / 100.0) / rows_f;
                let step_x = cell_w + (*gap * rect.width() / 100.0);
                let step_y = cell_h + (*gap * rect.height() / 100.0);
                let base_col = resolve_color(fill.as_deref(), accent, surface, border, accent)
                    .unwrap_or(accent);
                let hi_col =
                    resolve_color(active_fill.as_deref(), accent, surface, border, base_col)
                        .unwrap_or(base_col);
                let wave_col = wave_fill.as_deref().and_then(|token| {
                    resolve_color(Some(token), accent, surface, border, base_col)
                });
                let center_col = center_fill.as_deref().and_then(|token| {
                    resolve_color(Some(token), accent, surface, border, base_col)
                });
                let radius_px = (*rx * scale).clamp(0.0, 255.0);
                let radius = egui::CornerRadius::same(radius_px as u8);
                let center_span = center_band_size.as_ref().copied().unwrap_or(0);
                let (center_col_start, center_col_end) = if center_span > 0 {
                    let span = center_span.min(*cols);
                    let start = (*cols - span) / 2;
                    (start, start + span - 1)
                } else {
                    ((cols.saturating_sub(1)) / 2, *cols / 2)
                };
                let (center_row_start, center_row_end) = if center_span > 0 {
                    let span = center_span.min(*rows);
                    let start = (*rows - span) / 2;
                    (start, start + span - 1)
                } else {
                    ((rows.saturating_sub(1)) / 2, *rows / 2)
                };
                let uses_aligned_wave_center = center_band_size.is_some()
                    || wave_scale_min.is_some()
                    || wave_rotation_degrees.abs() > 0.0
                    || wave_phase_offset.abs() > 0.0;
                let wave_center_col = if uses_aligned_wave_center {
                    (cols_f - 1.0) * 0.5
                } else {
                    cols_f * 0.5
                };
                let wave_center_row = if uses_aligned_wave_center {
                    (rows_f - 1.0) * 0.5
                } else {
                    rows_f * 0.5
                };
                let settle = match (settle_start, settle_end) {
                    (Some(start), Some(end)) => {
                        let t = ((progress - *start) / (*end - *start)).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    }
                    _ => 0.0,
                };
                let settled_color = settle_fill
                    .as_ref()
                    .and_then(|value| {
                        resolve_color(Some(value.as_str()), accent, surface, border, base_col)
                    })
                    .or(wave_col)
                    .unwrap_or(base_col);
                let intro_scale = if *skip_intro { 1.0 } else { ease_out(intro) };
                for r_idx in 0..*rows {
                    for c_idx in 0..*cols {
                        let is_center = active_col.is_some_and(|ac| ac == c_idx)
                            && active_row.is_some_and(|ar| ar == r_idx);
                        let is_center_band = c_idx >= center_col_start
                            && c_idx <= center_col_end
                            && r_idx >= center_row_start
                            && r_idx <= center_row_end;
                        let dist = ((f32::from(c_idx) - wave_center_col).powi(2)
                            + (f32::from(r_idx) - wave_center_row).powi(2))
                        .sqrt();
                        let phase = progress * std::f32::consts::TAU * *wave_speed
                            + *wave_phase_offset
                            - dist * 0.7;
                        let wave = 0.55 + 0.45 * phase.sin();
                        let pulse = 0.5 - 0.5 * phase.cos();
                        let wave_blend = ((wave - 0.25) / 0.65).clamp(0.0, 1.0);
                        let animated_scale = if let Some(min_scale) = wave_scale_min {
                            (1.0 - (1.0 - min_scale) * pulse) * intro_scale
                        } else if is_center {
                            0.45 + 0.55 * wave
                        } else {
                            (0.65 + 0.35 * wave) * intro_scale
                        };
                        let s = animated_scale * (1.0 - settle) + settle;
                        let cx = gx + f32::from(c_idx) * step_x + cell_w * 0.5;
                        let cy = gy + f32::from(r_idx) * step_y + cell_h * 0.5;
                        let cell_rect = egui::Rect::from_center_size(
                            egui::pos2(cx, cy),
                            egui::vec2((cell_w * s).max(1.0), (cell_h * s).max(1.0)),
                        );
                        let animated_color = if is_center {
                            hi_col
                        } else if is_center_band {
                            center_col.unwrap_or_else(|| {
                                wave_col.map_or(base_col, |highlight| {
                                    blend(base_col, highlight, wave_blend)
                                })
                            })
                        } else {
                            wave_col.map_or(base_col, |highlight| {
                                blend(base_col, highlight, wave_blend)
                            })
                        };
                        let cell_color = blend(animated_color, settled_color, settle);
                        let cell_alpha = (0.35 + 0.65 * wave) * (1.0 - settle) + settle;
                        let cell_fill = fade(cell_color, cell_alpha);
                        let rotation = *wave_rotation_degrees * pulse * (1.0 - settle);
                        if rotation.abs() < 0.001 {
                            painter.rect_filled(cell_rect, radius, cell_fill);
                        } else {
                            painter.add(egui::Shape::convex_polygon(
                                rounded_rect_polygon(cell_rect, radius_px, rotation),
                                cell_fill,
                                egui::Stroke::NONE,
                            ));
                        }
                    }
                }
            }
            VectorRigElement::Bars {
                x,
                y,
                w,
                h,
                count,
                gap,
                orientation,
                mode,
                fill,
                track_fill,
                rx,
                values,
            } => {
                let n = usize::from((*count).max(1));
                let bx = map_x(rect, *x);
                let by = map_y(rect, *y);
                let bw = rect.width() * (*w / 100.0);
                let bh = rect.height() * (*h / 100.0);
                let bar_col = resolve_color(fill.as_deref(), accent, surface, border, accent)
                    .unwrap_or(accent);
                let track_col =
                    resolve_color(track_fill.as_deref(), accent, surface, border, surface)
                        .unwrap_or(surface);
                let radius = egui::CornerRadius::same((*rx * scale).clamp(0.0, 255.0) as u8);
                let is_waveform = mode == "waveform";
                let vertical = orientation == "vertical" || is_waveform;
                for idx in 0..n {
                    let target = values.get(idx).copied().unwrap_or(0.65);
                    let anim_val = if is_waveform {
                        (0.2 + 0.75 * ((progress * 18.0 + idx as f32 * 0.85).sin().abs()) * target)
                            .clamp(0.08, 1.0)
                    } else {
                        (target * ease_out((intro * 1.25 - idx as f32 * 0.08).clamp(0.0, 1.0)))
                            .clamp(0.0, 1.0)
                    };
                    if vertical {
                        let gap_px = *gap * rect.width() / 100.0;
                        let slot_w =
                            ((bw - gap_px * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
                        let sx = bx + idx as f32 * (slot_w + gap_px);
                        let fh = (bh * anim_val).max(2.0);
                        let fy = if is_waveform {
                            by + (bh - fh) * 0.5
                        } else {
                            by + bh - fh
                        };
                        painter.rect_filled(
                            egui::Rect::from_min_size(egui::pos2(sx, fy), egui::vec2(slot_w, fh)),
                            radius,
                            bar_col,
                        );
                    } else {
                        let gap_px = *gap * rect.height() / 100.0;
                        let slot_h =
                            ((bh - gap_px * (n.saturating_sub(1) as f32)) / n as f32).max(1.0);
                        let sy = by + idx as f32 * (slot_h + gap_px);
                        painter.rect_filled(
                            egui::Rect::from_min_size(egui::pos2(bx, sy), egui::vec2(bw, slot_h)),
                            radius,
                            fade(track_col, 0.75),
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_size(
                                egui::pos2(bx, sy),
                                egui::vec2((bw * anim_val).max(2.0), slot_h),
                            ),
                            radius,
                            bar_col,
                        );
                    }
                }
            }
            VectorRigElement::Nodes {
                x,
                y,
                w,
                h,
                count,
                orientation,
                node_rx,
                fill,
                stroke,
                accent: node_accent,
                pulse_speed,
            } => {
                let n = usize::from((*count).max(2));
                let nx = map_x(rect, *x);
                let ny = map_y(rect, *y);
                let nw = rect.width() * (*w / 100.0);
                let nh = rect.height() * (*h / 100.0);
                let node_fill = resolve_color(fill.as_deref(), accent, surface, border, surface)
                    .unwrap_or(surface);
                let node_stroke = resolve_color(stroke.as_deref(), accent, surface, border, border)
                    .unwrap_or(border);
                let pulse_col =
                    resolve_color(node_accent.as_deref(), accent, surface, border, accent)
                        .unwrap_or(accent);
                let radius = egui::CornerRadius::same((*node_rx * scale).clamp(0.0, 255.0) as u8);
                let vertical = orientation == "vertical";
                let active_pos = (progress * *pulse_speed).fract() * ((n - 1) as f32);
                for idx in 0..n {
                    let t = idx as f32 / ((n - 1) as f32);
                    let box_rect = if vertical {
                        let box_h = (nh / n as f32) * 0.62;
                        let cy = ny + box_h * 0.5 + t * (nh - box_h);
                        egui::Rect::from_center_size(
                            egui::pos2(nx + nw * 0.5, cy),
                            egui::vec2(nw * 0.82, box_h),
                        )
                    } else {
                        let box_w = (nw / n as f32) * 0.68;
                        let cx = nx + box_w * 0.5 + t * (nw - box_w);
                        egui::Rect::from_center_size(
                            egui::pos2(cx, ny + nh * 0.5),
                            egui::vec2(box_w, nh * 0.72),
                        )
                    };
                    if idx + 1 < n {
                        let next_t = (idx + 1) as f32 / ((n - 1) as f32);
                        let (from, to) = if vertical {
                            let box_h = (nh / n as f32) * 0.62;
                            (
                                egui::pos2(nx + nw * 0.5, box_rect.bottom()),
                                egui::pos2(
                                    nx + nw * 0.5,
                                    ny + box_h * 0.5 + next_t * (nh - box_h) - box_h * 0.5,
                                ),
                            )
                        } else {
                            let box_w = (nw / n as f32) * 0.68;
                            (
                                egui::pos2(box_rect.right(), ny + nh * 0.5),
                                egui::pos2(
                                    nx + box_w * 0.5 + next_t * (nw - box_w) - box_w * 0.5,
                                    ny + nh * 0.5,
                                ),
                            )
                        };
                        painter.line_segment(
                            [from, to],
                            egui::Stroke::new(1.5 * scale, fade(node_stroke, 0.55)),
                        );
                    }
                    let dist = (active_pos - idx as f32).abs();
                    let is_lit = dist < 0.7;
                    painter.rect_filled(box_rect, radius, node_fill);
                    painter.rect_stroke(
                        box_rect,
                        radius,
                        egui::Stroke::new(
                            (if is_lit { 2.2 } else { 1.1 }) * scale,
                            if is_lit {
                                pulse_col
                            } else {
                                fade(node_stroke, 0.5)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            VectorRigElement::Viewfinder {
                corner_size,
                stroke,
                stroke_width,
                rec_dot,
            } => {
                let col = resolve_color(stroke.as_deref(), accent, surface, border, accent)
                    .unwrap_or(accent);
                let sw = (*stroke_width * scale).max(1.0);
                let cw = rect.width() * (*corner_size / 100.0);
                let ch = rect.height() * (*corner_size / 100.0);
                let inset = rect.shrink2(egui::vec2(rect.width() * 0.04, rect.height() * 0.04));
                let s = egui::Stroke::new(sw, fade(col, ease_out(intro)));
                // 4 corner brackets
                painter.line_segment(
                    [inset.left_top(), inset.left_top() + egui::vec2(cw, 0.0)],
                    s,
                );
                painter.line_segment(
                    [inset.left_top(), inset.left_top() + egui::vec2(0.0, ch)],
                    s,
                );
                painter.line_segment(
                    [inset.right_top(), inset.right_top() - egui::vec2(cw, 0.0)],
                    s,
                );
                painter.line_segment(
                    [inset.right_top(), inset.right_top() + egui::vec2(0.0, ch)],
                    s,
                );
                painter.line_segment(
                    [
                        inset.left_bottom(),
                        inset.left_bottom() + egui::vec2(cw, 0.0),
                    ],
                    s,
                );
                painter.line_segment(
                    [
                        inset.left_bottom(),
                        inset.left_bottom() - egui::vec2(0.0, ch),
                    ],
                    s,
                );
                painter.line_segment(
                    [
                        inset.right_bottom(),
                        inset.right_bottom() - egui::vec2(cw, 0.0),
                    ],
                    s,
                );
                painter.line_segment(
                    [
                        inset.right_bottom(),
                        inset.right_bottom() - egui::vec2(0.0, ch),
                    ],
                    s,
                );
                if *rec_dot && ((progress * 6.0) as i32 % 2 == 0) {
                    painter.circle_filled(
                        inset.left_top() + egui::vec2(cw * 0.5, ch * 0.45),
                        (4.0 * scale).max(2.5),
                        egui::Color32::from_rgb(239, 68, 68),
                    );
                }
            }
            VectorRigElement::SplitBackdrop {
                split_percent,
                orientation,
                left_color,
                right_color,
            } => {
                let left = resolve_color(left_color.as_deref(), accent, surface, border, accent)
                    .unwrap_or(accent);
                let right = resolve_color(right_color.as_deref(), accent, surface, border, surface)
                    .unwrap_or(surface);
                let ratio = (*split_percent / 100.0).clamp(0.05, 0.95);
                if orientation == "vertical" {
                    let split_y = rect.top() + rect.height() * ratio;
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            rect.left_top(),
                            egui::pos2(rect.right(), split_y),
                        ),
                        egui::CornerRadius::ZERO,
                        left,
                    );
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(rect.left(), split_y),
                            rect.right_bottom(),
                        ),
                        egui::CornerRadius::ZERO,
                        right,
                    );
                } else {
                    let split_x = rect.left() + rect.width() * ratio;
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            rect.left_top(),
                            egui::pos2(split_x, rect.bottom()),
                        ),
                        egui::CornerRadius::ZERO,
                        left,
                    );
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(split_x, rect.top()),
                            rect.right_bottom(),
                        ),
                        egui::CornerRadius::ZERO,
                        right,
                    );
                }
            }
            VectorRigElement::Path {
                d,
                view_box,
                fill,
                stroke,
                stroke_width,
                line_cap: _,
                trim_start,
                trim_end,
                alpha,
            } => {
                let Ok(subpaths) = crate::editing_studio::svg_path::flatten_svg_path(d) else {
                    continue;
                };
                let a = alpha.evaluate(progress, intro);
                let vb = view_box.unwrap_or([0.0, 0.0, 100.0, 100.0]);
                let vw = vb[2].max(0.001);
                let vh = vb[3].max(0.001);
                let map_pt = |pt: [f32; 2]| {
                    egui::pos2(
                        rect.left() + ((pt[0] - vb[0]) / vw) * rect.width(),
                        rect.top() + ((pt[1] - vb[1]) / vh) * rect.height(),
                    )
                };
                if let Some(fill_col) =
                    resolve_color(fill.as_deref(), accent, surface, border, accent)
                {
                    let fill_col = fade(fill_col, a);
                    for sp in &subpaths {
                        if sp.closed && sp.points.len() >= 3 {
                            let pts: Vec<egui::Pos2> =
                                sp.points.iter().copied().map(map_pt).collect();
                            painter.add(egui::Shape::convex_polygon(
                                pts,
                                fill_col,
                                egui::Stroke::NONE,
                            ));
                        }
                    }
                }
                if let Some(stroke_col) =
                    resolve_color(stroke.as_deref(), accent, surface, border, border)
                    && *stroke_width > 0.0
                {
                    let ts = trim_start.evaluate(progress, intro).clamp(0.0, 1.0);
                    let te = trim_end.evaluate(progress, intro).clamp(0.0, 1.0);
                    let sliced = crate::editing_studio::svg_path::slice_subpaths(&subpaths, ts, te);
                    let egui_stroke =
                        egui::Stroke::new((*stroke_width * scale).max(0.6), fade(stroke_col, a));
                    for pts in sliced {
                        let mapped: Vec<egui::Pos2> = pts.into_iter().map(map_pt).collect();
                        painter.add(egui::Shape::line(mapped, egui_stroke));
                    }
                }
            }
        }
    }
}

/// Cartouche de secours pour une animation `CodeMotionSpec` dont la frame n'est pas
/// encore cachée : on n'affiche jamais le code source, seulement son identité et sa plage.
pub fn paint_code_motion_placeholder(
    painter: &egui::Painter,
    rect: egui::Rect,
    spec: &crate::editing_studio::CodeMotionSpec,
    accent: egui::Color32,
    start_us: i64,
    end_us: i64,
) {
    if !rect.is_finite() || rect.width() <= 2.0 || rect.height() <= 2.0 {
        return;
    }
    painter.rect_filled(rect, egui::CornerRadius::same(8), fade(DARK_SURFACE, 0.85));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(1.5, fade(accent, 0.8)),
        egui::StrokeKind::Inside,
    );
    let label = spec.badge_label.as_deref().unwrap_or("Motion déterministe");
    let label_size = (rect.height() * 0.14).clamp(11.0, 22.0);
    painter.text(
        rect.center() - egui::vec2(0.0, label_size * 0.6),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(label_size),
        accent,
    );
    painter.text(
        rect.center() + egui::vec2(0.0, label_size * 0.8),
        egui::Align2::CENTER_CENTER,
        &spec.runtime_version,
        egui::FontId::proportional((label_size * 0.7).clamp(9.0, 14.0)),
        fade(accent, 0.75),
    );
    painter.text(
        rect.center() + egui::vec2(0.0, label_size * 1.6),
        egui::Align2::CENTER_CENTER,
        format!(
            "{:.2} s - {:.2} s",
            start_us as f64 / 1_000_000.0,
            end_us as f64 / 1_000_000.0
        ),
        egui::FontId::proportional((label_size * 0.65).clamp(8.0, 12.0)),
        fade(accent, 0.65),
    );
}

pub fn paint_html_widget_placeholder(
    painter: &egui::Painter,
    rect: egui::Rect,
    widget: &HtmlWidgetSpec,
    accent: egui::Color32,
) {
    if !rect.is_finite() || rect.width() <= 2.0 || rect.height() <= 2.0 {
        return;
    }
    painter.rect_filled(rect, egui::CornerRadius::same(8), fade(DARK_SURFACE, 0.85));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(1.5, fade(accent, 0.8)),
        egui::StrokeKind::Inside,
    );
    let label = widget
        .badge_label
        .as_deref()
        .unwrap_or("Widget HyperFrames HTML/CSS");
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional((rect.height() * 0.14).clamp(11.0, 22.0)),
        accent,
    );
}
