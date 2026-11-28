use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};

/// Marge périphérique extérieure partagée par la coque et les écrans principaux
/// (repère Electron / IDE bureau : 12 pt horizontaux, respiration verticale symétrique).
pub const SHELL_OUTER_MARGIN_X: i8 = 12;
pub const SHELL_OUTER_MARGIN_TOP: i8 = 10;
pub const SHELL_OUTER_MARGIN_BOTTOM: i8 = 12;
/// Sous Windows, le Studio et le Navigateur démarrent directement sous la barre de titre ;
/// une marge haute plus serrée évite de coller les cartes à la barre sans perdre de hauteur utile.
pub const STUDIO_OUTER_MARGIN_TOP: i8 = 6;
pub const STUDIO_OUTER_MARGIN_BOTTOM: i8 = 10;

pub fn shell_workspace_margin() -> egui::Margin {
    egui::Margin {
        left: SHELL_OUTER_MARGIN_X,
        right: SHELL_OUTER_MARGIN_X,
        top: SHELL_OUTER_MARGIN_TOP,
        bottom: SHELL_OUTER_MARGIN_BOTTOM,
    }
}

pub fn studio_workspace_margin() -> egui::Margin {
    egui::Margin {
        left: SHELL_OUTER_MARGIN_X,
        right: SHELL_OUTER_MARGIN_X,
        top: STUDIO_OUTER_MARGIN_TOP,
        bottom: STUDIO_OUTER_MARGIN_BOTTOM,
    }
}

static ACTIVE_THEME_IS_DARK: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    Light,
    #[default]
    Dark,
    Auto,
}

impl Appearance {
    /// Sans préférence enregistrée, la coque démarre en thème sombre : c’est la
    /// palette du Studio de montage, et les deux surfaces se touchent à l’écran.
    /// `auto` reste explicitement le choix « suivre Windows ».
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            Some("auto") => Self::Auto,
            _ => Self::Dark,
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

/// Jetons sombres de la coque, alignés sur les valeurs déjà mesurées du Studio
/// (`app/editing_studio_theme.rs` pour le fond et l’accent cyan,
/// `app/studio_shell_theme.rs` pour l’accent de la barre latérale).
pub const STUDIO_APP_BG: egui::Color32 = egui::Color32::from_rgb(20, 20, 20);
pub const STUDIO_PANEL_BG: egui::Color32 = egui::Color32::from_rgb(24, 24, 28);
pub const STUDIO_SURFACE_BG: egui::Color32 = egui::Color32::from_rgb(32, 32, 36);
pub const STUDIO_CARD_HOVER: egui::Color32 = egui::Color32::from_rgb(40, 40, 48);
pub const STUDIO_BORDER_SUBTLE: egui::Color32 = egui::Color32::from_rgb(38, 38, 43);
pub const STUDIO_BORDER_ACTIVE: egui::Color32 = egui::Color32::from_rgb(56, 56, 68);
pub const STUDIO_ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 193, 205);
pub const STUDIO_SELECTION: egui::Color32 = egui::Color32::from_rgb(36, 44, 52);
pub const STUDIO_ON_ACCENT: egui::Color32 = egui::Color32::from_rgb(6, 40, 43);
pub const STUDIO_TEXT: egui::Color32 = egui::Color32::from_rgb(240, 240, 245);
pub const STUDIO_TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(176, 176, 186);

/// Repli clair des mêmes rôles : gris neutres et accent cyan, sans olive ni beige.
const LIGHT_ACCENT: egui::Color32 = egui::Color32::from_rgb(14, 116, 144);
const LIGHT_TEXT: egui::Color32 = egui::Color32::from_rgb(31, 35, 40);
const LIGHT_TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(85, 93, 102);
const LIGHT_BORDER: egui::Color32 = egui::Color32::from_rgb(216, 220, 225);
const LIGHT_BORDER_ACTIVE: egui::Color32 = egui::Color32::from_rgb(160, 168, 178);
const LIGHT_SURFACE: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const LIGHT_CANVAS: egui::Color32 = egui::Color32::from_rgb(246, 247, 249);
const LIGHT_HOVER: egui::Color32 = egui::Color32::from_rgb(234, 238, 241);
const LIGHT_SELECTION: egui::Color32 = egui::Color32::from_rgb(201, 232, 238);
const DARK_TITLEBAR: egui::Color32 = egui::Color32::from_rgb(31, 31, 31);
const LIGHT_TITLEBAR: egui::Color32 = egui::Color32::from_rgb(238, 241, 244);
const DARK_SIDEBAR: egui::Color32 = egui::Color32::from_rgb(20, 22, 24);
const LIGHT_SIDEBAR: egui::Color32 = egui::Color32::from_rgb(248, 249, 251);

