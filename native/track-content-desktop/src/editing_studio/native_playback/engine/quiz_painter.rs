use eframe::egui;

use crate::editing_studio::{
    CanvasBackgroundMode, Composition, MediaFitMode, QuizClip, parse_color,
};

const DESIGN_WIDTH: f32 = 1080.0;
const DESIGN_HEIGHT: f32 = 1920.0;
const REVEAL_GREEN: egui::Color32 = egui::Color32::from_rgb(72, 213, 151);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(247, 251, 255);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(154, 176, 196);

pub(super) fn blur_video_frame_rgba(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Option<(u32, u32, Vec<u8>)> {
    if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
        return None;
    }
    let scale = (160.0 / width.max(height) as f32).min(1.0);
    let small_width = ((width as f32 * scale).round() as u32).max(1);
    let small_height = ((height as f32 * scale).round() as u32).max(1);
    let mut small = image::RgbaImage::new(small_width, small_height);
    for y in 0..small_height {
        let source_y = (((y as f64 + 0.5) * height as f64 / small_height as f64).floor() as u32)
            .min(height - 1);
        for x in 0..small_width {
            let source_x = (((x as f64 + 0.5) * width as f64 / small_width as f64).floor() as u32)
                .min(width - 1);
            let source_index = ((source_y as usize * width as usize) + source_x as usize) * 4;
            let pixel = rgba.get(source_index..source_index + 4)?;
            small.put_pixel(x, y, image::Rgba([pixel[0], pixel[1], pixel[2], pixel[3]]));
        }
    }
    let blurred = image::imageops::blur(&small, 2.5);
    Some((small_width, small_height, blurred.into_raw()))
}

