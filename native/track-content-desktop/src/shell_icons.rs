use eframe::egui;

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Home,
    Projects,
    Import,
    Production,
    History,
    Tools,
    Sites,
    Browser,
    SelectMedia,
    Settings,
    Context,
    PanelLayout,
    RightPanel,
    BottomPanel,
    FocusPanel,
    RestorePanel,
    PreviewExpand,
    PreviewCollapse,
    FullscreenEnter,
    FullscreenExit,
    Share,
    Terminal,
    Navigation,
    StudioViews,
    CollapseSidebar,
    ExpandSidebar,
    Bookmark,
    ChevronDown,
    ChevronRight,
    Back,
    Forward,
    Refresh,
    Close,
    Clear,
    Hide,
    Play,
    Stop,
    NewTab,
    Download,
    Info,
    Check,
    Timeline,
    TextLines,
    Microphone,
    FrameTarget,
    Bell,
    Search,
    Plus,
}

fn point(rect: egui::Rect, x: f32, y: f32) -> egui::Pos2 {
    egui::pos2(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

fn line(painter: &egui::Painter, rect: egui::Rect, points: &[(f32, f32)], stroke: egui::Stroke) {
    painter.add(egui::Shape::line(
        points.iter().map(|(x, y)| point(rect, *x, *y)).collect(),
        stroke,
    ));
}

fn outline_rect(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(2),
        stroke,
        egui::StrokeKind::Inside,
    );
}

pub fn paint(painter: &egui::Painter, rect: egui::Rect, icon: Icon, color: egui::Color32) {
    let rect = rect.shrink(if matches!(icon, Icon::StudioViews) {
        0.5
    } else {
        1.5
    });
    let stroke = egui::Stroke::new(
        if matches!(icon, Icon::StudioViews) {
            (rect.width() / 14.0).clamp(1.2, 1.6)
        } else {
            (rect.width() / 10.0).clamp(1.4, 2.0)
        },
        color,
    );
    match icon {
        Icon::Home => {
            line(
                painter,
                rect,
                &[(0.12, 0.48), (0.5, 0.16), (0.88, 0.48)],
                stroke,
            );
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.25, 0.43), point(rect, 0.75, 0.88)),
                stroke,
            );
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.43, 0.64), point(rect, 0.57, 0.88)),
                stroke,
            );
        }
        Icon::Projects => {
            line(
                painter,
                rect,
                &[
                    (0.14, 0.30),
                    (0.42, 0.30),
                    (0.52, 0.42),
                    (0.86, 0.42),
                    (0.86, 0.82),
                    (0.14, 0.82),
                    (0.14, 0.30),
                ],
                stroke,
            );
            line(painter, rect, &[(0.16, 0.46), (0.84, 0.46)], stroke);
        }
        Icon::Import => {
            line(
                painter,
                rect,
                &[(0.20, 0.63), (0.20, 0.83), (0.80, 0.83), (0.80, 0.63)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.50, 0.15), (0.50, 0.64), (0.30, 0.44)],
                stroke,
            );
            line(painter, rect, &[(0.50, 0.64), (0.70, 0.44)], stroke);
        }
        Icon::Production => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.15, 0.36), point(rect, 0.85, 0.84)),
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.15, 0.36), (0.25, 0.16), (0.85, 0.16), (0.75, 0.36)],
                stroke,
            );
            line(painter, rect, &[(0.39, 0.16), (0.29, 0.36)], stroke);
            line(painter, rect, &[(0.64, 0.16), (0.54, 0.36)], stroke);
        }
        Icon::History => {
            painter.circle_stroke(point(rect, 0.51, 0.51), rect.width() * 0.35, stroke);
            line(
                painter,
                rect,
                &[(0.51, 0.29), (0.51, 0.52), (0.69, 0.61)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.15, 0.42), (0.15, 0.18), (0.38, 0.18)],
                stroke,
            );
            line(painter, rect, &[(0.15, 0.18), (0.30, 0.32)], stroke);
        }
        Icon::Tools => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.13, 0.18), point(rect, 0.87, 0.82)),
                stroke,
            );
            line(painter, rect, &[(0.14, 0.37), (0.86, 0.37)], stroke);
            painter.circle_filled(point(rect, 0.25, 0.28), rect.width() * 0.035, color);
            painter.circle_filled(point(rect, 0.37, 0.28), rect.width() * 0.035, color);
            line(painter, rect, &[(0.25, 0.54), (0.75, 0.54)], stroke);
            line(painter, rect, &[(0.25, 0.68), (0.62, 0.68)], stroke);
        }
        Icon::Sites => {
            painter.circle_stroke(point(rect, 0.5, 0.5), rect.width() * 0.38, stroke);
            line(painter, rect, &[(0.12, 0.5), (0.88, 0.5)], stroke);
            line(painter, rect, &[(0.5, 0.12), (0.5, 0.88)], stroke);
            line(
                painter,
                rect,
                &[
                    (0.30, 0.20),
                    (0.39, 0.34),
                    (0.42, 0.50),
                    (0.39, 0.66),
                    (0.30, 0.80),
                ],
                stroke,
            );
            line(
                painter,
                rect,
                &[
                    (0.70, 0.20),
                    (0.61, 0.34),
                    (0.58, 0.50),
                    (0.61, 0.66),
                    (0.70, 0.80),
                ],
                stroke,
            );
        }
        Icon::Browser => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.10, 0.14), point(rect, 0.90, 0.86)),
                stroke,
            );
            line(painter, rect, &[(0.12, 0.34), (0.88, 0.34)], stroke);
            painter.circle_stroke(point(rect, 0.5, 0.61), rect.width() * 0.20, stroke);
            line(painter, rect, &[(0.30, 0.61), (0.70, 0.61)], stroke);
            line(painter, rect, &[(0.5, 0.42), (0.5, 0.80)], stroke);
        }
        Icon::SelectMedia => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.08, 0.13), point(rect, 0.70, 0.82)),
                stroke,
            );
            painter.circle_filled(point(rect, 0.25, 0.32), rect.width() * 0.045, color);
            line(
                painter,
                rect,
                &[
                    (0.14, 0.70),
                    (0.32, 0.49),
                    (0.44, 0.61),
                    (0.54, 0.51),
                    (0.68, 0.69),
                ],
                stroke,
            );
            line(painter, rect, &[(0.84, 0.61), (0.84, 0.91)], stroke);
            line(painter, rect, &[(0.69, 0.76), (0.99, 0.76)], stroke);
        }
        Icon::Settings => {
            painter.circle_stroke(point(rect, 0.5, 0.5), rect.width() * 0.23, stroke);
            painter.circle_stroke(point(rect, 0.5, 0.5), rect.width() * 0.09, stroke);
            for (x, y, x2, y2) in [
                (0.5, 0.04, 0.5, 0.20),
                (0.5, 0.80, 0.5, 0.96),
                (0.04, 0.5, 0.20, 0.5),
                (0.80, 0.5, 0.96, 0.5),
                (0.17, 0.17, 0.29, 0.29),
                (0.71, 0.71, 0.83, 0.83),
                (0.71, 0.29, 0.83, 0.17),
                (0.17, 0.83, 0.29, 0.71),
            ] {
                line(painter, rect, &[(x, y), (x2, y2)], stroke);
            }
        }
        Icon::Context => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.19, 0.12), point(rect, 0.81, 0.88)),
                stroke,
            );
            painter.circle_filled(point(rect, 0.5, 0.34), rect.width() * 0.045, color);
            line(painter, rect, &[(0.5, 0.48), (0.5, 0.72)], stroke);
        }
        Icon::PanelLayout => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.10, 0.16), point(rect, 0.90, 0.84)),
                stroke,
            );
            line(painter, rect, &[(0.34, 0.17), (0.34, 0.83)], stroke);
            line(painter, rect, &[(0.66, 0.17), (0.66, 0.83)], stroke);
        }
        Icon::RightPanel => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.10, 0.16), point(rect, 0.90, 0.84)),
                stroke,
            );
            line(painter, rect, &[(0.64, 0.17), (0.64, 0.83)], stroke);
            line(painter, rect, &[(0.73, 0.36), (0.82, 0.36)], stroke);
            line(painter, rect, &[(0.73, 0.50), (0.82, 0.50)], stroke);
            line(painter, rect, &[(0.73, 0.64), (0.82, 0.64)], stroke);
        }
        Icon::BottomPanel => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.10, 0.16), point(rect, 0.90, 0.84)),
                stroke,
            );
            line(painter, rect, &[(0.11, 0.60), (0.89, 0.60)], stroke);
            line(painter, rect, &[(0.26, 0.73), (0.74, 0.73)], stroke);
        }
        Icon::FocusPanel => {
            line(
                painter,
                rect,
                &[(0.40, 0.16), (0.16, 0.16), (0.16, 0.40)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.60, 0.16), (0.84, 0.16), (0.84, 0.40)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.16, 0.60), (0.16, 0.84), (0.40, 0.84)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.84, 0.60), (0.84, 0.84), (0.60, 0.84)],
                stroke,
            );
        }
        Icon::RestorePanel => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.10, 0.16), point(rect, 0.90, 0.84)),
                stroke,
            );
            line(painter, rect, &[(0.62, 0.17), (0.62, 0.83)], stroke);
            line(painter, rect, &[(0.70, 0.36), (0.84, 0.36)], stroke);
            line(painter, rect, &[(0.70, 0.50), (0.84, 0.50)], stroke);
            line(painter, rect, &[(0.70, 0.64), (0.84, 0.64)], stroke);
        }
        Icon::PreviewExpand => {
            line(
                painter,
                rect,
                &[(0.42, 0.16), (0.16, 0.16), (0.16, 0.42)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.58, 0.16), (0.84, 0.16), (0.84, 0.42)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.16, 0.58), (0.16, 0.84), (0.42, 0.84)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.84, 0.58), (0.84, 0.84), (0.58, 0.84)],
                stroke,
            );
        }
        Icon::PreviewCollapse => {
            line(painter, rect, &[(0.16, 0.16), (0.40, 0.40)], stroke);
            line(
                painter,
                rect,
                &[(0.40, 0.18), (0.40, 0.40), (0.18, 0.40)],
                stroke,
            );
            line(painter, rect, &[(0.84, 0.16), (0.60, 0.40)], stroke);
            line(
                painter,
                rect,
                &[(0.60, 0.18), (0.60, 0.40), (0.82, 0.40)],
                stroke,
            );
            line(painter, rect, &[(0.16, 0.84), (0.40, 0.60)], stroke);
            line(
                painter,
                rect,
                &[(0.40, 0.82), (0.40, 0.60), (0.18, 0.60)],
                stroke,
            );
            line(painter, rect, &[(0.84, 0.84), (0.60, 0.60)], stroke);
            line(
                painter,
                rect,
                &[(0.60, 0.82), (0.60, 0.60), (0.82, 0.60)],
                stroke,
            );
        }
        Icon::FullscreenEnter => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.27, 0.27), point(rect, 0.73, 0.73)),
                stroke,
            );
            for (start, end, head_a, head_b) in [
                ((0.43, 0.43), (0.14, 0.14), (0.14, 0.33), (0.33, 0.14)),
                ((0.57, 0.43), (0.86, 0.14), (0.67, 0.14), (0.86, 0.33)),
                ((0.43, 0.57), (0.14, 0.86), (0.14, 0.67), (0.33, 0.86)),
                ((0.57, 0.57), (0.86, 0.86), (0.67, 0.86), (0.86, 0.67)),
            ] {
                line(painter, rect, &[start, end], stroke);
                line(painter, rect, &[end, head_a], stroke);
                line(painter, rect, &[end, head_b], stroke);
            }
        }
        Icon::FullscreenExit => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.27, 0.27), point(rect, 0.73, 0.73)),
                stroke,
            );
            for (start, end, head_a, head_b) in [
                ((0.14, 0.14), (0.43, 0.43), (0.24, 0.22), (0.22, 0.24)),
                ((0.86, 0.14), (0.57, 0.43), (0.76, 0.22), (0.78, 0.24)),
                ((0.14, 0.86), (0.43, 0.57), (0.24, 0.78), (0.22, 0.76)),
                ((0.86, 0.86), (0.57, 0.57), (0.76, 0.78), (0.78, 0.76)),
            ] {
                line(painter, rect, &[start, end], stroke);
                line(painter, rect, &[end, head_a], stroke);
                line(painter, rect, &[end, head_b], stroke);
            }
        }
        Icon::Share => {
            line(painter, rect, &[(0.31, 0.50), (0.67, 0.28)], stroke);
            line(painter, rect, &[(0.31, 0.50), (0.67, 0.72)], stroke);
            painter.circle_stroke(point(rect, 0.24, 0.50), rect.width() * 0.13, stroke);
            painter.circle_stroke(point(rect, 0.75, 0.22), rect.width() * 0.13, stroke);
            painter.circle_stroke(point(rect, 0.75, 0.78), rect.width() * 0.13, stroke);
        }
        Icon::Terminal => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.12, 0.18), point(rect, 0.88, 0.82)),
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.27, 0.40), (0.43, 0.51), (0.27, 0.63)],
                stroke,
            );
            line(painter, rect, &[(0.51, 0.64), (0.72, 0.64)], stroke);
        }
        Icon::Navigation => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.12, 0.17), point(rect, 0.88, 0.83)),
                stroke,
            );
            line(painter, rect, &[(0.37, 0.18), (0.37, 0.82)], stroke);
            line(painter, rect, &[(0.19, 0.34), (0.30, 0.34)], stroke);
            line(painter, rect, &[(0.19, 0.49), (0.30, 0.49)], stroke);
            line(painter, rect, &[(0.19, 0.64), (0.30, 0.64)], stroke);
        }
        Icon::StudioViews => {
            for (top, checked) in [(0.06, true), (0.29, true), (0.52, false), (0.75, true)] {
                let checkbox =
                    egui::Rect::from_min_max(point(rect, 0.04, top), point(rect, 0.35, top + 0.17));
                outline_rect(painter, checkbox, stroke);
                if checked {
                    line(
                        painter,
                        rect,
                        &[(0.08, top + 0.08), (0.16, top + 0.15), (0.31, top + 0.02)],
                        stroke,
                    );
                }
                line(
                    painter,
                    rect,
                    &[(0.49, top + 0.085), (0.96, top + 0.085)],
                    stroke,
                );
            }
        }
        Icon::CollapseSidebar | Icon::ExpandSidebar => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.12, 0.16), point(rect, 0.88, 0.84)),
                stroke,
            );
            line(painter, rect, &[(0.38, 0.17), (0.38, 0.83)], stroke);
            let points = if matches!(icon, Icon::ExpandSidebar) {
                &[(0.58, 0.36), (0.72, 0.50), (0.58, 0.64)]
            } else {
                &[(0.76, 0.36), (0.62, 0.50), (0.76, 0.64)]
            };
            line(painter, rect, points, stroke);
        }
        Icon::ChevronDown => line(
            painter,
            rect,
            &[(0.20, 0.35), (0.50, 0.65), (0.80, 0.35)],
            stroke,
        ),
        Icon::ChevronRight => line(
            painter,
            rect,
            &[(0.35, 0.20), (0.65, 0.50), (0.35, 0.80)],
            stroke,
        ),
        Icon::Back => {
            line(painter, rect, &[(0.76, 0.50), (0.24, 0.50)], stroke);
            line(
                painter,
                rect,
                &[(0.45, 0.25), (0.20, 0.50), (0.45, 0.75)],
                stroke,
            );
        }
        Icon::Forward => {
            line(painter, rect, &[(0.24, 0.50), (0.76, 0.50)], stroke);
            line(
                painter,
                rect,
                &[(0.55, 0.25), (0.80, 0.50), (0.55, 0.75)],
                stroke,
            );
        }
        Icon::Refresh => {
            line(
                painter,
                rect,
                &[
                    (0.70, 0.22),
                    (0.51, 0.14),
                    (0.31, 0.20),
                    (0.18, 0.37),
                    (0.17, 0.58),
                    (0.29, 0.76),
                    (0.49, 0.84),
                    (0.69, 0.78),
                    (0.81, 0.62),
                ],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.70, 0.22), (0.83, 0.20), (0.82, 0.36)],
                stroke,
            );
        }
        Icon::Bookmark => {
            line(
                painter,
                rect,
                &[
                    (0.25, 0.12),
                    (0.75, 0.12),
                    (0.75, 0.88),
                    (0.50, 0.70),
                    (0.25, 0.88),
                    (0.25, 0.12),
                ],
                stroke,
            );
        }
        Icon::Close => {
            line(painter, rect, &[(0.25, 0.25), (0.75, 0.75)], stroke);
            line(painter, rect, &[(0.75, 0.25), (0.25, 0.75)], stroke);
        }
        Icon::Clear => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.12, 0.16), point(rect, 0.88, 0.84)),
                stroke,
            );
            line(painter, rect, &[(0.13, 0.34), (0.87, 0.34)], stroke);
            line(painter, rect, &[(0.25, 0.51), (0.43, 0.51)], stroke);
            line(painter, rect, &[(0.25, 0.67), (0.47, 0.67)], stroke);
            line(painter, rect, &[(0.62, 0.48), (0.78, 0.64)], stroke);
            line(painter, rect, &[(0.78, 0.48), (0.62, 0.64)], stroke);
        }
        Icon::Hide => {
            line(
                painter,
                rect,
                &[
                    (0.10, 0.50),
                    (0.28, 0.31),
                    (0.50, 0.22),
                    (0.72, 0.31),
                    (0.90, 0.50),
                    (0.72, 0.69),
                    (0.50, 0.78),
                    (0.28, 0.69),
                    (0.10, 0.50),
                ],
                stroke,
            );
            painter.circle_stroke(point(rect, 0.50, 0.50), rect.width() * 0.12, stroke);
            line(painter, rect, &[(0.16, 0.84), (0.84, 0.16)], stroke);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    point(rect, 0.28, 0.15),
                    point(rect, 0.28, 0.85),
                    point(rect, 0.82, 0.50),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(
                egui::Rect::from_min_max(point(rect, 0.23, 0.23), point(rect, 0.77, 0.77)),
                egui::CornerRadius::same(1),
                color,
            );
        }
        Icon::NewTab => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.12, 0.28), point(rect, 0.70, 0.86)),
                stroke,
            );
            line(painter, rect, &[(0.38, 0.61), (0.86, 0.13)], stroke);
            line(
                painter,
                rect,
                &[(0.60, 0.13), (0.86, 0.13), (0.86, 0.39)],
                stroke,
            );
        }
        Icon::Download => {
            line(
                painter,
                rect,
                &[(0.50, 0.12), (0.50, 0.62), (0.30, 0.43)],
                stroke,
            );
            line(painter, rect, &[(0.50, 0.62), (0.70, 0.43)], stroke);
            line(
                painter,
                rect,
                &[(0.18, 0.65), (0.18, 0.84), (0.82, 0.84), (0.82, 0.65)],
                stroke,
            );
        }
        Icon::Info => {
            painter.circle_stroke(point(rect, 0.5, 0.5), rect.width() * 0.42, stroke);
            painter.circle_filled(point(rect, 0.5, 0.30), rect.width() * 0.055, color);
            line(painter, rect, &[(0.50, 0.45), (0.50, 0.72)], stroke);
        }
        Icon::Check => {
            let stroke = egui::Stroke::new(1.8, color);
            line(
                painter,
                rect,
                &[(0.22, 0.52), (0.42, 0.74), (0.78, 0.26)],
                stroke,
            );
        }
        Icon::Timeline => {
            line(painter, rect, &[(0.08, 0.24), (0.92, 0.24)], stroke);
            for x in [0.22, 0.42, 0.62, 0.82] {
                line(painter, rect, &[(x, 0.24), (x, 0.34)], stroke);
            }
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.14, 0.46), point(rect, 0.52, 0.60)),
                stroke,
            );
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.58, 0.68), point(rect, 0.88, 0.82)),
                stroke,
            );
        }
        Icon::TextLines => {
            line(painter, rect, &[(0.14, 0.24), (0.86, 0.24)], stroke);
            line(painter, rect, &[(0.14, 0.44), (0.72, 0.44)], stroke);
            line(painter, rect, &[(0.14, 0.62), (0.86, 0.62)], stroke);
            line(painter, rect, &[(0.14, 0.80), (0.58, 0.80)], stroke);
        }
        Icon::Microphone => {
            outline_rect(
                painter,
                egui::Rect::from_min_max(point(rect, 0.38, 0.10), point(rect, 0.62, 0.52)),
                stroke,
            );
            line(
                painter,
                rect,
                &[
                    (0.26, 0.50),
                    (0.26, 0.62),
                    (0.38, 0.72),
                    (0.62, 0.72),
                    (0.74, 0.62),
                    (0.74, 0.50),
                ],
                stroke,
            );
            line(painter, rect, &[(0.50, 0.72), (0.50, 0.86)], stroke);
            line(painter, rect, &[(0.34, 0.88), (0.66, 0.88)], stroke);
        }
        Icon::FrameTarget => {
            line(
                painter,
                rect,
                &[(0.14, 0.32), (0.14, 0.14), (0.32, 0.14)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.68, 0.14), (0.86, 0.14), (0.86, 0.32)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.86, 0.68), (0.86, 0.86), (0.68, 0.86)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.32, 0.86), (0.14, 0.86), (0.14, 0.68)],
                stroke,
            );
            painter.circle_filled(point(rect, 0.50, 0.50), rect.width() * 0.07, color);
        }
        Icon::Bell => {
            line(
                painter,
                rect,
                &[
                    (0.22, 0.68),
                    (0.28, 0.60),
                    (0.28, 0.42),
                    (0.36, 0.30),
                    (0.64, 0.30),
                    (0.72, 0.42),
                    (0.72, 0.60),
                    (0.78, 0.68),
                ],
                stroke,
            );
            line(painter, rect, &[(0.18, 0.68), (0.82, 0.68)], stroke);
            painter.circle_stroke(point(rect, 0.50, 0.80), rect.width() * 0.10, stroke);
            painter.circle_filled(point(rect, 0.50, 0.24), rect.width() * 0.05, color);
        }
        Icon::Search => {
            painter.circle_stroke(point(rect, 0.42, 0.42), rect.width() * 0.24, stroke);
            line(painter, rect, &[(0.60, 0.60), (0.86, 0.86)], stroke);
        }
        Icon::Plus => {
            line(painter, rect, &[(0.50, 0.16), (0.50, 0.84)], stroke);
            line(painter, rect, &[(0.16, 0.50), (0.84, 0.50)], stroke);
        }
    }
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    selected: bool,
    enabled: bool,
    tooltip: &str,
    size: egui::Vec2,
    color_override: Option<egui::Color32>,
) -> egui::Response {
    let button = egui::Button::new("")
        .min_size(size)
        .corner_radius(egui::CornerRadius::same(4))
        .fill(if selected {
            ui.visuals().selection.bg_fill
        } else {
            egui::Color32::TRANSPARENT
        })
        .stroke(if selected {
            egui::Stroke::new(1.0, ui.visuals().selection.stroke.color)
        } else {
            egui::Stroke::NONE
        });
    let response = ui.add_enabled(enabled, button);
    let color = color_override.unwrap_or_else(|| {
        if !enabled {
            ui.visuals().weak_text_color()
        } else if selected {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().text_color()
        }
    });
    let icon_padding = if matches!(icon, Icon::StudioViews) {
        2.0
    } else {
        6.0
    };
    paint(
        ui.painter(),
        response.rect.shrink(icon_padding),
        icon,
        color,
    );
    response.on_hover_text(tooltip)
}

