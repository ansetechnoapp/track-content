//! Thème natif du Shell : fond de la fenêtre, cadre CEF et pages du Navigateur.
//! « auto » suit Windows, comme `prefers-color-scheme` dans l’interface.

use std::sync::atomic::{AtomicU8, Ordering};
use tao::window::Theme;

const PREFER_DARK: u8 = 0;
const PREFER_LIGHT: u8 = 1;
const PREFER_SYSTEM: u8 = 2;

/// Dernier `ui_appearance` lu ou écrit par ce processus. La fenêtre le relit à
/// chaque cycle, sans rouvrir la base.
static PREFERENCE: AtomicU8 = AtomicU8::new(PREFER_DARK);

fn preference_code(preference: &str) -> u8 {
    match preference.trim() {
        "light" => PREFER_LIGHT,
        "auto" => PREFER_SYSTEM,
        _ => PREFER_DARK,
    }
}

/// À appeler dès que le réglage est lu ou enregistré.
pub(crate) fn remember_preference(preference: &str) {
    PREFERENCE.store(preference_code(preference), Ordering::Release);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeTheme {
    Dark,
    Light,
}

impl NativeTheme {
    pub(crate) fn current(system: Theme) -> Self {
        Self::resolve(PREFERENCE.load(Ordering::Acquire), system)
    }

    fn resolve(preference: u8, system: Theme) -> Self {
        match preference {
            PREFER_LIGHT => Self::Light,
            PREFER_SYSTEM if system == Theme::Light => Self::Light,
            _ => Self::Dark,
        }
    }

    /// Valeur attendue par le protocole CEF.
    pub(crate) const fn token(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// `--bg-app` de `tokens.css`.
    const fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Dark => (0x0c, 0x0d, 0x10),
            Self::Light => (0xea, 0xed, 0xf2),
        }
    }

    pub(crate) const fn rgba(self) -> (u8, u8, u8, u8) {
        let (red, green, blue) = self.rgb();
        (red, green, blue, 255)
    }

    /// `COLORREF` Win32 : `0x00BBGGRR`.
    pub(crate) const fn colorref(self) -> u32 {
        let (red, green, blue) = self.rgb();
        (blue as u32) << 16 | (green as u32) << 8 | red as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_theme_follows_windows_and_explicit_choices_do_not() {
        for (preference, system, expected) in [
            ("auto", Theme::Light, NativeTheme::Light),
            ("auto", Theme::Dark, NativeTheme::Dark),
            ("light", Theme::Dark, NativeTheme::Light),
            ("dark", Theme::Light, NativeTheme::Dark),
            ("sepia", Theme::Light, NativeTheme::Dark),
        ] {
            assert_eq!(
                NativeTheme::resolve(preference_code(preference), system),
                expected,
                "{preference} avec Windows {system:?}"
            );
        }
    }

    #[test]
    fn native_backgrounds_are_the_shell_design_tokens() {
        let tokens = include_str!(concat!(env!("TC_UI_ROOT"), "/src/styles/tokens.css"));
        let declared = tokens
            .lines()
            .filter_map(|line| line.trim().strip_prefix("--bg-app: #"))
            .map(|value| u32::from_str_radix(value.trim_end_matches(';'), 16).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            declared,
            [NativeTheme::Dark, NativeTheme::Light].map(|theme| {
                let (red, green, blue, alpha) = theme.rgba();
                assert_eq!(alpha, 255);
                u32::from_be_bytes([0, red, green, blue])
            })
        );
        assert_eq!(NativeTheme::Dark.colorref(), 0x0010_0d0c);
        assert_eq!(NativeTheme::Light.colorref(), 0x00f2_edea);
    }
}