struct Palette {
    accent: egui::Color32,
    text: egui::Color32,
    muted: egui::Color32,
    border: egui::Color32,
    border_active: egui::Color32,
    surface: egui::Color32,
    canvas: egui::Color32,
    hover: egui::Color32,
    active: egui::Color32,
    selection: egui::Color32,
    titlebar: egui::Color32,
    titlebar_surface: egui::Color32,
    sidebar: egui::Color32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                accent: STUDIO_ACCENT,
                text: STUDIO_TEXT,
                muted: STUDIO_TEXT_SECONDARY,
                border: STUDIO_BORDER_SUBTLE,
                border_active: STUDIO_BORDER_ACTIVE,
                surface: STUDIO_SURFACE_BG,
                canvas: STUDIO_PANEL_BG,
                hover: STUDIO_CARD_HOVER,
                active: STUDIO_CARD_HOVER,
                selection: STUDIO_SELECTION,
                titlebar: DARK_TITLEBAR,
                titlebar_surface: egui::Color32::from_rgb(38, 39, 41),
                sidebar: DARK_SIDEBAR,
            }
        } else {
            Self {
                accent: LIGHT_ACCENT,
                text: LIGHT_TEXT,
                muted: LIGHT_TEXT_MUTED,
                border: LIGHT_BORDER,
                border_active: LIGHT_BORDER_ACTIVE,
                surface: LIGHT_SURFACE,
                canvas: LIGHT_CANVAS,
                hover: LIGHT_HOVER,
                active: LIGHT_SELECTION,
                selection: LIGHT_SELECTION,
                titlebar: LIGHT_TITLEBAR,
                titlebar_surface: LIGHT_SURFACE,
                sidebar: LIGHT_SIDEBAR,
            }
        }
    }
}

fn active_palette() -> Palette {
    Palette::new(ACTIVE_THEME_IS_DARK.load(Ordering::Relaxed))
}

pub(crate) fn is_dark_mode() -> bool {
    ACTIVE_THEME_IS_DARK.load(Ordering::Relaxed)
}

pub(crate) fn sidebar_bg() -> egui::Color32 {
    active_palette().sidebar
}

pub(crate) fn application_titlebar_visuals() -> egui::Visuals {
    let dark = is_dark_mode();
    let palette = active_palette();
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = palette.titlebar;
    visuals.window_fill = palette.titlebar_surface;
    visuals.window_stroke = egui::Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = egui::CornerRadius::same(4);
    visuals.menu_corner_radius = egui::CornerRadius::same(4);
    visuals.hyperlink_color = palette.accent;
    visuals.selection.bg_fill = palette.selection;
    visuals.selection.stroke = egui::Stroke::new(1.0, palette.accent);
    visuals.widgets.noninteractive.bg_fill = palette.titlebar;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, palette.muted);
    visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, palette.muted);
    visuals.widgets.hovered.weak_bg_fill = palette.hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, palette.text);
    visuals.widgets.active.weak_bg_fill = palette.active;
    visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, palette.text);
    visuals.widgets.open = visuals.widgets.hovered;
    visuals
}

fn apply_visuals_to_style(style: &mut egui::Style, dark: bool) {
    let palette = Palette::new(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = palette.canvas;
    visuals.window_fill = palette.surface;
    visuals.extreme_bg_color = if dark { STUDIO_APP_BG } else { palette.surface };
    visuals.faint_bg_color = palette.hover;
    visuals.hyperlink_color = palette.accent;
    visuals.selection.bg_fill = palette.selection;
    visuals.selection.stroke = egui::Stroke::new(1.0, palette.accent);
    visuals.widgets.noninteractive.bg_fill = palette.surface;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, palette.muted);
    visuals.widgets.inactive.bg_fill = palette.surface;
    visuals.widgets.inactive.weak_bg_fill = palette.surface;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, palette.text);
    visuals.widgets.hovered.bg_fill = palette.hover;
    visuals.widgets.hovered.weak_bg_fill = palette.hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, palette.border_active);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, palette.text);
    visuals.widgets.active.bg_fill = palette.active;
    visuals.widgets.active.weak_bg_fill = palette.active;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, palette.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, palette.text);
    style.visuals = visuals;
}

