# LOT-X2-SPEC — Workspace 4 Quadrants Plein Cadre, Pilule Copilote Flottante, Timeline Virtualisée & Hover-Scrub Universel

Date : 2026-12-16  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **T05** (Pilule flottante `Copilote / Décisions (N)` + resizer `WorkPanel` PointerEvent) · **T06** (En-têtes pistes compacts `104px` + virtualisation clips timeline) · **T07** (Hover-Scrub vidéo réutilisable + badge `Ajouté` & filtre `Non utilisés` dans `TabMedia.svelte`) · **T08** (Bascule en-têtes compacts dans `UnifiedTimelineToolbar.svelte` & accessibilité `TimelineChronologiesBar.svelte`).  
Objectif : **Rendre l'espace `Montage vidéo` immédiatement aussi fluide, respirant et tactile que CapCut sur écran `1360×860`, sans toucher aux fichiers protégés ni alourdir `StudioTimelineStrip.svelte`.**

---

## 0. Garde-fous Absolus & Inventaire Exact

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

### Contraintes transversales obligatoires
- **100 % `tokens.css` (Clair & Sombre) :** **0** nouvelle couleur hexadécimale ni `rgba(...)` codée en dur dans UI v2 (utiliser `color-mix(in srgb, var(...) X%, transparent)` si une transparence est nécessaire).
- **Zéro warning :** `pnpm check` à exactement `0 errors and 0 warnings`, `cargo clippy --bins --tests -- -D warnings` à `0 warning`, `0 #[allow(dead_code)]`, `0` balise `svelte-ignore` multi-codes séparés par des espaces (utiliser des virgules si strictement indispensable).
- **Modularité stricte :**
  - `StudioTimelineStrip.svelte` : **au plus 1 ligne modifiée** (`class:compact-headers`), taille finale **`< 42 600` octets**.
  - `TabMedia.svelte` : **`< 28 000` octets**.
  - `TimelineTracksArea.svelte` : **`< 21 000` octets**.
  - `TimelineTrackHeaders.svelte` : **`< 14 000` octets**.
  - `StudioMontageView.svelte` : **`< 19 000` octets**.
  - `0` fichier Rust `> 204 800 o` (200 Ko), `0` fichier UI v2 `> 46 080 o` (45 Ko).

### Nouveaux fichiers à créer (3 fichiers UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/CopilotFloatingPill.svelte` *(T05, `< 7 000 o`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineViewportVirtualizer.ts` *(T06, `< 6 000 o`)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/MediaHoverScrubThumb.svelte` *(T07, `< 7 000 o`)*

### Fichiers existants à modifier (10 fichiers)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioMontageView.svelte` *(T05 — montage `<CopilotFloatingPill />`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/WorkPanel.svelte` *(T05 — migration resizer `MouseEvent` → `PointerEvent`)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts` *(T06 — `viewportWidthPx` + `compactTrackHeaders` persisté)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` *(T06 — virtualisation par fenêtre temporelle + mesure passive `ResizeObserver`/`scroll`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` *(T06 — micro-icône famille de piste lisible en mode compact)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(T06 — 1 seule ligne : `class:compact-headers={timelineViewport.compactTrackHeaders}` sur `<section class="studio-timeline">`)*
7. `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css` *(T06 — règles `.studio-timeline.compact-headers` à `--tl-head-w: 104px`, 100 % `tokens.css`)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/TabMedia.svelte` *(T07 — `<MediaHoverScrubThumb />`, badge `Ajouté` / `Ajouté ×N`, filtre usage `Tous / Non utilisés / Sur timeline`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/UnifiedTimelineToolbar.svelte` *(T08 — bouton bascule en-têtes compacts)*
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineChronologiesBar.svelte` *(T08 — `aria-label` explicite et focus propre sur `+`)*
11. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrement des 3 nouveaux fichiers UI v2 dans `expected_paths`)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X2-REPORT.md`

---

## 1. Étape 1 (T05) — Mode 4 Quadrants Plein Cadre & Pilule Flottante `Copilote / Décisions (N)`

