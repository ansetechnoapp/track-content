# Audit Architecte & Correctifs Chirurgicaux — Lot M3

- **Date :** 2026-12-07
- **Verdict d'audit :** **CORRECTIONS CHIRURGICALES REQUISES (4 défauts concrets détectés à la relecture ligne par ligne)**
- **Destinataire :** Agent d'implémentation local.

L'implémentation du Lot M3 compile proprement (`pnpm check` = 0 erreur, `pnpm build` OK, `cargo clippy -- -D warnings` = 0 warning, `studio_motion_ops` 15/15, `parity_contract_tests` 3/3, 0 fichier hors budget < 45 Ko / < 200 Ko), mais l'audit ligne par ligne a révélé **4 défauts concrets** (dont **2 bugs critiques** : destruction de l'interpolation/des poignées Bézier + déclenchement de lecture vidéo sur clic Motion Path, et création accidentelle de masque en cliquant dans le `<select>` de forme de la barre flottante).

Appliquer **strictement dans l'ordre** les 4 correctifs ci-dessous, puis exécuter séquentiellement les validations de la Section 5 et ajouter `## 4. Revalidation post-audit M3` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M3-REPORT.md`.

---

## Correctif 1 (CRITIQUE — Motion Path : FPS réel, Null `startUs`, préservation Bézier/Linéaire & blocage Play/Pause) : `motionPathHelpers.ts` + `MotionPathOverlay.svelte`

### Problèmes constatés
1. **`motionPathHelpers.ts` :**
   - `const fps = Math.max(1, comp.fps || 30);` : `Composition` ne possède pas de champ `fps`, mais `fps_num` et `fps_den` (`comp.fps` vaut toujours `undefined`, forçant 30 fps sur les compositions 24/25/60 fps et faussant le seek et la frame active).
   - `resolveBaseCenter` retourne `startUs: 0` pour un `transform_group` (Null Object) au lieu de `min(member.start_us)`, décalant toute la trajectoire des Nulls.
2. **`MotionPathOverlay.svelte` :**
   - `findInterpolation` teste `raw === 'Hold' || raw === 'Linear' || raw === 'CubicBezier'`. Or le format persisté de `kf.interpolation` est structuré (`snake_case` ou objet Bézier) : le test échoue systématiquement, **écrasant toute clé `Linear` ou `Hold` en `CubicBezier` et détruisant les poignées `x1, y1, x2, y2` existantes** à chaque drag sur l'image ! (`normalizeKeyframeInterpolation` était importé mais inutilisé.)
   - `<rect class="motion-path-key">` n'intercepte ni `onclick` ni `ondblclick` : **cliquer sur un point de trajectoire remonte jusqu'à `.stage-frame` et lance/met en pause la lecture vidéo** (et un double-clic ouvre l'Aperçu agrandi).
   - `import type { Composition }` est inutilisé.

### Correction exacte
1. **Dans `motionPathHelpers.ts` :**
   - Calculer le FPS exact depuis `fps_num` / `fps_den` :
     ```ts
     const fps = comp.fps_num > 0 && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30;
     ```
   - Dans `resolveBaseCenter`, avant le `return` final, vérifier les `transform_groups` :
     ```ts
     const grp = (comp.transform_groups ?? []).find((g) => g.group_id === clipId);
     if (grp) {
       let minStart = Infinity;
       for (const mid of grp.member_clip_ids) {
         const m =
           comp.video_clips.find((c) => c.clip_id === mid) ??
           comp.image_clips.find((c) => c.clip_id === mid) ??
           comp.text_clips.find((c) => c.clip_id === mid) ??
           comp.graphic_clips.find((c) => c.clip_id === mid) ??
           comp.quiz_clips.find((c) => c.clip_id === mid);
         if (m) minStart = Math.min(minStart, m.start_us);
       }
       return { x: cw * 0.5, y: ch * 0.5, startUs: minStart < Infinity ? minStart : 0 };
     }
     ```
2. **Dans `MotionPathOverlay.svelte` :**
   - Supprimer l'import inutilisé `import type { Composition } from '../../../lib/types';`.
   - Remplacer `findInterpolation` par :
     ```ts
     function resolveExistingInterpolation(prop: 'position_x' | 'position_y', frame: number) {
       const kf = (comp.keyframes ?? []).find(
         (k) => k.clip_id === clipId && k.frame === frame && normalizeAnimationProperty(k.property) === prop,
       );
       if (!kf) return { interpolation: 'Linear' as const };
       const norm = normalizeKeyframeInterpolation(kf.interpolation as Parameters<typeof normalizeKeyframeInterpolation>[0]);
       return norm.kind === 'CubicBezier'
         ? { interpolation: 'CubicBezier' as const, x1: norm.x1, y1: norm.y1, x2: norm.x2, y2: norm.y2 }
         : { interpolation: norm.kind };
     }
     ```
     et utiliser `...resolveExistingInterpolation('position_x', kp.frame)` et `...resolveExistingInterpolation('position_y', kp.frame)` dans `motionWorkspace.batchUpdateKeyframes(...)`.
   - Sur `<rect ... class="motion-path-key">`, ajouter `onclick={(e) => e.stopPropagation()}` et `ondblclick={(e) => e.stopPropagation()}` (avec `<!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->` juste au-dessus).

---

## Correctif 2 (CRITIQUE — Masque interactif : clic barre flottante, bords de resize & anti-RPC parasite) : `MotionMaskOverlay.svelte` + `motionMaskHelpers.ts`

### Problèmes constatés
1. **`MotionMaskOverlay.svelte` :**
   - Quand un clip sélectionné n'a pas encore de masque, `handleOverlayPointerDown` ne vérifie pas si le clic provient de `.motion-pen-bar`. Conséquence : **cliquer sur le `<select>` de forme (`Rectangle / Arrondi / Ellipse`) en bas du canevas crée immédiatement un masque 60 % × 60 % en bas de l'image** !
   - `startMoveMask`, `startResizeMask` et `startCornerRadiusDrag` appellent `commitMask(latest)` même si la souris n'a pas bougé (RPC + entrée Undo inutiles au simple clic).
   - `liveMaskOverride` n'est pas nettoyé dans `onDestroy` si l'overlay est démonté pendant un drag.
   - `<!-- svelte-ignore a11y_no_static_element_interactions -->` sur `.motion-mask-overlay` omet `a11y_click_events_have_key_events` (warning `svelte-check`).
2. **`motionMaskHelpers.ts` :**
   - Dans `resizeMaskByHandle`, tirer un bord `w` ou `n` au-delà du bord opposé pousse le bord opposé (`right = clamp(right, left + 4, 100)`) au lieu de bloquer le bord tiré à `origRight - 4` / `origBottom - 4`.

### Correction exacte
1. **Dans `MotionMaskOverlay.svelte` :**
   - Importer `onDestroy` de `'svelte'` et ajouter :
     ```ts
     onDestroy(() => {
       if (clipId && motionWorkspace.liveMaskOverride?.clipId === clipId) {
         motionWorkspace.liveMaskOverride = null;
       }
     });
     ```
   - Au tout début de `handleOverlayPointerDown` :
     ```ts
     if ((e.target as HTMLElement | null)?.closest('.motion-pen-bar')) return;
     ```
   - Dans `startMoveMask`, `startResizeMask` et `startCornerRadiusDrag` :
     - Suivre `let moved = false;` (passé à `true` dès que le pointeur bouge dans `onMove`) ; dans `onUp`, n'appeler `commitMask(latest)` que si `moved` est vrai (sinon remettre simplement `motionWorkspace.liveMaskOverride = null;`).
     - Dans `startCornerRadiusDrag`, remplacer `Math.max(pt.x - startPt.x, pt.y - startPt.y)` par `((pt.x - startPt.x) + (pt.y - startPt.y)) * 0.5`.
   - Afficher une pilule `.motion-drag-dims` lorsque `motionWorkspace.liveMaskOverride?.clipId === clipId` (`{Math.round(activeMask.width_percent)}% × {Math.round(activeMask.height_percent)}% · R {Math.round(activeMask.corner_radius_px ?? 0)}px`).
   - Remplacer `<!-- svelte-ignore a11y_no_static_element_interactions -->` par `<!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->`.
2. **Dans `motionMaskHelpers.ts` :**
   - Dans `resizeMaskByHandle`, sauvegarder `origLeft`, `origRight`, `origTop`, `origBottom`, puis après le bloc `shiftKey`, borner chaque côté modifié contre son bord opposé fixe :
     ```ts
     if (handle.includes('w')) left = clamp(left, 0, Math.min(96, origRight - 4));
     if (handle.includes('e')) right = clamp(right, Math.max(4, origLeft + 4), 100);
     if (handle.includes('n')) top = clamp(top, 0, Math.min(96, origBottom - 4));
     if (handle.includes('s')) bottom = clamp(bottom, Math.max(4, origTop + 4), 100);
     ```

---

## Correctif 3 (FONCTIONNEL — Intégrité d'Isolation & Synchronisation sélection) : `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts`

1. Dans `enterTemplateIsolation` : remplacer `studio.selectedClipId = inst.master_clip_id;` par `studio.selectClip(inst.master_clip_id);` pour synchroniser `selectedClipId` et `selectedClipIds`.
2. Dans `deleteTransformGroup(groupId)` : sortir de l'isolation si le groupe supprimé est le groupe isolé :
   ```ts
   if (this.isolationContext?.kind === 'group' && this.isolationContext.id === groupId) {
     this.isolationContext = null;
   }
   ```

---

## Correctif 4 (NETTOYAGE — Garde `isContentEditable` sur `Escape`) : `StudioMotionWorkspace.svelte`

Dans `handleKeyDown`, supprimer le bloc `const t = ...` dupliqué en tête et placer le `if (e.key === 'Escape' && motionWorkspace.isolationContext && motionWorkspace.activeTool !== 'pen')` **immédiatement après** la garde unifiée `target` (`INPUT`, `TEXTAREA`, `SELECT`, `target.isContentEditable`).

---

## Section 5 — Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et ajouter `## 4. Revalidation post-audit M3` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M3-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 15 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
