# LOT-UP123-REPORT — Finition UI/UX Pro du Studio (Vagues UP1 + UP2 + UP3)

Date : 2026-12-18  
Spécification : [LOT-UP123-COMBINED-SPEC.md](LOT-UP123-COMBINED-SPEC.md)

## 1. Résumé des 3 Vagues Code-Only

### Vague 1 — Lot UP1 : Calme, Discrétion & Espace Utile (`Montage vidéo`)
- **UP1.1 (`src/editing_studio/timeline_diff.rs`) :** Résolution des noms humains d'assets depuis `comp.assets` (`name.trim()`, sinon nom de fichier de `path`, sinon `asset_id`) pour `video_clips`, `image_clips` et `audio_clips`. Troncature propre de `text_clips` à 36 caractères. Ajout du test unitaire `diff_resolves_human_asset_name_instead_of_uuid`.
- **UP1.2 (`StudioAgentDiffBar.svelte`) :** Barre compacte (`min-height: 32px`), compteurs sémantiques (`+`/`~`/`-`), stepper de revue (`‹`, `idx / total`, `›` avec aperçu cliquable), et popover flottant borné (`position: absolute`, backdrop, filtres `Tous`/`Ajoutés`/`Modifiés`/`Supprimés`, fermeture `Escape`).
- **UP1.3 (`TabMedia.svelte` + `studio-layout.css`) :** En-tête compact sur 3 lignes (`Projet`, `Sous-proj.`, `IA`, `Banques` + `+ Importer` sur la même ligne ; rangée unique de filtres avec bascule `Non utilisés`), cartes Hover-Reveal (`.media-select-cb` dans `.media-thumb`, `.media-insert-fab` au survol, badge `✓` / `×N`), suppression du `00:00` sur les images fixes.
- **UP1.4 (`studioCatalog.svelte.ts`, `StudioMontageView.svelte`, `studio-layout.css`, `catalog.ts`, `StudioCatalogBrowser.svelte`) :** Cache mémoire + `requestSeq` anti-race-condition, barre d'onglets scrollable (`‹` / `›` + molette), suppression du doublon `<CopilotFloatingPill />`, mode compact aligné, `MONTAGE_PANEL_RESIZE.previewMin = 360`, `@container (max-width: 319px)` et Hover-Reveal sur `StudioCatalogBrowser`.

### Vague 2 — Lot UP2 : Cohérence Shell, Comparaison & Lecteur Vidéo
- **UP2.1 (`Titlebar.svelte` + `shell.css`) :** Masquage du bouton `Panneau inférieur` quand indisponible, bouton capsule `Exporter` (et `Annuler {pct}%`), libellé `Copilote` responsive, et discrétion de l'icône `saved` (`opacity: 0.48`).
- **UP2.2 (`VideoReviewStage.svelte`) :** Suppression du double état vide `.vr-empty-cta` et affichage conditionnel de `.vr-controls` uniquement quand `hasVersion` est vrai (bandeau calme `.vr-empty-footer` sinon).
- **UP2.3 (`StudioComparisonView.svelte`, `studio-comparison.css`, `PreviewHeaderBar.svelte`) :** Barre `.cmp-bar` sur 1 ligne (`flex-wrap: nowrap`), toggle icône pour couper le montage en solo, libellés raccourcis (`Lire sél.`, `Top 3 Niche`, `Verdict`, `Capturer A/B`), `.cmp-media-popover` borné à `min(300px, calc(100vw - 16px))`, et harmonisation de `PreviewHeaderBar` (`Montage` en mode compact, badge résolution à `>= 540px`).

