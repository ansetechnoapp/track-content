# LOT-PERF3-SPEC — Moteur de Timeline Hybride `<canvas>` 2D/HiDPI Unifié (4 Timelines → 1 Moteur + 4 Profils) (100 % Code-Only)

**Plan parent :** `native/track-content-desktop/docs/core-architecture-evolution/MASTER-PLAN.md`  
**Ordre :** Lot 4 / 5 (exécuté en **100 % Code-Only** directement après `LOT-PERF2-SPEC.md`, suivi immédiatement par `LOT-PERF4-SPEC.md`).

---

## 0. RÈGLE ABSOLUE : 100 % CODE-ONLY — ZÉRO COMMANDE LONGUE

- **INTERDICTION STRICTE** d'exécuter `cargo` (`check`, `clippy`, `test`, `build`, `run`), `pnpm` (`check`, `build`), `node --test`, `Capture-PerfBaseline.ps1` ou `Invoke-MaintenanceGate.ps1` pendant ce lot.
- Écris, modifie et supprime **100 % du code** demandé dans cette spécification (Rust, Svelte/TS, schémas JSON, scripts PowerShell ASCII pur, tests unitaires inclus), puis **arrête-toi immédiatement** avec uniquement la liste des fichiers touchés et leurs tailles en octets.
- **Aucune vérification ne sera lancée avant la fin complète de l'écriture de TOUS les lots (`PERF-1A` → `PERF-4`).** La passe globale de build / `clippy` / `pnpm` / tests et corrections progressives est regroupée exclusivement dans `FINAL-VERIFICATION-CHECKLIST.md`.

### Objectif d'architecture
Remplacer les **4 implémentations de timelines 100 % DOM** proches du plafond des 45 Ko (`StudioTimelineStrip.svelte` 42,4 Ko, `AudioTimeline.svelte` 42,0 Ko, `VisualsTimeline.svelte` 40,4 Ko, `TextAudioTimeline.svelte` 25,5 Ko) par **un unique moteur hybride `<canvas>` 2D/HiDPI** (`< 2 ms/frame`, **0 nœud DOM par clip**, 60–120 fps constants même avec 300+ clips sur un documentaire de 45 min) habillé par **4 profils déclaratifs légers** (`< 12 Ko` chacun).

### Fichiers protégés dans PERF-3
- `src/storage.rs`, `src/editing_studio/voice_studio/*`, les autres composants `resources/ui-v2/src/components/studio/audio/*` (hors `AudioTimeline.svelte`), `scripts/bridge-watch.ps1`.
- Aucune nouvelle dépendance npm (`package.json` et `pnpm-lock.yaml` intacts : API native Canvas 2D + `devicePixelRatio` uniquement).

---

## Étape 1 — Noyau de Rendu `<canvas>` 2D/HiDPI Unifié (`resources/ui-v2/src/components/studio/timeline/`)

Créer 4 modules modulaires (tous `< 16 Ko`, 100 % alimentés par les couleurs CSS lues dynamiquement depuis `getComputedStyle(root)` sur les variables `tokens.css` afin de supporter instantanément les thèmes Clair & Sombre sans couleur codée en dur) :

1. **`timelineCanvasTypes.ts` (< 6 Ko) :**
   - Modèle agnostique d'atelier : `CanvasTimelineTrack`, `CanvasTimelineClip` (kind, startUs, durationUs, label, sublabel, badge, colorToken, selected, locked, muted, candidate, waveformPeaks?, thumbUrl?, keyframes?, fades?, envelopePoints?), `CanvasTimelineMarker` (cues, silences, chapitres, zones baux), `CanvasHitTarget` (`clip_body | trim_left | trim_right | fade_in | fade_out | keyframe | envelope_point | marker | empty_track`).
2. **`timelineCanvasTheme.ts` (< 5 Ko) :**
   - Lit une fois par changement de `data-theme` les variables `tokens.css` (`--bg-canvas`, `--bg-panel`, `--bg-surface`, `--separator`, `--text-primary`, `--text-secondary`, `--text-muted`, `--accent`, `--success`, `--warning`, `--error`, `--track-video`, `--track-text`, `--track-audio`, `--track-template`) dans un objet `ResolvedTimelinePalette` mis en cache.
3. **`timelineCanvasRenderer.ts` (< 16 Ko) :**
   - Dessin 1-pass HiDPI (`ctx.setTransform(dpr, 0, 0, dpr, 0, 0)`) uniquement dans la fenêtre visible calculée par `computeVisibleTimeWindowUs` (`timelineViewportVirtualizer.ts`) :
     - fond de pistes alterné + séparateurs + grille temporelle synchronisée avec `UnifiedTimelineRuler`,
     - blocs clips avec bords arrondis, état sélectionné/verrouillé/muté/candidat,
     - **formes d'onde audio** dessinées directement en `Path2D` sur `<canvas>` depuis `timelineMediaVisuals.ts` (`getCachedWaveform` / `audioWaveformFast.ts` pour WAV PCM 320 bins),
     - **atlas de vignettes filmstrip** (`ImageBitmap` / `HTMLImageElement` mis en cache LRU borné à 128 images) pour les clips vidéo et image,
     - triangles de fondus (`fade-in` / `fade-out`), courbes d'enveloppe audio et losanges de keyframes (`clipKeyframeDots`),
     - repères (cues, zones silences, marqueurs baux `workspaceLeases`).
   - Budget strict : zéro allocation DOM, redraw uniquement sur invalidation via `requestAnimationFrame` coalescé (`scheduleRender()`).