pub(super) fn paint_quiz_clip(
    painter: &egui::Painter,
    viewport: egui::Rect,
    composition: &Composition,
    time_us: i64,
    clip: &QuizClip,
    clue_texture: Option<&egui::TextureHandle>,
    blur_texture: Option<&egui::TextureHandle>,
) {
    if !viewport.is_positive() || clip.duration_us <= 0 {
        return;
    }

    let local_us = time_us.saturating_sub(clip.start_us);
    if local_us < 0 || local_us >= clip.duration_us {
        return;
    }

    let background_mode = composition.canvas_background_mode(&clip.clip_id);
    let fit_mode = composition.media_fit_mode(&clip.clip_id);
    let clip_painter = painter.with_clip_rect(viewport);
    let animation = super::preview_animation(composition, &clip.clip_id, clip.start_us, time_us);

    if background_mode == CanvasBackgroundMode::Blur {
        if let Some(texture) = blur_texture {
            let blurred = opacity_painter(&clip_painter, animation.opacity * 0.6);
            super::paint_texture_fit(
                &blurred,
                viewport,
                texture,
                MediaFitMode::Cover,
                None,
                false,
            );
        } else {
            opacity_painter(&clip_painter, animation.opacity * 0.6).rect_filled(
                viewport,
                egui::CornerRadius::ZERO,
                quiz_color(&clip.background_color, [11, 32, 48]),
            );
        }
    } else if background_mode == CanvasBackgroundMode::SolidColor
        && let Some(color) = parse_color(composition.canvas_background_color(&clip.clip_id))
    {
        opacity_painter(&clip_painter, animation.opacity).rect_filled(
            viewport,
            egui::CornerRadius::ZERO,
            egui::Color32::from_rgb(color[0], color[1], color[2]),
        );
    }

    let fit_mode = if background_mode == CanvasBackgroundMode::Blur {
        MediaFitMode::Contain
    } else {
        fit_mode
    };
    let base_rect = quiz_canvas_rect(viewport, fit_mode);
    let center = base_rect.center()
        + egui::vec2(
            animation.position_x * viewport.width(),
            animation.position_y * viewport.height(),
        );
    let canvas_rect = egui::Rect::from_center_size(
        center,
        egui::vec2(
            base_rect.width() * animation.scale_x.max(0.0),
            base_rect.height() * animation.scale_y.max(0.0),
        ),
    );
    let scale = (canvas_rect.width() / DESIGN_WIDTH).max(0.0001);
    let content_shape_start = next_shape_index(&clip_painter);
    let local_seconds = local_us as f32 / 1_000_000.0;
    let timing = quiz_timing(clip.draft.duration_seconds as f32);
    let duration_seconds = timing.duration_seconds;
    let extended = timing.extended;
    let reveal = ease(local_seconds, timing.reveal_start, timing.reveal_end);
    let intro = ease(local_seconds, 0.0, 0.8);
    let clue_in = ease(local_seconds, 0.55, 1.35);
    let options_in = ease(local_seconds, 1.35, if extended { 2.25 } else { 2.1 });
    let timer_start = if extended { 2.25 } else { 2.1 };
    let timer_progress = ((local_seconds - timer_start)
        / (timing.reveal_start - timer_start).max(0.001))
    .clamp(0.0, 1.0);

    let mut animated = clip_painter.clone();
    animated.multiply_opacity(animation.opacity.clamp(0.0, 1.0));
    paint_quiz_canvas_background(&animated, canvas_rect, scale, clip);

    let point = |x: f32, y: f32| {
        egui::pos2(
            canvas_rect.left() + x * scale,
            canvas_rect.top() + y * scale,
        )
    };
    let sized_rect = |x: f32, y: f32, width: f32, height: f32| {
        egui::Rect::from_min_size(point(x, y), egui::vec2(width * scale, height * scale))
    };

    let header_painter = opacity_painter(&animated, intro);
    header_painter.circle_filled(
        point(78.0, 91.0),
        8.0 * scale,
        quiz_color(&clip.accent_color, [101, 230, 207]),
    );
    paint_quiz_text(
        &header_painter,
        "QUIZ EXPRESS",
        egui::Rect::from_min_size(point(101.0, 72.0), egui::vec2(540.0 * scale, 38.0 * scale)),
        21.0 * scale,
        quiz_color(&clip.accent_color, [101, 230, 207]),
        false,
    );
    let badge = sized_rect(850.0, 70.0, 154.0, 42.0);
    header_painter.rect_filled(
        badge,
        egui::CornerRadius::same((21.0 * scale).clamp(0.0, 255.0) as u8),
        egui::Color32::from_rgba_unmultiplied(
            clip_bg_rgb(clip)[0],
            clip_bg_rgb(clip)[1],
            clip_bg_rgb(clip)[2],
            185,
        ),
    );
    header_painter.rect_stroke(
        badge,
        egui::CornerRadius::same((21.0 * scale).clamp(0.0, 255.0) as u8),
        egui::Stroke::new(1.5 * scale, egui::Color32::from_white_alpha(55)),
        egui::StrokeKind::Inside,
    );
    paint_quiz_text(
        &header_painter,
        "01 / 01",
        egui::Rect::from_min_size(point(850.0, 75.0), egui::vec2(154.0 * scale, 31.0 * scale)),
        17.0 * scale,
        TEXT_MUTED,
        true,
    );

    let question_painter = opacity_painter(&animated, intro);
    let subject_rect = sized_rect(76.0, 146.0, 928.0, 34.0);
    let subject = if clip.draft.title.trim().is_empty() {
        "QUIZ"
    } else {
        clip.draft.title.trim()
    };
    paint_quiz_text(
        &question_painter,
        subject,
        subject_rect,
        18.0 * scale,
        quiz_color(&clip.accent_color, [101, 230, 207]),
        false,
    );
    let question_chars = clip.draft.question.chars().count();
    let question_size = if question_chars > 92 {
        36.0
    } else if question_chars > 58 {
        44.0
    } else if question_chars > 38 {
        52.0
    } else {
        61.0
    };
    paint_quiz_text(
        &question_painter,
        if clip.draft.question.trim().is_empty() {
            "Quel pays correspond à ce drapeau ?"
        } else {
            &clip.draft.question
        },
        sized_rect(76.0, 180.0, 928.0, 190.0),
        question_size * scale,
        TEXT_PRIMARY,
        false,
    );

    let clue_rect = sized_rect(130.0, 390.0, 820.0, 430.0);
    let clue_painter = opacity_painter(&animated, clue_in);
    paint_quiz_card(
        &clue_painter,
        clue_rect,
        egui::Color32::from_rgb(16, 29, 47),
        quiz_color(&clip.accent_color, [101, 230, 207]),
        3.0 * scale,
        34.0 * scale,
    );
    let inset = clue_rect.shrink(12.0 * scale);
    if let Some(texture) = clue_texture {
        super::paint_texture_fit(
            &clue_painter,
            inset,
            texture,
            MediaFitMode::Contain,
            None,
            false,
        );
    } else {
        let flag_rect = egui::Rect::from_center_size(
            clue_rect.center() + egui::vec2(0.0, 16.0 * scale),
            egui::vec2(690.0 * scale, 350.0 * scale),
        );
        super::paint_procedural_flag(&clue_painter, flag_rect, &clip.draft.country_id);
    }
    let clue_label = sized_rect(152.0, 405.0, 220.0, 31.0);
    clue_painter.rect_filled(
        clue_label,
        egui::CornerRadius::same((12.0 * scale).clamp(0.0, 255.0) as u8),
        egui::Color32::from_black_alpha(170),
    );
    paint_quiz_text(
        &clue_painter,
        "INDICE VISUEL",
        clue_label,
        17.0 * scale,
        TEXT_PRIMARY,
        false,
    );

    let instruction_alpha = (options_in * 1.4).clamp(0.0, 1.0);
    let instruction_painter = opacity_painter(&animated, instruction_alpha);
    paint_centered_quiz_text(
        &instruction_painter,
        "Observe les couleurs et choisis une réponse",
        point(540.0, 864.0),
        21.0 * scale,
        TEXT_MUTED,
        920.0 * scale,
    );

    let options = (0..3)
        .map(|index| {
            clip.draft
                .options
                .get(index)
                .map(String::as_str)
                .unwrap_or("Option")
        })
        .collect::<Vec<_>>();
    let correct_index = clip.draft.correct_index.min(2);
    let option_start = if extended { 930.0 } else { 930.0 };
    for index in 0..3 {
        let option_delay = index as f32 * 0.1;
        let option_alpha =
            ease(local_seconds, 1.35 + option_delay, 2.25 + option_delay).max(reveal);
        let correct = reveal > 0.1 && index == correct_index;
        let wrong = reveal > 0.1 && index != correct_index;
        let card_painter =
            opacity_painter(&animated, option_alpha * if wrong { 0.52 } else { 1.0 });
        let y = option_start + index as f32 * 124.0;
        let card = sized_rect(76.0, y, 928.0, 108.0);
        let shadow = card.translate(egui::vec2(0.0, 9.0 * scale));
        card_painter.rect_filled(
            shadow,
            egui::CornerRadius::same((24.0 * scale).clamp(0.0, 255.0) as u8),
            egui::Color32::from_black_alpha(72),
        );
        let card_fill = if correct {
            egui::Color32::from_rgba_unmultiplied(72, 213, 151, 31)
        } else if wrong {
            egui::Color32::from_rgba_unmultiplied(255, 111, 104, 10)
        } else {
            egui::Color32::from_rgb(16, 29, 47)
        };
        let card_stroke = if correct {
            REVEAL_GREEN
        } else if wrong {
            egui::Color32::from_rgb(255, 111, 104)
        } else {
            egui::Color32::from_white_alpha(40)
        };
        if correct {
            card_painter.rect_stroke(
                card.expand(6.0 * scale),
                egui::CornerRadius::same((28.0 * scale).clamp(0.0, 255.0) as u8),
                egui::Stroke::new(
                    5.0 * scale,
                    egui::Color32::from_rgba_unmultiplied(72, 213, 151, 95),
                ),
                egui::StrokeKind::Outside,
            );
        }
        paint_quiz_card(
            &card_painter,
            card,
            card_fill,
            card_stroke,
            if correct { 3.0 } else { 2.0 } * scale,
            24.0 * scale,
        );
        let badge_center = point(125.0, y + 54.0);
        card_painter.circle_filled(
            badge_center,
            29.0 * scale,
            if correct {
                REVEAL_GREEN
            } else if wrong {
                egui::Color32::from_rgba_unmultiplied(255, 111, 104, 110)
            } else {
                egui::Color32::from_rgb(20, 38, 58)
            },
        );
        paint_centered_quiz_text(
            &card_painter,
            &char::from(b'A' + index as u8).to_string(),
            badge_center,
            29.0 * scale,
            if correct {
                egui::Color32::from_rgb(8, 17, 31)
            } else {
                TEXT_PRIMARY
            },
            54.0 * scale,
        );
        paint_quiz_text(
            &card_painter,
            options[index],
            sized_rect(182.0, y + 23.0, 730.0, 67.0),
            31.0 * scale,
            TEXT_PRIMARY,
            false,
        );
        if correct {
            paint_centered_quiz_text(
                &card_painter,
                "✓",
                point(958.0, y + 54.0),
                36.0 * scale,
                REVEAL_GREEN,
                48.0 * scale,
            );
        }
    }

    let timer_rect = sized_rect(76.0, 1370.0, 928.0, 12.0);
    let timer_alpha = options_in.max(1.0 - reveal);
    let timer_painter = opacity_painter(&animated, timer_alpha);
    timer_painter.rect_filled(
        timer_rect,
        egui::CornerRadius::same((6.0 * scale).clamp(0.0, 255.0) as u8),
        egui::Color32::from_white_alpha(30),
    );
    let remaining_width = timer_rect.width() * (1.0 - timer_progress);
    paint_timer_gradient(
        &timer_painter,
        timer_rect,
        remaining_width,
        quiz_rgb(&clip.accent_color, [101, 230, 207]),
        quiz_rgb(&clip.secondary_color, [255, 209, 102]),
        scale,
    );
    let count = (3 - (timer_progress * 3.0).floor() as i32).clamp(1, 3);
    let countdown = if reveal > 0.05 {
        "RÉPONSE".to_owned()
    } else {
        format!("{count:02}")
    };
    paint_quiz_text(
        &timer_painter,
        &countdown,
        sized_rect(832.0, 1343.0, 172.0, 34.0),
        22.0 * scale,
        quiz_color(&clip.accent_color, [101, 230, 207]),
        true,
    );

    let bottom = sized_rect(76.0, 1540.0, 928.0, 164.0);
    if reveal <= 0.05 {
        let wait_painter = opacity_painter(&animated, options_in);
        paint_quiz_card(
            &wait_painter,
            bottom,
            egui::Color32::from_rgba_unmultiplied(16, 29, 47, 220),
            egui::Color32::from_white_alpha(34),
            2.0 * scale,
            26.0 * scale,
        );
        paint_quiz_text(
            &wait_painter,
            "Ta réponse ?",
            sized_rect(104.0, 1582.0, 365.0, 50.0),
            22.0 * scale,
            TEXT_MUTED,
            false,
        );
        paint_quiz_text(
            &wait_painter,
            "Le résultat arrive ensuite",
            sized_rect(505.0, 1582.0, 468.0, 50.0),
            20.0 * scale,
            quiz_color(&clip.accent_color, [101, 230, 207]),
            true,
        );
    } else {
        let answer_painter = opacity_painter(&animated, reveal);
        paint_quiz_card(
            &answer_painter,
            bottom,
            egui::Color32::from_rgba_unmultiplied(72, 213, 151, 22),
            REVEAL_GREEN,
            2.5 * scale,
            26.0 * scale,
        );
        let answer = options.get(correct_index).copied().unwrap_or("Option");
        paint_quiz_text(
            &answer_painter,
            &format!("BONNE RÉPONSE · {}", answer.to_uppercase()),
            sized_rect(104.0, 1564.0, 850.0, 44.0),
            20.0 * scale,
            REVEAL_GREEN,
            true,
        );
        paint_quiz_text(
            &answer_painter,
            if clip.draft.explanation.trim().is_empty() {
                "La réponse correcte est révélée."
            } else {
                &clip.draft.explanation
            },
            sized_rect(104.0, 1607.0, 850.0, 76.0),
            23.0 * scale,
            TEXT_PRIMARY,
            false,
        );
    }

    let cta_alpha = quiz_cta_alpha(local_seconds, timing);
    let cta_painter = opacity_painter(&animated, cta_alpha);
    let cta_y = point(76.0, 1810.0).y;
    let cta_x = point(76.0, 1810.0).x;
    let cta_width = 350.0 * scale;
    let cta_track =
        egui::Rect::from_min_size(egui::pos2(cta_x, cta_y), egui::vec2(cta_width, 7.0 * scale));
    cta_painter.rect_filled(
        cta_track,
        egui::CornerRadius::same((4.0 * scale).clamp(0.0, 255.0) as u8),
        egui::Color32::from_white_alpha(30),
    );
    cta_painter.rect_filled(
        egui::Rect::from_min_size(
            cta_track.min,
            egui::vec2(
                cta_width * (local_seconds / duration_seconds).clamp(0.0, 1.0),
                cta_track.height(),
            ),
        ),
        egui::CornerRadius::same((4.0 * scale).clamp(0.0, 255.0) as u8),
        quiz_color(&clip.accent_color, [101, 230, 207]),
    );
    let cta_text = if clip.cta_text.trim().is_empty() {
        "Tu avais bon ? Commente A, B ou C"
    } else {
        &clip.cta_text
    };
    paint_quiz_text(
        &cta_painter,
        cta_text,
        sized_rect(450.0, 1780.0, 554.0, 50.0),
        20.0 * scale,
        TEXT_MUTED,
        true,
    );

    let content_shape_end = next_shape_index(&clip_painter);
    rotate_shape_range(
        &clip_painter,
        content_shape_start,
        content_shape_end,
        canvas_rect.center(),
        animation.rotation_degrees,
    );
}

