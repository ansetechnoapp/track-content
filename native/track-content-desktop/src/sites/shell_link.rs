//! Ce que le Shell et le Navigateur échangent à chaque cycle de la fenêtre :
//! thème, place laissée aux onglets et raccourcis globaux frappés dans une page.
use super::Workspace;

/// Jetons du protocole CEF v13. Tout autre texte venu du moteur est ignoré.
const SHELL_SHORTCUTS: [&str; 4] = [
    "command_palette",
    "toggle_browser",
    "toggle_rail",
    "toggle_sessions",
];

fn known_shortcut(raw: &str) -> Option<&'static str> {
    SHELL_SHORTCUTS.into_iter().find(|known| *known == raw)
}

impl Workspace {
    /// Le moteur n’est prévenu que si le thème change.
    pub(crate) fn set_browser_appearance(&mut self, appearance: &'static str) {
        self.flow_browser.appearance = appearance;
    }

    /// Panneau latéral, lecture et export gardent moins d’onglets en mémoire.
    pub(crate) fn constrain_live_tabs(&mut self, constrained: bool) {
        self.flow_browser.tab_suspender.set_constrained(constrained);
    }

    pub(crate) fn take_shell_shortcuts(&mut self) -> Vec<&'static str> {
        self.flow_browser
            .shell_shortcuts
            .drain(..)
            .filter_map(|raw| known_shortcut(&raw))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_protocol_shortcuts_reach_the_shell() {
        let mut workspace = Workspace::default();
        workspace.flow_browser.shell_shortcuts.extend(
            ["toggle_browser", "close_window", "", "command_palette", "toggle_sessions"]
                .map(str::to_owned),
        );
        assert_eq!(
            workspace.take_shell_shortcuts(),
            ["toggle_browser", "command_palette", "toggle_sessions"]
        );
        assert!(
            workspace.take_shell_shortcuts().is_empty(),
            "un raccourci n’est relayé qu’une fois"
        );
    }

    #[test]
    fn live_tabs_follow_the_memory_left_by_the_editor() {
        let mut workspace = Workspace::default();
        let full_screen = workspace.flow_browser.tab_suspender.max_live_tabs;
        workspace.constrain_live_tabs(true);
        assert_eq!(workspace.flow_browser.tab_suspender.max_live_tabs, 2);
        workspace.constrain_live_tabs(false);
        assert_eq!(
            workspace.flow_browser.tab_suspender.max_live_tabs,
            full_screen
        );
        assert_eq!(full_screen, 6);
    }
}
