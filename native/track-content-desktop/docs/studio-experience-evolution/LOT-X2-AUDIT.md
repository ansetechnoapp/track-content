# LOT-X2-AUDIT — Audit Architecte Cloud & 3 Correctifs Chirurgicaux Obligatoires Post-X2

Date : 2026-12-16  
Périmètre audité : **100 % des 14 fichiers créés/modifiés du Lot X2** (`LOT-X2-REPORT.md`, `CopilotFloatingPill.svelte`, `MediaHoverScrubThumb.svelte`, `timelineViewportVirtualizer.ts`, `timelineViewport.svelte.ts`, `StudioMontageView.svelte`, `WorkPanel.svelte`, `TimelineTracksArea.svelte`, `TimelineTrackHeaders.svelte`, `StudioTimelineStrip.svelte`, `TabMedia.svelte`, `UnifiedTimelineToolbar.svelte`, `TimelineChronologiesBar.svelte`, `studio-timeline.css`, `parity_contract_tests.rs`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 3 correctifs chirurgicaux obligatoires (2 bugs fonctionnels critiques + 1 finition tokens CSS / rAF) avant validation définitive du Lot X2 et passage au Lot X3.**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **9 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`.
- **Portes qualité au vert :** `pnpm check` (`0 errors, 0 warnings`), `pnpm build` (97 assets), `cargo clippy --bins --tests -- -D warnings` (`0 warning`), `parity_contract_tests` (`3/3 PASS`), `no_unprotected_commands` (`7/7 PASS`), `Invoke-MaintenanceGate.ps1` (`PASS`, `FAIL: 0, WARN: 0`).
- **T05 resizer `WorkPanel.svelte` PointerEvent, T06 `timelineViewportVirtualizer.ts` + `TimelineTracksArea.svelte` + `TimelineTrackHeaders.svelte`, T07 `TabMedia.svelte` (`Ajouté` + filtre `Non utilisés`), T08 toolbar & chronologies :** propres et conformes.

---

## Correctif 1 (CRITIQUE — Mode en-têtes compacts `104px` neutralisé par `style="--tl-head-w:..."` inline) — `StudioTimelineStrip.svelte`

### Défaut constaté dans le code
Dans `StudioTimelineStrip.svelte:1024`, l'attribut inline :
```svelte
style="height:{resolvedTimelineHeightPx}px; --tl-head-w:{laneHeadersWidth}px;"
```
a une spécificité CSS **supérieure** à `.studio-timeline.compact-headers { --tl-head-w: 104px; }` dans `studio-timeline.css`. Conséquence : cliquer sur le bouton *En-têtes compacts* ne réduit jamais la largeur de la colonne de gauche (bloquée à `172px`/`220px`). De plus, `laneHeadersWidth` est utilisé dans les 5 calculs de coordonnées souris/zoom (`lignes 382, 392, 422, 425, 560`) : une simple surcharge `!important` en CSS créerait un décalage de `68px` à `116px` lors du scrub, du zoom et du drag de clips.

### Correction exacte
Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` :
1. Juste après `let laneHeadersWidth = $state(172);` (ligne 137), ajouter :
   ```ts
   const headW = $derived(timelineViewport.compactTrackHeaders ? 104 : laneHeadersWidth);
   ```
2. Utiliser `headW` à la place de `laneHeadersWidth` dans les 6 usages de lecture (lignes 382, 392, 422, 425, 560 et 1024 : `--tl-head-w:{headW}px;`), en gardant `laneHeadersWidth = width >= 1180 ? 220 : 172;` ligne 356 intact.
3. Taille finale garantie : `StudioTimelineStrip.svelte` reste **strictement `< 42 600` octets** (~42 390 o), et les coordonnées souris/règle/scrub restent alignées au pixel près en mode standard comme en mode compact `104px`.

---

## Correctif 2 (CRITIQUE — Clic sur `Décisions (N)` ouvre un `WorkPanel` vide) — `CopilotFloatingPill.svelte`

### Défaut constaté dans le code
Dans `CopilotFloatingPill.svelte:28` :
```ts
if (pendingDecisions > 0) {
  app.openWorkPanelTab('decisions');
  return;
}
```
Or `WORK_PANEL_TABS` (`catalog.ts:364`) et `WorkPanel.svelte` n'ont **aucun onglet `'decisions'`** : `<AsyncView loader={loadWorkPanelDecisionQueue} compact />` est rendu directement en tête de l'onglet `'home'`. Cliquer sur `Décisions (N)` ouvre donc un panneau latéral totalement vide.

### Correction exacte
Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/CopilotFloatingPill.svelte` :
- Dans `handleClick()`, appeler **`app.openWorkPanelTab('home')`** dans tous les cas (en conservant la distinction visuelle `.has-decisions` / `Décisions ({pendingDecisions})` et `.has-agent` / `Agent actif ({activeAgentCount})`).

---

## Correctif 3 (MOYEN — 2 variables CSS inexistantes dans `tokens.css` + `ratio` capturé dans `rAF`) — `CopilotFloatingPill.svelte` & `MediaHoverScrubThumb.svelte`

### Défauts constatés dans le code
1. **`CopilotFloatingPill.svelte:72` :** utilise `font-size: var(--text-xs);` alors que `--text-xs` **n'existe pas** dans `src/styles/tokens.css` → remplacer par `font-size: 11.5px;`.
2. **`MediaHoverScrubThumb.svelte:144` :** utilise `border-radius: var(--radius-xs);` alors que `--radius-xs` **n'existe pas** dans `src/styles/tokens.css` → remplacer par `border-radius: var(--radius-sm);` (défini à `5px` dans `tokens.css`).
3. **`MediaHoverScrubThumb.svelte:79` :** le callback `requestAnimationFrame` assigne `el.currentTime = ratio * durationSec` (valeur capturée au premier mouvement de la frame) au lieu de `el.currentTime = scrubRatio * durationSec` (dernière position curseur à l'instant du frame).

---

## Portes de Revalidation Séquentielles Obligatoires (100 % des cœurs logiques — zéro `--jobs 2`, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter **`## 4. Revalidation post-audit X2`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X2-REPORT.md` :

1. Vérifier les 9 fichiers protégés (`0` modification), les tailles exactes (`StudioTimelineStrip.svelte < 42 600 o`, `CopilotFloatingPill.svelte < 7 000 o`, `MediaHoverScrubThumb.svelte < 7 000 o`) et `0` nouvelle couleur hex/rgba.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` régénéré).
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1` → **3/3 PASS**.
6. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` → **`PASS` (`FAIL: 0, WARN: 0`)**.
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` → **code 0**.
