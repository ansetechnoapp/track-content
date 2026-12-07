//! Primitives vectorielles de motion design dessinées par le lecteur natif.
//!
//! Chaque motif est déterministe : il ne dépend que de la boîte du clip, de la
//! progression du clip et d’un salage par index, jamais d’un aléatoire global.

use eframe::egui;

use crate::editing_studio::TextClipBoxStyle;
use crate::editing_studio::parse_color;

/// Inclinaison appliquée au badge néon et à son texte, en degrés.
pub const BADGE_TILT_DEGREES: f32 = -2.2;

const DARK_SURFACE: egui::Color32 = egui::Color32::from_rgb(10, 12, 16);

/// Braise commune aux trois moteurs (`#ffd166` côté PixiJS et HyperFrames).
const EMBER_AMBER: egui::Color32 = egui::Color32::from_rgb(255, 209, 102);

fn fade(color: egui::Color32, alpha: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * alpha.clamp(0.0, 1.0)) as u8,
    )
}

fn mix(a: egui::Color32, b: egui::Color32, amount: f32) -> egui::Color32 {
    let t = amount.clamp(0.0, 1.0);
    egui::Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

/// Bruit statique reproductible dans `0.0..1.0`, identique au rendu PixiJS et HyperFrames.
fn noise(index: u64, salt: u64) -> f32 {
    let angle =
        f64::from((index % 4096) as u32) * 12.9898 + f64::from((salt % 4096) as u32) * 78.233;
    let value = (angle.sin() * 43758.5453).fract();
    (if value < 0.0 { value + 1.0 } else { value }) as f32
}

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn rotate_point(center: egui::Pos2, point: egui::Pos2, radians: f32) -> egui::Pos2 {
    let (sin, cos) = (radians.sin(), radians.cos());
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    egui::pos2(
        center.x + dx * cos - dy * sin,
        center.y + dx * sin + dy * cos,
    )
}

fn cornered_style(style: &TextClipBoxStyle, scale: f32) -> egui::CornerRadius {
    egui::CornerRadius::same(
        (style.corner_radius_px.unwrap_or(0.0) * scale).clamp(0.0, 255.0) as u8,
    )
}

struct Ink {
    accent: egui::Color32,
    surface: egui::Color32,
    border: egui::Color32,
    width: f32,
}

impl Ink {
    fn new(style: &TextClipBoxStyle, text_color: egui::Color32, scale: f32) -> Self {
        let border = style
            .border_color_hex
            .as_deref()
            .and_then(parse_color)
            .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
            .unwrap_or(text_color);
        let surface = style
            .background_color_hex
            .as_deref()
            .and_then(parse_color)
            .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
            .unwrap_or(DARK_SURFACE);
        Self {
            accent: text_color,
            surface,
            border,
            width: (style.border_width_px.unwrap_or(1.5) * scale).max(0.6),
        }
    }

    fn stroke(&self, color: egui::Color32, multiplier: f32) -> egui::Stroke {
        egui::Stroke::new(self.width * multiplier, color)
    }
}

/// Texte substitué au texte écrit par le clip pendant l’introduction.
pub fn animated_text(pattern: &str, text: &str, intro_progress: f32) -> Option<String> {
    match pattern {
        "odometer_counter" => odometer_text(text, intro_progress),
        "typewriter_code" => typewriter_text(text, intro_progress),
        _ => None,
    }
}

/// Rotation propre au motif, appliquée au texte du clip.
pub fn text_angle_degrees(pattern: &str) -> Option<f32> {
    match pattern {
        "angled_neon_badge" => Some(BADGE_TILT_DEGREES),
        _ => None,
    }
}

fn odometer_text(text: &str, intro_progress: f32) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    if !chars.first().is_some_and(|ch| ch.is_ascii_digit())
        || !chars.last().is_some_and(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    #[derive(Clone, Copy)]
    enum Token {
        Digit,
        Separator(char),
    }
    let mut tokens = Vec::with_capacity(text.len());
    let mut digits = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            tokens.push(Token::Digit);
            digits.push(ch);
        } else if !digits.is_empty() {
            tokens.push(Token::Separator(ch));
        }
    }
    if digits.len() < 2 || digits.len() > 15 {
        return None;
    }
    let target: u128 = digits.parse().ok()?;
    let value = ((target as f64) * f64::from(ease_out_cubic(intro_progress))).round() as u128;
    let rendered = value.to_string();
    let offset = digits.len() - rendered.len();
    let mut next = 0usize;
    let mut out = String::with_capacity(text.len());
    for token in tokens {
        match token {
            Token::Digit => {
                let ch = if next < offset {
                    '0'
                } else {
                    rendered[next - offset..].chars().next().unwrap_or('0')
                };
                next += 1;
                out.push(ch);
            }
            Token::Separator(ch) => out.push(ch),
        }
    }
    Some(out)
}