#[derive(Clone, Copy)]
struct QuizTiming {
    duration_seconds: f32,
    extended: bool,
    reveal_start: f32,
    reveal_end: f32,
    cta_start: f32,
    cta_end: f32,
}

fn quiz_timing(requested_duration_seconds: f32) -> QuizTiming {
    let duration_seconds = requested_duration_seconds.max(1.0);
    let extended = duration_seconds >= 8.0;
    let reveal_start = if extended {
        5.8_f32.max(duration_seconds - 3.2)
    } else {
        3.45_f32.max(duration_seconds - 1.55)
    };
    let reveal_end = (duration_seconds - 0.65).min(reveal_start + 0.85);
    let explanation_start = (reveal_end - 0.15).min(reveal_start + 0.58);
    let cta_start = if extended {
        (explanation_start + 0.75).max(duration_seconds - 1.15)
    } else {
        (explanation_start + 0.3).max(duration_seconds - 0.55)
    };
    QuizTiming {
        duration_seconds,
        extended,
        reveal_start,
        reveal_end,
        cta_start,
        cta_end: (cta_start + 0.2).max(duration_seconds - 0.15),
    }
}

fn quiz_cta_alpha(local_seconds: f32, timing: QuizTiming) -> f32 {
    ease(local_seconds, timing.cta_start, timing.cta_end).max(ease(
        local_seconds,
        timing.reveal_start,
        timing.reveal_end,
    ))
}

