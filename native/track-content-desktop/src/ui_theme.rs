use eframe::egui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
    #[default]
    Auto,
}

impl Appearance {
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::Auto,
        }
    }

    pub fn setting_value(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Auto => "auto",
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
            Self::Auto => egui::ThemePreference::System,
        });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    Compact,
    #[default]
    Standard,
}

impl Density {
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("compact") => Self::Compact,
            _ => Self::Standard,
        }
    }

    pub fn setting_value(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Standard => "standard",
        }
    }
}

pub fn configure(ctx: &egui::Context, density: Density) {
    let accent_light = egui::Color32::from_rgb(83, 117, 31);
    let accent_dark = egui::Color32::from_rgb(198, 237, 114);
    ctx.all_styles_mut(|style| {
        let dark = style.visuals.dark_mode;
        let accent = if dark { accent_dark } else { accent_light };
        let text = if dark {
            egui::Color32::from_rgb(236, 241, 236)
        } else {
            egui::Color32::from_rgb(28, 39, 41)
        };
        let muted = if dark {
            egui::Color32::from_rgb(165, 179, 180)
        } else {
            egui::Color32::from_rgb(78, 96, 97)
        };
        let border = if dark {
            egui::Color32::from_rgb(52, 68, 72)
        } else {
            egui::Color32::from_rgb(210, 220, 215)
        };
        let surface = if dark {
            egui::Color32::from_rgb(23, 31, 34)
        } else {
            egui::Color32::from_rgb(255, 255, 253)
        };
        let canvas = if dark {
            egui::Color32::from_rgb(17, 23, 25)
        } else {
            egui::Color32::from_rgb(245, 247, 239)
        };
        let mut visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = canvas;
        visuals.window_fill = surface;
        visuals.extreme_bg_color = if dark {
            egui::Color32::from_rgb(10, 14, 16)
        } else {
            surface
        };
        visuals.faint_bg_color = if dark {
            egui::Color32::from_rgb(29, 41, 44)
        } else {
            egui::Color32::from_rgb(236, 241, 232)
        };
        visuals.hyperlink_color = accent;
        visuals.selection.bg_fill = if dark {
            egui::Color32::from_rgb(40, 55, 26)
        } else {
            egui::Color32::from_rgb(226, 235, 208)
        };
        visuals.selection.stroke = egui::Stroke::new(1.0, accent);
        visuals.widgets.noninteractive.bg_fill = surface;
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, muted);
        visuals.widgets.inactive.bg_fill = surface;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, text);
        visuals.widgets.hovered.bg_fill = if dark {
            egui::Color32::from_rgb(36, 50, 54)
        } else {
            egui::Color32::from_rgb(238, 243, 229)
        };
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(
            1.0,
            if dark {
                egui::Color32::from_rgb(88, 111, 110)
            } else {
                egui::Color32::from_rgb(174, 191, 163)
            },
        );
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text);
        visuals.widgets.active.bg_fill = if dark {
            egui::Color32::from_rgb(40, 55, 26)
        } else {
            egui::Color32::from_rgb(226, 235, 208)
        };
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, accent);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, text);
        style.visuals = visuals;
    });
    ctx.style_mut(|style| {
        let (item_spacing, button_padding, interact_size) = match density {
            Density::Compact => (
                egui::vec2(6.0, 5.0),
                egui::vec2(8.0, 4.0),
                egui::vec2(22.0, 24.0),
            ),
            Density::Standard => (
                egui::vec2(9.0, 9.0),
                egui::vec2(10.0, 6.0),
                egui::vec2(24.0, 28.0),
            ),
        };
        style.spacing.item_spacing = item_spacing;
        style.spacing.button_padding = button_padding;
        style.spacing.interact_size = interact_size;
    });
}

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
pub fn accent(ui: &egui::Ui) -> egui::Color32 {
    ui.visuals().hyperlink_color
}
pub fn accent_text(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        egui::Color32::from_rgb(10, 14, 16)
    } else {
        egui::Color32::WHITE
    }
}
pub fn warning(ui: &egui::Ui) -> egui::Color32 {
    colors(ui.visuals().dark_mode)[1]
}
pub fn success(ui: &egui::Ui) -> egui::Color32 {
    colors(ui.visuals().dark_mode)[2]
}

pub fn workspace_panel<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let width = ui.available_width().max(0.0);
    let frame = egui::Frame::new()
        .fill(ui.visuals().window_fill())
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 12));
    let horizontal_insets =
        frame.inner_margin.sum().x + frame.outer_margin.sum().x + (frame.stroke.width * 2.0);
    frame.show(ui, |ui| {
        ui.set_min_width((width - horizontal_insets).max(0.0));
        add_contents(ui)
    })
}

// Appelée par app/dynamic_text_ui.rs, fichier encore non branché dans l’arborescence des modules.
#[allow(dead_code)]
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

    #[test]
    fn density_setting_accepts_known_values_and_defaults_safely() {
        assert_eq!(Density::from_setting(Some("compact")), Density::Compact);
        assert_eq!(Density::from_setting(Some("standard")), Density::Standard);
        assert_eq!(
            Density::from_setting(Some("future-value")),
            Density::Standard
        );
        assert_eq!(Density::from_setting(None), Density::Standard);
        assert_eq!(Density::Compact.setting_value(), "compact");
    }

    #[test]
    fn density_configures_global_spacing() {
        let context = egui::Context::default();
        configure(&context, Density::Compact);
        let compact = context.style();
        assert_eq!(compact.spacing.item_spacing, egui::vec2(6.0, 5.0));
        assert_eq!(compact.spacing.button_padding, egui::vec2(8.0, 4.0));

        configure(&context, Density::Standard);
        let standard = context.style();
        assert_eq!(standard.spacing.item_spacing, egui::vec2(9.0, 9.0));
    }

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
