use super::egui;

macro_rules! theme_color {
    ($name:ident, $dark:expr, $light:expr) => {
        #[allow(non_snake_case)]
        pub(super) fn $name() -> egui::Color32 {
            if crate::ui_theme::is_dark_mode() { $dark } else { $light }
        }
    };
}

// Rôles de surface et de texte. Ils sont lus au moment du dessin pour que le
// Studio suive le même choix Clair/Sombre que la coque de l'application.
theme_color!(APP_BG, egui::Color32::from_rgb(17, 19, 21), egui::Color32::from_rgb(246, 247, 249));
theme_color!(STRIP, egui::Color32::from_rgb(25, 28, 32), egui::Color32::from_rgb(239, 242, 245));
theme_color!(PANEL, egui::Color32::from_rgb(27, 30, 34), egui::Color32::WHITE);
theme_color!(PANEL_HEADER, STRIP(), egui::Color32::from_rgb(245, 247, 249));
theme_color!(PANEL_RAISED, egui::Color32::from_rgb(35, 39, 44), egui::Color32::from_rgb(241, 244, 247));
theme_color!(CANVAS, egui::Color32::from_rgb(32, 36, 40), egui::Color32::from_rgb(248, 249, 251));
theme_color!(PLAYER_BG, egui::Color32::BLACK, egui::Color32::BLACK);
theme_color!(GUTTER, egui::Color32::from_rgb(32, 36, 40), egui::Color32::from_rgb(239, 242, 245));
theme_color!(ROW_SELECTED, egui::Color32::from_rgb(20, 57, 61), egui::Color32::from_rgb(216, 239, 243));
theme_color!(SEPARATOR, egui::Color32::from_rgb(54, 60, 67), egui::Color32::from_rgb(216, 220, 225));
theme_color!(HOVER, egui::Color32::from_rgb(42, 47, 53), egui::Color32::from_rgb(234, 238, 241));
theme_color!(ACTIVE, egui::Color32::from_rgb(51, 59, 65), egui::Color32::from_rgb(220, 234, 238));
theme_color!(MENU_PRESSED_BG, egui::Color32::from_rgb(35, 39, 44), egui::Color32::from_rgb(228, 235, 239));
theme_color!(INPUT_BG, egui::Color32::from_rgb(17, 19, 21), egui::Color32::WHITE);
theme_color!(ACCENT, egui::Color32::from_rgb(8, 194, 205), egui::Color32::from_rgb(14, 116, 144));
theme_color!(ACCENT_HOVER, egui::Color32::from_rgb(34, 207, 218), egui::Color32::from_rgb(12, 98, 120));
theme_color!(TEXT, egui::Color32::from_rgb(229, 233, 237), egui::Color32::from_rgb(31, 35, 40));
theme_color!(TEXT_MUTED, egui::Color32::from_rgb(160, 169, 178), egui::Color32::from_rgb(85, 93, 102));
theme_color!(TEXT_DISABLED, egui::Color32::from_rgb(115, 125, 134), egui::Color32::from_rgb(133, 142, 150));
theme_color!(TEXT_ICON, egui::Color32::from_rgb(201, 201, 201), egui::Color32::from_rgb(87, 96, 103));
theme_color!(TRACK_HIDDEN_CLIP_BORDER, egui::Color32::from_rgb(105, 110, 118), egui::Color32::from_rgb(120, 128, 136));
theme_color!(ON_ACCENT, egui::Color32::from_rgb(6, 40, 43), egui::Color32::WHITE);
theme_color!(ERROR, egui::Color32::from_rgb(211, 112, 103), egui::Color32::from_rgb(157, 28, 28));
theme_color!(WARNING, egui::Color32::from_rgb(212, 165, 80), egui::Color32::from_rgb(120, 75, 0));
theme_color!(STATUS_SUCCESS, egui::Color32::from_rgb(133, 220, 170), egui::Color32::from_rgb(23, 102, 45));
theme_color!(STATUS_SUCCESS_BG, egui::Color32::from_rgb(20, 50, 30), egui::Color32::from_rgb(225, 242, 230));
theme_color!(STATUS_WARNING_BG, egui::Color32::from_rgb(50, 40, 20), egui::Color32::from_rgb(250, 237, 206));
theme_color!(STATUS_NEUTRAL_BG, egui::Color32::from_rgb(40, 40, 45), egui::Color32::from_rgb(241, 244, 247));
theme_color!(STATUS_ERROR_BG, egui::Color32::from_rgb(73, 45, 43), egui::Color32::from_rgb(252, 233, 231));
theme_color!(STATUS_ACCENT_BG, egui::Color32::from_rgb(23, 53, 58), egui::Color32::from_rgb(216, 239, 243));
theme_color!(STATUS_VARIATION_BG, egui::Color32::from_rgb(49, 39, 75), egui::Color32::from_rgb(231, 225, 244));
theme_color!(STATUS_VARIATION, egui::Color32::from_rgb(223, 208, 255), egui::Color32::from_rgb(104, 70, 166));
theme_color!(AB_B_ACCENT, egui::Color32::from_rgb(160, 138, 255), egui::Color32::from_rgb(104, 70, 166));
theme_color!(WORK_AREA_ACCENT, egui::Color32::from_rgb(184, 133, 255), egui::Color32::from_rgb(123, 72, 190));
theme_color!(WORK_AREA_BG, egui::Color32::from_rgb(38, 30, 51), egui::Color32::from_rgb(239, 232, 247));
theme_color!(TIMELINE_HIGHLIGHT_BG, egui::Color32::from_rgb(173, 125, 35), egui::Color32::from_rgb(250, 237, 206));
theme_color!(TIMELINE_HIGHLIGHT_TEXT, egui::Color32::WHITE, egui::Color32::from_rgb(66, 48, 13));
theme_color!(PLAYHEAD, egui::Color32::from_rgb(147, 147, 147), egui::Color32::from_rgb(103, 113, 121));
theme_color!(PLAYHEAD_HANDLE, egui::Color32::WHITE, egui::Color32::from_rgb(31, 35, 40));
theme_color!(TEXTURE_TINT, egui::Color32::WHITE, egui::Color32::WHITE);
theme_color!(GRID, egui::Color32::from_rgb(42, 47, 53), egui::Color32::from_rgb(222, 226, 230));
theme_color!(BACKDROP, egui::Color32::from_black_alpha(132), egui::Color32::from_black_alpha(96));
theme_color!(COMMENT_TO_VERIFY, egui::Color32::from_rgb(115, 180, 236), egui::Color32::from_rgb(43, 100, 152));
theme_color!(COMMENT_RESOLVED, egui::Color32::from_rgb(91, 164, 126), egui::Color32::from_rgb(37, 112, 76));
theme_color!(COMMENT_OPEN, egui::Color32::from_rgb(238, 185, 77), egui::Color32::from_rgb(133, 83, 9));