fn next_shape_index(painter: &egui::Painter) -> egui::layers::ShapeIdx {
    painter.ctx().graphics(|layers| {
        layers
            .get(painter.layer_id())
            .map_or(egui::layers::ShapeIdx(0), |shapes| shapes.next_idx())
    })
}

fn rotate_shape_range(
    painter: &egui::Painter,
    start: egui::layers::ShapeIdx,
    end: egui::layers::ShapeIdx,
    center: egui::Pos2,
    rotation_degrees: f32,
) {
    if rotation_degrees.abs() <= f32::EPSILON || end.0 <= start.0 {
        return;
    }
    let angle = rotation_degrees.to_radians();
    let rotation = egui::emath::Rot2::from_angle(angle);
    painter.ctx().graphics_mut(|layers| {
        let Some(shapes) = layers.get_mut(painter.layer_id()) else {
            return;
        };
        for index in start.0..end.0 {
            shapes.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                clipped.shape = rotate_shape(clipped.shape.clone(), center, rotation, angle);
            });
        }
    });
}

fn rotate_position(
    position: egui::Pos2,
    center: egui::Pos2,
    rotation: egui::emath::Rot2,
) -> egui::Pos2 {
    center + rotation * (position - center)
}

fn rotate_shape(
    shape: egui::epaint::Shape,
    center: egui::Pos2,
    rotation: egui::emath::Rot2,
    angle: f32,
) -> egui::epaint::Shape {
    use egui::epaint::Shape;

    match shape {
        Shape::Noop => Shape::Noop,
        Shape::Vec(mut shapes) => {
            for shape in &mut shapes {
                *shape = rotate_shape(shape.clone(), center, rotation, angle);
            }
            Shape::Vec(shapes)
        }
        Shape::Circle(mut circle) => {
            circle.center = rotate_position(circle.center, center, rotation);
            Shape::Circle(circle)
        }
        Shape::Ellipse(ellipse) => {
            let points = (0..48)
                .map(|index| {
                    let angle = std::f32::consts::TAU * index as f32 / 48.0;
                    rotate_position(
                        egui::pos2(
                            ellipse.center.x + ellipse.radius.x * angle.cos(),
                            ellipse.center.y + ellipse.radius.y * angle.sin(),
                        ),
                        center,
                        rotation,
                    )
                })
                .collect();
            Shape::Path(egui::epaint::PathShape::convex_polygon(
                points,
                ellipse.fill,
                ellipse.stroke,
            ))
        }
        Shape::LineSegment { mut points, stroke } => {
            for point in &mut points {
                *point = rotate_position(*point, center, rotation);
            }
            Shape::LineSegment { points, stroke }
        }
        Shape::Path(mut path) => {
            for point in &mut path.points {
                *point = rotate_position(*point, center, rotation);
            }
            Shape::Path(path)
        }
        Shape::Rect(rect) => {
            let points = rounded_rect_points(rect.rect, rect.corner_radius)
                .into_iter()
                .map(|point| rotate_position(point, center, rotation))
                .collect();
            Shape::Path(egui::epaint::PathShape::convex_polygon(
                points,
                rect.fill,
                rect.stroke,
            ))
        }
        Shape::Text(mut text) => {
            text.pos = rotate_position(text.pos, center, rotation);
            text.angle += angle;
            Shape::Text(text)
        }
        Shape::Mesh(mut mesh) => {
            for vertex in &mut std::sync::Arc::make_mut(&mut mesh).vertices {
                vertex.pos = rotate_position(vertex.pos, center, rotation);
            }
            Shape::Mesh(mesh)
        }
        Shape::QuadraticBezier(mut curve) => {
            for point in &mut curve.points {
                *point = rotate_position(*point, center, rotation);
            }
            Shape::QuadraticBezier(curve)
        }
        Shape::CubicBezier(mut curve) => {
            for point in &mut curve.points {
                *point = rotate_position(*point, center, rotation);
            }
            Shape::CubicBezier(curve)
        }
        Shape::Callback(callback) => Shape::Callback(callback),
    }
}