fn typewriter_text(text: &str, intro_progress: f32) -> Option<String> {
    use unicode_segmentation::UnicodeSegmentation;
    if text.is_empty() {
        return None;
    }
    let graphemes: Vec<&str> = text.graphemes(true).collect();
    let shown = (graphemes.len() as f32 * intro_progress.clamp(0.0, 1.0)).round() as usize;
    let mut out = graphemes[..shown.min(graphemes.len())].concat();
    if shown < graphemes.len() {
        out.push('_');
    }
    Some(out)
}

/// Dessine le motif procédural dans la boîte du clip.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    painter: &egui::Painter,
    rect: egui::Rect,
    pattern: &str,
    style: &TextClipBoxStyle,
    text_color: egui::Color32,
    text: &str,
    progress: f32,
    intro_progress: f32,
) {
    if !rect.is_finite() || rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let scale = (rect.width() * rect.height()).sqrt() / 200.0;
    let ink = Ink::new(style, text_color, scale.clamp(0.35, 3.0));
    match pattern {
        "paper_grain_backdrop" => paper_grain(painter, rect, &ink, intro_progress),
        "angled_neon_badge" => neon_badge(painter, rect, &ink, intro_progress),
        "terminal_window" => terminal_window(painter, rect, style, &ink, intro_progress),
        "typewriter_code" => typewriter_gutter(painter, rect, &ink, intro_progress),
        "odometer_counter" => odometer_cells(painter, rect, &ink, text, intro_progress),
        "bezier_agent_tree" => bezier_tree(painter, rect, &ink, intro_progress),
        "node_step_card" => node_step_card(painter, rect, style, &ink, intro_progress),
        "tilt_3d_card" => tilt_card(painter, rect, &ink, progress, intro_progress),
        "sphere_card_mosaic" => sphere_mosaic(painter, rect, &ink, progress),
        "neural_network_mesh" => neural_mesh(painter, rect, &ink, progress, intro_progress),
        "ember_campfire_glow" => campfire(painter, rect, &ink, progress, intro_progress),
        "singularity_rays_curve" => singularity(painter, rect, &ink, progress, intro_progress),
        "chronology_axis_bar" => chronology_axis(painter, rect, &ink, intro_progress),
        _ => {}
    }
}

fn paper_grain(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, intro_progress: f32) {
    painter.rect_filled(rect, egui::CornerRadius::ZERO, ink.surface);
    let columns = 14u64;
    let rows = 14u64;
    for row in 0..rows {
        for column in 0..columns {
            let index = row * columns + column;
            let speckle = noise(index, 7);
            let gate = noise(index, 13);
            if gate < 0.62 {
                continue;
            }
            let x = rect.left() + rect.width() * ((column as f32 + speckle) / columns as f32);
            let y = rect.top() + rect.height() * ((row as f32 + gate) / rows as f32);
            let size = (1.0 + speckle * 2.0) * intro_progress.max(0.15);
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(size, size)),
                egui::CornerRadius::ZERO,
                fade(egui::Color32::WHITE, 0.05 + speckle * 0.07),
            );
        }
    }
    let center = rect.center();
    for step in 0..4 {
        let radius = rect.width().max(rect.height()) * (0.65 - step as f32 * 0.12);
        painter.circle_stroke(
            center,
            radius * intro_progress.max(0.2),
            ink.stroke(fade(ink.accent, 0.05), 0.8),
        );
    }
}

