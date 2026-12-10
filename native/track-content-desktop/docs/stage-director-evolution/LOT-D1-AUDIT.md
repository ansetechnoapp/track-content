# LOT-D1-AUDIT — Audit Architecte Cloud & 7 Correctifs Chirurgicaux Post-D1

Date : 2026-12-10  
Périmètre audité : **19 fichiers** (`LOT-D1-REPORT.md`, 7 fichiers Rust + schéma JSON v1, 10 fichiers UI v2)  
Verdict : **NON VALIDÉ — 7 correctifs chirurgicaux obligatoires (5 bloquants, 1 haut, 1 moyen) avant validation définitive du Lot D1 et passage au Lot D2.**

---

## Garde-fous absolus pendant les corrections
- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o), `resources/ui-v2/src/lib/state.svelte.ts` (31 917 o).
- **Plafonds stricts :** `StudioPreviewStage.svelte` **strictement < 44 800 octets** (actuellement 43 923 o), **0 fichier UI v2 > 45 Ko** (46 080 o), **0 fichier Rust > 200 Ko** (hors `storage.rs`).
- **Zéro code mort & zéro mojibake :** `0 #[allow(dead_code)]`, `0 warning` Clippy (`--all-targets -- -D warnings`), `0 erreur` `svelte-check`, et **zéro séquence UTF-8 corrompue** (`ðŸ`, etc.) dans les sources.

---

## Correctif 1 (BLOQUANT — Mutations UI non synchronisées avec `studio.activeComp`) — `motionWorkspace.svelte.ts`

### Problème constaté
Dans `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts`, les 5 mutations `setClipStageMeta`, `upsertStageAction`, `deleteStageAction`, `setStageCamera` et `applyStagePatch` appellent **`bridge.call('studio.stage.*', ...)`** directement au lieu de **`studio.mutate('studio.stage.*', ...)`**. La `composition` retournée par Rust est ignorée : **`studio.activeComp` n'est jamais rafraîchi**, rendant toute action en Mode Plateau muette à l'écran.