fn rounded_rect_points(rect: egui::Rect, radius: egui::CornerRadius) -> Vec<egui::Pos2> {
    let max_radius = (rect.width().min(rect.height()) * 0.5).max(0.0);
    let corners = [
        (
            rect.right() - f32::from(radius.ne).min(max_radius),
            rect.top() + f32::from(radius.ne).min(max_radius),
            f32::from(radius.ne).min(max_radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (
            rect.right() - f32::from(radius.se).min(max_radius),
            rect.bottom() - f32::from(radius.se).min(max_radius),
            f32::from(radius.se).min(max_radius),
            0.0,
        ),
        (
            rect.left() + f32::from(radius.sw).min(max_radius),
            rect.bottom() - f32::from(radius.sw).min(max_radius),
            f32::from(radius.sw).min(max_radius),
            std::f32::consts::FRAC_PI_2,
        ),
        (
            rect.left() + f32::from(radius.nw).min(max_radius),
            rect.top() + f32::from(radius.nw).min(max_radius),
            f32::from(radius.nw).min(max_radius),
            std::f32::consts::PI,
        ),
    ];
    let mut points = Vec::with_capacity(20);
    for (cx, cy, radius, start) in corners {
        for step in 0..=4 {
            let angle = start + std::f32::consts::FRAC_PI_2 * step as f32 / 4.0;
            points.push(egui::pos2(
                cx + radius * angle.cos(),
                cy + radius * angle.sin(),
            ));
        }
    }
    points
}

fn quiz_canvas_rect(viewport: egui::Rect, fit: MediaFitMode) -> egui::Rect {
    let design_ratio = DESIGN_WIDTH / DESIGN_HEIGHT;
    let viewport_ratio = viewport.width() / viewport.height().max(1.0);
    let size = match fit {
        MediaFitMode::Contain if viewport_ratio > design_ratio => {
            egui::vec2(viewport.height() * design_ratio, viewport.height())
        }
        MediaFitMode::Contain => egui::vec2(viewport.width(), viewport.width() / design_ratio),
        MediaFitMode::Cover if viewport_ratio > design_ratio => {
            egui::vec2(viewport.width(), viewport.width() / design_ratio)
        }
        MediaFitMode::Cover => egui::vec2(viewport.height() * design_ratio, viewport.height()),
    };
    egui::Rect::from_center_size(viewport.center(), size)
}

fn paint_quiz_canvas_background(
    painter: &egui::Painter,
    rect: egui::Rect,
    scale: f32,
    clip: &QuizClip,
) {
    let background = quiz_color(&clip.background_color, [11, 32, 48]);
    let accent = quiz_color(&clip.accent_color, [101, 230, 207]);
    let secondary = quiz_color(&clip.secondary_color, [255, 209, 102]);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, background);
    painter.circle_filled(
        egui::pos2(rect.right() - 12.0 * scale, rect.top() + 34.0 * scale),
        220.0 * scale,
        accent.gamma_multiply(0.075),
    );
    painter.circle_filled(
        egui::pos2(rect.left() + 28.0 * scale, rect.bottom() - 16.0 * scale),
        190.0 * scale,
        secondary.gamma_multiply(0.065),
    );
    let grid_color = accent.gamma_multiply(0.09);
    let step = 72.0 * scale;
    let mut x = rect.left();
    while x <= rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(scale.max(0.5), grid_color),
        );
        x += step.max(1.0);
    }
    let mut y = rect.top();
    while y <= rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            egui::Stroke::new(scale.max(0.5), grid_color),
        );
        y += step.max(1.0);
    }
}

