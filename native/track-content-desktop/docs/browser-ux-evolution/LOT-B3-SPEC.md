# LOT-B3-SPEC — Protocole CEF v11 : Favicons Natifs & Raccourcis Clavier Protégés

- **Statut :** **MODULES `browser-runtime/src/favicons.rs` + CLIENT UI v2 LIVRÉS PAR CLOUD (`tc_v1.198.0`) — RACCORDEMENT PROTOCOLE v11 & RECONSTRUCTION CEF À FINALISER EN LOCAL.**
- **Plan parent :** `native/track-content-desktop/docs/browser-ux-evolution/MASTER-PLAN.md`

## 1. Déjà livré par le Cloud
- `browser-runtime/src/favicons.rs` (`FaviconStore`, validation PNG `<= 32×32` & `<= 5 800 B` base64, garde anti-péremption par origine/génération, 3 tests unitaires).
- Client UI v2 (`browser.svelte.ts::ensureFavicon` / `faviconForPage` + rendu `<img>` avec fallback initiale dans `NavigatorRail.svelte`) + raccourcis `Ctrl+T`/`Ctrl+W` focus WebView2 dans `App.svelte`.

## 2. Raccordement à effectuer par l'Agent Local
1. Déclarer `pub mod favicons;` dans `browser-runtime/src/lib.rs`.
2. Monter `PROTOCOL_VERSION: u32 = 10 -> 11` dans `browser-runtime/src/protocol.rs` (et mettre à jour les 4 gardes de version : `protocol.rs` test, `packaging/Build-AgentUpdate.mjs:34`, `agent-control/core.mjs:100`, `embed.rs:1734`, `native_export/engine_tests.rs:27`).
3. Dans `browser-runtime/src/protocol.rs` :
   - Ajouter `Event::FaviconUpdated { page_id: PageId, favicon_key: String, png_base64: String }`.
   - Ajouter `Command::SetCaptureLock { locked: bool }`.
4. Dans `browser-runtime/src/host.rs` :
   - Brancher `on_favicon_urlchange` -> `download_image(..., is_favicon = 1)` -> `Image::as_png` -> `FaviconStore::accept_downloaded_png` -> émettre `Event::FaviconUpdated`.
   - Unifier `PageCreate` (`+`) et `Ctrl+T` sur une page vide focalisée dans l'omnibox, intercepter `IDC_CLOSE_TAB` (`Ctrl+W`) vers `ClosePage`, et respecter `capture_locked` dans les deux cas.
5. Côté hôte Desktop (`embed.rs`, `flow_browser.rs`, `media_helpers.rs`, `src/ui_bridge/handlers/browser_dispatch.rs`) :
   - Stocker la map `favicon_key -> png_base64`, exposer `faviconKey` par page dans `browser_snapshot()`, ajouter le RPC `"browser.favicon.get"` (et l'entrée registre/allowlist si applicable).
6. Fermer toutes les sessions CEF, reconstruire `browser-runtime`, et vérifier les 4 tests (taille bornée, image invalide, icône périmée, ancien protocole refusé) + test réel `Ctrl+T` / `Ctrl+W`.
