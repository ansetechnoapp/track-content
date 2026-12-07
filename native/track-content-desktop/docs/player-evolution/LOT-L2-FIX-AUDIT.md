# Audit Architecte — Lot L2-FIX (Stabilisation Canevas Interactif, Keyframes & Mutations)

- **Date :** 2026-12-07
- **Implémentation locale auditée :** 13 fichiers (`LOT-L2-FIX-REPORT.md` — `pnpm check` 0 erreur, `pnpm build` OK, `cargo check` / `cargo clippy -- -D warnings` OK, `cargo test studio_timeline_ops` 15/15 OK).
- **Verdict :** Les 4 piliers principaux sont correctement implémentés. L'audit ligne par ligne a toutefois relevé **6 défauts résiduels** (une course sur drag rapide, un double RPC/double Undo sur texte/graphique, une collision `z-index` en multi-pistes, une marge de modularité critique de 78 octets sur `studio.svelte.ts`, la restauration de durée sur `resetTransformations`, et des finitions `TextTreatment` / `CubicBezier` / clamp).

---

## Correctifs chirurgicaux à appliquer dans l'ordre

### Fix 1 — Course sur `liveTransformDraft` lors de deux gestes rapides (`StudioPreviewStage.svelte`)
**Problème :** `transformCommitSeq` n'était incrémenté qu'au début de `handleCommitTransform` (`pointerup`), pas sur `onDraftChange` (`pointermove`). Si un 2e drag commence avant la fin du commit précédent, le `finally` du 1er commit efface le brouillon du 2e drag en cours.

**Modification dans `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` :**
1. Remplacer `let transformCommitSeq = 0;` par `let draftEpoch = 0;`.
2. Remplacer `setLiveDraft` par :
```typescript
function setLiveDraft(draft: LiveTransformDraft | null, bumpEpoch = false) {
  if (bumpEpoch) draftEpoch += 1;
  liveTransformDraft = draft;
  previewLive.draft = draft;
}
```
3. Dans `$effect` sur `studio.activeCompId`, remplacer `setLiveDraft(null);` par `setLiveDraft(null, true);`.
4. Sur `<PreviewTransformOverlay ... />`, passer `onDraftChange={(d) => setLiveDraft(d, true)}`.
5. Dans `handleCommitTransform(draft)` (combiné avec le Fix 2 ci-dessous), capturer `const commitEpoch = draftEpoch;` au début, et dans `finally`:
```typescript
if (commitEpoch === draftEpoch) setLiveDraft(null, false);
```

---

### Fix 2 — Commit atomique unique (1 RPC + 1 Undo) pour Texte & Graphique (`studio_timeline_ops.rs` + `StudioPreviewStage.svelte`)
**Problème :** `handleCommitTransform` envoyait deux RPC séparés (et empilait deux snapshots Undo) lors d'un resize de clip Texte ou Graphique (`xPercent`/`yPercent` puis `setKeyframes`).