fn paint_quiz_card(
    painter: &egui::Painter,
    rect: egui::Rect,
    fill: egui::Color32,
    stroke: egui::Color32,
    stroke_width: f32,
    radius: f32,
) {
    let rounding = egui::CornerRadius::same(radius.clamp(0.0, 255.0) as u8);
    painter.rect_filled(rect, rounding, fill);
    painter.rect_stroke(
        rect,
        rounding,
        egui::Stroke::new(stroke_width.max(0.0), stroke),
        egui::StrokeKind::Inside,
    );
}

fn paint_quiz_text(
    painter: &egui::Painter,
    text: &str,
    rect: egui::Rect,
    font_size: f32,
    color: egui::Color32,
    centered: bool,
) {
    if text.is_empty() || !rect.is_positive() {
        return;
    }
    let galley = painter.layout(
        text.to_owned(),
        egui::FontId::proportional(font_size.max(1.0)),
        color,
        rect.width().max(1.0),
    );
    let position = if centered {
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        )
    } else {
        egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5)
    };
    painter.galley(position, galley, color);
}

fn paint_centered_quiz_text(
    painter: &egui::Painter,
    text: &str,
    center: egui::Pos2,
    font_size: f32,
    color: egui::Color32,
    width: f32,
) {
    let rect = egui::Rect::from_center_size(center, egui::vec2(width.max(1.0), font_size * 1.7));
    paint_quiz_text(painter, text, rect, font_size, color, true);
}

