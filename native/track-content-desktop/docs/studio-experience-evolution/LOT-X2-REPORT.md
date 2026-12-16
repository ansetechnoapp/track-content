# LOT-X2-REPORT — Compte-rendu d'implémentation et de validation

Date : 2026-12-16  
Spécification : `native/track-content-desktop/docs/studio-experience-evolution/LOT-X2-SPEC.md`  
Tâches réalisées : **T05**, **T06**, **T07**, **T08**

---

## 1. Résumé des réalisations

### T05 — Pilule Copilote Flottante & Resizer `WorkPanel` PointerEvent
- **Créé** : `native/track-content-desktop/resources/ui-v2/src/components/studio/CopilotFloatingPill.svelte` (`2 898 o`, `< 7 000 o`)
  - Affichée uniquement lorsque `!app.workPanelVisible && !studio.expandedPreviewOpen`.
  - Hydratation silencieuse de `autopilot.loadForProject(pid, { quiet: true })` lorsque `autopilot.summary === null && !autopilot.loading`.
  - 3 états visuels 100 % `tokens.css` : `Décisions (N)` (`.has-decisions`), `Agent actif (N)` (`.has-agent`), et `Copilote` neutre.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioMontageView.svelte` (`17 752 o`, `< 19 000 o`)
  - Montage de `<CopilotFloatingPill />` à la fin de `.studio-root` avec `position: relative;`.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/WorkPanel.svelte`
  - Migration de `startResize` de `MouseEvent` / `onmousedown` vers `PointerEvent` / `onpointerdown` avec `setPointerCapture` et nettoyage complet (`pointermove`, `pointerup`, `pointercancel`, `blur`).

### T06 — En-têtes pistes compacts (`104 px`) & Virtualisation de la Timeline
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts`
  - Ajout de `viewportWidthPx`, `compactTrackHeaders` (persisté sous `tc_ui_v2_timeline_compact_headers`), `setViewportWidth(px)` et `toggleCompactTrackHeaders()`.
- **Créé** : `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineViewportVirtualizer.ts` (`1 877 o`, `< 6 000 o`)
  - `computeVisibleTimeWindowUs`, `buildPinnedClipIdSet`, `filterVisibleTrackClips`.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` (`19 328 o`, `< 21 000 o`)
  - Mesure passive de `.tl-tracks-scroll` via `ResizeObserver` + `scroll` (`{ passive: true }`) et filtrage des clips visibles avec conservation des clips épinglés (sélection, déplacement, survol).
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` (`42 377 o`, `< 42 600 o`)
  - **1 seule ligne ajoutée** : `class:compact-headers={timelineViewport.compactTrackHeaders}` sur `<section class="studio-timeline">`.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` (`12 339 o`, `< 14 000 o`)
  - Ajout de `.tl-track-family-icon` (`mic`, `layers`, `media`) avant `.track-name`.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css`
  - Règles `.studio-timeline.compact-headers` (`--tl-head-w: 104px`, 100 % `tokens.css`).

### T07 — Hover-Scrub Universel (`MediaHoverScrubThumb.svelte`) & `TabMedia.svelte`
- **Créé** : `native/track-content-desktop/resources/ui-v2/src/components/studio/MediaHoverScrubThumb.svelte` (`4 033 o`, `< 7 000 o`)
  - Résolution proxy `studioProxies.resolvePlaybackPath(path, 'half')` avec repli automatique sur `onerror`.
  - Scrub 60 fps via `requestAnimationFrame`, ligne verticale `var(--accent)` et pastille timecode `color-mix(in srgb, var(--bg-canvas) 82%, transparent)`.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/TabMedia.svelte` (`27 017 o`, `< 28 000 o`)
  - Intégration de `<MediaHoverScrubThumb />` dans les 2 grilles (*Sources du montage* et *Hub média du projet*).
  - Filtre local `usageFilter` (`Tous` / `Non utilisés (N)` / `Sur timeline (N)`) via `.usage-pills`.
  - Badge `Ajouté` / `Ajouté ×N` (`.media-badge-tl.added`).

### T08 — Finitions Toolbar, Chronologies & Parité
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/UnifiedTimelineToolbar.svelte`
  - Bouton icône `sidebar` dans `.tl-tool-right` pour basculer `timelineViewport.toggleCompactTrackHeaders()`.
- **Modifié** : `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineChronologiesBar.svelte`
  - Ajout de `aria-label="Nouvelle chronologie"` sur `.tl-chrono-add`.
- **Modifié** : `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`
  - Enregistrement des 3 nouveaux fichiers UI v2 dans `expected_paths`.

---

## 2. Contrôle des 9 fichiers protégés & Tailles exactes

- **Fichiers protégés** (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`) : **0 modification apportée par ce lot**.
- **Tailles exactes** :
  - `CopilotFloatingPill.svelte` : `2 898` octets (`< 7 000`)
  - `timelineViewportVirtualizer.ts` : `1 877` octets (`< 6 000`)
  - `MediaHoverScrubThumb.svelte` : `4 033` octets (`< 7 000`)
  - `StudioTimelineStrip.svelte` : `42 377` octets (`< 42 600`)
  - `TabMedia.svelte` : `27 017` octets (`< 28 000`)
  - `TimelineTracksArea.svelte` : `19 328` octets (`< 21 000`)
  - `TimelineTrackHeaders.svelte` : `12 339` octets (`< 14 000`)
  - `StudioMontageView.svelte` : `17 752` octets (`< 19 000`)
  - Fichiers UI v2 `> 46 080 o` : `0`
  - Fichiers Rust `> 204 800 o` : `0`

