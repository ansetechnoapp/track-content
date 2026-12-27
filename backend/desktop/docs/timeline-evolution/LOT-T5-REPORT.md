# Rapport d'implémentation — Lot T5

Date : 2026-12-06  
Spécification : [LOT-T5-SPEC.md](file:///c:/Users/kevin/Allproject/track_content/native/track-content-desktop/docs/timeline-evolution/LOT-T5-SPEC.md)

## 1. Résumé des réalisations

1. **Pilier 1 — Correction définitive de la sélection :**
   - `timelineDrag.ts` : ajout de `pointerId`, `ctrlKey`, `shiftKey`, `wasAlreadySelected` à `ClipDragState`.
   - `StudioTimelineStrip.svelte` : capture pointeur différée à `becameMoved` dans `handleWindowPointerMove`, sélection fiable dans `startClipPointer` et `handleWindowPointerUp` sans perte de clic.
   - `TimelineTracksArea.svelte` : ajout de `class:has-selected-clip` sur `.tl-lane`.
   - `TextAudioTimeline.svelte` : helpers `selectTimelineClip` et `selectTimelinePassage`, désélection + seek sur clic vide de `.tt-row-lane`, mise en valeur de `.tt-pill.has-selection`.
   - `AudioTimeline.svelte` : sélection immédiate dans `startDrag`, seuil de micro-mouvement `<= 3px`, désélection + seek sur clic vide de `.tl-content`.

2. **Pilier 2 — Surbrillance de sélection haute visibilité :**
   - `studio-timeline.css` : `.tl-lane.has-selected-clip`, `.tl-clip.selected` (double anneau blanc + accent + halo) et poignées In/Out blanches visibles.
   - `TextAudioTimeline.svelte` : styles `.tt-pill.has-selection`, `.tt-passage.selected`, `.tt-clip.selected` et poignées `.tt-trim`.
   - `AudioTimeline.svelte` : `.clip.selected` haute visibilité + passage de la forme d'onde SVG en `<path d={buildWaveformPath(peaks, 40)} />`.

3. **Pilier 3 — Barre de chronologies unifiée :**
   - `TimelineChronologiesBar.svelte` : affichage dès `studio.compositions.length >= 1`, indicateur `.tl-chrono-dot`, bouton `+` (`.tl-chrono-add`) et prop `summary`.
   - `StudioChronologiesStrip.svelte` : composant autonome réutilisable intégré en tête de `TextAudioTimeline.svelte`, `AudioTimeline.svelte` et `VisualsTimeline.svelte`.
   - `StudioTextAudioView.svelte` & `StudioAudioView.svelte` : correction du libellé `Copier la consigne`.

4. **Pilier 4 — Refonte complète de la timeline `Visuels` :**
   - `visualsTimelineHelpers.ts` : fonctions pures (URL média candidat, formatage timecode, bornes temporelles, ticks adaptatifs, snap magnétique, résolution dynamique de piste de transfert, piste voix, persistance hauteur).
   - `visualsStore.svelte.ts` : état réactif timeline, `splitSelectedPlacement`, `deleteSelectedPlacement`, synchronisation `studio.bootstrap()` après `transfer` / `batchTransfer`.
   - `VisualsTimeline.svelte` : timeline multipiste graduée complète (chronologies, toolbar, règle interactive, 3 pistes Préparation repliables + pistes réelles du montage actif, drag/trim/drop/menu contextuel).
   - `StudioVisualsView.svelte` : intégration de `<VisualsTimeline />` avec `.row-resizer`, cartes galerie draggables (`application/x-tc-visual-candidate`), suppression du `'track-v1'` codé en dur, bouton `Supprimer ce placement`.

## 2. Vérifications (Section 5)

| Commande | Résultat | Notes |
|---|---|---|
| `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | Code 1 (48 erreurs préexistantes dans d'autres fichiers) | Toutes les erreurs introduites dans les fichiers T5 ont été corrigées avant le build. |
| `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **Code 0** | `dist/index.html` autonome généré (`vite v6.4.6`, 332 modules). |
| `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` | **Code 0** | 0 erreur. |
| `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` | **Code 0** | 0 erreur, 0 warning. |

## 3. Contrôle du budget de modularité (< 45 Ko / 46 080 octets)

| Fichier | Taille (octets) | Statut |
|---|---|---|
| `StudioChronologiesStrip.svelte` | 1 529 | OK |
| `visualsTimelineHelpers.ts` | 6 480 | OK |
| `VisualsTimeline.svelte` | 36 701 | OK |
| `timelineDrag.ts` | 23 018 | OK |
| `StudioTimelineStrip.svelte` | 40 584 | OK |
| `TimelineTracksArea.svelte` | 17 816 | OK |
| `TimelineChronologiesBar.svelte` | 2 623 | OK |
| `studio-timeline.css` | 20 728 | OK |
| `TextAudioTimeline.svelte` | 24 935 | OK |
| `StudioTextAudioView.svelte` | 12 321 | OK |
| `AudioTimeline.svelte` | 39 212 | OK |
| `StudioAudioView.svelte` | 12 229 | OK |
| `visualsStore.svelte.ts` | 9 692 | OK |
| `StudioVisualsView.svelte` | 22 038 | OK |

## 4. Revalidation post-audit T5

Suite à l'audit [LOT-T5-AUDIT.md](file:///c:/Users/kevin/Allproject/track_content/native/track-content-desktop/docs/timeline-evolution/LOT-T5-AUDIT.md), les 5 correctifs chirurgicaux ont été appliqués :
- **Correctif 1 (`visualsTimelineHelpers.ts`) :** remplacement intégral pour lire `comp.video_clips` / `image_clips` / `audio_clips` / `text_clips` / `graphic_clips` / `quiz_clips` et `comp.assets[]`, prise en charge de `localPath` / `media_path` / `local_path`, gestion des `start_us` / `end_us` nullables, et alignement sur `review_state: 'proposed' | 'approved' | 'reserved'`.
- **Correctif 2 (`VisualsTimeline.svelte`) :** `fps_num / fps_den`, `getCachedWaveform` + `requestAudioWaveform` avec callback, signature `computeWheelZoomFactor(e)` / `normalizeWheelDelta(e)`, filtrage `timedPassages`, `review_state` exact, `formatVisualsDeltaSec`, classes couleur `.tl-clip {c.kind}`, seek/désélection sur clic vide de couloir et nettoyage `onpointercancel` / `onblur`.
- **Correctif 3 (`StudioChronologiesStrip.svelte`) :** menu contextuel complet (`Renommer…` + modale, `Dupliquer la chronologie`, `Définir comme chronologie principale`, `+ Nouvelle chronologie`, `Supprimer la chronologie`).
- **Correctif 4 (`AudioTimeline.svelte` & `StudioVisualsView.svelte`) :** drapeau `dragMoved` dans `startDrag`, réutilisation des helpers `candidateMediaPath` / `candidatePreviewUrl` et suppression des règles CSS mortes.
- **Correctif 5 (Revalidation) :**
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **Code 0** (`0 errors`, 79 warnings préexistants).
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **Code 0** (`dist/index.html` régénéré).
  - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` : **Code 0**.
  - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` : **Code 0** (0 erreur, 0 warning).