fn opacity_painter(painter: &egui::Painter, opacity: f32) -> egui::Painter {
    let mut result = painter.clone();
    result.multiply_opacity(opacity.clamp(0.0, 1.0));
    result
}

fn paint_timer_gradient(
    painter: &egui::Painter,
    track: egui::Rect,
    width: f32,
    start: [u8; 3],
    end: [u8; 3],
    scale: f32,
) {
    let width = width.clamp(0.0, track.width());
    if width <= 0.0 {
        return;
    }
    const SEGMENTS: usize = 48;
    let segment_width = track.width() / SEGMENTS as f32;
    for index in 0..SEGMENTS {
        let left = index as f32 * segment_width;
        if left >= width {
            break;
        }
        let mix = index as f32 / (SEGMENTS - 1) as f32;
        let color = egui::Color32::from_rgb(
            lerp_channel(start[0], end[0], mix),
            lerp_channel(start[1], end[1], mix),
            lerp_channel(start[2], end[2], mix),
        );
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(track.left() + left, track.top()),
                egui::vec2(
                    (segment_width + 0.5 * scale).min(width - left),
                    track.height(),
                ),
            ),
            egui::CornerRadius::same((track.height() * 0.5).clamp(0.0, 255.0) as u8),
            color,
        );
    }
}

