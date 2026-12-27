import { app } from './state.svelte';
import { registerPushListener } from './state/shellPushHandlers';
import { workspaceHub } from './workspaceHub.svelte';

/** Jetons partagés avec le moteur du Navigateur (`Event::ShellShortcut`). */
export type ShellShortcut = 'command_palette' | 'toggle_browser' | 'toggle_rail' | 'toggle_sessions';

/**
 * Même effet que le raccourci soit frappé dans l’interface ou dans une page Chromium.
 * `Ctrl+Maj+B` replie le rail dans le Navigateur, la barre latérale ailleurs.
 * `Ctrl+Maj+S` bascule la carte Sessions uniquement dans le Navigateur.
 */
export function runShellShortcut(shortcut: ShellShortcut): void {
  if (workspaceHub.locked) return;
  if (shortcut === 'command_palette') {
    app.toggleCommandPalette();
  } else if (shortcut === 'toggle_browser') {
    app.toggleBrowser();
  } else if (shortcut === 'toggle_sessions') {
    if (!app.isBrowser) return;
    void import('./browser.svelte')
      .then(({ browser }) => {
        browser.toggleSessionsPanel();
      })
      .catch((error: unknown) => console.error('Panneau Sessions indisponible.', error));
  } else if (app.isBrowser) {
    void import('./browser.svelte')
      .then(({ browser }) => browser.toggleRail())
      .catch((error: unknown) => console.error('Rail du Navigateur indisponible.', error));
  } else {
    app.toggleSidebar();
  }
}

/** Une page affichée dans le panneau latéral laisse la barre latérale tranquille. */
export function listenToBrowserShortcuts(): () => void {
  return registerPushListener('browser.shell_shortcut', (payload) => {
    const shortcut = (payload as { shortcut?: unknown } | null)?.shortcut;
    if (shortcut === 'command_palette' || shortcut === 'toggle_browser') {
      runShellShortcut(shortcut);
    } else if ((shortcut === 'toggle_rail' || shortcut === 'toggle_sessions') && app.isBrowser) {
      runShellShortcut(shortcut);
    }
  });
}
