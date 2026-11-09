use super::super::editing_studio_theme::*;
use super::egui;

pub(super) fn segmented<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for &(value, label) in options {
            let selected = *current == value;
            let text_color = if selected { ACCENT } else { TEXT_MUTED };
            let fill = if selected {
                egui::Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 41)
            } else {
                PANEL_RAISED
            };
            let stroke_color = if selected { ACCENT } else { SEPARATOR };
            let btn = egui::Button::new(egui::RichText::new(label).small().color(text_color))
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, stroke_color))
                .corner_radius(egui::CornerRadius::same(12));
            if ui.add(btn).clicked() && !selected {
                *current = value;
                changed = true;
            }
        }
    });
    changed
}

pub(super) fn labeled_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).small().color(TEXT_MUTED));
        let available = ui.available_width();
        let slider_w = (available - 110.0).max(60.0);
        ui.spacing_mut().slider_width = slider_w;
        let response = ui.add(
            egui::Slider::new(value, range)
                .show_value(false),
        );
        if response.changed() {
            changed = true;
        }
        let dv = egui::DragValue::new(value)
            .speed(0.01)
            .custom_formatter(|v, _| format!("{v:.2}"))
            .suffix(format!(" {unit}"))
            .fixed_decimals(2);
        if ui.add(dv).changed() {
            changed = true;
        }
    });
    changed
}

pub(super) fn db_slider(
    ui: &mut egui::Ui,
    label: &str,
    linear_gain: &mut f32,
) -> bool {
    let mut db = if *linear_gain > 0.0001 {
        20.0 * linear_gain.log10()
    } else {
        -60.0
    };
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).small().color(TEXT_MUTED));
        let available = ui.available_width();
        let slider_w = (available - 110.0).max(60.0);
        ui.spacing_mut().slider_width = slider_w;
        if ui
            .add(
                egui::Slider::new(&mut db, -60.0..=6.0)
                    .show_value(false),
            )
            .changed()
        {
            *linear_gain = 10.0_f32.powf(db / 20.0);
            changed = true;
        }
        let dv = egui::DragValue::new(&mut db)
            .speed(0.1)
            .suffix(" dB")
            .fixed_decimals(1);
        if ui.add(dv).changed() {
            *linear_gain = 10.0_f32.powf(db / 20.0);
            changed = true;
        }
    });
    changed
}
