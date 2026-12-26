# LOT-B2-SPEC — Nouvelle Interface Navigateur (`Titlebar` + Rail `224/48 px` + 6 Correctifs UX)

- **Statut :** **CODE UI v2 LIVRÉ PAR CLOUD (`tc_v1.198.0`) — EN ATTENTE DE REVUE LOCALE + PERSISTANCE SQLITE `railCollapsed`.**
- **Plan parent :** `native/track-content-desktop/docs/browser-ux-evolution/MASTER-PLAN.md`

## 1. Fichiers UI v2 déjà livrés par le Cloud
- `resources/ui-v2/src/lib/navigatorActions.svelte.ts` (store dérivé partagé + résumé session `X sur Y` + routage `Médias` -> `Visuels`).
- `resources/ui-v2/src/components/browser/NavigatorActions.svelte` (composant unique `variant: 'titlebar' | 'dock'`, libellés visibles + `title` natif, compaction `● N` sous `1020 px`).
- `resources/ui-v2/src/components/browser/NavigatorSessionsDrawer.svelte` (tiroir interne `224 px` : liste, compteur d'onglets, création/renommage/suppression, alerte catalogue).
- `resources/ui-v2/src/components/browser/NavigatorRail.svelte` (4 raccourcis compacts + bouton Replier en haut, onglets avec favicons/clic milieu/focus-within, `+ Nouvel onglet`, pied 1 ligne session + Favoris, mode compact `48 px`).
- `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` (retrait `navigator-toolbar` en mode `screen`, préservation en mode `dock`, `workspaceLayout.contextMenu` dans `externalOverlayActive`, suppression `mediaGalleryModal`).
- `resources/ui-v2/src/components/Titlebar.svelte` (`is-browser`, `NavigatorActions` via `AsyncView`, hover sidebar désactivé sur Navigateur, `title` natif au lieu de `use:tooltip` coupé par CEF).
- `resources/ui-v2/src/styles/navigator-workspace.css` (`transition: width` supprimée, 100 % `tokens.css`).
- `resources/ui-v2/src/styles/shell-overhaul.css` (`.titlebar.is-browser .tb-center { min-width: 96px; }` + `.toast.browser-rail-toast`).
- `resources/ui-v2/src/lib/browser.svelte.ts` (déduplication `syncViewport` 1/frame + `railTab: 'tabs' | 'bookmarks' | 'sessions'` + cache favicons B3).
- `resources/ui-v2/src/App.svelte` (Échap ferme le tiroir rail, raccourcis `Ctrl+T`/`Ctrl+W` focus WebView2, toast ancré sur le rail).

## 2. Points à vérifier / compléter par l'Agent Local
1. Persister `browser_workspace_rail_collapsed` en SQLite/préférences shell (`src/sites/media_helpers.rs` + `src/storage/` hors `src/storage.rs` si plafond proche).
2. Enregistrer les 3 nouveaux fichiers UI v2 dans `src/ui_bridge/parity_contract_tests.rs`.
3. Vérifier en live à `1360×860` et `980×680` (Clair & Sombre) : zéro débordement `Titlebar` en capture, zéro clignotement au basculement `224 px <-> 48 px`, mode `dock` intact.
