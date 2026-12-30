//! Relais clavier Win32/CEF : transmet une liste blanche stricte de raccourcis
//! globaux du Shell vers l'hôte Rust/WebView2 avant que Chromium ne les consomme,
//! tout en préservant AZERTY/AltGr et la saisie dans les champs éditables.
//!
//! Contrat partagé avec `frontend/desktop-ui/src/App.svelte` et `shellShortcuts.ts` :
//! - `Ctrl+Maj+E` (`toggle_browser`) : global partout, y compris en champ éditable.
//! - `Ctrl+K` (`command_palette`) : uniquement hors champ éditable.
//! - `Ctrl+Maj+B` (`toggle_rail`) : uniquement hors champ éditable.
//! - `Ctrl+Maj+S` (`toggle_sessions`) : uniquement hors champ éditable.

use cef::*;

/// Couleur `--bg-app` sombre (`tokens.css:10`, `#0c0d10`) en ARGB 32 bits.
pub(crate) const DARK_BG_APP_ARGB: u32 = 0xFF0C_0D10;
/// Couleur `--bg-app` claire (`tokens.css:93`, `#eaedf2`) en ARGB 32 bits.
pub(crate) const LIGHT_BG_APP_ARGB: u32 = 0xFFEA_EDF2;

/// Touches virtuelles Windows (VK_*).
const VK_B: i32 = 0x42;
const VK_E: i32 = 0x45;
const VK_K: i32 = 0x4B;
const VK_S: i32 = 0x53;

/// Drapeaux CEF (`cef_event_flags_t`) nécessaires au filtrage clavier.
const FLAG_SHIFT_DOWN: u32 = 1 << 1;
const FLAG_CONTROL_DOWN: u32 = 1 << 2;
const FLAG_ALT_DOWN: u32 = 1 << 3;
const FLAG_COMMAND_DOWN: u32 = 1 << 7;
const FLAG_ALTGR_DOWN: u32 = 1 << 12;
const FLAG_IS_REPEAT: u32 = 1 << 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellShortcut {
    CommandPalette,
    ToggleBrowser,
    ToggleRail,
    ToggleSessions,
}

impl ShellShortcut {
    /// Valeur transportée par `Event::ShellShortcut`.
    pub const fn token(self) -> &'static str {
        match self {
            Self::CommandPalette => "command_palette",
            Self::ToggleBrowser => "toggle_browser",
            Self::ToggleRail => "toggle_rail",
            Self::ToggleSessions => "toggle_sessions",
        }
    }
}

/// Thème imposé par le Shell. Le réglage « auto » est résolu par l’hôte, qui
/// connaît le thème de Windows : le moteur ne reçoit que `light` ou `dark`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserAppearance {
    Light,
    Dark,
}