pub fn action_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    enabled: bool,
    accessibility_label: &str,
    tooltip: &str,
    size: egui::Vec2,
) -> egui::Response {
    let button = egui::Button::new("")
        .min_size(size)
        .corner_radius(egui::CornerRadius::same(4));
    let response = ui.add_enabled(enabled, button);
    let color = if !enabled {
        ui.visuals().weak_text_color()
    } else if response.hovered() || response.has_focus() {
        ui.visuals().widgets.hovered.fg_stroke.color
    } else {
        ui.visuals().text_color()
    };
    let padding = (size.x * 0.22).clamp(4.0, 7.0);
    paint(ui.painter(), response.rect.shrink(padding), icon, color);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, accessibility_label)
    });
    if enabled {
        response.on_hover_text(tooltip)
    } else {
        response.on_disabled_hover_text(tooltip)
    }
}

pub fn workspace_rail_toggle_rect(rail_rect: egui::Rect) -> egui::Rect {
    const BUTTON_SIZE: f32 = 28.0;
    let horizontal_inset = if rail_rect.width() <= 44.0 {
        (rail_rect.width() - BUTTON_SIZE) * 0.5
    } else {
        rail_rect.width() - BUTTON_SIZE - 8.0
    };
    let top = (rail_rect.bottom() - 70.0)
        .max(rail_rect.top() + 8.0)
        .min(rail_rect.bottom() - BUTTON_SIZE);
    egui::Rect::from_min_size(
        egui::pos2(rail_rect.left() + horizontal_inset, top),
        egui::vec2(BUTTON_SIZE, BUTTON_SIZE),
    )
}

