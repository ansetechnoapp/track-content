# Audit Architecte & Correctifs Chirurgicaux — Lot M1

- **Date :** 2026-12-07
- **Verdict d'audit :** **CORRECTIONS CHIRURGICALES REQUISES (5 anomalies détectées à la relecture ligne par ligne)**
- **Destinataire :** Agent d'implémentation local.

L'implémentation du Lot M1 est globalement très propre (`pnpm check` = 0 erreur, `pnpm build` OK, `cargo clippy -- -D warnings` = 0 warning, `studio_motion_ops` 10/10, `parity_contract_tests` 3/3, budget < 45 Ko UI v2 et < 200 Ko Rust respecté). Toutefois, l'audit ligne par ligne a mis en évidence **5 bugs concrets** (dont **1 bug critique de sérialisation Rust `CompositionBlendMode`** et **2 bugs fonctionnels Graph Editor / Shy**) à corriger avant validation définitive et passage au Lot M2.

Appliquer **strictement dans l'ordre** les 5 correctifs ci-dessous, puis exécuter séquentiellement les validations de la Section 6 et ajouter `## 3. Revalidation post-audit M1` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M1-REPORT.md`.

---

## Correctif 1 (CRITIQUE — Sérialisation `CompositionBlendMode`) : `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte`

### Problème constaté
`const BLEND_MODES = ['Normal', 'Add', 'Multiply', 'Screen', 'Darken', 'Lighten'] as const;` envoie des valeurs PascalCase anglaises en dur alors que `CompositionBlendMode` en Rust utilise la sérialisation officielle exposée par `studio.data?.blendModes` (`Array<{ mode: string; label: string }>`). Changer le mode de fusion dans l'onglet *Pile Calques (Z)* risque donc de rejeter la requête RPC (`Mode de fusion invalide`) et de ne pas afficher la valeur courante de `comp.clip_blend_modes[activeVisId]`.

### Correction exacte
1. Supprimer la constante codée en dur `BLEND_MODES`.
2. Ajouter :
   ```ts
   const blendModes = $derived(
     studio.data?.blendModes?.length
       ? studio.data.blendModes
       : [{ mode: 'normal', label: 'Normal' }],
   );
   ```
3. Sur le `<select>` de fusion dans la boucle `comp.tracks` :
   ```svelte
   <select
     class="motion-curve-prop-select"
     value={comp.clip_blend_modes?.[activeVisId] ?? blendModes[0]?.mode ?? 'normal'}
     onchange={(e) =>
       void studio.mutate('studio.composition.update_clip', {
         clipId: activeVisId,
         blendMode: (e.currentTarget as HTMLSelectElement).value,
       })}
   >
     {#each blendModes as bm (bm.mode)}
       <option value={bm.mode}>{bm.label}</option>
     {/each}
   </select>
   ```

---

## Correctif 2 (FONCTIONNEL — Graph Editor : segment actif, Null Object, pic vitesse `×`, poignées Overshoot) : `motionKeyframeHelpers.ts` + `MotionCurvePanel.svelte` + `motionWorkspace.svelte.ts` + `studio-motion-workspace.css`

### Problèmes constatés
1. Dans `MotionCurvePanel.svelte`, les boutons de presets appellent `applyEasingPresetAtPlayhead(...)` au lieu d'appliquer le preset sur `activeKey` (le segment choisi dans le menu déroulant `F0 → F24`).
2. Dans `motionWorkspace.svelte.ts`, `applyEasingPresetAtPlayhead` ne résout pas le `start_us` d'un **Null Object (`transform_group`)** et calcule `localUs` depuis `0` au lieu de `min(member.start_us)`.
3. En mode `Vitesse (Speed)`, le pic de vitesse (`×`) demandé en Section 5 de `LOT-M1-SPEC.md` n'est pas affiché.
4. Dans `MotionCurvePanel.svelte`, le repère `viewBox="0 0 260 190"` avec `toSvgY(y) = 145 - y * 100` place `y = 1.5` à `-5` et `y = -0.5` à `195` : les poignées en *Overshoot* sortent du cadre SVG.

### Correction exacte
1. **Dans `motionKeyframeHelpers.ts` :**
   Ajouter un helper `sampleCubicBezierSpeedProfile(x1, y1, x2, y2, samples = 48): { points: Array<{ x: number; speed: number }>; peakMultiplier: number }` (en conservant `sampleCubicBezierSpeed` qui délègue à `.points` pour compatibilité) où `peakMultiplier` est `maxSpeed` (vitesse maximale relative par rapport à une pente linéaire `1.0`).
