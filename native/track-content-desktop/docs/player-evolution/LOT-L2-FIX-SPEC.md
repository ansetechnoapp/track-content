# Spécification d'implémentation — Lot L2-FIX : Stabilisation Canevas Interactif, Keyframes & Mutations

> **Destinataire :** Agent d'implémentation local.
> **Contexte :** Une session vidéo terrain (`20261206-2258`) a révélé 4 anomalies majeures et 4 défauts connexes sur la manipulation directe du lecteur central (Lot L2). Ce lot corrige **l'intégralité** des causes racines en une seule passe propre, testée et vérifiée.
> **Règle absolue :** Implémenter strictement chaque section ci-dessous dans l'ordre, ne rien improviser hors périmètre, respecter le budget de modularité (`< 45 Ko` par fichier UI v2, notamment garder `studio.svelte.ts < 45 Ko`), puis exécuter toutes les commandes de vérification et rédiger `LOT-L2-FIX-REPORT.md`.

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveau fichier à créer (UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewLiveState.svelte.ts` *(micro-store réactif < 1 Ko partagé entre le lecteur et l'inspecteur)*

### Fichiers existants à modifier
1. `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs` *(tolérance `snake_case`/`PascalCase`, batch `setKeyframes` sans clones redondants, correction `resetTransformations` tous types + toutes keyframes, 2 tests unitaires)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioTypes.ts` *(typage exact `KeyframeEntry.interpolation` tagué Rust `{ kind }`)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioHelpers.ts` *(normalisation `AnimationProperty` + `KeyframeInterpolation` + évaluation `cubic_bezier` parité `animation.rs`)*
4. `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(file séquentielle `mutationQueue` sur `mutate`/`undo`/`redo`/`retrySave` — rester **strictement < 45 Ko / 46 080 octets**)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts` *(ancrage coin opposé dans `computeHandleResize` avec retour `{ scaleX, scaleY, posX, posY }`, `hasPositionKeyframes` normalisé, `zIndex` dans `ClipCanvasBox`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewStageModel.ts` *(propagation `zIndex` réel sur `ClipCanvasBox` et tri croissant)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewHelpers.ts` *(helper `buildTextTreatmentCss` pour rendre `comp.text_audio.treatments` dans le lecteur)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransformOverlay.svelte` *(resize ancré conservant `posX`/`posY` ou `xPercent`/`yPercent`, `z-index` dynamique des hit-boxes, classe `.is-compact-box`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(token anti-race `transformCommitSeq`, sync `previewLive.draft`, ordre CSS `translate → rotate → scale`, rendu `buildTextTreatmentCss`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorMediaTab.svelte` *(commit atomique `setKeyframes` pour Échelle %, affichage live `previewLive.draft`, ajout champ `Rotation (°)`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorAnimationTab.svelte` *(lecture `normalizeAnimationProperty` et `normalizeKeyframeInterpolation`)*
12. `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview-l2.css` *(poignées `10px` avec hit-area `::after` étendue de `6px`, masquage des poignées latérales sur `.is-compact-box`)*

### Rapport obligatoire à créer à la fin
* `native/track-content-desktop/docs/player-evolution/LOT-L2-FIX-REPORT.md`

---

## 1. Pilier 1 — Contrat de sérialisation Keyframes Rust ↔ UI v2 (Fix snap-back 100% / Inspecteur figé)

**Cause racine :** `src/editing_studio/animation.rs` sérialise `AnimationProperty` en `snake_case` (`"position_x"`, `"position_y"`, `"scale_x"`, `"scale_y"`, `"rotation_degrees"`, `"opacity"`) et `KeyframeInterpolation` en objet tagué `#[serde(tag = "kind", rename_all = "snake_case")]` (`{ "kind": "hold" }`, `{ "kind": "linear" }`, `{ "kind": "cubic_bezier", "x1": ..., "y1": ..., "x2": ..., "y2": ... }`). Le frontend filtrait en `PascalCase`, ne retrouvait jamais les keyframes sauvegardées et retombait sur `1.0` / `0.0`.

### 1.1 `resources/ui-v2/src/lib/studio/studioTypes.ts`
Mettre à jour `KeyframeEntry` et ajouter `LiveTransformDraft` (ou garder `LiveTransformDraft` réexporté proprement) :
```typescript
export type KeyframeInterpolationValue =
  | string
  | { kind: 'hold' }
  | { kind: 'linear' }
  | { kind: 'cubic_bezier'; x1: number; y1: number; x2: number; y2: number }
  | { CubicBezier: { x1: number; y1: number; x2: number; y2: number } };

export interface KeyframeEntry {
  keyframe_id: string;
  clip_id: string;
  property: string;
  frame: number;
  value: number;
  interpolation: KeyframeInterpolationValue;
}
```

### 1.2 `resources/ui-v2/src/lib/studio/studioHelpers.ts`
Ajouter ces 3 helpers purs exportés et mettre à jour `evaluateAnimatedProperty` :

1. **`normalizeAnimationProperty(property: string): string`**
   ```typescript
   const ANIM_PROP_CANONICAL: Record<string, string> = {
     positionx: 'position_x',
     position_x: 'position_x',
     positiony: 'position_y',
     position_y: 'position_y',
     scalex: 'scale_x',
     scale_x: 'scale_x',
     scaley: 'scale_y',
     scale_y: 'scale_y',
     rotationdegrees: 'rotation_degrees',
     rotation_degrees: 'rotation_degrees',
     opacity: 'opacity',
   };

   export function normalizeAnimationProperty(property: string): string {
     const key = property.trim().toLowerCase().replace(/[\s-]+/g, '_');
     return ANIM_PROP_CANONICAL[key] ?? ANIM_PROP_CANONICAL[key.replace(/_/g, '')] ?? key;
   }
   ```

2. **`normalizeKeyframeInterpolation(interp)`**
   Retourne `{ kind: 'Hold' | 'Linear' | 'CubicBezier'; x1: number; y1: number; x2: number; y2: number }` :
   * Défaut : `{ kind: 'Linear', x1: 0.25, y1: 0.1, x2: 0.25, y2: 1.0 }`.
   * Si `typeof interp === 'string'` : `'hold'` (insensible à la casse) -> `'Hold'`, sinon `'Linear'`.
   * Si objet avec `kind` :
     * `interp.kind === 'hold'` -> `'Hold'`
     * `interp.kind === 'cubic_bezier'` -> `'CubicBezier'` avec `x1`, `y1`, `x2`, `y2` finis (fallback défauts).
     * sinon -> `'Linear'`.
   * Si objet legacy `'CubicBezier' in interp` -> `'CubicBezier'` avec ses coordonnées.

3. **`evaluateCubicBezierProgress(progress, x1, y1, x2, y2)`**
   Implémenter la parité exacte avec `animation.rs` (`cubic_bezier` + dichotomie 24 itérations sur `bezier_parameter_for_x`).

4. **Mettre à jour `evaluateAnimatedProperty(comp, clipId, property, localTimeUs)` :**
   * Calculer `const targetProp = normalizeAnimationProperty(property);`
   * `defaultVal = targetProp === 'scale_x' || targetProp === 'scale_y' || targetProp === 'opacity' ? 1.0 : 0.0;`
   * Filtrer `comp.keyframes.filter((k) => k.clip_id === clipId && normalizeAnimationProperty(k.property) === targetProp)`
   * Dans la boucle d'interpolation :
     * `const interp = normalizeKeyframeInterpolation(a.interpolation);`
     * Si `interp.kind === 'Hold'` -> `return a.value;`
     * `const eased = interp.kind === 'CubicBezier' ? evaluateCubicBezierProgress(t, interp.x1, interp.y1, interp.x2, interp.y2) : t;`
     * `return a.value + (b.value - a.value) * eased;`

### 1.3 `resources/ui-v2/src/components/studio/inspector/InspectorAnimationTab.svelte`
* Importer `normalizeAnimationProperty` et `normalizeKeyframeInterpolation` depuis `../../../lib/studio/studioHelpers`.
* Dans `clipKeyframesForProp` : filtrer avec `normalizeAnimationProperty(k.property) === normalizeAnimationProperty(animProp)`.
* Simplifier `interpKind(key)` et `interpCurve(key)` en déléguant directement à `normalizeKeyframeInterpolation(key?.interpolation)`.

### 1.4 `resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts`
* Importer `normalizeAnimationProperty` depuis `../../../lib/studio/studioHelpers`.
* Dans `hasPositionKeyframes(comp, clipId)` : comparer `const p = normalizeAnimationProperty(k.property); return p === 'position_x' || p === 'position_y';`.

---

## 2. Pilier 2 — File de mutations sérialisée, zéro conflit de révision & optimisation backend Rust

### 2.1 Backend Rust : `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs`

1. **Tolérance `snake_case` + `PascalCase` dans `parse_animation_property` et `parse_keyframe_interpolation` :**
   * `parse_animation_property(raw: &str)` accepte `"PositionX" | "position_x"`, `"PositionY" | "position_y"`, `"ScaleX" | "scale_x"`, `"ScaleY" | "scale_y"`, `"RotationDegrees" | "rotation_degrees"`, `"Opacity" | "opacity"`.
   * Pour `interpolation` dans `apply_set_keyframe_object` : accepter `"Hold" | "hold"`, `"CubicBezier" | "cubic_bezier"`, et défaut `"Linear"`.

2. **Batch `setKeyframes` rapide sans clones redondants :**
   * Modifier `apply_set_keyframe_object` pour insérer ou mettre à jour directement dans `composition.keyframes` (même logique exacte que `set_keyframe` dans `operations_part2.rs` : vérifier `composition.clip_exists(clip_id)` ou `transform_groups`, mettre à jour la clé existante si `(clip_id, property, frame)` correspond, sinon pousser une nouvelle `CompositionKeyframe` avec `uuid::Uuid::new_v4().to_string()`).
   * Ne plus appeler `composition.apply_timeline_edit(&TimelineEdit::SetKeyframe { ... })` à chaque itération de `setKeyframes` (qui clonait la `Composition` complète et lançait `sync_text_audio` + `validate()` à chaque propriété).
   * La validation finale unique `composition.validate()` en fin de `handle_composition_update_clip_extended` (qui appelle `validate_keyframes(composition)`) garantit toutes les bornes (durée, valeurs finies, plages, unicité, pas d'audio) en une seule passe atomique.

3. **Correction complète de `resetTransformations` dans `handle_composition_update_clip_extended` :**
   Remplacer le bloc actuel `if params.get("resetTransformations")...` par :
   * Détecter `let is_video = composition.video_clips.iter().any(|c| c.clip_id == clip_id);`
   * Détecter `let is_visual_framing = is_video || composition.image_clips.iter().any(|c| c.clip_id == clip_id) || composition.quiz_clips.iter().any(|c| c.clip_id == clip_id);`
   * Si `is_video` : réinitialiser `video_playback_rates.remove(clip_id)` (équivalent 1.0×) et `clip_visual_variations.remove(clip_id)` (toutes les variations à `false`).
   * Si `is_visual_framing` : réinitialiser `SetFramingMode` vers `(MediaFitMode::Contain, CanvasBackgroundMode::None)` (via `composition.set_media_fit_mode(clip_id, MediaFitMode::Contain)?` et `composition.set_canvas_background_mode(clip_id, CanvasBackgroundMode::None)?`).
   * **Pour tous les types de clips :** supprimer **toutes** les keyframes du clip :
     ```rust
     composition.keyframes.retain(|key| key.clip_id != clip_id);
     ```
   * Si `clip` est dans `graphic_clips` : recentrer `clip.x_percent = 50.0; clip.y_percent = 50.0;`.
   * (Ne pas déplacer un `text_clip` déjà positionné par preset sauf ses keyframes qui sont bien vidées.)

4. **Tests unitaires Rust obligatoires dans `mod tests` de `studio_timeline_ops.rs` :**
   * `set_keyframes_batch_accepts_snake_case_and_replaces_existing_frame` : vérifie qu'un batch mixant `ScaleX`/`scale_y`/`position_x` met à jour en place sans doublon et valide `comp.validate().is_ok()`.
   * `reset_transformations_succeeds_on_image_clip_and_clears_all_keyframes` : crée une composition avec un `ImageClip`, lui ajoute des keyframes `ScaleX`, `ScaleY`, `PositionX`, `PositionY`, `RotationDegrees` sur les frames `0` et `15`, exécute le reset transformations (via un helper `apply_reset_transformations(&mut comp, clip_id)`), et vérifie `Ok(())` et `comp.keyframes.is_empty()`.

### 2.2 File de mutations sérialisée : `resources/ui-v2/src/lib/studio.svelte.ts`
**Contrainte stricte :** `studio.svelte.ts` pèse ~45 329 octets et doit rester **strictement sous 46 080 octets (45 Ko)**.
* Ajouter une file séquentielle compacte :
  ```typescript
  private mutationTail: Promise<unknown> = Promise.resolve();

  private enqueueMutation<T>(task: () => Promise<T>): Promise<T> {
    const run = this.mutationTail.then(task, task);
    this.mutationTail = run.then(() => undefined, () => undefined);
    return run;
  }
  ```
* Envelopper le corps réseau de `mutate()`, `undo()`, `redo()` et `retrySave()` dans `return this.enqueueMutation(async () => { ... });`.
* **Attention au pushUndoSnapshot :** dans `mutate()`, prendre le snapshot undo (`if (recordUndo) this.pushUndoSnapshot()`) **à l'intérieur** de `enqueueMutation` juste avant `bridge.call(...)`, afin que chaque mutation capture l'état réel produit par la mutation précédente dans la file (et non un état périmé).
* **Attention à `createComposition` / `deleteComposition` :** si besoin, pas d'ajout superflu dans `studio.svelte.ts`. Vérifier la taille finale en octets de `studio.svelte.ts` : si elle dépasse `45 800` octets, déplacer `copyClipContextJson` et `copyWorkAreaPrompt` vers `studioActions.ts` pour garder une marge confortable (< 44 Ko).

### 2.3 Micro-store live : `resources/ui-v2/src/components/studio/preview/previewLiveState.svelte.ts` (NOUVEAU)
Créer ce petit fichier :
```typescript
import type { LiveTransformDraft } from './previewTransformHelpers';

class PreviewLiveState {
  draft = $state<LiveTransformDraft | null>(null);
}

export const previewLive = new PreviewLiveState();
```

### 2.4 `resources/ui-v2/src/components/studio/inspector/InspectorMediaTab.svelte`
1. Importer `previewLive` depuis `../preview/previewLiveState.svelte`.
2. Lire les valeurs en direct pendant le drag sur le canevas :
   * `const liveDraft = $derived(previewLive.draft?.clipId === selectedId ? previewLive.draft : null);`
   * `const shownScalePct = $derived(Math.round((liveDraft?.scaleX ?? studio.evaluateProperty(selectedRef.clipId, 'ScaleX', localTimeUs)) * 100));`
   * `const shownPosX = $derived(Math.round(liveDraft?.posX ?? studio.evaluateProperty(selectedRef.clipId, 'PositionX', localTimeUs)));`
   * `const shownPosY = $derived(Math.round(liveDraft?.posY ?? studio.evaluateProperty(selectedRef.clipId, 'PositionY', localTimeUs)));`
   * `const shownRotation = $derived(Math.round((liveDraft?.rotationDeg ?? studio.evaluateProperty(selectedRef.clipId, 'RotationDegrees', localTimeUs)) * 10) / 10);`
3. **Correction du double RPC sur `Échelle (%)` :** remplacer les 2 `updateExtended({ setKeyframe: ... })` par **un seul appel atomique** :
   ```typescript
   updateExtended({
     setKeyframes: [
       { property: 'ScaleX', frame: currentFrame, value: factor, interpolation: 'Linear' },
       { property: 'ScaleY', frame: currentFrame, value: factor, interpolation: 'Linear' },
     ],
   });
   ```
4. **Ajout du champ `Rotation (°)` :** juste sous `Position X / Y`, ajouter une ligne `.flat-row` avec libellé `Rotation (°)`, `<input class="text-input mono" style="height:24px;" type="number" step="1" min="-3600" max="3600" disabled={selectedTrackLocked || !playheadInsideClip} value={shownRotation} onchange={...} />` envoyant `setKeyframe: { property: 'RotationDegrees', frame: currentFrame, value: Number(e.currentTarget.value), interpolation: 'Linear' }`.
5. **Variations visuelles :** ne montrer la section `Variations & Transform` (`Miroir H`, `Recadrage +4 %`, `Zoom lent`, `Look doux`) que si `selectedVideo` (car `TimelineEdit::SetClipVariation` est réservé aux clips vidéo), tout en gardant le bouton `Réinitialiser les transformations` visible et fonctionnel **aussi bien pour `selectedVideo` que pour `selectedImage`**.

### 2.5 Protection anti-race dans `StudioPreviewStage.svelte`
* Synchroniser `liveTransformDraft` avec `previewLive.draft` dans le callback `onDraftChange` :
  ```typescript
  function setLiveDraft(draft: LiveTransformDraft | null) {
    liveTransformDraft = draft;
    previewLive.draft = draft;
  }
  ```
* Dans `$effect` sur `studio.activeCompId` et au démontage (`onDestroy` ou cleanup `$effect`), remettre `previewLive.draft = null`.
* Ajouter un compteur `let transformCommitSeq = 0;` :
  * Au début de `handleCommitTransform(draft)`: `const seq = ++transformCommitSeq;`
  * Dans `finally`: `if (seq === transformCommitSeq) setLiveDraft(null);` (ne jamais écraser un nouveau drag démarré pendant que le commit précédent s'achevait).
  * **Important :** dans `handleCommitTransform`, conserver `liveTransformDraft` affiché pendant l'attente de `await studio.updateClipExtended(...)`, puis dès la fin du `await`, `replaceComposition` aura mis à jour les keyframes (désormais lues correctement en `snake_case`), donc `setLiveDraft(null)` n'entraînera **aucun saut visuel**.

---

## 3. Pilier 3 — Physique de redimensionnement naturelle & ergonomie des poignées

### 3.1 `resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts`
1. Ajouter `zIndex: number;` à `ClipCanvasBox`.
2. Remplacer `computeHandleResize(...)` par la version ancrée sur le coin/bord opposé (standard CapCut/Premiere/Figma), avec mode centré optionnel via `Alt` :
   ```typescript
   export function computeHandleResize(opts: {
     handle: Exclude<TransformHandleKind, 'rotate'>;
     dxComp: number;
     dyComp: number;
     startScaleX: number;
     startScaleY: number;
     startPosX: number;
     startPosY: number;
     baseWidth: number;
     baseHeight: number;
     rotationDeg: number;
     lockAspect: boolean;
     centered?: boolean;
   }): { scaleX: number; scaleY: number; posX: number; posY: number; shiftCompX: number; shiftCompY: number }
   ```
   **Spécification mathématique exacte :**
   * Projeter `(dxComp, dyComp)` dans le repère local du calque (`rad = (-rotationDeg * Math.PI) / 180`).
   * `sxSign = handle.includes('e') ? 1 : handle.includes('w') ? -1 : 0;`
   * `sySign = handle.includes('s') ? 1 : handle.includes('n') ? -1 : 0;`
   * `const mult = opts.centered ? 2 : 1;`
   * `let nextScaleX = sxSign !== 0 ? startScaleX + (mult * sxSign * localDx) / Math.max(1, baseWidth) : startScaleX;`
   * `let nextScaleY = sySign !== 0 ? startScaleY + (mult * sySign * localDy) / Math.max(1, baseHeight) : startScaleY;`
   * Si `lockAspect && sxSign !== 0 && sySign !== 0` :
     * `const ratio = startScaleY / Math.max(0.01, startScaleX);`
     * Harmoniser `nextScaleX` / `nextScaleY` sur l'axe le plus déplacé, puis clamper proprement dans `[0.08, 10.0]` tout en préservant le ratio si une borne est atteinte.
   * Sinon clamper séparément `nextScaleX` et `nextScaleY` dans `[0.08, 10.0]`.
   * Arrondir les échelles à 3 décimales (`Math.round(v * 1000) / 1000`).
   * Calculer le décalage du centre en repère local pour garder le coin/bord opposé immobile :
     * `const shiftLocalX = opts.centered ? 0 : (sxSign * (scaleX - startScaleX) * baseWidth) / 2;`
     * `const shiftLocalY = opts.centered ? 0 : (sySign * (scaleY - startScaleY) * baseHeight) / 2;`
   * Re-projeter en repère composition (`fwdRad = (rotationDeg * Math.PI) / 180`) :
     * `const shiftCompX = shiftLocalX * Math.cos(fwdRad) - shiftLocalY * Math.sin(fwdRad);`
     * `const shiftCompY = shiftLocalX * Math.sin(fwdRad) + shiftLocalY * Math.cos(fwdRad);`
   * Retourner `{ scaleX, scaleY, posX: Math.round(startPosX + shiftCompX), posY: Math.round(startPosY + shiftCompY), shiftCompX, shiftCompY }`.

### 3.2 `resources/ui-v2/src/components/studio/preview/PreviewTransformOverlay.svelte`
Dans `startHandleResize(e, box, handle)` :
* Déterminer `const usePercent = (box.kind === 'text' || box.kind === 'graphic') && !hasPositionKeyframes(comp, box.clipId);`
* Passer `startPosX: box.posX`, `startPosY: box.posY`, `lockAspect: isCorner && !me.shiftKey`, `centered: me.altKey` à `computeHandleResize(...)`.
* Construire `latestDraft` en **conservant toujours la position** :
  * Si `usePercent` :
    ```typescript
    const nextCenterX = box.centerX + res.shiftCompX;
    const nextCenterY = box.centerY + res.shiftCompY;
    const xPercent = Math.max(0, Math.min(100, (nextCenterX / Math.max(1, comp.width)) * 100));
    const yPercent = Math.max(0, Math.min(100, (nextCenterY / Math.max(1, comp.height)) * 100));
    latestDraft = { clipId: box.clipId, kind: box.kind, scaleX: res.scaleX, scaleY: res.scaleY, xPercent, yPercent };
    ```
  * Sinon :
    ```typescript
    latestDraft = { clipId: box.clipId, kind: box.kind, scaleX: res.scaleX, scaleY: res.scaleY, posX: res.posX, posY: res.posY };
    ```
* Mettre à jour le tooltip des poignées : `title="Glisser pour redimensionner (Maj : libre · Alt : depuis le centre)"`.
* Ajouter sur `.stage-transform-box` : `class:is-compact-box={selectedBox.width * stageScale < 56 || selectedBox.height * stageScale < 56}`.

### 3.3 `resources/ui-v2/src/styles/studio-preview-l2.css`
* Passer `.stage-handle` à `width: 10px; height: 10px;` et ajouter un pseudo-élément invisible de saisie élargie :
  ```css
  .stage-handle::after {
    content: '';
    position: absolute;
    inset: -6px;
  }
  ```
* Sur `.stage-transform-box.is-compact-box`, masquer les 4 poignées latérales intermédiaires pour éviter l'agglutination :
  ```css
  .stage-transform-box.is-compact-box .stage-handle.is-n,
  .stage-transform-box.is-compact-box .stage-handle.is-e,
  .stage-transform-box.is-compact-box .stage-handle.is-s,
  .stage-transform-box.is-compact-box .stage-handle.is-w {
    display: none;
  }
  ```

---

## 4. Pilier 4 — Cohérence d'empilement (`z-index`), hit-testing exact, ordre transform & rendu `TextTreatment`

### 4.1 Hit-testing aligné sur l'ordre réel des pistes (`previewStageModel.ts` & `PreviewTransformOverlay.svelte`)
* Dans `buildStageCanvasBoxes(...)` (`previewStageModel.ts`), ajouter le paramètre `trackZIndex: (trackId: string) => number` (passé depuis `StudioPreviewStage.svelte`).
* Renseigner `zIndex: trackZIndex(layer.trackId)` pour chaque calque visuel, et `zIndex: trackZIndex(trackId)` dans `addOverlayBox` pour les graphiques, textes et quiz.
* À la fin de `buildStageCanvasBoxes(...)`, trier les boîtes par ordre d'empilement croissant :
  ```typescript
  return boxes.sort((a, b) => a.zIndex - b.zIndex);
  ```
* Dans `PreviewTransformOverlay.svelte` :
  * Sur chaque `.stage-hit-box` : appliquer `z-index: {20 + box.zIndex};`.
  * Sur `.stage-transform-box` : appliquer `z-index: {Math.max(40, 26 + boxes.length)};`.
  * Sur `.stage-inline-text-editor` : garder `z-index: 60;` (ou dans CSS).
  * **Résultat vérifié :** si un clip texte est sur une piste située *sous* une piste image (donc visuellement masqué derrière la photo), un clic sur la photo sélectionne bien la photo et non le texte caché. Si le texte est au-dessus de la photo, il s'affiche devant et capte bien le clic.

### 4.2 Harmonisation ordre CSS `translate → rotate → scale` (`StudioPreviewStage.svelte`)
* Dans `layerTransformStyle(layer)` :
  Remplacer :
  `transform: translate(${px}px, ${py}px) scale(${sx * flipX * cropScale * slowZoom}, ${sy * cropScale * slowZoom}) rotate(${rot}deg);`
  Par :
  `transform: translate(${px}px, ${py}px) rotate(${rot}deg) scale(${sx * flipX * cropScale * slowZoom}, ${sy * cropScale * slowZoom});`
* Dans `overlayKeyframeStyle(clipId, startUs, trackId)` :
  Remplacer :
  `transform: translate(calc(-50% + ${px}px), calc(-50% + ${py}px)) scale(${sx}, ${sy}) rotate(${rot}deg);`
  Par :
  `transform: translate(calc(-50% + ${px}px), calc(-50% + ${py}px)) rotate(${rot}deg) scale(${sx}, ${sy});`

### 4.3 Rendu de `comp.text_audio.treatments` dans le lecteur (`previewHelpers.ts` & `StudioPreviewStage.svelte`)
* Dans `resources/ui-v2/src/components/studio/preview/previewHelpers.ts`, ajouter un helper pur exporté :
  ```typescript
  export function buildTextTreatmentCss(
    treatment: TextTreatmentEntry | null | undefined,
    scale: number,
  ): string
  ```
  Qui génère le CSS inline correspondant aux champs non-nuls de `treatment` :
  * `font_family` -> `font-family: "${treatment.font_family}", sans-serif;`
  * `font_weight` -> `font-weight: ${treatment.font_weight};`
  * `letter_spacing_px` -> `letter-spacing: ${(treatment.letter_spacing_px * scale).toFixed(2)}px;`
  * `line_height` -> `line-height: ${treatment.line_height};`
  * `max_width_percent` -> `max-width: ${treatment.max_width_percent}%;`
  * `wrap === false` -> `white-space: nowrap;` (sinon `white-space: pre-wrap;`)
  * `outline` -> `-webkit-text-stroke: ${Math.max(0.5, treatment.outline.width_px * scale).toFixed(2)}px ${treatment.outline.color_hex}; paint-order: stroke fill;`
  * `shadow` -> `text-shadow: ${(treatment.shadow.offset_x_px * scale).toFixed(1)}px ${(treatment.shadow.offset_y_px * scale).toFixed(1)}px ${(treatment.shadow.blur_px * scale).toFixed(1)}px ${treatment.shadow.color_hex};`
  * `background` -> `background: ${treatment.background.color_hex}; padding: ${Math.max(2, treatment.background.padding_y_px * scale).toFixed(1)}px ${Math.max(4, treatment.background.padding_x_px * scale).toFixed(1)}px; border-radius: ${Math.max(2, treatment.background.radius_px * scale).toFixed(1)}px;`
  * `frame` -> `outline: ${Math.max(1, treatment.frame.width_px * scale).toFixed(1)}px solid ${treatment.frame.color_hex}; outline-offset: ${Math.max(1, treatment.frame.padding_px * 0.25 * scale).toFixed(1)}px; border-radius: ${Math.max(2, treatment.frame.radius_px * scale).toFixed(1)}px;`
* Dans `StudioPreviewStage.svelte` :
  * Dériver une `Map<string, TextTreatmentEntry>` depuis `comp?.text_audio?.treatments`.
  * Appliquer `buildTextTreatmentCss(textTreatmentMap.get(tx.clip_id), stageScale)` sur chaque `.stage-text-overlay` (et ne supprimer `text-shadow` que si ni `treatment.shadow` ni absence de fond).

---

## 5. Vérifications obligatoires avant clôture

Exécuter toutes ces commandes dans l'ordre et consigner leurs résultats exacts (code retour, durée, compteurs) dans `LOT-L2-FIX-REPORT.md` :

1. **Vérification tailles fichiers UI v2 (< 45 Ko / 46 080 octets) :**
   Vérifier la taille en octets de tous les fichiers UI v2 créés ou modifiés, en particulier `studio.svelte.ts` et `StudioPreviewStage.svelte`.
2. **TypeScript / Svelte :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   *(Aucun nouveau diagnostic dans les fichiers touchés ; `dist/index.html` régénéré avec succès.)*
3. **Rust (check, clippy strict, tests ciblés) :**
   ```powershell
   cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops -- --nocapture
   ```
4. **Rédaction du rapport :**
   Créer `native/track-content-desktop/docs/player-evolution/LOT-L2-FIX-REPORT.md` contenant :
   * Liste des fichiers créés/modifiés avec leur taille exacte en octets.
   * Checklist des 4 piliers (`[x]`).
   * Résultats bruts des commandes (`pnpm check`, `pnpm build`, `cargo check`, `cargo clippy`, `cargo test`).
   * Tout écart ou point d'attention pour l'audit de l'Architecte Cloud.