pub fn configure(ctx: &egui::Context, density: Density) {
    // Garder les deux palettes indépendantes : egui conserve un style par thème.
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        apply_visuals_to_style(style, true);
    });
    ctx.style_mut_of(egui::Theme::Light, |style| {
        apply_visuals_to_style(style, false);
    });

    let is_dark = ctx.theme() == egui::Theme::Dark;
    ACTIVE_THEME_IS_DARK.store(is_dark, Ordering::Relaxed);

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
    ctx.all_styles_mut(|style| {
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
        STUDIO_ON_ACCENT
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
        .fill(ui.visuals().panel_fill)
        .show(ui, render)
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
    fn appearance_defaults_to_dark_and_keeps_the_explicit_choice() {
        assert_eq!(Appearance::default(), Appearance::Dark);
        assert_eq!(Appearance::from_setting(None), Appearance::Dark);
        assert_eq!(Appearance::from_setting(Some("auto")), Appearance::Auto);
        assert_eq!(Appearance::from_setting(Some("light")), Appearance::Light);
    }

    #[test]
    fn shell_and_studio_outer_margins_are_horizontally_symmetric() {
        let shell = shell_workspace_margin();
        let studio = studio_workspace_margin();
        assert_eq!(shell.left, SHELL_OUTER_MARGIN_X);
        assert_eq!(shell.right, SHELL_OUTER_MARGIN_X);
        assert_eq!(studio.left, SHELL_OUTER_MARGIN_X);
        assert_eq!(studio.right, SHELL_OUTER_MARGIN_X);
        assert!(shell.top > 0 && shell.bottom > 0);
        assert!(studio.top > 0 && studio.bottom > 0);
    }

    #[test]
    fn shell_palette_keeps_the_studio_accent_and_aa_contrast() {
        // Le cyan de la coque est celui du Studio : une seule accentuation à l'écran.
        assert_eq!(STUDIO_ACCENT, egui::Color32::from_rgb(0, 193, 205));
        let ratio = |foreground: egui::Color32, background: egui::Color32| {
            let (a, b) = (luminance(foreground), luminance(background));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for (foreground, background) in [
            (STUDIO_TEXT, STUDIO_PANEL_BG),
            (STUDIO_TEXT_SECONDARY, STUDIO_PANEL_BG),
            (STUDIO_TEXT, STUDIO_SURFACE_BG),
            (STUDIO_ACCENT, STUDIO_PANEL_BG),
            (STUDIO_ON_ACCENT, STUDIO_ACCENT),
            // Les pastilles d'état du Studio se posent sur une surface, plus sur un
            // aplat beige : les trois couleurs sémantiques doivent y tenir aussi.
            (colors(true)[0], STUDIO_SURFACE_BG),
            (colors(true)[1], STUDIO_SURFACE_BG),
            (colors(true)[2], STUDIO_SURFACE_BG),
            (LIGHT_TEXT, LIGHT_SURFACE),
            (LIGHT_TEXT_MUTED, LIGHT_SURFACE),
            (LIGHT_ACCENT, LIGHT_SURFACE),
        ] {
            assert!(
                ratio(foreground, background) >= 4.5,
                "contrast {:.2} below AA for {foreground:?} on {background:?}",
                ratio(foreground, background)
            );
        }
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

    #[test]
    fn theme_switching_preserves_dark_visuals() {
        let context = egui::Context::default();
        configure(&context, Density::Standard);

        context.set_theme(egui::ThemePreference::Light);
        configure(&context, Density::Standard);
        assert!(!context.style().visuals.dark_mode);

        context.set_theme(egui::ThemePreference::Dark);
        configure(&context, Density::Standard);
        assert!(
            context.style().visuals.dark_mode,
            "Le mode sombre a été écrasé par le mode clair !"
        );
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