fn badge_polygon(rect: egui::Rect, inset: f32) -> Vec<egui::Pos2> {
    let center = rect.center();
    let inner = egui::Rect::from_center_size(
        center,
        egui::vec2(
            (rect.width() - inset).max(1.0),
            (rect.height() - inset).max(1.0),
        ),
    );
    [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
    ]
    .into_iter()
    .map(|point| rotate_point(center, point, BADGE_TILT_DEGREES.to_radians()))
    .collect()
}

fn neon_badge(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, intro_progress: f32) {
    let outer = badge_polygon(rect, 0.0);
    painter.add(egui::Shape::convex_polygon(
        outer.clone(),
        fade(ink.surface, 0.94),
        ink.stroke(ink.border, 1.4),
    ));
    for glow in 1..=2 {
        let inset = glow as f32 * 3.5;
        let ring = badge_polygon(rect, inset);
        painter.add(egui::Shape::convex_polygon(
            ring,
            egui::Color32::TRANSPARENT,
            ink.stroke(fade(ink.border, 0.45 / glow as f32), 0.9),
        ));
    }
    let center = rect.center();
    let tail = egui::pos2(
        center.x + rect.width() * 0.34,
        center.y + rect.height() * 0.28,
    );
    painter.line_segment(
        [
            rotate_point(
                center,
                egui::pos2(rect.left(), center.y),
                BADGE_TILT_DEGREES.to_radians(),
            ),
            rotate_point(center, tail, BADGE_TILT_DEGREES.to_radians()),
        ],
        ink.stroke(fade(ink.border, 0.7 * intro_progress), 0.7),
    );
}

fn terminal_window(
    painter: &egui::Painter,
    rect: egui::Rect,
    style: &TextClipBoxStyle,
    ink: &Ink,
    intro_progress: f32,
) {
    let radius = cornered_style(style, 1.0);
    painter.rect_filled(rect, radius, ink.surface);
    let header = egui::Rect::from_min_max(
        rect.left_top(),
        egui::pos2(
            rect.right(),
            rect.top() + (18.0 * (rect.height() / 220.0).max(0.6)),
        ),
    );
    painter.rect_filled(
        header,
        egui::CornerRadius {
            nw: radius.nw,
            ne: radius.ne,
            sw: 0,
            se: 0,
        },
        mix(ink.surface, ink.accent, 0.12),
    );
    for dot in 0..3 {
        painter.circle_filled(
            egui::pos2(
                header.left() + header.height() * (0.75 + dot as f32 * 0.85),
                header.center().y,
            ),
            header.height() * 0.16,
            fade(ink.accent, 0.45 + dot as f32 * 0.2),
        );
    }
    painter.rect_stroke(
        rect,
        radius,
        ink.stroke(ink.border, 1.2),
        egui::StrokeKind::Inside,
    );
    let scan = rect.top() + rect.height() * intro_progress;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 2.0, scan),
            egui::pos2(rect.right() - 2.0, scan),
        ],
        ink.stroke(fade(ink.accent, 0.18), 0.8),
    );
}

fn typewriter_gutter(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, intro_progress: f32) {
    let gutter = egui::pos2(rect.left() + rect.width() * 0.02, rect.top());
    painter.line_segment(
        [gutter, egui::pos2(gutter.x, rect.bottom())],
        ink.stroke(fade(ink.accent, 0.35), 0.8),
    );
    for line in 1..6 {
        let y = rect.top() + rect.height() * (line as f32 / 6.0);
        painter.line_segment(
            [egui::pos2(gutter.x - 3.0, y), egui::pos2(gutter.x + 3.0, y)],
            ink.stroke(fade(ink.accent, 0.25), 0.7),
        );
    }
    let underline = egui::pos2(
        rect.left() + rect.width() * intro_progress,
        rect.bottom() - 1.0,
    );
    painter.line_segment(
        [egui::pos2(rect.left(), underline.y), underline],
        ink.stroke(fade(ink.accent, 0.55), 1.1),
    );
}

