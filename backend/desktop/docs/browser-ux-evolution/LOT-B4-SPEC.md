# LOT-B4-SPEC — Prototype Occlusion Partielle Win32 (`Bounds.occlusion`)

- **Statut :** **MODULE `src/ui_v2/browser_occlusion.rs` + COLLECTE `occlusionRects` UI v2 LIVRÉS PAR CLOUD (`tc_v1.198.0`) — RACCORDEMENT WIN32 & VALIDATION PROTOTYPE EN LOCAL.**
- **Plan parent :** `native/track-content-desktop/docs/browser-ux-evolution/MASTER-PLAN.md`

## 1. Déjà livré par le Cloud
- `src/ui_v2/browser_occlusion.rs` (`OcclusionRectDip`, `PixelOcclusionRect`, `OcclusionPlan`, `plan_viewport_occlusion`, 3 tests unitaires).
- Collecte automatique `collectOcclusionRects` (`.popover`, `.app-ctx-menu`, `.toast`) et envoi dans `browser.viewport.sync` depuis `NavigatorWorkspace.svelte` / `browser.svelte.ts`.

## 2. Raccordement Prototype à effectuer par l'Agent Local
1. Déclarer `mod browser_occlusion;` dans `src/ui_v2/mod.rs`.
2. Ajouter `pub occlusion_rects: Vec<BrowserViewportRect>` dans `src/ui_bridge/browser.rs::BrowserViewportRequest` et parser `"occlusionRects"` dans `src/ui_bridge/handlers/browser_dispatch.rs`.
3. Dans `src/ui_v2/host_cef_slot.rs` et `src/ui_v2/cef_compositor.rs` :
   - Appliquer `plan_viewport_occlusion(...)` pour soustraire chaque rectangle de `subtract_rects` de la région `sites_slot` (`CombineRgn(..., RGN_DIFF)`) tout en le conservant dans la région WebView2.
   - Transmettre le premier rectangle principal dans `Bounds.occlusion` si utile au runtime CEF.
4. Tester sur la fenêtre ouverte (popover Menu, menu contextuel, toast, infobulles Titlebar) : confirmer absence de clignotement et réactivité des clics. Ne décider d'un rail au survol qu'après validation de ce prototype.