### 1.1 Nouveau composant `CopilotFloatingPill.svelte` (`< 7 000 o`)
Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/CopilotFloatingPill.svelte` :
- **Imports vérifiés :** `Icon`, `app` (`state.svelte.ts`), `studio` (`studio.svelte.ts`), `autopilot` (`autopilot.svelte.ts`), `workspaceLeases` (`workspaceLeases.svelte.ts`), `tooltip` (`tooltip.ts`).
- **Condition d'affichage :** visible uniquement lorsque `!app.workPanelVisible && !studio.expandedPreviewOpen`.
- **Hydratation légère :** si `app.activeProject.projectId` change et que `autopilot.summary === null && !autopilot.loading`, appeler silencieusement `void autopilot.loadForProject(app.activeProject.projectId, { quiet: true }).catch(() => undefined)` dans un `$effect` afin que `autopilot.pendingCount` soit exact même lorsque `WorkPanel` est fermé.
- **États visuels (100 % `tokens.css`) :**
  - `pendingDecisions = $derived(autopilot.pendingCount)`
  - `activeAgentCount = $derived(workspaceLeases.leases.filter((l) => l.projectId === app.activeProject.projectId && l.ownerKind !== 'human_ui').length)`
  - Si `pendingDecisions > 0` : classe `.has-decisions` (bordure/fond `var(--warning)` / `var(--warning-soft)`), `<Icon name="bell" size={13} />`, texte `Décisions ({pendingDecisions})`, clic → `app.openWorkPanelTab('decisions')`.
  - Sinon si `activeAgentCount > 0` : classe `.has-agent` (bordure/fond `var(--accent-stroke)` / `var(--accent-soft)`), `<Icon name="sparkles" size={13} />`, texte `Agent actif ({activeAgentCount})`, clic → `app.openWorkPanelTab('home')`.
  - Sinon : style discret neutre (`var(--bg-panel)` + `var(--shadow-popup)` + `1px solid var(--separator)`), `<Icon name="sparkles" size={13} />`, texte `Copilote`, clic → `app.openWorkPanelTab('home')`.
- **Positionnement :** `position: absolute; right: 14px; bottom: 14px; z-index: 24;`. Hover léger vers `var(--bg-surface-hover)` + `var(--accent)`. Tooltip : `{ label: 'Ouvrir le Copilote & Décisions', shortcut: 'Ctrl+J' }`.

### 1.2 Intégration dans `StudioMontageView.svelte`
- Importer `CopilotFloatingPill` et le monter à la fin de `<div class="studio-root" ...>` (ajouter `position: relative;` sur `.studio-root` si non présent).
- Ne modifier aucune règle existante de grille 3 colonnes ni de redimensionnement.

### 1.3 Migration PointerEvent dans `WorkPanel.svelte`
- Remplacer `startResize(event: MouseEvent)` et `onmousedown={startResize}` par `startResize(event: PointerEvent)` et `onpointerdown={startResize}` :
  - Ignorer si `event.button !== 0`.
  - Appeler `handleEl?.setPointerCapture(event.pointerId)` dans un `try/catch`.
  - Écouter `pointermove`, `pointerup`, `pointercancel` et `blur` sur `window` avec nettoyage systématique dans `cleanup()`.

---

## 2. Étape 2 (T06) — En-têtes Pistes Compacts (`104px`) & Virtualisation de la Timeline

### 2.1 Extension de `resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts`
Conserver 100 % des exports existants et ajouter :
- `const STORAGE_COMPACT_HEADERS_KEY = 'tc_ui_v2_timeline_compact_headers';`
- `viewportWidthPx = $state<number>(0);`
- `compactTrackHeaders = $state<boolean>(readStoredCompactHeaders());` *(défaut `false`)*
- `setViewportWidth(px: number): void` *(ignore si non fini ou `<= 0`, arrondit à l'entier pour éviter le churn réactif)*
- `toggleCompactTrackHeaders(): void` *(bascule et persiste `'1'` / `'0'` dans `localStorage` dans un `try/catch`)*

### 2.2 Nouveau module pur `timelineViewportVirtualizer.ts` (`< 6 000 o`)
Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineViewportVirtualizer.ts` :
```typescript
export interface TimeWindowUs {
  startUs: number;
  endUs: number;
}

export function computeVisibleTimeWindowUs(
  scrollLeftPx: number,
  viewportWidthPx: number,
  pxPerSec: number,
  overscanPx = 420,
): TimeWindowUs
```
- Si `!Number.isFinite(viewportWidthPx) || viewportWidthPx <= 0 || !Number.isFinite(pxPerSec) || pxPerSec <= 0`, retourner `{ startUs: 0, endUs: Number.POSITIVE_INFINITY }` (sécurité 100 % : aucun clip n'est jamais masqué avant la première mesure réelle).
- Sinon :
  - `startPx = Math.max(0, scrollLeftPx - overscanPx)`
  - `endPx = scrollLeftPx + viewportWidthPx + overscanPx`
  - Convertir en microsecondes (`Math.floor((startPx / pxPerSec) * 1_000_000)` et `Math.ceil((endPx / pxPerSec) * 1_000_000)`).
- `export function buildPinnedClipIdSet(selectedClipIds: readonly string[], movingClipIds: readonly string[], hoverEffectClipId: string | null | undefined): Set<string>`
- `export function filterVisibleTrackClips<T extends { clipId: string }>(clips: readonly T[], windowUs: TimeWindowUs, getBounds: (clip: T) => { startUs: number; durationUs: number }, pinnedIds: ReadonlySet<string>): T[]`
  - Conserve tout clip dont `pinnedIds.has(clip.clipId)` OU dont `bounds.startUs + Math.max(1, bounds.durationUs) >= windowUs.startUs && bounds.startUs <= windowUs.endUs`.

### 2.3 Branchement dans `TimelineTracksArea.svelte`
- Importer `timelineViewport` et les 3 helpers de `timelineViewportVirtualizer.ts`.
- Ajouter un `$effect` sur `lanesInnerEl` qui trouve `const scrollEl = lanesInnerEl.closest('.tl-tracks-scroll') as HTMLElement | null;` :
  - Mesure immédiatement `scrollEl.clientWidth` et `scrollEl.scrollLeft` → `timelineViewport.setViewportWidth(...)` / `setScrollLeft(...)`.
  - Attache un `ResizeObserver` sur `scrollEl` et un écouteur `scroll` (`{ passive: true }`) avec nettoyage complet dans le retour du `$effect`.
- Calculer :
  - `const visibleTimeWindow = $derived(computeVisibleTimeWindowUs(timelineViewport.scrollLeft, timelineViewport.viewportWidthPx, pxPerSec, 420));`
  - `const pinnedClipIds = $derived(buildPinnedClipIdSet(studio.selectedClipIds, clipDrag?.movingClipIds ?? [], externalDrop?.hoverClipId));`
- Dans la boucle `{#each comp.tracks as track, tIdx (track.track_id)}`, calculer `const visibleClips = filterVisibleTrackClips(clips, visibleTimeWindow, effectiveBoundsForClip, pinnedClipIds);` et itérer `{#each visibleClips as clip (clip.clipId)}`.
- **Important :** conserver `clips.some(...)` pour `class:has-selected-clip` afin que l'état de piste reste toujours exact même si un clip sélectionné est hors écran.

### 2.4 En-têtes pistes compacts (`TimelineTrackHeaders.svelte`, `StudioTimelineStrip.svelte`, `studio-timeline.css`)
1. **`StudioTimelineStrip.svelte` (1 seule ligne ajoutée) :**
   - Sur `<section class="studio-timeline"` (ligne 1020), ajouter `class:compact-headers={timelineViewport.compactTrackHeaders}`.
2. **`TimelineTrackHeaders.svelte` :**
   - Ajouter une micro-icône de famille de piste avant `.track-name` :
     - `trackFamily === 'audio'` → `<Icon name="mic" size={11} />`
     - `trackFamily === 'template'` → `<Icon name="layers" size={11} />`
     - sinon (`visual` ou `empty`) → `<Icon name="media" size={11} />`
     enveloppée dans `<span class="tl-track-family-icon" aria-hidden="true">...</span>`.
3. **`studio-timeline.css` (100 % `tokens.css`) :**
   - Ajouter `.studio-timeline.compact-headers { --tl-head-w: 104px; }`
   - Ajouter `.tl-track-family-icon { display: inline-flex; align-items: center; color: var(--text-muted); flex-shrink: 0; }`
   - En mode `.studio-timeline.compact-headers` :
     - `.tl-track-head { padding: 0 3px 0 4px; gap: 2px; }`
     - `.tl-track-grip { display: none; }`
     - `.tl-track-head:hover .tl-track-grip { display: inline-flex; }`
     - `.track-name { max-width: 34px; font-size: 10px; }`
     - `.tl-ruler-corner { padding: 0 4px; font-size: 10px; }`
   - Garantir qu'aucun bouton Lock / Eye / Mute / Kebab ne déborde ni ne soit coupé à `104px`.

---

## 3. Étape 3 (T07) — Hover-Scrub Universel (`MediaHoverScrubThumb.svelte`) + Badge `Ajouté` & Filtre `Non utilisés` (`TabMedia.svelte`)

### 3.1 Nouveau composant réutilisable `MediaHoverScrubThumb.svelte` (`< 7 000 o`)
Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/MediaHoverScrubThumb.svelte` :
- **Props :** `{ path: string; cacheKey?: string | number; durationUs?: number; alt?: string }`.
- **Résolution proxy X1 transparente :**
  - `const playbackPath = $derived(studioProxies.resolvePlaybackPath(path, 'half'));`
  - `const mediaSrc = $derived(bridge.mediaUrl(playbackPath, cacheKey));`
  - Sur `onerror` du `<video>` : si `playbackPath !== path`, appeler `studioProxies.markProxyFailed(playbackPath)` pour repli immédiat sur la source originale.
- **Interaction Hover-Scrub fluide 60 fps :**
  - `onpointerenter` : active `hovering = true`.
  - `onpointermove` : calcule `ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)))`, met à jour `scrubRatio = ratio`, et planifie un seul `requestAnimationFrame` pour recaler `videoEl.currentTime = ratio * durationSec` lorsque `videoEl.readyState >= 1 && !videoEl.seeking && Number.isFinite(durationSec) && durationSec > 0`.
  - `onpointerleave` : annule tout `rafId` en attente, remet `hovering = false`, et recale `videoEl.currentTime = Math.min(0.1, durationSec * 0.05)` si `readyState >= 1`.
  - Nettoyage `cancelAnimationFrame` dans un `$effect` teardown au démontage.
- **Feedback visuel (100 % `tokens.css`) :**
  - Quand `hovering === true` : affiche une fine ligne verticale de scrub (`width: 2px; background: var(--accent); pointer-events: none;`) à `left: {scrubRatio * 100}%` et une micro-pastille timecode en bas à gauche (`formatDurationShort(Math.round(scrubRatio * effectiveDurationUs))`).
- **Attributs vidéo obligatoires :** `muted playsinline preload="metadata" draggable="false"`.

### 3.2 Améliorations de `TabMedia.svelte` (`< 28 000 o`)
1. Importer `MediaHoverScrubThumb` et l'utiliser dans les **2 grilles** (*Sources du montage* et *Hub média du projet*) pour les éléments `kind === 'video'` disposant d'un `path`.
2. Ajouter un état local `let usageFilter = $state<'all' | 'unused' | 'used'>('all');` (zéro ajout dans `studio.svelte.ts`) et calculer `usageFilterCounts` (`unused`, `used`) sur `compAssets`.
3. Ajouter une rangée compacte de 3 puces d'usage juste sous `.type-pills` (`.usage-pills`) :
   - `Tous` · `Non utilisés ({usageFilterCounts.unused})` · `Sur timeline ({usageFilterCounts.used})`.
4. Filtrer `filteredCompAssets` selon `usageFilter` (`unused` → `(usageCounts[a.asset_id] ?? 0) === 0`, `used` → `(usageCounts[a.asset_id] ?? 0) > 0`).
5. Mettre à niveau le badge d'usage sur chaque carte & ligne de *Sources du montage* :
   - Quand `count === 1` : afficher **`Ajouté`** (classe `.media-badge-tl.added`, fond `var(--accent-soft)`, texte `var(--accent)`, bordure `1px solid var(--accent-stroke)`).
   - Quand `count > 1` : afficher **`Ajouté ×{count}`**.

---

## 4. Étape 4 (T08) — Finitions `UnifiedTimelineToolbar.svelte`, `TimelineChronologiesBar.svelte` & Parité

1. **`UnifiedTimelineToolbar.svelte` :**
   - Importer `timelineViewport` depuis `../../../lib/studio/timelineViewport.svelte`.
   - Dans Zone 3 (`.tl-tool-right`, juste après le bouton `mic` et avant le séparateur `.tl-tool-sep` du timecode), ajouter un bouton icône :
     ```svelte
     <button
       type="button"
       class="tl-tool-btn icon-only"
       class:active={timelineViewport.compactTrackHeaders}
       use:tooltip={{
         label: timelineViewport.compactTrackHeaders
           ? 'En-têtes de pistes standard'
           : 'En-têtes de pistes compacts',
         detail: 'Réduit la colonne de gauche à 104 px pour agrandir la timeline',
       }}
       onclick={() => timelineViewport.toggleCompactTrackHeaders()}
     >
       <Icon name="sidebar" size={13} />
     </button>
     ```
2. **`TimelineChronologiesBar.svelte` :**
   - Ajouter `aria-label="Nouvelle chronologie"` sur `.tl-chrono-add` et s'assurer que le focus clavier est propre (`:focus-visible` via `tokens.css`).
3. **`src/ui_bridge/parity_contract_tests.rs` :**
   - Ajouter les 3 nouveaux chemins dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
     - `"resources/ui-v2/src/components/studio/CopilotFloatingPill.svelte"`
     - `"resources/ui-v2/src/components/studio/timeline/timelineViewportVirtualizer.ts"`
     - `"resources/ui-v2/src/components/studio/MediaHoverScrubThumb.svelte"`

---

## 5. Portes de Validation Séquentielles Obligatoires (`--jobs 2` — TOUTES à code retour 0)

Exécuter dans cet ordre exact puis rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X2-REPORT.md` :