### Vague 3 — Lot UP3 : Ergonomie NLE Timeline, Transport & Micro-Aperçus
- **UP3.1 (`tokens.css`, `TimelineTrackHeaders.svelte`, `studio-timeline.css`) :** Tokens `--track-visual`, `--track-text`, `--track-audio`, `--track-template` (thèmes sombre et clair), filet latéral 3 px par famille, pistes vides atténuées (`opacity: 0.72`), Hover-Reveal sur `.tl-track-actions`, et contraste renforcé de `.tl-tool-btn`.
- **UP3.2 (`TimelineChronologiesBar.svelte`) :** Suppression du double point `• •` (icône `pin` seule sur `idx === 0`, point `.tl-chrono-dot` seul sur `idx > 0 && isActive`).
- **UP3.3 (`PreviewTransportBar.svelte`) :** Alignement de `PANEL_MENU_ITEMS` sur les 11 vrais onglets de `COMPOSITION_PANELS`.
- **UP3.4 (`StudioCaptionsPanel.svelte`) :** Micro-vignettes typographiques réelles à 2 étages pour `doc_clean`, `kinetic_yellow`, `pill_accent` et `minimal_bottom`.

## 2. Fichiers modifiés et tailles exactes (`Get-Item`)

| Fichier | Taille (octets) | Plafond |
|---|---:|---:|
| `src/editing_studio/timeline_diff.rs` | 15 468 | < 204 800 |
| `resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte` | 11 209 | < 46 080 |
| `resources/ui-v2/src/components/studio/TabMedia.svelte` | 31 056 | < 36 864 |
| `resources/ui-v2/src/styles/studio-layout.css` | 12 123 | < 46 080 |
| `resources/ui-v2/src/lib/studio/studioCatalog.svelte.ts` | 7 329 | < 46 080 |
| `resources/ui-v2/src/components/studio/StudioMontageView.svelte` | 21 123 | < 46 080 |
| `resources/ui-v2/src/lib/catalog.ts` | 21 075 | < 46 080 |
| `resources/ui-v2/src/components/studio/StudioCatalogBrowser.svelte` | 14 138 | < 46 080 |
| `resources/ui-v2/src/components/Titlebar.svelte` | 22 378 | < 46 080 |
| `resources/ui-v2/src/styles/shell.css` | 38 030 | < 41 984 |
| `resources/ui-v2/src/components/studio/video-review/VideoReviewStage.svelte` | 17 900 | < 46 080 |
| `resources/ui-v2/src/components/studio/StudioComparisonView.svelte` | 13 525 | < 46 080 |
| `resources/ui-v2/src/styles/studio-comparison.css` | 11 364 | < 46 080 |
| `resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` | 12 480 | < 46 080 |
| `resources/ui-v2/src/styles/tokens.css` | 5 316 | < 46 080 |
| `resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` | 12 548 | < 46 080 |
| `resources/ui-v2/src/styles/studio-timeline.css` | 26 190 | < 30 720 |
| `resources/ui-v2/src/components/studio/timeline/TimelineChronologiesBar.svelte` | 2 855 | < 46 080 |
| `resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` | 11 921 | < 46 080 |
| `resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte` | 12 037 | < 46 080 |

## 3. Contrôle des garde-fous
- **11 fichiers protégés :** `0` modifié (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).
- **100 % `tokens.css` :** Aucune couleur hexadécimale ni `rgba()` codée en dur ajoutée dans les composants `.svelte` modifiés.

## 4. Résultats de la Passe de Vérification Unique
- **`pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** `0 errors and 0 warnings`.
- **`Invoke-MaintenanceGate.ps1` (sans `-SkipTests`) :**
  - `[PASS] 1. Workspace Hygiene` (8.3s)
  - `[PASS] 2. Modularity Budget` — Rust >200KB: 0, UI v2 >45KB: 0 (0.4s)
  - `[PASS] 3. Cargo Check` — 0 compile errors
  - `[PASS] 4. Cargo Clippy (-D warnings)` — 0 warnings/errors (128.2s)
  - `[FAIL] 5. Cargo Test` — 1 645 passed (dont `timeline_diff`), 2 échecs préexistants hors périmètre dans `active_planner::review_*` (`table project_registry has no column named name`)
  - `[PASS] 6. UI v2 (pnpm check & build)` — 0 errors, dist built (95.1s)
- **`cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` :** `Finished dev profile`, code retour `0` (1m 23s).