// Les familles de clips restent reconnaissables sur un canevas clair.
theme_color!(CLIP_VIDEO_BODY, egui::Color32::from_rgb(38, 58, 62), egui::Color32::from_rgb(212, 236, 239));
theme_color!(CLIP_VIDEO_HEAD, ACCENT(), egui::Color32::from_rgb(14, 116, 144));
theme_color!(CLIP_IMAGE_BODY, egui::Color32::from_rgb(58, 47, 77), egui::Color32::from_rgb(234, 226, 247));
theme_color!(CLIP_IMAGE_HEAD, egui::Color32::from_rgb(155, 132, 214), egui::Color32::from_rgb(115, 89, 166));
theme_color!(CLIP_TEXT_BODY, egui::Color32::from_rgb(33, 59, 49), egui::Color32::from_rgb(218, 239, 226));
theme_color!(CLIP_TEXT_HEAD, egui::Color32::from_rgb(79, 191, 143), egui::Color32::from_rgb(34, 128, 86));
theme_color!(CLIP_AUDIO_BODY, egui::Color32::from_rgb(38, 58, 72), egui::Color32::from_rgb(215, 229, 240));
theme_color!(CLIP_AUDIO_HEAD, egui::Color32::from_rgb(91, 135, 168), egui::Color32::from_rgb(60, 103, 138));
theme_color!(CLIP_SEQUENCER_BODY, egui::Color32::from_rgb(46, 32, 64), egui::Color32::from_rgb(232, 219, 245));
theme_color!(CLIP_SEQUENCER_HEAD, egui::Color32::from_rgb(175, 82, 222), egui::Color32::from_rgb(115, 40, 159));
theme_color!(PARTITION_VOICE_BODY, egui::Color32::from_rgb(58, 64, 50), egui::Color32::from_rgb(231, 238, 221));
theme_color!(PARTITION_MUSIC_BODY, egui::Color32::from_rgb(51, 47, 66), egui::Color32::from_rgb(229, 222, 243));
theme_color!(PARTITION_EFFECT_BODY, egui::Color32::from_rgb(62, 51, 44), egui::Color32::from_rgb(244, 231, 219));
theme_color!(AUDIO_TRACK_VOICE_ACCENT, egui::Color32::from_rgb(80, 200, 180), egui::Color32::from_rgb(20, 117, 104));
theme_color!(AUDIO_TRACK_MUSIC_ACCENT, egui::Color32::from_rgb(140, 120, 220), egui::Color32::from_rgb(104, 70, 166));
theme_color!(AUDIO_TRACK_EFFECT_ACCENT, egui::Color32::from_rgb(220, 160, 60), egui::Color32::from_rgb(164, 92, 0));
theme_color!(AUDIO_SOLO_GOLD, egui::Color32::from_rgb(238, 185, 77), egui::Color32::from_rgb(139, 95, 0));
theme_color!(AUDIO_CLIP_VOICE_BODY, egui::Color32::from_rgb(31, 46, 43), egui::Color32::from_rgb(222, 240, 236));
theme_color!(AUDIO_CLIP_VOICE_BAND, egui::Color32::from_rgb(38, 71, 66), egui::Color32::from_rgb(199, 230, 224));
theme_color!(AUDIO_CLIP_VOICE_WAVE, egui::Color32::from_rgb(110, 231, 210), egui::Color32::from_rgb(20, 117, 104));
theme_color!(AUDIO_CLIP_MUSIC_BODY, egui::Color32::from_rgb(34, 30, 51), egui::Color32::from_rgb(236, 229, 248));
theme_color!(AUDIO_CLIP_MUSIC_BAND, egui::Color32::from_rgb(49, 43, 75), egui::Color32::from_rgb(218, 207, 241));
theme_color!(AUDIO_CLIP_MUSIC_WAVE, egui::Color32::from_rgb(180, 162, 248), egui::Color32::from_rgb(104, 70, 166));
theme_color!(AUDIO_CLIP_EFFECT_BODY, egui::Color32::from_rgb(48, 36, 26), egui::Color32::from_rgb(249, 237, 220));
theme_color!(AUDIO_CLIP_EFFECT_BAND, egui::Color32::from_rgb(70, 52, 36), egui::Color32::from_rgb(241, 220, 189));
theme_color!(AUDIO_CLIP_EFFECT_WAVE, egui::Color32::from_rgb(246, 193, 104), egui::Color32::from_rgb(164, 92, 0));
theme_color!(AUDIO_CLIP_CANDIDATE_BODY, egui::Color32::from_rgb(59, 43, 25), egui::Color32::from_rgb(250, 240, 220));
theme_color!(AUDIO_CLIP_CANDIDATE_BAND, egui::Color32::from_rgb(82, 60, 33), egui::Color32::from_rgb(244, 225, 190));
theme_color!(AUDIO_CLIP_CANDIDATE_WAVE, egui::Color32::from_rgb(245, 205, 145), egui::Color32::from_rgb(145, 91, 13));
theme_color!(AUDIO_CLIP_CANDIDATE_EDGE, egui::Color32::from_rgb(236, 181, 91), egui::Color32::from_rgb(145, 91, 13));
theme_color!(KEYFRAME_POSITION, egui::Color32::from_rgb(76, 205, 197), egui::Color32::from_rgb(20, 117, 104));
theme_color!(KEYFRAME_SCALE, egui::Color32::from_rgb(126, 181, 255), egui::Color32::from_rgb(41, 108, 192));
theme_color!(KEYFRAME_ROTATION, egui::Color32::from_rgb(196, 144, 255), egui::Color32::from_rgb(123, 72, 190));
theme_color!(KEYFRAME_OPACITY, egui::Color32::from_rgb(241, 192, 101), egui::Color32::from_rgb(161, 102, 0));