1. **Intégrité fichiers protégés, tailles exactes & hygiène CSS :**
   - Vérifier que **0** des 9 fichiers protégés n'a été modifié (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`).
   - Vérifier les tailles exactes : `StudioTimelineStrip.svelte < 42 600 o`, `TabMedia.svelte < 28 000 o`, `TimelineTracksArea.svelte < 21 000 o`, `TimelineTrackHeaders.svelte < 14 000 o`, `StudioMontageView.svelte < 19 000 o`, chaque nouveau module `< 7 000 o`, `0` fichier UI v2 `> 46 080 o`, `0` fichier Rust `> 204 800 o`.
   - Vérifier **0** nouvelle couleur hexadécimale ni `rgba(...)` dans les fichiers UI v2 créés/modifiés.
2. **Svelte Check strict :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   *(BLOQUANT : `0 errors and 0 warnings`.)*
3. **Build UI v2 multi-chunks :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
4. **Cargo Clippy strict (`--jobs 2`) :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
5. **Tests ciblés (`--jobs 2`, `-- --test-threads=1`) :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2 -- --test-threads=1
   ```
6. **Porte Qualité Unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   *(BLOQUANT : `PASS`, `FAIL: 0`, `WARN: 0`.)*
7. **Build binaire `debug` (pour test visuel immédiat) & Rapport :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
   ```
   Consigner toutes les tailles en octets, les sorties exactes des 7 portes et le contrôle des 9 fichiers protégés dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X2-REPORT.md`.