1. **Dans `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs`** (`handle_composition_update_clip_extended`), remplacer le bloc `text_clips` existant par :
```rust
if let Some(clip) = composition.text_clips.iter_mut().find(|c| c.clip_id == clip_id) {
    if let Some(align) = params.get("alignment").and_then(Value::as_str) {
        clip.alignment = match align {
            "left" => TextAlignment::Left,
            "right" => TextAlignment::Right,
            _ => TextAlignment::Center,
        };
    }
    if let Some(x) = params.get("xPercent").and_then(Value::as_f64) {
        clip.x_percent = (x as f32).clamp(0.0, 100.0);
    }
    if let Some(y) = params.get("yPercent").and_then(Value::as_f64) {
        clip.y_percent = (y as f32).clamp(0.0, 100.0);
    }
}
```
2. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`**, remplacer le corps de `handleCommitTransform(draft)` par un seul appel `studio.updateClipExtended(draft.clipId, patch)` :
```typescript
async function handleCommitTransform(draft: LiveTransformDraft) {
  if (!comp) return;
  const commitEpoch = draftEpoch;
  const box = canvasBoxes.find((b) => b.clipId === draft.clipId);
  const frame = computeClipCurrentFrame(studio.playheadUs, box?.startUs ?? 0, fps);
  const round2 = (v: number) => Math.round(v * 100) / 100;
  try {
    const patch: Record<string, unknown> = {};
    if (draft.xPercent !== undefined || draft.yPercent !== undefined) {
      patch.xPercent = round2(draft.xPercent ?? box?.xPercent ?? 50);
      patch.yPercent = round2(draft.yPercent ?? box?.yPercent ?? 50);
    }
    const kfUpdates: Array<Record<string, unknown>> = [];
    if (draft.posX !== undefined) kfUpdates.push({ property: 'PositionX', frame, value: draft.posX, interpolation: 'Linear' });
    if (draft.posY !== undefined) kfUpdates.push({ property: 'PositionY', frame, value: draft.posY, interpolation: 'Linear' });
    if (draft.scaleX !== undefined) kfUpdates.push({ property: 'ScaleX', frame, value: draft.scaleX, interpolation: 'Linear' });
    if (draft.scaleY !== undefined) kfUpdates.push({ property: 'ScaleY', frame, value: draft.scaleY, interpolation: 'Linear' });
    if (draft.rotationDeg !== undefined) kfUpdates.push({ property: 'RotationDegrees', frame, value: draft.rotationDeg, interpolation: 'Linear' });
    if (kfUpdates.length > 0) patch.setKeyframes = kfUpdates;
    if (Object.keys(patch).length > 0) {
      await studio.updateClipExtended(draft.clipId, patch);
    }
  } finally {
    if (commitEpoch === draftEpoch) setLiveDraft(null, false);
  }
}
```

---

### Fix 3 — Isolation `z-index` sur montages multi-pistes (`studio-preview-l2.css` + `PreviewTransformOverlay.svelte`)
**Problème :** `.stage-clip-mask` n'avait pas de `z-index` (pas de contexte d'empilement isolé), `.stage-transform-box` utilisait `boxes.length` au lieu du `zIndex` maximal, et `.stage-inline-text-editor` était resté à `z-index: 40` (recouvrable par une `.stage-hit-box` au-delà de 18 pistes).

1. **Dans `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview-l2.css` :**
   - Ajouter `z-index: 1;` dans `.stage-clip-mask`.
   - Passer `z-index: 40;` à `z-index: 70;` dans `.stage-inline-text-editor`.
2. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransformOverlay.svelte` :**
   - Ajouter dans `<script>` :
     ```typescript
     const maxBoxZ = $derived(boxes.reduce((max, b) => Math.max(max, b.zIndex), 0));
     ```
   - Sur `.stage-transform-box`, remplacer `z-index:{Math.max(40, 26 + boxes.length)};` par `z-index:{Math.max(50, 25 + maxBoxZ)};`.
   - Sur `<textarea class="stage-inline-text-editor" ...>`, ajouter `z-index:{Math.max(70, 30 + maxBoxZ)};` dans l'attribut `style`.

---

### Fix 4 — Marge de modularité sur `studio.svelte.ts` (`46 002 o` → `< 44,8 Ko`)
**Problème :** `studio.svelte.ts` est à `46 002` octets (78 octets sous le plafond strict de `46 080` octets).

1. **Dans `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioActions.ts` :**
   - Importer `buildClipContextPayload, buildWorkAreaPromptText` depuis `./studioHelpers`.
   - Ajouter `workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null };` à `StudioClipActionsHost`.
   - Ajouter et exporter `copyClipContextJsonAction(host: StudioClipActionsHost, clipId: string): Promise<void>` et `copyWorkAreaPromptAction(host: StudioClipActionsHost, kind: 'animate_still' | 'find_broll' | 'audio_cuts' | 'full_context'): Promise<void>` avec la logique exacte actuellement dans `studio.svelte.ts`.