pub(super) fn track_hidden_row_tint() -> egui::Color32 {
    if crate::ui_theme::is_dark_mode() {
        egui::Color32::from_rgba_unmultiplied(98, 105, 112, 38)
    } else {
        egui::Color32::from_rgba_unmultiplied(98, 105, 112, 24)
    }
}
pub(super) fn track_hidden_clip_tint() -> egui::Color32 {
    if crate::ui_theme::is_dark_mode() {
        egui::Color32::from_rgba_unmultiplied(87, 94, 101, 138)
    } else {
        egui::Color32::from_rgba_unmultiplied(87, 94, 101, 88)
    }
}
/// Assombrit une couleur de `factor` : une piste coupée se lit plus sombre que
/// la piste active, sans changer de teinte.
pub(super) fn darken_color(color: egui::Color32, factor: f32) -> egui::Color32 {
    egui::Color32::from_rgb(
        (color.r() as f32 * factor) as u8,
        (color.g() as f32 * factor) as u8,
        (color.b() as f32 * factor) as u8,
    )
}

pub(super) const RADIUS_PANEL: u8 = 6;
pub(super) const RADIUS_CONTROL: u8 = 7;
pub(super) const RADIUS_CLIP: u8 = 4;
pub(super) const CHRONOLOGY_BAR_HEIGHT: f32 = 28.0;
pub(super) const STRIP_HEIGHT: f32 = 32.0;
pub(super) const RULER_HEIGHT: f32 = 24.0;
pub(super) const TIMELINE_ROW_MAX_HEIGHT: f32 = 84.0;
pub(super) const UNIFIED_HEADER_WIDTH_WIDE: f32 = 220.0;
pub(super) const UNIFIED_HEADER_WIDTH_COMPACT: f32 = 172.0;
pub(super) const UNIFIED_HEADER_COMPACT_BREAKPOINT: f32 = 1180.0;