2. **Dans `motionWorkspace.svelte.ts` :**
   * Ajouter un helper interne `resolveTargetStartUs(comp, targetId): number` qui retourne le `start_us` du clip ou, si `targetId` est un `transform_group`, le `Math.min(...memberStarts)` de ses membres visuels.
   * L'utiliser dans `applyEasingPresetAtPlayhead(clipId, property, preset, explicitFrame?: number)` et, si `explicitFrame !== undefined`, cibler directement `sorted.find((k) => k.frame === explicitFrame)` (sinon logique existante autour de `currentFrame`).
3. **Dans `MotionCurvePanel.svelte` :**
   * Passer `activeKey?.frame` en 4e argument lors du clic sur un bouton preset :
     `onclick={() => targetId && motionWorkspace.applyEasingPresetAtPlayhead(targetId, prop, p.id, activeKey?.frame)}`.
   * Réinitialiser `selectedSegmentFrame = null` via un `$effect` quand `targetId` ou `prop` change.
   * Mettre à jour le SVG : `viewBox="0 0 260 200"`, rectangle de référence `x="30" y="60" width="200" height="90"`, lignes de grille sur `y="60"..y="150"`, `toSvgY(y) = 150 - y * 90`, et dans `startHandleDrag` :
     `const svgY = ((ev.clientY - rect.top) / Math.max(1, rect.height)) * 200;` et `const normY = (150 - svgY) / 90;`.
   * En mode `Vitesse (Speed)`, utiliser `sampleCubicBezierSpeedProfile(...)` et afficher un discret badge/texte SVG ou coordonnée `Pic : {speedProfile.peakMultiplier.toFixed(2)}×`.
4. **Dans `studio-motion-workspace.css` :**
   Passer `.motion-curve-svg` à `width: 260px; height: 190px; flex: 0 0 auto;`.

---

## Correctif 3 (FONCTIONNEL — Shy cohérent) : `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`

### Problème constaté
`hiddenTrackIds` ne contient pas les pistes Shy (qui ne sont fusionnées qu'inline sur `<TimelineTrackHeaders>` et `<TimelineTracksArea>`). `visibleTrackCount`, `firstVisibleTrackId` et `<TimelineWorkAreaBar>` comptent donc toujours les pistes Shy masquées.

### Correction exacte
*(Rester strictement ≤ 43 Ko.)*
Remplacer `const hiddenTrackIds = $derived(studio.foldedTemplateHiddenTrackIds());` par :
```ts
const hiddenTrackIds = $derived.by(() => {
  const base = studio.foldedTemplateHiddenTrackIds();
  if (!motionMode || !motionWorkspace.hideShyTracks || motionWorkspace.shyTrackIds.length === 0) {
    return base;
  }
  const merged = new Set(base);
  for (const id of motionWorkspace.shyTrackIds) merged.add(id);
  return merged;
});
```
et repasser simplement `{hiddenTrackIds}` à `<TimelineTrackHeaders>` et `<TimelineTracksArea>` (suppression des 2 `new Set([...])` inline).

---

## Correctif 4 (ERGONOMIE — Lasso scrollé + Solo `canvasBoxes`) : `MotionDopeSheetPanel.svelte` & `StudioPreviewStage.svelte`

1. **`MotionDopeSheetPanel.svelte` :**
   Dans `startLasso`, calculer `const top = Math.min(startY, ev.clientY) - rect.top + rowsEl.scrollTop;` pour que le cadre visuel du lasso reste parfaitement aligné avec le pointeur même si la liste des propriétés est scrollée.
2. **`StudioPreviewStage.svelte`** *(rester strictement ≤ 42 Ko)* :
   Dans le `$derived` `activeGraphics`, ajouter `if (soloTrackIds.size > 0 && !soloTrackIds.has(g.track_id)) return false;` et retirer le `{#if !soloTrackIds.size || soloTrackIds.has(g.track_id)}` redondant dans le template, afin que `canvasBoxes` et le mode Fil de fer excluent bien les graphiques hors Solo.

---

## Correctif 5 (ROBUSTESSE Rust) : `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs`

Dans `apply_batch_update_keyframes` :
1. Si `is_group` est vrai, vérifier qu'aucune piste d'un membre du groupe n'est verrouillée (sinon retourner `Err("Au moins une piste membre du groupe est verrouillée.".to_owned())`).
2. Dans le `match interp_str`, accepter aussi les alias snake_case (`"Hold" | "hold"`, `"CubicBezier" | "cubic_bezier"`) comme dans `studio_timeline_ops.rs`.

---

## Section 6 — Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et ajouter `## 3. Revalidation post-audit M1` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M1-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 10 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles : **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