### Correction exacte
1. Remplacer tous les `bridge.call('studio.stage.*', ...)` de ces 5 méthodes par **`studio.mutate('studio.stage.*', ...)`** (comme `setClipMask`, `alignSelectedClips` et `applyCamera25d` dans le même fichier — `studio.mutate` injecte déjà `projectId` / `compositionId`, met à jour `studio.activeComp` et gère l'historique Undo/Redo).
2. Dans `upsertStageAction`, si la réponse retourne `typeof res?.actionId === 'string'`, sélectionner automatiquement `this.selectedStageActionId = res.actionId`.

---

## Correctif 2 (BLOQUANT — Drag/Resize cassé & retour `Actions` impossible) — `MotionActionBarsTimeline.svelte` & `StudioMotionWorkspace.svelte`

### Problèmes constatés
1. Dans `MotionActionBarsTimeline.svelte::endDrag()`, `dragState = null;` est exécuté avant la branche `if (dragState === null)` : les poignées `left` et `right` ne redimensionnent jamais la barre (elles déplacent seulement `start_us` si `Shift` n'est pas enfoncé), il n'y a aucune prévisualisation en direct pendant le glissement (`pointermove`), aucune ligne de tête de lecture (`studio.playheadUs`), et la touche `Delete`/`Backspace` ne supprime pas l'action sélectionnée.
2. Dans `StudioMotionWorkspace.svelte`, `.motion-bottom-modebar` n'affiche que `Pistes`, `Dope Sheet` et `Courbes` : si l'utilisateur quitte `Actions`, il ne peut plus y revenir sans basculer tout le mode de travail.

### Correction exacte
1. Dans `MotionActionBarsTimeline.svelte` :
   - Ajouter un état réactif `dragPreview = $state<{ actionId: string; startUs: number; durationUs: number } | null>(null)`.
   - Sur `beginDrag(ev, action, mode)` : capturer `active = { action: { ...action }, mode, startX: ev.clientX, trackWidth }`, brancher `pointermove` (qui met à jour `dragPreview` en direct), `pointerup` (commit) et `pointercancel` / `blur` (annulation propre sans commit, nettoyage garanti des écouteurs) :
     - `mode === 'move'` : `startUs = Math.max(0, active.action.start_us + deltaUs)`, `durationUs = active.action.duration_us`.
     - `mode === 'left'` : `endUs = active.action.start_us + active.action.duration_us`, `startUs = Math.max(0, Math.min(endUs - 50_000, active.action.start_us + deltaUs))`, `durationUs = endUs - startUs`.
     - `mode === 'right'` : `startUs = active.action.start_us`, `durationUs = Math.max(50_000, active.action.duration_us + deltaUs)`.
   - Afficher la ligne verticale de tête de lecture (`.stage-actions-playhead` à `left: ${pct(studio.playheadUs)}%`, couleur `var(--accent)`) et rendre la règle/piste cliquable pour déplacer `studio.seek(...)`.
   - Gérer `Delete` / `Backspace` sur une barre focalisée pour appeler `motionWorkspace.deleteStageAction(act.action_id)`.
2. Dans `StudioMotionWorkspace.svelte` :
   - Ajouter le bouton d'onglet **`Actions`** en première position dans `.motion-bottom-modebar` (`class:active={motionWorkspace.timelineMode === 'actions'}`, `onclick={() => (motionWorkspace.timelineMode = 'actions')}`).

---

## Correctif 3 (BLOQUANT — Boutons `+ Texte` / `+ Image / Média` morts & contrôles Caméra/Focus/Texte complets) — `StudioMotionWorkspace.svelte`, `MotionStageCastPanel.svelte` & `MotionStageInspector.svelte`

### Problèmes constatés
1. En mode `stage`, `MotionStageCastPanel.svelte` modifie `motionWorkspace.leftDrawerTab = 'Texte' | 'Médias'`, mais `.motion-left-drawer-wrap` n'est monté que dans la branche `{:else}` (`pro`) de `StudioMotionWorkspace.svelte` : les deux boutons du pied de panneau ne font rien.
2. Dans `MotionStageInspector.svelte` :
   - Sélectionner `Profondeur Z manuelle` n'affiche aucun curseur Z de mise au point.
   - Le bouton `● Poser clé ici` enregistre en dur `{ pan_x: 0, pan_y: 0, zoom: 1.08 }` sans aucun contrôle `Pan X / Pan Y / Zoom / Inclinaison` ni enregistrement automatique quand `cameraRecordArmed` est armé.
   - Les boutons de style rapide texte (`Word Pop`, `Bandeau surligné`) spécifiés à l'Étape 3.3 sont absents.

### Correction exacte
1. Dans `StudioMotionWorkspace.svelte` :
   - Sortir `{#if motionWorkspace.leftDrawerTab}<div class="motion-left-drawer-wrap">...</div>{/if}` du `{:else}` pour qu'il s'ouvre proprement à côté de `MotionStageCastPanel` en mode `stage` (avec un bouton `×` discret de fermeture ou re-clic via `motionWorkspace.toggleLeftDrawer(...)`).
2. Dans `MotionStageCastPanel.svelte` :
   - Utiliser `motionWorkspace.toggleLeftDrawer('Texte')` et `motionWorkspace.toggleLeftDrawer('Médias')` (avec état actif `class:is-primary` quand le tiroir correspondant est ouvert).
3. Dans `MotionStageInspector.svelte` :
   - Afficher un curseur **`Plan de netteté Z (-1.0 .. +1.0)`** dès que `cam.focus_mode.mode === 'manual_z'`.
   - Ajouter 4 curseurs compacts pour la pose caméra courante (`Pan X`, `Pan Y`, `Zoom`, `Inclinaison`), synchronisés sur `evaluateStageCameraAt(cam, currentFrame)` :
     - Si `motionWorkspace.cameraRecordArmed` est actif, toute modification d'un curseur enregistre immédiatement la clé à `currentFrame` via `recordCameraPoseAtPlayhead(...)`.
     - Le bouton **`● Poser clé ici`** enregistre la pose courante des 4 curseurs (et non plus une constante codée en dur).
   - Dans la carte `Élément sélectionné` quand `isTextSelected` est vrai, ajouter deux boutons de style rapide sous la case `Derrière les personnages` :
     - **`Bandeau surligné`** : met à jour le `TextClip` avec fond contrasté (`background_color_hex: '#facc15'`, `color_hex: '#111827'`, `corner_radius_px: 8`, `padding_x_px: 14`, `padding_y_px: 6`, `bold: true`) via `studio.mutate('studio.composition.update_clip', ...)`.
     - **`Word Pop`** : applique un style titre fort (`bold: true`, `fontSizePx: 64`) + ajoute une action `scale_pop` rapide si absente.

---

## Correctif 4 (BLOQUANT — Rendu canevas Z-index, `stageScale`, préservation `filter`/`opacity` & continuité des actions) — `motionStageHelpers.ts`, `StudioPreviewStage.svelte` & `src/editing_studio/stage_director.rs`

### Problèmes constatés
1. `getMinCharacterZ(comp)` dans `motionStageHelpers.ts` utilise l'indice brut `idx` (`0, 1...`) au lieu du `z-index` CSS inversé de `StudioPreviewStage.svelte` (`Math.max(1, trackCount - idx + 2)`). Un personnage sur la piste 0 produit `minCharacterZ = 0` -> texte à `z-index: -1` (caché derrière le fond noir). De plus, il ne filtre pas les personnages actifs à `playheadUs`.
2. `camTx` et `camTy` ne sont pas multipliés par `stageScale` dans `applyStageVisualEvaluation`, décalant l'aperçu d'un facteur ~3× par rapport au rendu 1920×1080.
3. Ajouter `; opacity: ...; filter: blur(...)` en fin de `baseStyle` écrase l'opacité keyframée et tous les filtres existants (`sepia`, `drop-shadow`, `mask feather`).
4. Dans `evaluate_stage_clip_delta` (Rust et TS), ignorer une action quand `playhead_us < start_us` ou `playhead_us > end_us` fait apparaître un élément au centre avant son entrée (`rise_in`/`slide_*`/`scale_pop`) et fait retomber brutalement `zoom_push` à `1.0` après la fin de sa barre.

### Correction exacte
1. **Continuité des actions (en stricte parité dans `src/editing_studio/stage_director.rs` ET `motionStageHelpers.ts`) :**
   - Pour les actions d'entrée (`RiseIn`, `SlideLeft`, `SlideRight`, `DropIn`, `ScalePop`) :
     - Si `playhead_us < action.start_us` -> évaluer à `raw_t = 0.0` (maintient l'élément prêt hors-champ/invisible avant son entrée, pas de flash) ;
     - Si `playhead_us > end_us` -> ne rien ajouter (élément posé à sa position finale).
   - Pour `ZoomPush` :
     - Si `playhead_us < action.start_us` -> ne rien ajouter ;
     - Si `playhead_us > end_us` -> évaluer à `raw_t = 1.0` (maintient le zoom atteint sans saut brutal).
   - Pour `FloatIdle` :
     - Actif sur `[action.start_us, end_us]` uniquement (le sinus vaut 0 aux deux bornes).
   - Ajouter des tests unitaires dans `stage_director.rs` couvrant `playhead_us < start_us` sur `RiseIn` et `playhead_us > end_us` sur `ZoomPush`.
2. **Correction de `getMinCharacterZ(comp, playheadUs)` et `applyStageVisualEvaluation(..., stageScale, baseStyle)` dans `motionStageHelpers.ts` :**
   - Calculer `z = Math.max(1, comp.tracks.length - idx + 2)` uniquement sur les clips `character` actifs à `playheadUs`.
   - Multiplier `camTx` et `camTy` par `stageScale` avant d'écrire `translate: ...px ...px`.
   - **Fusionner `filter` et `opacity` dans `baseStyle`** au lieu de les écraser :
     - Si `blurPx > 0.1` : si `baseStyle` contient déjà `filter: ...;`, y concaténer ` blur(${blurPx.toFixed(1)}px)` ; sinon ajouter `filter: blur(${blurPx.toFixed(1)}px);`.
     - Si `delta.opacityMul < 0.999` : multiplier la valeur de `opacity: <n>;` déjà présente dans `baseStyle` par `delta.opacityMul` (au lieu d'en ajouter une seconde).
3. **Dans `StudioPreviewStage.svelte` (+24 octets seulement, fichier reste < 44 000 o < 44 800 o) :**
   - Passer `stageScale` aux deux appels existants `applyStageVisualEvaluation(comp, layer.clipId, z, studio.playheadUs, stageScale, ...)` et `applyStageOverlayEvaluation(comp, clipId, z, studio.playheadUs, stageScale, ...)`.

---

## Correctif 5 (BLOQUANT — Conflit de révision CLI `save_composition` & catalogue `COMMANDS`) — `src/agent_cli/editing_studio/stage_director.rs` & `src/agent_cli/editing_studio.rs`

### Problèmes constatés
1. Dans `src/agent_cli/editing_studio/stage_director.rs::save_and_notify`, `comp.revision` est incrémenté manuellement **avant** `store.save_composition(comp)`. Or `StudioStore::save_composition(&comp)` (cf. `src/agent_cli/editing_studio/motion_studio.rs`) incrémente lui-même la révision et retourne `saved: Composition`. Pré-incrémenter fausse le contrôle optimiste et renvoie une révision désynchronisée.
2. `stage show` appelle les évaluateurs avec des valeurs factices (`clip_id: ""`, `dof_0: 0.0`) dans `preview_eval`.
3. `src/agent_cli/editing_studio.rs::COMMANDS` ne liste pas encore les 6 routes `editing-studio stage *`.

### Correction exacte
1. Dans `src/agent_cli/editing_studio/stage_director.rs::save_and_notify` :
   - Supprimer l'incrément manuel de `comp.revision` ; appeler `let saved = store.save_composition(comp)?;`, notifier avec `saved.revision`, et retourner `Ok(saved.revision)` (exactement comme `motion_studio.rs`).
2. Dans `stage show` :
   - Remplacer les valeurs factices par une vraie évaluation à `t = 0` des clips présents dans `comp.clip_stage_meta` (calcul réel de `camera_at_0`, `focus_z`, `effective_z`, `dof_blur_px`, `action_delta` pour chaque clip de la scène).
3. Dans `src/agent_cli/editing_studio.rs::COMMANDS` :
   - Ajouter les 6 commandes `editing-studio stage <show|clip-meta|action-upsert|action-delete|camera-set|apply-patch> ...`.
4. Ajouter un test unitaire dans `src/agent_cli/editing_studio/stage_director.rs` vérifiant le roundtrip `clip-meta` + `action-upsert` + `camera-set` et le rejet de révision obsolète (`expected_revision` incorrect).

---

## Correctif 6 (HAUT — Nettoyage mojibake UTF-8, vrais noms de calques & détection de flottement réelle)

### Problèmes constatés
1. Double-encodage UTF-8 visible dans `MotionCanvasRibbon.svelte` (`ð¬ Plateau`) et `MotionActionBarsTimeline.svelte` (`ð¬ Caméra`).
2. Les listes et menus (`MotionStageCastPanel`, `MotionStageInspector`, `MotionCanvasRibbon`, `MotionActionBarsTimeline`) affichent `Calque 4a8f1` / `Image 4a8f1` au lieu du vrai nom de l'asset ou du texte.
3. `MotionStageCastPanel.svelte` lit `(c as { position_y?: number }).position_y` (toujours `0`), rendant l'alerte `⚠ Poser` inopérante.

### Correction exacte
1. Supprimer **toute** séquence mojibake dans `MotionCanvasRibbon.svelte` et `MotionActionBarsTimeline.svelte` (utiliser `<Icon name="film" size={12} />` / `Plateau` / `Caméra` en UTF-8 propre).
2. Ajouter `resolveStageClipLabel(comp: Composition | null | undefined, clipId: string): string` dans `motionStageHelpers.ts` (résout le nom d'asset dans `comp.assets`, `graphic.label`, extrait `text.text` ou `quiz.draft.question`, avec fallback propre) et l'utiliser dans les 4 composants Plateau.
3. Dans `MotionStageCastPanel.svelte`, calculer `positionY` réel via `studio.evaluateProperty(clipId, 'PositionY', Math.max(0, studio.playheadUs - clipStartUs))` normalisé en pourcentage de `comp.height`, et faire en sorte que `groundClip(clipId)` remette `groundOffsetY: 0` **et** aligne le clip en bas (`motionWorkspace.alignSelectedClips('bottom')` après sélection ou `studio.updateClipExtended`).

---

## Correctif 7 (MOYEN — Parité RPC `snake_case`, verrouillage `track.locked`, unicité `action_id` & `ui_rpc_equivalents`)

### Correction exacte
1. Dans `src/ui_bridge/studio_stage_ops.rs` :
   - Passer tous les codes d'erreur en `snake_case` (`"invalid_params"`, `"storage_error"`, `"not_found"`, `"track_locked"`).
   - Refuser toute mutation (`apply_set_clip_meta`, `apply_upsert_action`, `handle_delete_action`) si la piste du clip ciblé a `track.locked == true`, avec test unitaire dédié.
2. Dans `src/editing_studio/stage_director.rs::validate_stage_director` :
   - Vérifier l'unicité des `action_id` dans `comp.stage_actions` via un `HashSet<&str>` (retourner une erreur explicite en cas de doublon) + test unitaire.
3. Dans `src/agent_registry/catalog_cli_stage.rs` :
   - Renseigner `ui_rpc_equivalents` sur chacune des 6 commandes CLI `stage` (`studio.stage.export_patch`, `studio.stage.set_clip_meta`, `studio.stage.upsert_action`, `studio.stage.delete_action`, `studio.stage.set_camera`, `studio.stage.apply_patch`) afin que `agent search` et la Palette `Ctrl+K` fassent le lien direct CLI ↔ UI RPC.

---

## Validation obligatoire après application des 7 correctifs

Exécuter dans cet ordre exact et ajouter la section **`## 3. Revalidation post-audit D1`** dans `native/track-content-desktop/docs/stage-director-evolution/LOT-D1-REPORT.md` :

1. **Contrôle UTF-8 & fichiers protégés :**
   - Vérifier 0 occurrence de `ðŸ` dans `native/track-content-desktop/resources/ui-v2/src/`.
   - Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` (44 995 o) et `state.svelte.ts` (31 917 o) sont intacts et que `StudioPreviewStage.svelte` reste **strictement < 44 800 octets**.
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`** -> code 0.
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** -> code 0.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** -> code 0 (0 warning, 0 `#[allow(dead_code)]`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** -> code 0 (100 % PASS, incluant les nouveaux tests de continuité d'actions, unicité `action_id`, piste verrouillée et CLI `stage`).