pub(super) fn unified_header_width(available_width: f32) -> f32 {
    if available_width < UNIFIED_HEADER_COMPACT_BREAKPOINT {
        UNIFIED_HEADER_WIDTH_COMPACT
    } else {
        UNIFIED_HEADER_WIDTH_WIDE
    }
}

pub(super) const TEXT_TITLE: f32 = 15.0;
pub(super) const TEXT_PANEL_TITLE: f32 = 12.5;
pub(super) const TEXT_BODY: f32 = 13.0;
pub(super) const TEXT_SMALL: f32 = 11.0;
pub(super) const TEXT_TINY: f32 = 10.0;
pub(super) const TEXT_MONO: f32 = 11.0;

const UI_FAMILY_NAME: &str = "studio-ui";
const BOLD_FAMILY_NAME: &str = "studio-bold";
const MONO_FAMILY_NAME: &str = "studio-mono";
const FONTS_INSTALLED_ID: &str = "track-content-studio-fonts";
const FONTS_BOUND_ID: &str = "track-content-studio-fonts-bound";

pub(super) fn ui_family() -> egui::FontFamily {
    egui::FontFamily::Name(UI_FAMILY_NAME.into())
}

pub(super) fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(BOLD_FAMILY_NAME.into())
}

pub(super) fn mono_family() -> egui::FontFamily {
    egui::FontFamily::Name(MONO_FAMILY_NAME.into())
}