---

## 3. Résultats des 7 Portes de Validation (`--jobs 2`)

1. **Intégrité, tailles exactes & hygiène CSS** : **PASS** (`0` couleur hex/rgba ajoutée, `0` dépassement de taille).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **PASS** (`svelte-check found 0 errors and 0 warnings`).
3. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **PASS** (`✓ built in 33.69s`, `97 fichiers dans dist/assets/`).
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** : **PASS** (`0` warning, `Finished dev profile in 3m 32s`).
5. **Tests ciblés (`--jobs 2`, `-- --test-threads=1`)** : **PASS**
   - `parity_contract_tests` : `3 passed; 0 failed` (`0.05s`)
   - `no_unprotected_commands` : `7 passed; 0 failed` (`23.87s`)
6. **`Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests`** : **PASS** (`FAIL: 0`, `WARN: 0`).
7. **`cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** : **PASS** (binaire `debug` compilé).

---

## 4. Revalidation post-audit X2

Date : 2026-12-16  
Audit appliqué : `native/track-content-desktop/docs/studio-experience-evolution/LOT-X2-AUDIT.md` (3 correctifs chirurgicaux obligatoires).

### 4.1 Correctifs appliqués
1. **En-têtes compacts `104 px` & alignement coordonnées/zoom (`StudioTimelineStrip.svelte`) :**
   - Ajout de `const headW = $derived(timelineViewport.compactTrackHeaders ? 104 : laneHeadersWidth);` après `let laneHeadersWidth = $state(172);`.
   - Remplacement des 6 usages de lecture (`lignes 383, 393, 423, 426, 561` et `--tl-head-w:{headW}px;` ligne `1025`) tout en préservant l'assignation `laneHeadersWidth = width >= 1180 ? 220 : 172;` ligne `357`.
2. **Ouverture de la file de décisions depuis la pilule flottante (`CopilotFloatingPill.svelte`) :**
   - Appel unifié de `app.openWorkPanelTab('home')` dans `handleClick()` (la file `<AsyncView loader={loadWorkPanelDecisionQueue} compact />` étant rendue en tête de `'home'`), tout en conservant les 3 états visuels (`.has-decisions` / `Décisions (N)`, `.has-agent` / `Agent actif (N)`, `Copilote`).
   - Remplacement de `font-size: var(--text-xs);` (absent de `tokens.css`) par `font-size: 11.5px;`.
3. **Tokens CSS & précision `requestAnimationFrame` du hover-scrub (`MediaHoverScrubThumb.svelte`) :**
   - Dans le callback `requestAnimationFrame`, assignation `el.currentTime = scrubRatio * durationSec;` (dernière position curseur connue au frame courant au lieu du `ratio` capturé au premier mouvement).
   - Remplacement de `border-radius: var(--radius-xs);` (absent de `tokens.css`) par `border-radius: var(--radius-sm);`.
4. **Intégrité, tailles exactes & hygiène CSS :**
   - **9 fichiers protégés intacts** (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`) : `0` modification.
   - `StudioTimelineStrip.svelte` : **`42 400` octets** (`< 42 600 o`)
   - `CopilotFloatingPill.svelte` : **`2 797` octets** (`< 7 000 o`)
   - `MediaHoverScrubThumb.svelte` : **`4 045` octets** (`< 7 000 o`)
   - **0** nouvelle couleur hex ou `rgba()` introduite.

### 4.2 Résultats des 7 Portes de Revalidation Séquentielles (100 % des 8 cœurs logiques — règle permanente `02-budget-automatisation.md`)
1. **Intégrité, 9 fichiers protégés, tailles exactes & hygiène CSS :** **PASS** (`0` modification sur fichiers protégés, `0` nouvelle couleur hex/rgba, budgets strictement respectés).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** **PASS** (`svelte-check found 0 errors and 0 warnings`, `EXIT=0`).
3. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** **PASS** (`✓ 461 modules transformed`, `✓ built in 25.91s`, `97 fichiers dans dist/assets/`, `EXIT=0`).
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` :** **PASS** (`0` warning, `0` error, `Finished dev profile in 1m 18s`, `EXIT=0`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1` :** **PASS** (`3 passed; 0 failed` en `0.04s`, compilation en `1m 05s`, `EXIT=0`).
6. **`Invoke-MaintenanceGate.ps1 -SkipTests` (8 cœurs logiques) :** **PASS** (`Overall Status: PASS`, `FAIL: 0`, `WARN: 0`, `Rust >200KB: 0`, `UI v2 >45KB: 0`, `97 assets`, rapport synchronisé vers `docs/maintenance-gate-report.md` et le pont Drive).
7. **`cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` :** **PASS** (`Finished dev profile in 57.84s`, `EXIT=0`).