fn odometer_cells(
    painter: &egui::Painter,
    rect: egui::Rect,
    ink: &Ink,
    text: &str,
    intro_progress: f32,
) {
    let digits = text.chars().filter(|ch| ch.is_ascii_digit()).count().max(1);
    let cell = rect.width() / digits as f32;
    for index in 0..=digits {
        let x = rect.left() + cell * index as f32;
        let rolling = ((intro_progress * digits as f32) - index as f32).clamp(0.0, 1.0);
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + rect.height() * (0.5 - 0.5 * rolling)),
                egui::pos2(x, rect.bottom() - rect.height() * (0.5 - 0.5 * rolling)),
            ],
            ink.stroke(fade(ink.accent, 0.28 + 0.25 * rolling), 0.8),
        );
    }
    painter.line_segment(
        [
            egui::pos2(rect.left(), rect.bottom()),
            egui::pos2(rect.left() + rect.width() * intro_progress, rect.bottom()),
        ],
        ink.stroke(ink.accent, 1.6),
    );
}

fn cubic_at(points: [egui::Pos2; 4], t: f32) -> egui::Pos2 {
    let mt = 1.0 - t;
    let a = egui::pos2(
        points[0].x * mt + points[1].x * t,
        points[0].y * mt + points[1].y * t,
    );
    let b = egui::pos2(
        points[1].x * mt + points[2].x * t,
        points[1].y * mt + points[2].y * t,
    );
    let c = egui::pos2(
        points[2].x * mt + points[3].x * t,
        points[2].y * mt + points[3].y * t,
    );
    let d = egui::pos2(a.x * mt + b.x * t, a.y * mt + b.y * t);
    let e = egui::pos2(b.x * mt + c.x * t, b.y * mt + c.y * t);
    egui::pos2(d.x * mt + e.x * t, d.y * mt + e.y * t)
}

fn bezier_tree(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, intro_progress: f32) {
    let master = egui::pos2(rect.center().x, rect.top() + rect.height() * 0.08);
    let leaves = 6u64;
    for leaf in 0..leaves {
        let share = (leaf as f32 + 0.5) / leaves as f32;
        let target = egui::pos2(rect.left() + rect.width() * share, rect.bottom());
        let points = [
            master,
            egui::pos2(master.x, master.y + rect.height() * 0.45),
            egui::pos2(target.x, target.y - rect.height() * 0.45),
            target,
        ];
        let local = (intro_progress * 1.35 - share * 0.3).clamp(0.0, 1.0);
        if local <= 0.0 {
            continue;
        }
        let steps = 18;
        let mut previous = points[0];
        for step in 1..=steps {
            let t = (step as f32 / steps as f32) * local;
            let next = cubic_at(points, t);
            painter.line_segment([previous, next], ink.stroke(fade(ink.accent, 0.75), 1.0));
            previous = next;
        }
        painter.circle_filled(target, rect.height() * 0.035, fade(ink.accent, 0.9 * local));
    }
    painter.circle_filled(master, rect.height() * 0.06, ink.accent);
    painter.circle_stroke(
        master,
        rect.height() * (0.06 + 0.05 * intro_progress),
        ink.stroke(fade(ink.accent, 0.4 * (1.0 - intro_progress)), 1.0),
    );
}

fn node_step_card(
    painter: &egui::Painter,
    rect: egui::Rect,
    style: &TextClipBoxStyle,
    ink: &Ink,
    intro_progress: f32,
) {
    let radius = cornered_style(style, 1.0);
    painter.rect_filled(rect, radius, fade(ink.surface, 0.85));
    painter.rect_stroke(
        egui::Rect::from_min_size(
            rect.left_top(),
            egui::vec2(rect.width(), rect.height() * 0.16),
        ),
        egui::CornerRadius::ZERO,
        ink.stroke(fade(ink.accent, 0.8), 1.0),
        egui::StrokeKind::Inside,
    );
    let bullet = rect.height() * 0.24;
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left() - bullet * 1.8, rect.center().y - bullet / 2.0),
            egui::vec2(bullet, bullet),
        ),
        egui::CornerRadius::same(2),
        fade(ink.accent, intro_progress),
    );
    painter.rect_stroke(
        rect,
        radius,
        ink.stroke(fade(ink.accent, 0.7), 1.0),
        egui::StrokeKind::Inside,
    );
}