// `Context::set_fonts` n'active les familles qu'au pass suivant : le premier
// pass du Studio doit donc se rabattre sur les familles d'egui pour ne pas
// façonner de texte avec une famille non liée (panic epaint).
pub(super) fn fonts_bound(ctx: &egui::Context) -> bool {
    let id = egui::Id::new(FONTS_BOUND_ID);
    if ctx.data(|data| data.get_temp::<bool>(id).unwrap_or(false)) {
        return true;
    }
    let bound = ctx.fonts(|fonts| {
        let families = fonts.families();
        families.contains(&ui_family())
            && families.contains(&bold_family())
            && families.contains(&mono_family())
    });
    if bound {
        ctx.data_mut(|data| data.insert_temp(id, true));
    }
    bound
}

pub(super) fn ui_font(ctx: &egui::Context, size: f32) -> egui::FontId {
    let family = if fonts_bound(ctx) {
        ui_family()
    } else {
        egui::FontFamily::Proportional
    };
    egui::FontId::new(size, family)
}

pub(super) fn bold_font(ctx: &egui::Context, size: f32) -> egui::FontId {
    let family = if fonts_bound(ctx) {
        bold_family()
    } else {
        egui::FontFamily::Proportional
    };
    egui::FontId::new(size, family)
}

pub(super) fn mono_font(ctx: &egui::Context, size: f32) -> egui::FontId {
    let family = if fonts_bound(ctx) {
        mono_family()
    } else {
        egui::FontFamily::Monospace
    };
    egui::FontId::new(size, family)
}

pub(super) fn alpha(color: egui::Color32, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

pub(super) fn color_from_rgb(rgb: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn read_font(candidates: &[std::path::PathBuf]) -> Option<Vec<u8>> {
    candidates.iter().find_map(|path| std::fs::read(path).ok())
}

fn windows_font(name: &str) -> Option<std::path::PathBuf> {
    let root = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("C:/Windows"));
    let path = root.join("Fonts").join(name);
    path.exists().then_some(path)
}

fn studio_proportional_font() -> Option<Vec<u8>> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("assets/fonts/InterVariable.ttf"));
    }
    candidates.push(std::path::PathBuf::from("assets/fonts/InterVariable.ttf"));
    if let Some(path) = windows_font("segoeui.ttf") {
        candidates.push(path);
    }
    read_font(&candidates)
}