4. **`timelineHitTest.ts` (< 10 Ko) :**
   - Résolution spatiale pure `(xPx, yPx) -> CanvasHitTarget` (priorité : poignées trim `6 px` → poignées fade → points enveloppe / keyframes → corps du clip → piste vide), plus helper `computeHoverCursor(target)` et sélection rectangle (lasso multi-clips).
5. **`TimelineCanvasSurface.svelte` (< 14 Ko) :**
   - Composant hôte réutilisable combinant :
     - **Couche basse `<canvas>`** redimensionnée proprement via `ResizeObserver` + `scrollLeft`/`scrollTop` virtuels (le canvas ne fait jamais 100 000 px de large : il garde la taille exacte du viewport visible et traduit par `-scrollLeft` pour ne jamais dépasser les limites GPU WebView2 !),
     - **Couche haute Svelte ultra-mince** uniquement pour : la tête de lecture déplacée en `transform: translate3d(x, 0, 0)`, le fantôme de drag actif / ligne de snap magnétique, les info-bulles au survol et les menus contextuels.
   - Branche directement les interactions `PointerEvent` (`setPointerCapture` / `pointercancel`) vers `timelineDrag.ts` et les callbacks d'atelier (`onSelect`, `onTrim`, `onMove`, `onDoubleClick`, `onContextMenu`, `onDropMedia`).

---

## Étape 2 — Migration de la Timeline Principale (`StudioTimelineStrip.svelte`)

1. Brancher `TimelineTracksArea.svelte` (et `StudioTimelineStrip.svelte`) sur `TimelineCanvasSurface.svelte` via un adaptateur léger `montageTimelineAdapter.ts` (< 8 Ko) qui projette `ExtendedComposition` + `studio` + `workspaceLeases` vers `CanvasTimelineTrack[]`.
2. Conserver à 100 % toutes les fonctionnalités existantes :
   - `TimelineTrackHeaders.svelte` (dont le mode en-têtes compacts 104 px),
   - `UnifiedTimelineToolbar.svelte`, `UnifiedTimelineRuler.svelte`, `TimelineWorkAreaBar.svelte`, `TimelineChronologiesBar.svelte`, `TimelineContextMenu.svelte`, `ZoneLockShield.svelte`,
   - gestes de drag/move/trim/ripple/snap magnétique (`timelineDrag.ts`), raccourcis clavier (`timelineShortcuts.ts`), drag & drop média/transition/grade/effet (`x-tc-transition`, `x-tc-grade`).
3. Ramener `StudioTimelineStrip.svelte` strictement sous **24 000 octets** (contre 42 400 o) et `TimelineTracksArea.svelte` sous **12 000 octets**.

---

## Étape 3 — Convergence des 3 Autres Timelines sur le Même Moteur `<canvas>`

Remplacer le rendu DOM par clip des 3 autres ateliers par 3 profils déclaratifs branchés sur `TimelineCanvasSurface.svelte` (tous `< 14 Ko` chacun, en préservant strictement leurs contrôles métier et leurs contrats RPC/store) :

1. **`AudioTimeline.svelte` (< 14 Ko, profil Audio) :**
   - Piste référence `V1 · Frames` (vidéo + images avec vignettes + clic seek), piste `Cues`, pistes `Voix` / `Musique` / `SFX` avec waveforms rapides `audioWaveformFast.ts` (320 bins, couleurs `tokens.css` par piste), poignées `fade-in`/`fade-out`, points d'enveloppe, durée `mm:ss`, menu contextuel (valider/rejeter prise candidate, changer de type, supprimer) et raccourcis.
2. **`VisualsTimeline.svelte` (< 14 Ko, profil Visuels) :**
   - Piste `Voix · Waveform`, bande passages du script minutés, bande placements visuels avec vignettes filmstrip, badges statut (`proposed | approved | reserved`), delta `Δ` (y compris négatif), transfert vers piste montage, menu contextuel et raccourcis.
3. **`TextAudioTimeline.svelte` (< 12 Ko, profil Texte & Audio) :**
   - Pistes parole/segments/sous-titres/propositions créatives (`ProposalTimelineRow` rendu sur canvas + actions rapides sur sélection) synchronisées sur le même `TimelineViewportStore`.

---

## Étape 4 — Tests & Parité

1. Ajouter des tests unitaires TypeScript ou Rust contractuels vérifiant la présence des 5 nouveaux modules canvas dans `src/ui_bridge/parity_contract_tests.rs` et la conformité `< 45 Ko` (et `< 24 Ko` pour les 4 timelines).
2. Vérifier que `StudioTimelineStrip.svelte`, `AudioTimeline.svelte`, `VisualsTimeline.svelte` et `TextAudioTimeline.svelte` ne rendent plus aucune boucle `{#each clips}` en nœuds DOM pour les clips de la timeline.