fn tilt_card(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, progress: f32, intro: f32) {
    let sway = (progress * std::f32::consts::TAU).sin() * 0.06;
    let center = rect.center();
    let corners = [
        egui::pos2(rect.left() + rect.width() * (0.06 + sway), rect.top()),
        egui::pos2(
            rect.right(),
            rect.top() + rect.height() * 0.10 * (1.0 - sway),
        ),
        egui::pos2(rect.right() - rect.width() * (0.06 + sway), rect.bottom()),
        egui::pos2(
            rect.left(),
            rect.bottom() - rect.height() * 0.10 * (1.0 - sway),
        ),
    ];
    let shadow = corners
        .iter()
        .map(|point| rotate_point(center, *point, sway * 0.4) + egui::vec2(6.0, 10.0))
        .collect();
    painter.add(egui::Shape::convex_polygon(
        shadow,
        fade(egui::Color32::BLACK, 0.45 * intro),
        egui::Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        corners.to_vec(),
        fade(ink.accent, 0.08),
        ink.stroke(fade(ink.accent, 0.85), 1.3),
    ));
    for row in 1..3 {
        let t = row as f32 / 3.0;
        let from = egui::pos2(
            corners[0].x + (corners[3].x - corners[0].x) * t,
            corners[0].y + (corners[3].y - corners[0].y) * t,
        );
        let to = egui::pos2(
            corners[1].x + (corners[2].x - corners[1].x) * t,
            corners[1].y + (corners[2].y - corners[1].y) * t,
        );
        painter.line_segment([from, to], ink.stroke(fade(ink.accent, 0.22), 0.8));
    }
}

fn sphere_mosaic(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, progress: f32) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.46;
    let spin = progress * std::f32::consts::TAU * 0.6;
    painter.circle_stroke(center, radius, ink.stroke(fade(ink.accent, 0.25), 0.9));
    for lat_index in 0..5i32 {
        let lat = (-60.0 + lat_index as f32 * 30.0).to_radians();
        for lon_index in 0..12i32 {
            let lon = (lon_index as f32 * 30.0).to_radians() + spin;
            let depth = lat.cos() * lon.cos();
            if depth <= 0.05 {
                continue;
            }
            let x = lat.cos() * lon.sin();
            let y = lat.sin();
            let size = radius * 0.13 * (0.55 + 0.45 * depth);
            let point = center + egui::vec2(x * radius, -y * radius);
            let card = egui::Rect::from_center_size(point, egui::vec2(size * 1.5, size));
            painter.rect_filled(
                card,
                egui::CornerRadius::same(2),
                fade(ink.accent, 0.15 + 0.55 * depth),
            );
        }
    }
}

fn neural_mesh(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, progress: f32, intro: f32) {
    let layers = [3usize, 5, 5, 2];
    let positions: Vec<Vec<egui::Pos2>> = layers
        .iter()
        .enumerate()
        .map(|(layer_index, count)| {
            (0..*count)
                .map(|node| {
                    egui::pos2(
                        rect.left()
                            + rect.width() * ((layer_index as f32 + 0.5) / layers.len() as f32),
                        rect.top() + rect.height() * ((node as f32 + 0.5) / *count as f32),
                    )
                })
                .collect()
        })
        .collect();
    for (layer_index, layer) in positions.iter().enumerate().take(positions.len() - 1) {
        let next = &positions[layer_index + 1];
        for (from_index, from) in layer.iter().enumerate() {
            for (to_index, to) in next.iter().enumerate() {
                let seed = noise((layer_index * 31 + from_index * 7 + to_index) as u64, 3);
                let live = (intro * 1.4 - layer_index as f32 * 0.2).clamp(0.0, 1.0);
                if seed > live {
                    continue;
                }
                let pulse = 0.18 + 0.5 * ((progress * 4.0 + seed * std::f32::consts::TAU).sin().abs());
                painter.line_segment(
                    [*from, *to],
                    ink.stroke(fade(ink.accent, pulse * live), 0.7),
                );
            }
        }
    }
    for layer in &positions {
        for node in layer {
            painter.circle_filled(*node, rect.height() * 0.022 + 1.5, ink.accent);
        }
    }
}