pub(super) fn install_fonts(ctx: &egui::Context) {
    let installed = egui::Id::new(FONTS_INSTALLED_ID);
    if ctx.data(|data| data.get_temp::<bool>(installed).unwrap_or(false)) {
        return;
    }
    let mut fonts = egui::FontDefinitions::default();
    let default_proportional = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_monospace = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut ui_fonts = Vec::new();
    if let Some(bytes) = studio_proportional_font() {
        fonts.font_data.insert(
            "studio-ui".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        ui_fonts.push("studio-ui".to_owned());
    }
    ui_fonts.extend(default_proportional.iter().cloned());
    fonts.families.insert(ui_family(), ui_fonts);

    let mut bold = Vec::new();
    if let Some(path) = windows_font("segoeuib.ttf")
        && let Ok(bytes) = std::fs::read(path)
    {
        fonts.font_data.insert(
            "studio-ui-bold".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        bold.push("studio-ui-bold".to_owned());
    }
    bold.extend(default_proportional);
    fonts.families.insert(bold_family(), bold);

    let mut mono = Vec::new();
    if let Some(path) = windows_font("consola.ttf")
        && let Ok(bytes) = std::fs::read(path)
    {
        fonts.font_data.insert(
            "studio-mono".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        mono.push("studio-mono".to_owned());
    }
    mono.extend(default_monospace);
    fonts.families.insert(mono_family(), mono);

    ctx.set_fonts(fonts);
    ctx.data_mut(|data| data.insert_temp(installed, true));
}

pub(super) fn apply_visuals(style: &mut egui::Style, fonts_bound: bool) {
    let (ui, bold, mono) = if fonts_bound {
        (ui_family(), bold_family(), mono_family())
    } else {
        (
            egui::FontFamily::Proportional,
            egui::FontFamily::Proportional,
            egui::FontFamily::Monospace,
        )
    };
    let dark = style.visuals.dark_mode;
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = APP_BG();
    visuals.window_fill = PANEL();
    visuals.extreme_bg_color = INPUT_BG();
    visuals.faint_bg_color = PANEL_RAISED();
    visuals.hyperlink_color = ACCENT();
    visuals.selection.bg_fill = alpha(ACCENT(), 41);
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT());
    visuals.widgets.noninteractive.bg_fill = PANEL();
    visuals.widgets.noninteractive.weak_bg_fill = PANEL();
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, SEPARATOR());
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT());
    visuals.widgets.inactive.bg_fill = PANEL_RAISED();
    visuals.widgets.inactive.weak_bg_fill = PANEL_RAISED();
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, SEPARATOR());
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT());
    visuals.widgets.hovered.bg_fill = HOVER();
    visuals.widgets.hovered.weak_bg_fill = HOVER();
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT_HOVER());
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT());
    visuals.widgets.active.bg_fill = ACTIVE();
    visuals.widgets.active.weak_bg_fill = ACTIVE();
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT());
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, TEXT());
    visuals.widgets.open.bg_fill = PANEL_RAISED();
    visuals.widgets.open.weak_bg_fill = PANEL_RAISED();
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, SEPARATOR());
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, TEXT());
    visuals.window_stroke = egui::Stroke::new(1.0, SEPARATOR());
    visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_PANEL);
    visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_PANEL);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(RADIUS_CONTROL);
    }
    style.visuals = visuals;
    style.animation_time = 0.09;
    style.spacing.button_padding = egui::vec2(10.0, 4.0);
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(TEXT_TITLE, bold.clone()),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(TEXT_BODY, ui.clone()),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(TEXT_BODY, ui.clone()),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(TEXT_SMALL, ui.clone()),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(TEXT_MONO, mono.clone()),
    );
}

// Alias de palette pour les surfaces partagées autour du Studio.
#[allow(non_snake_case)]
pub(super) fn STUDIO_CANVAS() -> egui::Color32 { APP_BG() }
#[allow(non_snake_case)]
pub(super) fn STUDIO_BORDER() -> egui::Color32 { SEPARATOR() }
#[allow(non_snake_case)]
pub(super) fn STUDIO_ACCENT() -> egui::Color32 { ACCENT() }

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: egui::Color32) -> f64 {
        fn channel(value: u8) -> f64 {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: egui::Color32, b: egui::Color32) -> f64 {
        let (lighter, darker) = {
            let a = luminance(a);
            let b = luminance(b);
            if a >= b { (a, b) } else { (b, a) }
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn studio_text_contrast_meets_aa() {
        for (foreground, background) in [
            (TEXT(), PANEL()),
            (TEXT(), STRIP()),
            (TEXT_MUTED(), PANEL()),
            (TEXT_MUTED(), STRIP()),
            (TEXT_MUTED(), CANVAS()),
            (ACCENT(), PANEL()),
            (ON_ACCENT(), ACCENT()),
            (ERROR(), PANEL()),
            (PLAYHEAD(), CANVAS()),
        ] {
            assert!(
                contrast(foreground, background) >= 4.5,
                "contrast {:.2} below AA for {:?} on {:?}",
                contrast(foreground, background),
                foreground,
                background
            );
        }
    }
}
