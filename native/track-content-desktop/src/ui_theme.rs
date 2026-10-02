use eframe::egui;

fn colors(dark: bool) -> [egui::Color32; 3] {
    if dark {
        [
            egui::Color32::from_rgb(255, 145, 145),
            egui::Color32::from_rgb(242, 207, 102),
            egui::Color32::from_rgb(136, 221, 136),
        ]
    } else {
        [
            egui::Color32::from_rgb(157, 28, 28),
            egui::Color32::from_rgb(120, 75, 0),
            egui::Color32::from_rgb(17, 102, 45),
        ]
    }
}

pub fn error(ui: &egui::Ui) -> egui::Color32 {
    colors(ui.visuals().dark_mode)[0]
}
pub fn warning(ui: &egui::Ui) -> egui::Color32 {
    colors(ui.visuals().dark_mode)[1]
}
pub fn success(ui: &egui::Ui) -> egui::Color32 {
    colors(ui.visuals().dark_mode)[2]
}

pub fn media_preview<R>(
    ui: &mut egui::Ui,
    render: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Frame::group(ui.style())
        .fill(egui::Visuals::dark().panel_fill)
        .show(ui, |ui| {
            ui.style_mut().visuals = egui::Visuals::dark();
            render(ui)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: egui::Color32) -> f64 {
        let linear = |byte: u8| {
            let value = f64::from(byte) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    #[test]
    fn status_text_has_at_least_four_point_five_contrast_on_both_native_themes() {
        for visuals in [egui::Visuals::light(), egui::Visuals::dark()] {
            for background in [
                visuals.panel_fill,
                visuals.window_fill(),
                visuals.faint_bg_color,
            ] {
                // Faint fills may be translucent/additive. Test the rendered
                // composite over the panel, not an invisible raw RGB value.
                let background = egui::Color32::from(
                    egui::Rgba::from(background)
                        + egui::Rgba::from(visuals.panel_fill)
                            * (1.0 - f32::from(background.a()) / 255.0),
                );
                for foreground in colors(visuals.dark_mode) {
                    let a = luminance(foreground);
                    let b = luminance(background);
                    let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(
                        contrast >= 4.5,
                        "foreground {foreground:?}, background {background:?}, contrast {contrast}"
                    );
                }
            }
        }
    }
}