fn campfire(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, progress: f32, intro: f32) {
    let base = egui::pos2(rect.center().x, rect.bottom() - rect.height() * 0.12);
    for ring in 0..6 {
        let radius = rect.height() * (0.10 + ring as f32 * 0.11) * (0.6 + 0.4 * intro);
        painter.circle_filled(
            base,
            radius,
            fade(
                if ring % 2 == 1 {
                    EMBER_AMBER
                } else {
                    ink.accent
                },
                0.10,
            ),
        );
    }
    for log in 0..2 {
        let tilt: f32 = if log == 0 { 0.35 } else { -0.35 };
        let half = rect.width() * 0.18;
        let direction = egui::vec2(tilt.cos(), tilt.sin()) * half;
        painter.line_segment(
            [base - direction, base + direction],
            ink.stroke(fade(ink.surface, 0.9), 3.4),
        );
    }
    for ember in 0..22u64 {
        let phase = noise(ember, 21);
        let drift = noise(ember, 29) - 0.5;
        let travel = (progress * (0.35 + phase * 0.55) + phase) % 1.0;
        let x = base.x + drift * rect.width() * 0.35 + (travel * 22.0).sin() * 6.0;
        let y = base.y - travel * rect.height() * 0.95;
        let alpha = (1.0 - travel) * intro;
        painter.circle_filled(
            egui::pos2(x, y),
            1.0 + (1.0 - travel) * 2.2,
            fade(
                if travel > 0.5 {
                    ink.accent
                } else {
                    EMBER_AMBER
                },
                alpha * 0.9,
            ),
        );
    }
}

fn singularity(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, progress: f32, intro: f32) {
    let center = rect.center();
    let reach = rect.width().max(rect.height()) * 0.5;
    for ring in 0..4 {
        painter.circle_filled(
            center,
            reach * (0.06 + ring as f32 * 0.05) * intro,
            fade(ink.accent, 0.12),
        );
    }
    for ray in 0..28u64 {
        let angle = (ray as f32 / 28.0) * std::f32::consts::TAU;
        let wobble = 0.55 + 0.45 * (progress * 3.0 + ray as f32).sin().abs();
        let inner = reach * 0.12;
        let outer = reach * (0.35 + 0.65 * wobble) * intro;
        painter.line_segment(
            [
                center + egui::vec2(angle.cos() * inner, angle.sin() * inner),
                center + egui::vec2(angle.cos() * outer, angle.sin() * outer),
            ],
            ink.stroke(fade(ink.accent, 0.35 + 0.4 * wobble), 0.8),
        );
    }
    let steps = 40;
    let mut previous = None;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let growth = ((7.0 * t).exp() - 1.0) / (7.0f32.exp() - 1.0);
        let point = egui::pos2(
            rect.left() + rect.width() * t,
            rect.bottom() - rect.height() * growth * intro,
        );
        if let (Some(from), true) = (previous, t <= progress) {
            painter.line_segment([from, point], ink.stroke(ink.accent, 1.6));
        }
        previous = Some(point);
    }
}

