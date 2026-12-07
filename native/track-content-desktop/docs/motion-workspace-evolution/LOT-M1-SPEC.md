# Spécification d'implémentation — Lot M1 : Socle After Effects complet (Dope Sheet interactif, Graph Editor Bézier, Null Objects / Parenting & Shy)

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Faire passer l'atelier **Motion & Vector** (`Vues du Studio → Timeline`) au niveau d'animation **After Effects** tout en préservant 100 % la synchronisation temps réel avec toutes les autres vues du Studio :
> 1. Appliquer les 3 micro-finitions détectées lors de la validation M0 (`$state.snapshot` avant `structuredClone`, Solo audio dans `StudioPreviewStage`, héritage `transform_groups` sur overlays dans `previewStageModel.ts`).
> 2. Exposer côté Rust les 3 nouveaux RPC atomiques (`upsert_transform_group`, `delete_transform_group`, `batch_update_keyframes`) et débloquer l'édition de keyframes sur les `ClipTransformGroup` dans `studio_timeline_ops.rs`.
> 3. Transformer `MotionDopeSheetPanel.svelte` en véritable **Dope Sheet interactif** (drag horizontal de clés, sélection multiple + lasso, `Alt+glisser` étirement temporel proportionnel, Copier/Coller de clés, `F9` Easy Ease groupé, édition des Null Objects).
> 4. Transformer `MotionCurvePanel.svelte` en **Graph Editor Bézier interactif** (poignées P1/P2 draggables à la souris sur le SVG, sélecteur de segment, bascule mode **Courbe** / **Vitesse**).
> 5. Ajouter les **Groupes Parents (Null Objects)**, le sélecteur **Parent** (*Pick Whip*), le **Mode de fusion inline** et les pistes **Shy** dans `MotionRightInspector.svelte` et `TimelineTrackHeaders.svelte`.
> **Rapport obligatoire à générer en fin de tâche :** `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M1-REPORT.md`

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers UI v2
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionKeyframeHelpers.ts` *(fonctions pures < 12 Ko)*

### Fichiers Rust existants à modifier
1. `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs` *(3 nouveaux handlers RPC + fonctions pures `apply_*` + 5 nouveaux tests unitaires en mémoire)*
2. `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs` *(autoriser `group_id` d'un `TransformGroup` dans `handle_composition_update_clip_extended`)*
3. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router les 3 nouvelles méthodes RPC)*
4. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `motionKeyframeHelpers.ts` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(micro-fix Solo audio uniquement, rester ≤ 42 Ko)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewStageModel.ts` *(héritage `transform_groups` sur overlays & captures PNG)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionDopeSheetPanel.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCurvePanel.svelte`
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte`
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(masquage des pistes Shy quand `motionMode && motionWorkspace.hideShyTracks`, rester ≤ 43 Ko)*
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` *(bouton Shy en mode Motion)*
10. `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css` *(styles Dope Sheet drag/lasso, Graph Editor interactif, Null Objects, Shy, `.track-btn`)*

### Garde-fous stricts
* **0 fichier UI v2 > 45 Ko** (`46 080` octets) — ne PAS modifier `studio.svelte.ts`.
* **0 fichier `.rs` > 200 Ko** (`204 800` octets).
* **Toujours** utiliser `structuredClone($state.snapshot(...))` sur tout objet venant d'un store Svelte 5 `$state`.
* **Zéro erreur `pnpm check`**, **`pnpm build` vert (`dist/index.html` régénéré)**, **`cargo clippy -- -D warnings` = 0 warning**, **tous les tests au vert**.

---

## 1. Micro-finitions M0 obligatoires (en premier)

### 1.1 `MotionRightInspector.svelte` (CRITIQUE runtime Svelte 5)
* Remplacer **toutes** les occurrences de `structuredClone(selectedGraphic.box_style!.vector_rig!)` par :
  ```ts
  structuredClone($state.snapshot(selectedGraphic.box_style!.vector_rig!))
  ```
  *(Sans `$state.snapshot(...)`, `structuredClone` sur un Proxy Svelte 5 `$state` lève `DataCloneError` au runtime.)*

### 1.2 `StudioPreviewStage.svelte` (Solo audio)
* Modifier le `$derived` `audioSpecs` pour respecter `soloTrackIds` :
  ```ts
  const audioSpecs = $derived.by(() => {
    const specs = buildAudioPlaybackSpecs(comp, (p) => bridge.mediaUrl(p));
    if (!comp || soloTrackIds.size === 0) return specs;
    const allowedIds = new Set(
      comp.audio_clips.filter((c) => soloTrackIds.has(c.track_id)).map((c) => c.clip_id),
    );
    return specs.filter((s) => allowedIds.has(s.id));
  });
  ```

### 1.3 `previewStageModel.ts` (Héritage `transform_groups` sur overlays)
* Dans `buildStageCanvasBoxes` → `addOverlayBox(...)` : remplacer les 5 appels `evaluateProperty(clipId, ...)` par :
  ```ts
  const eff = evaluateEffectiveClipTransform(comp, clipId, localUs, playheadUs, evaluateProperty);
  const sx = resolveDraftNumber(liveTransformDraft, clipId, 'scaleX', eff.scaleX);
  const sy = resolveDraftNumber(liveTransformDraft, clipId, 'scaleY', eff.scaleY);
  const px = resolveDraftNumber(liveTransformDraft, clipId, 'posX', eff.posX);
  const py = resolveDraftNumber(liveTransformDraft, clipId, 'posY', eff.posY);
  const rot = resolveDraftNumber(liveTransformDraft, clipId, 'rotationDeg', eff.rotationDeg);
  ```
* Dans `captureStageFramePng` → `graphicLayers` et `textLayers` : remplacer de même les 6 appels `evaluateProperty(...)` par `const eff = evaluateEffectiveClipTransform(comp, clipId, localUs, playheadUs, evaluateProperty);` et utiliser `eff.posX`, `eff.posY`, `eff.scaleX`, `eff.scaleY`, `eff.rotationDeg`, `eff.opacity`.

---

## 2. Backend Rust : Null Objects (`TransformGroup`) & Édition atomique de keyframes

### 2.1 `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs`
Dans `handle_composition_update_clip_extended` :
* Remplacer :
  ```rust
  if !composition.clip_exists(clip_id) {
      return Err("Clip introuvable dans cette composition.".to_owned());
  }
  ```
  par :
  ```rust
  let is_transform_group = composition
      .transform_groups
      .iter()
      .any(|group| group.group_id == clip_id);
  if !composition.clip_exists(clip_id) && !is_transform_group {
      return Err("Clip ou groupe de transformation introuvable dans cette composition.".to_owned());
  }
  ```
* Dans la branche `removeKeyframe` : si `is_transform_group` est vrai, retirer directement dans `composition.keyframes.retain(|k| !(k.clip_id == clip_id && k.property == property && k.frame == frame))` (car `TimelineEdit::RemoveKeyframe` peut vérifier l'existence d'un clip). Conserver `TimelineEdit::RemoveKeyframe` pour les clips normaux.
* Vérifier que `parse_animation_property` est accessible (`pub(crate) fn parse_animation_property`) afin que `studio_motion_ops.rs` puisse la réutiliser sans duplication.

### 2.2 `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs`
Ajouter les 3 fonctions pures `pub(crate) fn apply_*` et leurs 3 handlers RPC `pub fn handle_*` (retournant directement `mutate_composition(...)` sans double enveloppe JSON) :

#### A. `studio.composition.upsert_transform_group`
* **Paramètres :** `{ projectId, compositionId, groupId?: string, name?: string, memberClipIds: string[] }`
* **Comportement (`apply_upsert_transform_group`) :**
  * Nettoie et déduplique `member_clip_ids` (en conservant l'ordre). Erreur si vide : `"Un groupe parent doit contenir au moins un calque visuel."`.
  * Vérifie que chaque membre est un clip visuel existant (`video`, `image`, `text`, `graphic`, `quiz`) et qu'aucune piste membre n'est verrouillée.
  * Génère `target_group_id` (`groupId` fourni s'il existe déjà, ou `format!("grp-{}", uuid::Uuid::new_v4().simple())`).
  * **Garantie d'unicité `Composition::validate()` :** retire tous les `member_clip_ids` de tous les *autres* `transform_groups` (`g.group_id != target_group_id`). Supprime ensuite tout autre groupe devenu vide **et** purge ses keyframes orphelines dans `comp.keyframes`.
  * Si `target_group_id` existe dans `comp.transform_groups` : met à jour son `name` (si fourni non vide) et `member_clip_ids`.
  * Sinon : pousse un nouveau `ClipTransformGroup { group_id, name: name.unwrap_or("Null Parent"), member_clip_ids }`.
  * Appelle `comp.validate()?`.
  * Le handler retourne `response` de `mutate_composition` avec `response["groupId"] = json!(target_group_id);`.

#### B. `studio.composition.delete_transform_group`
* **Paramètres :** `{ projectId, compositionId, groupId: string }`
* **Comportement (`apply_delete_transform_group`) :**
  * Vérifie que `group_id` existe dans `comp.transform_groups` (sinon erreur `"Groupe parent introuvable."`).
  * Retire le groupe de `comp.transform_groups`.
  * Purge toutes ses keyframes : `comp.keyframes.retain(|k| k.clip_id != group_id)`.
  * Appelle `comp.validate()?`.

#### C. `studio.composition.batch_update_keyframes`
* **Paramètres :**
  ```json
  {
    "projectId": "...",
    "compositionId": "...",
    "clipId": "clip-or-group-id",
    "remove": [{ "property": "PositionX", "frame": 10 }],
    "upsert": [{ "property": "PositionX", "frame": 25, "value": 120.0, "interpolation": "CubicBezier", "x1": 0.42, "y1": 0.0, "x2": 0.58, "y2": 1.0 }]
  }
  ```
* **Comportement (`apply_batch_update_keyframes`) :**
  * Vérifie que `clip_id` existe comme clip visuel OU comme `transform_group` (et si clip, que sa piste n'est pas verrouillée).
  * Calcule la borne `max_frame` du clip (ou du `transform_group` via `crate::editing_studio::animation::transform_group_time_span` → `max_keyframe_frame(comp, end_us - start_us)`).
  * **Étape 1 (remove) :** pour chaque entrée de `remove`, parse `property` via `parse_animation_property`, puis supprime la clé correspondante `(clip_id, property, frame)` dans `comp.keyframes`.
  * **Étape 2 (upsert) :** pour chaque entrée de `upsert`, parse `property`, borne `frame` dans `0..=max_frame`, parse `interpolation` (`Hold` / `Linear` / `CubicBezier` avec `x1, y1, x2, y2` clampés `x: 0..=1`, `y: -8..=8`), puis met à jour si `(clip_id, property, frame)` existe déjà ou pousse un nouveau `CompositionKeyframe`.
  * Appelle `comp.validate()?`.

### 2.3 Routage dans `src/ui_bridge/handlers/studio_dispatch.rs`
Ajouter dans le `match method` juste après `align_clips` :
```rust
"studio.composition.upsert_transform_group" => {
    studio_motion_ops::handle_composition_upsert_transform_group(pid, params)
}
"studio.composition.delete_transform_group" => {
    studio_motion_ops::handle_composition_delete_transform_group(pid, params)
}
"studio.composition.batch_update_keyframes" => {
    studio_motion_ops::handle_composition_batch_update_keyframes(pid, params)
}
```

### 2.4 Tests unitaires obligatoires dans `studio_motion_ops.rs` (en mémoire pure)
Ajouter 5 nouveaux tests unitaires (portant le total de `studio_motion_ops` à **10 tests**) :
1. `upsert_transform_group_creates_reassigns_and_prunes_empty_previous_group`
2. `delete_transform_group_removes_group_and_its_keyframes`
3. `batch_update_keyframes_moves_and_eases_multiple_keys_atomically`
4. `batch_update_keyframes_supports_transform_group_target`
5. `batch_update_keyframes_rejects_locked_track`

---

## 3. Helpers & Store Frontend (`motionKeyframeHelpers.ts` + `motionWorkspace.svelte.ts`)

### 3.1 Nouveau fichier `src/components/studio/motion-workspace/motionKeyframeHelpers.ts`
Fonctions TypeScript pures (aucune dépendance Svelte) :
1. `export const MOTION_ANIM_PROPERTIES`:
   ```ts
   export const MOTION_ANIM_PROPERTIES = [
     { id: 'PositionX', label: 'Position X', unit: 'px' },
     { id: 'PositionY', label: 'Position Y', unit: 'px' },
     { id: 'ScaleX', label: 'Échelle X', unit: '×' },
     { id: 'ScaleY', label: 'Échelle Y', unit: '×' },
     { id: 'RotationDegrees', label: 'Rotation', unit: '°' },
     { id: 'Opacity', label: 'Opacité', unit: '%' },
   ] as const;
   ```
2. `keyframeSelectionKey(clipId: string, property: string, frame: number): string` (normalise `property` via `normalizeAnimationProperty`).
3. `computeShiftedFrames(entries: Array<{ key: string; frame: number }>, deltaFrames: number, maxFrame: number): Map<string, number>` — décale un lot de clés sans sortir de `0..=maxFrame`.
4. `computeStretchedFrames(entries: Array<{ key: string; frame: number }>, draggedKey: string, nextDraggedFrame: number, maxFrame: number): Map<string, number>` — pour **`Alt+glisser`** (étirement temporel proportionnel) : choisit l'ancre opposée (`minFrame` si on tire la clé droite, `maxFrame` si on tire la clé gauche) et répartit proportionnellement toutes les clés intermédiaires, bornées dans `0..=maxFrame`.
5. `sampleCubicBezierSpeed(x1: number, y1: number, x2: number, y2: number, samples = 48): Array<{ x: number; speed: number }>` — calcule la courbe de vitesse `dy/dt / dx/dt` normalisée sur `0..1` pour le mode **Vitesse (Speed Graph)** du Graph Editor.
6. `clampBezierHandle(x: number, y: number, snapGrid: boolean): { x: number; y: number }` — borne `x` dans `[0, 1]` et `y` dans `[-0.5, 1.5]` (pas de `0.05` si `snapGrid` / `Maj` maintenu).

### 3.2 Extensions dans `src/lib/motionWorkspace.svelte.ts`
Ajouter à `MotionWorkspaceStore` :
* `selectedKeyframeKeys = $state<string[]>([]);` (réinitialisé dans `syncCompositionContext`)
* `copiedKeyframes = $state<Array<{ property: string; relativeFrame: number; value: number; interpolation: 'Hold' | 'Linear' | 'CubicBezier'; x1: number; y1: number; x2: number; y2: number }>>([]);`
* `shyTrackIds = $state<string[]>([]);` + `hideShyTracks = $state<boolean>(false);` (réinitialisés dans `syncCompositionContext`)
* `selectedGroupId = $state<string | null>(null);` (réinitialisé dans `syncCompositionContext` ; si `studio.selectedClipId` change vers un clip non nul, laisser l'utilisateur choisir entre clip actif et groupe, ou repasser `selectedGroupId = null` quand on sélectionne explicitement un autre clip).
* `graphMode = $state<'curve' | 'speed'>('curve');`
* Méthodes :
  * `toggleShyTrack(trackId: string)` / `isTrackShy(trackId: string)`
  * `selectKeyframe(key: string, additive: boolean)` / `setSelectedKeyframes(keys: string[])` / `clearKeyframeSelection()`
  * `upsertTransformGroup(opts: { groupId?: string; name: string; memberClipIds: string[] }): Promise<string | null>` → appelle `studio.mutate('studio.composition.upsert_transform_group', opts)`
  * `deleteTransformGroup(groupId: string): Promise<void>` → appelle `studio.mutate('studio.composition.delete_transform_group', { groupId })` et efface `selectedGroupId` s'il correspond
  * `setClipParentGroup(clipId: string, targetGroupId: string | null): Promise<void>` :
    * Si `targetGroupId` est fourni : ajoute `clipId` aux `member_clip_ids` de ce groupe via `upsertTransformGroup`.
    * Si `null` : retire `clipId` de son groupe actuel (et appelle `deleteTransformGroup` s'il était le dernier membre, sinon `upsertTransformGroup` avec les membres restants).
  * `batchUpdateKeyframes(clipId: string, remove: Array<{ property: string; frame: number }>, upsert: Array<{ property: string; frame: number; value: number; interpolation: 'Hold' | 'Linear' | 'CubicBezier'; x1?: number; y1?: number; x2?: number; y2?: number }>): Promise<void>` → appelle `studio.mutate('studio.composition.batch_update_keyframes', { clipId, remove, upsert })`.
  * `copySelectedKeyframes(targetId: string)` et `pasteKeyframesAtFrame(targetId: string, anchorFrame: number)` (via `batchUpdateKeyframes`).
  * `deleteSelectedKeyframes(targetId: string)` (via `batchUpdateKeyframes`).
  * `applyEasyEaseToSelection(targetId: string)` : si `selectedKeyframeKeys.length > 0`, passe toutes les clés sélectionnées de `targetId` en `CubicBezier (0.42, 0.0, 0.58, 1.0)` en **1 seul RPC atomique** `batchUpdateKeyframes` ; sinon retombe sur `applyEasingPresetAtPlayhead(targetId, this.selectedAnimProp, 'ease')`.

---

## 4. Dope Sheet Interactif (`MotionDopeSheetPanel.svelte`)

1. **Cible animée unifiée (`targetId`) :**
   * Affiche soit `motionWorkspace.selectedGroupId` (un **Null Object / Groupe parent** avec badge `NULL`), soit `studio.selectedClipId`.
   * Dans la barre d'outils du Dope Sheet, si `comp.transform_groups?.length > 0`, afficher un `<select>` rapide permettant de basculer entre le clip sélectionné et n'importe quel Null Object.
   * Pour un Null Object, calculer son intervalle `[startUs, durationUs]` comme `[min(member.start_us), max(member.start_us + member.duration_us) - min]` (miroir exact de `transform_group_time_span` dans `animation.rs`).
2. **Drag horizontal direct + `Alt+glisser` (Étirement proportionnel) :**
   * Sur `onpointerdown` d'un losange `.motion-ds-key` :
     * Sélectionner la clé (`Ctrl`/`Maj` = additif).
     * Démarrer un drag pointeur local (`dragState`) qui calcule `deltaFrames` en live (sur `window` `pointermove`) à partir de la largeur réelle de `.motion-ds-lane`.
     * Si `e.altKey` et ≥ 2 clés sélectionnées : calculer les nouvelles frames via `computeStretchedFrames(...)` et afficher un badge flottant `Étirement` ; sinon utiliser `computeShiftedFrames(...)` et afficher `Δ +N img`.
     * Sur `pointerup` : si déplacé (`moved && delta !== 0`), envoyer **1 seul appel atomique** `motionWorkspace.batchUpdateKeyframes(targetId, removeList, upsertList)` et mettre à jour `selectedKeyframeKeys` vers les nouvelles frames !
     * Sur simple clic (non déplacé) : déplacer la tête de lecture (`studio.seek(...)`) sur la frame de la clé.
3. **Lasso de sélection multiple :**
   * Cliquer-glisser dans la zone vide de `.motion-ds-rows` trace un rectangle `.motion-ds-lasso` et sélectionne tous les losanges `.motion-ds-key[data-kf-key]` intersectés.
4. **Actions barre d'outils Dope Sheet :**
   * `Animées (U)` · `Easy Ease (F9)` · `Copier` · `Coller` · `Suppr.` (désactivés intelligemment si aucune clé sélectionnée / presse-papiers vide).
   * Raccourci `Delete`/`Backspace` dans le Dope Sheet (hors inputs) supprime les clés sélectionnées.

---

## 5. Graph Editor Bézier Interactif (`MotionCurvePanel.svelte`)

1. **Cible & Sélecteur de segment :**
   * Supporte le même `targetId` (clip ou Null Object) + sélecteur de propriété (`PositionX`..`Opacity`).
   * Si la propriété a ≥ 2 clés triées par `frame`, afficher un `<select>` de segment (`F0 → F24`, `F24 → F60`, etc.) permettant d'éditer l'interpolation sortante de n'importe quelle clé (pas seulement la première).
2. **Bascule 2 modes :**
   * Boutons segmentés **`Courbe (Valeur)`** | **`Vitesse (Speed)`** pilotant `motionWorkspace.graphMode`.
   * En mode **`Courbe (Valeur)`** : graphe SVG plein cadre (`viewBox="0 0 260 190"`, grille 4×4 + zone overshoot `-0.5..1.5`) avec courbe Bézier cubique et **2 poignées circulaires P1 et P2 draggables à la souris (`onpointerdown` → live preview 60fps → commit `studio.updateClipExtended` au `pointerup`)** ; maintenir `Maj` aimante sur la grille `0.05`.
   * En mode **`Vitesse (Speed)`** : affiche la courbe de vitesse générée par `sampleCubicBezierSpeed(x1, y1, x2, y2)` (aire remplie cyan translucide + ligne de crête + pic de vitesse affiché en `×`), tout en gardant les presets 1-clic et les 4 champs `x1/y1/x2/y2` actifs pour sculpter le profil d'accélération en direct.

---

## 6. Null Objects / Parenting, Shy & Fusion inline (`MotionRightInspector.svelte` + `TimelineTrackHeaders.svelte` + `StudioTimelineStrip.svelte`)

1. **`MotionRightInspector.svelte` :**
   * Corriger les `structuredClone($state.snapshot(...))` (Section 1.1).
   * Dans l'onglet **`Pile Calques (Z)`** :
     * **En-tête compact :** bouton **`+ Null`** (crée un `ClipTransformGroup` avec les clips visuels sélectionnés — ou le clip actif — via `motionWorkspace.upsertTransformGroup`) et bascule **`Shy`** (`motionWorkspace.hideShyTracks`, affichant le nombre de pistes Shy masquées).
     * **Section `Groupes Parents (Null)`** (si `(comp.transform_groups?.length ?? 0) > 0`) : carte par groupe affichant nom, nombre de calques liés, bouton **`Animer`** (active `motionWorkspace.selectedGroupId = group.group_id` et bascule la zone basse sur `dopesheet`), et bouton **`×`** (`deleteTransformGroup`).
     * **Sur chaque piste de la Pile (Z)** :
       * Bouton **Shy** discret (`H` ou icône compacte) pilotant `motionWorkspace.toggleShyTrack(track.track_id)`.
       * Pour le clip actif de la piste (s'il est visuel) : mini sélecteur **Parent** (`Aucun` ou liste des `comp.transform_groups`, appelant `motionWorkspace.setClipParentGroup(clipId, value || null)`) et mini sélecteur **Fusion** (`Normal`, `Add`, `Multiply`, `Screen`, `Darken`, `Lighten`, appelant `studio.mutate('studio.composition.update_clip', { clipId, blendMode })`).
2. **`TimelineTrackHeaders.svelte` & `StudioTimelineStrip.svelte` :**
   * Dans `TimelineTrackHeaders.svelte` : quand `showSoloControls` est vrai, ajouter un petit bouton **Shy** (`.tl-shy-btn`, libellé `H`, `use:tooltip={'Marquer la piste comme Shy (secondaire)'}`) à côté de `S`.
   * Dans `StudioTimelineStrip.svelte` : calculer `effectiveHiddenTrackIds` qui combine `hiddenTrackIds` (gabarits repliés) avec `motionWorkspace.shyTrackIds` lorsque `motionMode && motionWorkspace.hideShyTracks`, et passer `effectiveHiddenTrackIds` à `<TimelineTrackHeaders>` et `<TimelineTracksArea>`.
3. **`StudioMotionWorkspace.svelte` :**
   * Sur `F9`, appeler `motionWorkspace.applyEasyEaseToSelection(activeTargetId)` (qui traite toute la multi-sélection du Dope Sheet en 1 RPC).
   * Dans `.motion-bottom-modebar`, ajouter à droite un petit indicateur de la cible active (`Cible : [Nom clip]` ou `Cible : NULL · [Nom groupe]`) et, si `motionWorkspace.shyTrackIds.length > 0`, un bouton rapide `Masquer Shy` / `Afficher Shy`.

---

## 7. Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et consigner les résultats exacts (codes retour, compteurs de tests, tailles des fichiers) dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M1-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 10 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** (notamment `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `studio.svelte.ts`) et **0 fichier `.rs` > 204 800 octets**.
