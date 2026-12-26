# LOT-C1-SPEC — Fusion « 1 Seule App » Studio <-> CEF (Protocole v12), Perf Réelles & Socle Multi-Plateformes

## 1. Protocole CEF v11 → v12 (`browser-runtime/src/protocol.rs`)
1. Passer `PROTOCOL_VERSION: u32 = 12;` et aligner les 4 gardes vérifiées :
   - `browser-runtime/src/protocol.rs:17,274`
   - `packaging/Build-DesktopPackage.ps1:95`
   - `src/sites/flow_browser/embed.rs:1823`
   - `src/editing_studio/native_export/engine_tests.rs:27`
2. Ajouter dans `protocol.rs` (avec `#[serde(default)]` où pertinent) :
   - `Config.appearance: BrowserAppearance` (ou `String` validé via `BrowserAppearance`)
   - `Command::SetAppearance { appearance: String }`
   - `Command::OpenUrlInSession { url: String, session_id: String, #[serde(default)] background: bool }`
   - `Event::ShellShortcut { shortcut: String }` (valeurs : `"command_palette" | "toggle_browser" | "toggle_rail"`).

## 2. Thème sombre Chromium, Zéro Flash & Relais Clavier (`browser-runtime/src/`)
1. Déclarer `mod keyboard_relay;` dans `browser-runtime/src/lib.rs` (fichier déjà livré par le Cloud).
2. Exposer `pub(crate) fn emit_shell_shortcut(shortcut: ShellShortcut)` dans `host.rs` pour pousser `Event::ShellShortcut` sur le canal IPC.
3. Brancher `ShellKeyboardRelay::new()` sur `BrowserClient::keyboard_handler` dans `host.rs`.
4. Dans `session_contexts.rs::register`, appliquer `context.set_chrome_color_scheme(appearance.cef_color_variant(), 0)` et ajouter `SessionContexts::apply_appearance(&mut self, appearance)` invoqué sur `Command::SetAppearance`.
5. Supprimer la boucle *eager* des 32 sessions dans `ProcessHandler::on_context_initialized` (`host.rs`) au profit du lazy init existant (`ensure_request_context`).
6. Propager `Settings.background_color` + `BrowserSettings.background_color` depuis `BrowserAppearance::background_argb()`, remplacer `WM_ERASEBKGND` dans `native_viewport.rs:31` et `host_cef_slot.rs:122` par un `FillRect` GDI uni sur `win32_colorref()`, et corriger `initial_theme_from_db()` (`ui_v2/mod.rs:28-39`) pour respecter le thème système sur `"auto"`.
7. Respecter `background` sur `Command::OpenUrlInSession` dans `host.rs` (`select_new = !background`).
8. Recompiler `browser-runtime` via `node native/track-content-desktop/browser-runtime/build.mjs` et vérifier `runtime/cef/154.0.34/runtime.json` (`protocol_version: 12`).

## 3. Hôte Rust / UI v2 : Focus Handoff, Perf & Drag `WorkPanel`
1. À réception de `Event::ShellShortcut` dans `ui_v2/mod.rs`, redonner explicitement le focus Win32 au HWND WebView2 avant d'émettre l'événement WS `browser.shell_shortcut` vers Svelte (`App.svelte` : `Ctrl+K` -> palette, `Ctrl+Maj+E` -> `app.toggleBrowser()`, `Ctrl+Maj+B` sur `browser` -> `browser.toggleRail()`).
2. Ajouter `studio.pause()` dans `AppState.openScreen('browser')` (`state.svelte.ts`) ; ne jamais geler WebGL2 en mode `dock`.
3. Rendre `TabSuspender.max_live_tabs` dynamique (`6` plein écran, `2` en `dock` / lecture / export) dans `tab_suspender.rs`, et abaisser `CefIdleReaper` à `30 s` quand un export FFmpeg tourne et que CEF est caché.
4. Dans `WorkPanel.svelte`, masquer/geler temporairement le slot CEF (placeholder `--bg-app`) entre `pointerdown` et `pointerup` sur la poignée de redimensionnement, puis envoyer un seul `Bounds` au relâchement.

## 4. Liaison `ChannelRecord` <-> Session CEF & Format court TikTok (`9:16`)
1. Ajouter les colonnes SQLite idempotentes (`ALTER TABLE ... ADD COLUMN` si absentes) sur `workspace_channels` (`store_channels.rs` / `workspace_hub/mod.rs`) :
   - `platform TEXT NOT NULL DEFAULT 'youtube'` (`"youtube" | "tiktok"`, jamais `"multi"`)
   - `cef_session_id TEXT` (nullable, validé par `protocol::valid_session_id`)
   - `external_channel_id TEXT`
   - `external_handle TEXT`
2. Mettre à jour `schemas/workspace-channel-request.v1.schema.json` (`camelCase` + `snake_case`) et valider en Rust dans `workspace_hub/validation.rs`.
3. À `BrowserUiCommand::SessionDelete` (`media_helpers.rs`), exécuter `UPDATE workspace_channels SET cef_session_id = NULL WHERE cef_session_id = ?1`, plus guérison douce en lecture (UUID absent du catalogue -> `None`, jamais de repli sur `"default"`).
4. Depuis `Titlebar.svelte`, changer de chaîne synchronise la session CEF active **uniquement si CEF tourne déjà et `!tabsLocked`** (ne jamais démarrer CEF à froid) et adapte le 4e raccourci `ESSENTIALS` de `NavigatorRail.svelte` (`YouTube Studio` vs `TikTok Studio`).
5. Dans `channel_plan/store_items.rs` et `channel_plan/mod.rs`, abaisser le plancher `target_duration_sec` de `30 s` à `10 s` (défaut issu de `channel.dna.target_duration_sec`) et assouplir `target_slot_sec >= 45` lorsque `target_duration_sec < 90`.