2. **Dans `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` :**
   - Retirer les imports `buildClipContextPayload, buildWorkAreaPromptText` (devenus inutilisés dans `studio.svelte.ts`).
   - Importer `copyClipContextJsonAction, copyWorkAreaPromptAction` depuis `./studio/studioActions`.
   - Déléguer `copyClipContextJson(clipId)` à `await copyClipContextJsonAction(this, clipId);` et `copyWorkAreaPrompt(kind)` à `await copyWorkAreaPromptAction(this, kind);`.
   - Vérifier que `studio.svelte.ts` passe **strictement sous 45 000 octets**.

---

### Fix 5 — Restauration de durée vidéo sur `resetTransformations` (`studio_timeline_ops.rs`)
**Problème :** Dans `apply_reset_transformations`, `composition.video_playback_rates.remove(clip_id)` remettait le débit à `1.0` sans rétablir `duration_us` d'un rush préalablement accéléré/ralenti.

**Modification dans `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs` :**
Dans `apply_reset_transformations`, remplacer :
```rust
if is_video {
    composition.video_playback_rates.remove(clip_id);
    composition.clip_visual_variations.remove(clip_id);
}
```
par :
```rust
if is_video {
    if composition.video_playback_rates.contains_key(clip_id) {
        composition.apply_timeline_edit(&TimelineEdit::SetPlaybackRate {
            clip_id: clip_id.to_owned(),
            playback_rate: 1.0,
        })?;
    }
    composition.clip_visual_variations.remove(clip_id);
}
```

---

### Fix 6 — Finitions `TextTreatment`, `CubicBezier` & clamp `computeHandleResize`
1. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`** (bloc `.stage-text-overlay`) :
   - Remplacer `class:plain={!tx.box_style}` par `class:plain={!tx.box_style && !txTreatment?.background}`.
   - Remplacer `{tx.box_style?.background_color_hex && !txTreatment?.shadow ? 'text-shadow:none;' : ''}` par `{(tx.box_style?.background_color_hex || txTreatment?.background) && !txTreatment?.shadow ? 'text-shadow:none;' : ''}`.
2. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewHelpers.ts`** (`buildTextTreatmentCss`) :
   - Assainir `font_family` :
     ```typescript
     const cleanFamily = treatment.font_family?.trim().replace(/["';]/g, '');
     if (cleanFamily && cleanFamily !== 'Système') {
       parts.push(`font-family: "${cleanFamily}", sans-serif;`);
     }
     ```
   - Ajouter la garde `treatment.outline && treatment.outline.width_px > 0` avant `-webkit-text-stroke`.
   - Ajouter la garde `treatment.frame && treatment.frame.width_px > 0` avant `outline: ...`.
3. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorAnimationTab.svelte`** :
   - Sur le champ `Valeur` (`onchange`), ajouter `...interpCurve(exactKeyAtPlayhead),` juste après `interpolation: interpKind(exactKeyAtPlayhead),` afin de ne pas réinitialiser les poignées Bézier `P1/P2` lorsqu'on modifie la valeur d'une image-clé existante.
4. **Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts`** (`computeHandleResize`) :
   - Sécuriser `round3` avec un clamp garanti :
     ```typescript
     const round3 = (v: number) => Math.round(Math.max(0.08, Math.min(10.0, v)) * 1000) / 1000;
     ```

---

## Vérifications finales obligatoires après application des 6 correctifs
1. Vérifier les tailles en octets (dont `studio.svelte.ts < 45 000 o`).
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → code 0, 0 erreur.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → code 0, `dist/index.html` régénéré.
4. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → code 0.
5. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → code 0.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops -- --nocapture` → 15/15 PASS.
7. Ajouter une section **« Revalidation post-audit L2-FIX »** dans `native/track-content-desktop/docs/player-evolution/LOT-L2-FIX-REPORT.md` avec les nouvelles tailles et codes retour.