fn lerp_channel(start: u8, end: u8, progress: f32) -> u8 {
    (f32::from(start) + (f32::from(end) - f32::from(start)) * progress.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8
}

fn ease(time: f32, start: f32, end: f32) -> f32 {
    let progress = ((time - start) / (end - start).max(0.001)).clamp(0.0, 1.0);
    1.0 - (1.0 - progress).powi(3)
}

fn quiz_color(hex: &str, fallback: [u8; 3]) -> egui::Color32 {
    parse_color(hex)
        .map(|[red, green, blue]| egui::Color32::from_rgb(red, green, blue))
        .unwrap_or_else(|| egui::Color32::from_rgb(fallback[0], fallback[1], fallback[2]))
}

fn quiz_rgb(hex: &str, fallback: [u8; 3]) -> [u8; 3] {
    parse_color(hex).unwrap_or(fallback)
}

fn clip_bg_rgb(clip: &QuizClip) -> [u8; 3] {
    quiz_rgb(&clip.background_color, [11, 32, 48])
}

#[cfg(test)]
mod tests {
    use super::{
        DESIGN_HEIGHT, DESIGN_WIDTH, blur_video_frame_rgba, paint_quiz_clip, quiz_canvas_rect,
        quiz_cta_alpha, quiz_timing,
    };
    use crate::editing_studio::{
        AnimationProperty, Composition, CompositionKeyframe, KeyframeInterpolation, MediaFitMode,
        QuizClip,
    };
    use eframe::egui;

    #[test]
    fn quiz_canvas_fit_modes_preserve_the_portrait_ratio() {
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let contain = quiz_canvas_rect(viewport, MediaFitMode::Contain);
        assert!((contain.width() - 607.5).abs() < 0.1);
        assert!((contain.height() - 1080.0).abs() < 0.1);
        assert!((contain.width() / contain.height() - DESIGN_WIDTH / DESIGN_HEIGHT).abs() < 0.001);

        let cover = quiz_canvas_rect(viewport, MediaFitMode::Cover);
        assert!((cover.width() - viewport.width()).abs() < 0.1);
        assert!(cover.height() > viewport.height());
    }

    #[test]
    fn quiz_canvas_contain_fills_a_portrait_viewport() {
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080.0, 1920.0));
        let contain = quiz_canvas_rect(viewport, MediaFitMode::Contain);
        assert!((contain.width() - viewport.width()).abs() < 0.1);
        assert!((contain.height() - viewport.height()).abs() < 0.1);
    }

    #[test]
    fn quiz_blur_is_derived_from_the_supplied_video_frame() {
        let red = vec![220, 20, 30, 255].repeat(32 * 18);
        let blue = vec![15, 40, 230, 255].repeat(32 * 18);
        let red_blur = blur_video_frame_rgba(32, 18, &red).unwrap();
        let blue_blur = blur_video_frame_rgba(32, 18, &blue).unwrap();

        assert_eq!((red_blur.0, red_blur.1), (32, 18));
        assert_eq!(red_blur.2.len(), blue_blur.2.len());
        assert_ne!(red_blur.2, blue_blur.2);
        assert!(blur_video_frame_rgba(32, 18, &[0; 8]).is_none());
    }

    #[test]
    fn native_quiz_painter_draws_the_clip_without_a_cached_video() {
        let context = egui::Context::default();
        let mut composition = Composition::blank("quiz-preview", "Quiz preview");
        let track_id = composition.tracks[0].track_id.clone();
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        let clip = QuizClip::from_draft("quiz-clip".into(), track_id, 0, draft);
        composition.quiz_clips.push(clip.clone());
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let output = context.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                paint_quiz_clip(
                    &painter,
                    viewport,
                    &composition,
                    4_000_000,
                    &clip,
                    None,
                    None,
                );
            },
        );
        assert!(!output.shapes.is_empty());
    }

    #[test]
    fn native_quiz_painter_applies_rotation_keyframes_to_the_whole_quiz() {
        let context = egui::Context::default();
        let mut composition = Composition::blank("quiz-preview", "Rotation Quiz");
        let track_id = composition.tracks[0].track_id.clone();
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        let clip = QuizClip::from_draft("quiz-clip".into(), track_id, 0, draft);
        composition.keyframes.push(CompositionKeyframe {
            keyframe_id: "quiz-rotation".into(),
            clip_id: clip.clip_id.clone(),
            property: AnimationProperty::RotationDegrees,
            frame: 0,
            value: 30.0,
            interpolation: KeyframeInterpolation::Linear,
        });
        composition.quiz_clips.push(clip.clone());

        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        let output = context.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                paint_quiz_clip(
                    &painter,
                    viewport,
                    &composition,
                    4_000_000,
                    &clip,
                    None,
                    None,
                );
            },
        );

        let expected_angle = 30.0_f32.to_radians();
        assert!(output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::epaint::Shape::Text(text)
                    if (text.angle - expected_angle).abs() < 0.001
            )
        }));
    }

    #[test]
    fn native_quiz_cta_appears_with_the_export_reveal_timing() {
        let timing = quiz_timing(9.0);
        assert!((timing.cta_start - 7.85).abs() < 0.001);
        assert!((timing.cta_end - 8.85).abs() < 0.001);
        assert_eq!(quiz_cta_alpha(5.0, timing), 0.0);
        assert!(quiz_cta_alpha(6.2, timing) > 0.5);
    }
}