fn chronology_axis(painter: &egui::Painter, rect: egui::Rect, ink: &Ink, intro: f32) {
    let y = rect.center().y;
    let head = rect.left() + rect.width() * intro;
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(head, y)],
        ink.stroke(ink.accent, 1.6),
    );
    for tick in 0..11u64 {
        let x = rect.left() + rect.width() * (tick as f32 / 10.0);
        if x > head {
            continue;
        }
        let tall = tick % 5 == 0;
        let half = rect.height() * if tall { 0.45 } else { 0.22 };
        painter.line_segment(
            [egui::pos2(x, y - half), egui::pos2(x, y + half)],
            ink.stroke(fade(ink.accent, if tall { 0.95 } else { 0.5 }), 1.0),
        );
        if tall {
            painter.circle_filled(egui::pos2(x, y), half * 0.35, fade(ink.accent, 0.9));
        }
    }
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(head, y - rect.height() * 0.4),
            egui::pos2(head + rect.height() * 0.5, y),
            egui::pos2(head, y + rect.height() * 0.4),
        ],
        ink.accent,
        egui::Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odometer_counts_up_with_the_target_separators() {
        let rolling = odometer_text("89,196", 0.0).unwrap();
        assert_eq!(rolling, "00,000");
        assert_eq!(odometer_text("89,196", 1.0).unwrap(), "89,196");
        let middle = odometer_text("47,152,463,253", 0.5).unwrap();
        assert_eq!(middle.chars().filter(|ch| *ch == ',').count(), 3);
        assert_eq!(middle.chars().filter(|ch| ch.is_ascii_digit()).count(), 11);
        assert!(middle.as_str() < "47,152,463,253");
        assert_eq!(
            odometer_text("47,152,463,253", 1.0).unwrap(),
            "47,152,463,253"
        );
        assert!(odometer_text("STEP 03/07", 0.5).is_none());
    }

    #[test]
    fn typewriter_reveals_graphemes_then_drops_the_caret() {
        assert_eq!(typewriter_text("migrate up", 0.0).unwrap(), "_");
        assert_eq!(typewriter_text("migrate up", 0.5).unwrap(), "migra_");
        assert_eq!(typewriter_text("migrate up", 1.0).unwrap(), "migrate up");
    }

    #[test]
    fn only_the_badge_tilts_its_own_text() {
        assert_eq!(
            text_angle_degrees("angled_neon_badge"),
            Some(BADGE_TILT_DEGREES)
        );
        assert_eq!(text_angle_degrees("terminal_window"), None);
    }

    fn motion_pattern_ids(source: &str) -> Vec<String> {
        let head = "const motionPatterns = new Set([";
        let start = source
            .find(head)
            .unwrap_or_else(|| panic!("Le registre des motifs motion est introuvable."))
            + head.len();
        let tail = source[start..]
            .find("])")
            .unwrap_or_else(|| panic!("Le registre des motifs motion est mal fermé."));
        source[start..start + tail]
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn the_two_web_engines_share_the_native_pattern_registry_and_badge_tilt() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let pixi = std::fs::read_to_string(
            manifest_dir.join("src/editing_studio/composition-renderer.js"),
        )
        .expect("Le moteur PixiJS est introuvable.");
        let hyperframes =
            std::fs::read_to_string(manifest_dir.join("../../tools/studio-hyperframes-scene.mjs"))
                .expect("Le moteur HyperFrames est introuvable.");
        let expected: Vec<String> = crate::editing_studio::SUPPORTED_PROCEDURAL_MOTION_PATTERNS
            .iter()
            .map(|pattern| (*pattern).to_owned())
            .collect();
        assert_eq!(motion_pattern_ids(&pixi), expected);
        assert_eq!(motion_pattern_ids(&hyperframes), expected);
        for source in [&pixi, &hyperframes] {
            assert!(
                source.contains("(-2.2 * Math.PI) / 180"),
                "L’inclinaison du badge doit rester identique au moteur natif."
            );
            assert!(
                source.contains("\"#0a0c10\""),
                "Le fond de repli des motifs doit rester celui du moteur natif."
            );
        }
        assert!(
            (f64::from(BADGE_TILT_DEGREES) + 2.2).abs() < 1e-6,
            "L’inclinaison native du badge diverge de celle des moteurs web."
        );
    }

    #[test]
    fn the_three_engines_share_the_motion_palette_and_the_sphere_card_ratio() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let own = std::fs::read_to_string(
            manifest_dir.join("src/editing_studio/native_playback/engine/motion_painter.rs"),
        )
        .expect("Le peintre motion natif est introuvable.");
        let pixi = std::fs::read_to_string(
            manifest_dir.join("src/editing_studio/composition-renderer.js"),
        )
        .expect("Le moteur PixiJS est introuvable.");
        let hyperframes =
            std::fs::read_to_string(manifest_dir.join("../../tools/studio-hyperframes-scene.mjs"))
                .expect("Le moteur HyperFrames est introuvable.");
        assert_eq!(
            (EMBER_AMBER.r(), EMBER_AMBER.g(), EMBER_AMBER.b()),
            (255, 209, 102),
            "La braise native doit rester #ffd166."
        );
        for source in [&pixi, &hyperframes] {
            assert!(
                source.contains("\"#ffd166\""),
                "La braise #ffd166 doit rester la même dans les trois moteurs."
            );
            assert!(
                source.contains("\"#ffffff\""),
                "Le grain du fond doit rester blanc dans les trois moteurs."
            );
            assert!(
                source.contains("size * 1.5"),
                "La carte de la mosaïque sphérique doit garder le même ratio."
            );
        }
        assert!(
            own.contains("size * 1.5") && own.contains("egui::Color32::WHITE"),
            "Le ratio de carte et le grain blanc du moteur natif ont changé de valeur."
        );
    }
}