impl BrowserAppearance {
    /// `None` : aucun thème imposé. Les surfaces de rendu locales gardent ainsi
    /// les couleurs par défaut de Chromium, donc des images identiques.
    pub fn from_token(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    /// Couleur de fond initiale ARGB alignée sur `--bg-app`.
    pub const fn background_argb(self) -> u32 {
        match self {
            Self::Light => LIGHT_BG_APP_ARGB,
            Self::Dark => DARK_BG_APP_ARGB,
        }
    }

    /// Couleur GDI Win32 (`COLORREF = 0x00BBGGRR`) pour `WM_ERASEBKGND`.
    pub const fn win32_colorref(self) -> u32 {
        let argb = self.background_argb();
        let r = (argb >> 16) & 0xFF;
        let g = (argb >> 8) & 0xFF;
        let b = argb & 0xFF;
        (b << 16) | (g << 8) | r
    }

    pub fn cef_color_variant(self) -> ColorVariant {
        match self {
            Self::Light => ColorVariant::LIGHT,
            Self::Dark => ColorVariant::DARK,
        }
    }
}

/// Fonction pure et déterministe de classification des raccourcis globaux.
///
/// Garde-fous critiques :
/// - **AZERTY / AltGr** : sous Windows, AltGr envoie `Ctrl+Alt`. Toute frappe
///   combinant `Ctrl` et `Alt` est immédiatement ignorée pour préserver
///   `{ [ | @ ] } ~ #`.
/// - **Champs éditables** : seul `Ctrl+Maj+E` (bascule Studio <-> Navigateur)
///   reste actif dans un champ éditable ; `Ctrl+K`, `Ctrl+Maj+B` et `Ctrl+Maj+S`
///   exigent `!focus_on_editable_field` (parité stricte avec `App.svelte`).
/// - **Raccourcis locaux** : `Ctrl+C/V/X/Z/Y/A/F/L/R` et `Ctrl+T/W/Tab/1..9`
///   restent intégralement gérés par Chromium / `native_commands.rs`.
pub fn classify_shell_shortcut(
    windows_key_code: i32,
    modifiers: u32,
    focus_on_editable_field: bool,
) -> Option<ShellShortcut> {
    let ctrl = (modifiers & FLAG_CONTROL_DOWN) != 0;
    let alt = (modifiers & FLAG_ALT_DOWN) != 0;
    let shift = (modifiers & FLAG_SHIFT_DOWN) != 0;
    let meta = (modifiers & FLAG_COMMAND_DOWN) != 0;
    // Selon la disposition, Chromium remplace `Ctrl+Alt` par ce seul drapeau.
    let altgr = (modifiers & FLAG_ALTGR_DOWN) != 0;

    // Garde-fou absolu AZERTY / AltGr et touches Meta.
    if !ctrl || alt || altgr || meta {
        return None;
    }

    match (windows_key_code, shift) {
        (VK_E, true) => Some(ShellShortcut::ToggleBrowser),
        (VK_K, false) if !focus_on_editable_field => Some(ShellShortcut::CommandPalette),
        (VK_B, true) if !focus_on_editable_field => Some(ShellShortcut::ToggleRail),
        (VK_S, true) if !focus_on_editable_field => Some(ShellShortcut::ToggleSessions),
        _ => None,
    }
}

/// Une touche maintenue répète `RAWKEYDOWN` : seul le premier appui agit, sinon
/// `Ctrl+Maj+E` basculerait en boucle entre le Studio et le Navigateur.
const fn is_first_press(modifiers: u32) -> bool {
    modifiers & FLAG_IS_REPEAT == 0
}

wrap_keyboard_handler! {
    pub struct ShellKeyboardRelay;
    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: Option<&mut sys::MSG>,
            _is_keyboard_shortcut: Option<&mut i32>,
        ) -> i32 {
            let Some(event) = event else {
                return 0;
            };
            if event.type_ != KeyEventType::RAWKEYDOWN {
                return 0;
            }
            let editable = event.focus_on_editable_field != 0;
            let Some(shortcut) =
                classify_shell_shortcut(event.windows_key_code, event.modifiers, editable)
            else {
                return 0;
            };
            if is_first_press(event.modifiers) {
                crate::host::emit_shell_shortcut(shortcut);
            }
            // Consommé, répétitions comprises : ni la page ni Chromium ne doivent
            // exécuter en plus leur propre `Ctrl+Maj+B`.
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    include!("../../crates/tc-core/src/ui_root.rs");

    #[test]
    fn relays_whitelisted_shortcuts_and_protects_azerty_altgr() {
        assert_eq!(
            classify_shell_shortcut(VK_K, FLAG_CONTROL_DOWN, false),
            Some(ShellShortcut::CommandPalette)
        );
        // Dans un champ texte (YouTube Studio / Docs), Ctrl+K / Ctrl+Maj+B / Ctrl+Maj+S restent à la page.
        assert_eq!(
            classify_shell_shortcut(VK_K, FLAG_CONTROL_DOWN, true),
            None
        );
        assert_eq!(
            classify_shell_shortcut(VK_B, FLAG_CONTROL_DOWN | FLAG_SHIFT_DOWN, true),
            None
        );
        assert_eq!(
            classify_shell_shortcut(VK_S, FLAG_CONTROL_DOWN | FLAG_SHIFT_DOWN, true),
            None
        );
        // Ctrl+Maj+E bascule Studio <-> Navigateur partout, y compris en champ éditable.
        assert_eq!(
            classify_shell_shortcut(VK_E, FLAG_CONTROL_DOWN | FLAG_SHIFT_DOWN, true),
            Some(ShellShortcut::ToggleBrowser)
        );
        // Ctrl+Maj+B replie/déplie le rail Navigateur hors champ éditable.
        assert_eq!(
            classify_shell_shortcut(VK_B, FLAG_CONTROL_DOWN | FLAG_SHIFT_DOWN, false),
            Some(ShellShortcut::ToggleRail)
        );
        // Ctrl+Maj+S bascule le panneau Sessions du Navigateur hors champ éditable.
        assert_eq!(
            classify_shell_shortcut(VK_S, FLAG_CONTROL_DOWN | FLAG_SHIFT_DOWN, false),
            Some(ShellShortcut::ToggleSessions)
        );
        // AltGr sur Ctrl+Alt+Maj+S reste protégé pour AZERTY.
        assert_eq!(
            classify_shell_shortcut(
                VK_S,
                FLAG_CONTROL_DOWN | FLAG_ALT_DOWN | FLAG_SHIFT_DOWN,
                false
            ),
            None
        );
        // Ctrl+S (enregistrer la page) reste à Chromium.
        assert_eq!(
            classify_shell_shortcut(VK_S, FLAG_CONTROL_DOWN, false),
            None
        );
        // AltGr (Ctrl+Alt) sur clavier AZERTY ne doit jamais être intercepté.
        assert_eq!(
            classify_shell_shortcut(VK_K, FLAG_CONTROL_DOWN | FLAG_ALT_DOWN, false),
            None
        );
        assert_eq!(
            classify_shell_shortcut(
                VK_E,
                FLAG_CONTROL_DOWN | FLAG_ALT_DOWN | FLAG_SHIFT_DOWN,
                false
            ),
            None
        );
        // Chromium peut signaler AltGr par son drapeau propre, sans `Alt`.
        assert_eq!(
            classify_shell_shortcut(VK_K, FLAG_CONTROL_DOWN | FLAG_ALTGR_DOWN, false),
            None
        );
        // Raccourcis locaux Chromium jamais interceptés.
        assert_eq!(classify_shell_shortcut(0x43, FLAG_CONTROL_DOWN, false), None); // Ctrl+C
        assert_eq!(classify_shell_shortcut(0x54, FLAG_CONTROL_DOWN, false), None); // Ctrl+T
        assert_eq!(classify_shell_shortcut(0x57, FLAG_CONTROL_DOWN, false), None); // Ctrl+W
    }

    #[test]
    fn a_held_key_is_consumed_but_relayed_only_once() {
        let pressed = FLAG_CONTROL_DOWN | FLAG_SHIFT_DOWN;
        assert!(is_first_press(pressed));
        let held = pressed | FLAG_IS_REPEAT;
        assert!(!is_first_press(held));
        assert_eq!(
            classify_shell_shortcut(VK_E, held, false),
            Some(ShellShortcut::ToggleBrowser),
            "la répétition reste reconnue pour ne pas atteindre la page"
        );
    }

    #[test]
    fn shortcut_tokens_match_the_shell_contract() {
        assert_eq!(ShellShortcut::CommandPalette.token(), "command_palette");
        assert_eq!(ShellShortcut::ToggleBrowser.token(), "toggle_browser");
        assert_eq!(ShellShortcut::ToggleRail.token(), "toggle_rail");
        assert_eq!(ShellShortcut::ToggleSessions.token(), "toggle_sessions");
    }

    #[test]
    fn shortcut_tokens_stay_in_parity_with_frontend_shell_shortcuts() {
        let desktop_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let ts = std::fs::read_to_string(ui_root(desktop_root).join("src/lib/shellShortcuts.ts"))
            .expect("shellShortcuts.ts de l'interface");
        for shortcut in [
            ShellShortcut::CommandPalette,
            ShellShortcut::ToggleBrowser,
            ShellShortcut::ToggleRail,
            ShellShortcut::ToggleSessions,
        ] {
            let quoted = format!("'{}'", shortcut.token());
            assert!(
                ts.contains(&quoted),
                "jeton {quoted} absent de shellShortcuts.ts"
            );
        }
    }

    #[test]
    fn appearance_maps_tokens_and_win32_colorref() {
        assert_eq!(BrowserAppearance::from_token("dark"), Some(BrowserAppearance::Dark));
        assert_eq!(BrowserAppearance::from_token("LIGHT"), Some(BrowserAppearance::Light));
        for unspecified in ["", "auto", "system"] {
            assert_eq!(BrowserAppearance::from_token(unspecified), None);
        }
        assert_eq!(BrowserAppearance::Dark.background_argb(), 0xFF0C_0D10);
        assert_eq!(BrowserAppearance::Dark.win32_colorref(), 0x0010_0D0C);
        assert_eq!(BrowserAppearance::Light.background_argb(), 0xFFEA_EDF2);
        assert_eq!(BrowserAppearance::Light.win32_colorref(), 0x00F2_EDEA);
    }

    #[test]
    fn backgrounds_are_the_shell_design_tokens() {
        let desktop_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let tokens = std::fs::read_to_string(ui_root(desktop_root).join("src/styles/tokens.css"))
            .expect("tokens.css de l'interface");
        let declared = tokens
            .lines()
            .filter_map(|line| line.trim().strip_prefix("--bg-app: #"))
            .map(|value| u32::from_str_radix(value.trim_end_matches(';'), 16).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            declared,
            [BrowserAppearance::Dark, BrowserAppearance::Light]
                .map(|appearance| appearance.background_argb() & 0x00FF_FFFF)
        );
    }
}