pub fn workspace_rail_toggle_button(
    ui: &mut egui::Ui,
    rail_rect: egui::Rect,
    collapsed: bool,
) -> egui::Response {
    let label = if collapsed {
        "Afficher le panneau"
    } else {
        "Masquer le panneau"
    };
    let icon = if collapsed {
        Icon::ExpandSidebar
    } else {
        Icon::CollapseSidebar
    };
    let rect = workspace_rail_toggle_rect(rail_rect);
    let response = ui
        .put(
            rect,
            egui::Button::new("")
                .min_size(rect.size())
                .fill(egui::Color32::TRANSPARENT)
                .stroke(egui::Stroke::NONE)
                .corner_radius(egui::CornerRadius::same(4)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    let color = if response.hovered() || response.has_focus() {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    paint(ui.painter(), response.rect.shrink(4.0), icon, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
}

pub fn text_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    enabled: bool,
    tooltip: &str,
    size: egui::Vec2,
    fill: egui::Color32,
    stroke: egui::Stroke,
    color_override: Option<egui::Color32>,
) -> egui::Response {
    let button = egui::Button::new("")
        .min_size(size)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(4));
    let response = ui.add_enabled(enabled, button);
    let color = color_override.unwrap_or_else(|| {
        if !enabled {
            ui.visuals().weak_text_color()
        } else if selected {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().text_color()
        }
    });
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(response.rect.left() + 18.0, response.rect.center().y),
        egui::vec2(17.0, 17.0),
    );
    paint(ui.painter(), icon_rect, icon, color);
    ui.painter().text(
        egui::pos2(icon_rect.right() + 8.0, response.rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        color,
    );
    response.on_hover_text(tooltip)
}

pub fn toolbar_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    enabled: bool,
    accessibility_label: &str,
    tooltip: &str,
    size: egui::Vec2,
    fill: egui::Color32,
    stroke: egui::Stroke,
    color: egui::Color32,
) -> egui::Response {
    let button = egui::Button::new("")
        .min_size(size)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(7));
    let response = ui.add_enabled(enabled, button);
    let padding = (size.x * 0.22).clamp(4.0, 7.0);
    paint(ui.painter(), response.rect.shrink(padding), icon, color);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, accessibility_label)
    });
    if enabled {
        response.on_hover_text(tooltip)
    } else {
        response.on_disabled_hover_text(tooltip)
    }
}

pub fn rail_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    let button = egui::Button::new("")
        .min_size(egui::vec2(48.0, 48.0))
        .fill(if selected {
            ui.visuals().selection.bg_fill
        } else {
            egui::Color32::TRANSPARENT
        })
        .stroke(if selected {
            egui::Stroke::new(1.0, ui.visuals().selection.stroke.color)
        } else {
            egui::Stroke::NONE
        })
        .corner_radius(egui::CornerRadius::same(8));
    let response = ui.add_enabled(enabled, button);
    if response.hovered() && !selected {
        ui.painter().rect_filled(
            response.rect,
            egui::CornerRadius::same(8),
            ui.visuals().widgets.hovered.bg_fill,
        );
    }
    if response.has_focus() && !selected {
        ui.painter().rect_stroke(
            response.rect,
            egui::CornerRadius::same(8),
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    let color = if !enabled {
        ui.visuals().weak_text_color()
    } else if selected {
        ui.visuals().hyperlink_color
    } else {
        ui.visuals().text_color()
    };
    let icon_rect = egui::Rect::from_center_size(response.rect.center(), egui::vec2(20.0, 20.0));
    paint(ui.painter(), icon_rect, icon, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    response.on_hover_text(tooltip)
}
