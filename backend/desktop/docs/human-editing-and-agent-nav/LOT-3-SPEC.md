# LOT-3-SPEC — Mini-Barre Flottante Contextuelle, Pont `✦ Retoucher`, Survie `humanOverrides` & Verrou « Zéro Boîte Noire »

- **Plan parent :** `docs/human-editing-and-agent-nav/MASTER-PLAN.md`
- **Dépendance :** `LOT-1-SPEC.md` (`SelectionTarget`, Z-order propre, `mp4_dirty`).
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; passer ensuite à l'écriture des 6 scénarios E2E puis à la Passe Unique `FINAL-VERIFICATION-CHECKLIST.md`).

---

## 1. Mini-Barre Flottante Contextuelle sur l'Aperçu (`PreviewFloatingContextBar.svelte`)

1. Créer `resources/ui-v2/src/components/studio/preview/PreviewFloatingContextBar.svelte` (< 12 Ko, 100 % `tokens.css` Sombre & Clair) monté dans `StudioPreviewStage.svelte` :
   - **Positionnement intelligent :** ancrée au-dessus du cadre sélectionné (`selectedCanvasBox` pour un clip natif, ou `motionCraftLive.selectedLayer.rect` projeté via `iframeScale` pour un sous-élément `LiveScene`), avec retournement automatique **en dessous** si `topPx < 44` et clamping horizontal dans le stage.
   - **Masquage automatique :** masquée dès que `studio.playing || activeDragMode !== null || editingTextClipId !== null || isPanning`.
   - **Actions rapides branchées strictement sur les mutations existantes (0 nouvel endpoint inutile) :**
     - *Sous-élément `LiveScene` :* Taille (`A−` / `A+`), Couleur rapide (pastilles tokens de la chaîne), Timing (`Début` / `Durée`), `Réinitialiser cet élément` (`motionCraftLive.resetElementOverride(id)`), `Masquer / Supprimer` (`removeOrHideElement(id)`), **`✦ Retoucher`**.
     - *Bloc `LiveScene` global :* `◈ Atelier Scène`, `Éclater en calques` (`unpackToNativeLayers(true)`), `Recuire MP4` (affiché si `mp4Dirty`), **`✦ Retoucher`**.
     - *Texte / Image / Vidéo / B-roll natif :* `Remplacer média` (ou `Style rapide` pour texte), `Cadrage (Entier/Remplir/Flou)`, `Réinitialiser transform`, `Couper au curseur`, **`✦ Retoucher`**.

---

## 2. Pont « Pointer & Demander à l'Agent » (`✦ Retoucher`) — Zéro Canal de Chat Parallèle

Réutiliser **strictement** la file persistée existante `editing_studio_corrections` (`editing-studio corrections next <project-id> --claim <agent-id>`), sans créer aucun démon LLM interne.

### 2.1 Backend Rust (RPC `studio.corrections.submit_targeted` + CLI + SSOT)
1. Ajouter un handler RPC `studio.corrections.submit_targeted` (dans `src/ui_bridge/studio_video_review.rs` ou `studio_data.rs`, routé depuis `handlers/studio_dispatch.rs`) et son équivalent CLI `editing-studio corrections submit-targeted <request.json>` (enregistré dans `agent_registry` + `parity_contract_tests.rs`).
2. Contrat du ticket (`<= 1 200 octets`, sans jamais stocker de base64 d'image dans le JSON) :
   - `projectId`, `compositionId`, `expectedRevision`, `clipId`, `clipKind`, `component?`, `subElementId?`, `subElementRect?`, `playheadUs`, `localTimeSec?`, `activeHumanOverrides` (uniquement les clés réellement modifiées sur la cible), `snapshotPngPath` (chemin fichier local écrit dans `project/<folderId>/docs/agent-captures/point-<reqId>.png`), `userInstruction`.
3. À la réception :
   - Enregistre un batch ciblé dans la file existante `editing_studio_corrections` (consommable immédiatement par `editing-studio corrections next <project-id> --claim <agent-id>`).
   - Écrit le miroir du dernier ticket dans `project/<folderId>/production/agent-inbox/latest-targeted-edit.json`.
   - Diffuse un événement léger `studio.corrections.updated` (qui incrémente le badge sur `CopilotFloatingPill.svelte` / `WorkPanel.svelte`).

### 2.2 Interaction UI dans `PreviewFloatingContextBar.svelte`
- Cliquer `✦ Retoucher` ouvre un popover compact d'une ligne (`input` auto-focusé, `Entrée` valide, `Échap` ferme).
- À la validation :
  1. Capture une image PNG locale de l'aperçu via `desktop.screenshot` (`zone: "preview"` → chemin local `point-<reqId>.png`).
  2. Envoie `studio.corrections.submit_targeted`.
  3. Copie automatiquement dans le presse-papiers une amorce courte de 2 lignes prête à coller dans tout agent ouvert :
     `Applique le ticket de retouche ciblée <relative_ticket_path> (clip <clipId>, élément <subElementId|global> @ <MM:SS.cc> : "<instruction>")`
  4. Affiche un toast de confirmation (`Ticket enregistré et copié pour l'agent`).

---

## 3. Survie & Réconciliation des `humanOverrides` + Fix Race Condition 50 s dans `craft-update`

### 3.1 Correction de la race condition de 50 s (`src/editing_studio/motion_craft.rs:1632-1810`)
Dans `update_motion_craft_clip_on_timeline` :
1. Lire les paramètres initiaux du clip, puis exécuter `execute_headless_render` **sans garder un snapshot `comp` vieux de 50 s pour la sauvegarde**.
2. **Après** `execute_headless_render` : acquérir `TimelineWriteGuard` (`src/editing_studio/write_guard.rs` du Lot 1) et exécuter une boucle de rechargement + sauvegarde `store.save_composition(&comp)` avec retry (3 essais) identique au patron de `save_motion_craft_clip_recipe_only`, en vérifiant que le clip existe toujours.

### 3.2 Exposition `humanOverridesSummary` dans `craft-recipe` (`motion_craft.rs:1595`)
Enrichir la sortie JSON de `get_motion_craft_clip_recipe` avec :
```json
"humanOverridesSummary": {
  "hasHumanEdits": true,
  "modifiedElementIds": ["line-0", "card-make"],
  "addedElementsCount": 1,
  "instruction": "Conserver strictement ces data-tc-id lors de toute régénération de scène."
}
```

### 3.3 Politique de fusion `PreserveHuman` + migration douce + signalement d'orphelins
1. Ajouter sur `MotionCraftUpdateClipRequest` (et `schemas/studio-motion-craft-update-request.v1.schema.json`) :
   ```rust
   #[serde(default)]
   pub override_policy: OverrideMergePolicy, // PreserveHuman (défaut) | MergePatch | ResetAll
   ```
2. Faire retourner par `studio-motion-craft-render.mjs` la liste `domElements: [{ id, kind, label, text }]` des `[data-tc-id]` effectivement présents dans le DOM rendu.
3. Dans `update_motion_craft_clip_on_timeline` en mode `PreserveHuman` (défaut) :
   - Conserver les `existing.scene_overrides.elements[id]` humains au-dessus de toute base non explicitement réinitialisée.
   - Confronter chaque clé `old_id` de `elements` aux `domElements` rendus :
     - Si `old_id` est absent du nouveau DOM : chercher parmi les nouveaux `data-tc-id` non surchargés un candidat **unique** de même `kind` et même `label` normalisé (ou texte identique >= 80 %). Si correspondance 1:1 unique → migrer l'override vers `new_id` et consigner dans `migratedOverrides`.
     - Sinon → déplacer l'entrée dans `scene_overrides.orphanedElements[old_id]`, retourner `"warnings": ["ORPHANED_HUMAN_OVERRIDE:<old_id>"]` dans la réponse CLI/RPC, et afficher dans `InspectorMotionCraftTab.svelte` une bannière compacte : `N retouche(s) humaine(s) non rattachée(s) · [Nettoyer]`.

---

## 4. Verrou d'Éditabilité « Zéro Boîte Noire » (`data-tc-*`) & Fallback UI

### 4.1 Audit pré-rendu ciblé sur `custom_html` (`resources/motion-runtimes/studio-motion-craft-render.mjs`)
Dans `runDomPreRenderAudit` (uniquement pour `component === 'custom_html'`, bloquant code 2 pour les appels agent ; simple avertissement en retouche humaine `hasHumanOverrides`) :
1. **`DUPLICATE_TC_ID` :** rejeter tout `data-tc-id` présent plus d'une fois dans le DOM.
2. **`UNEDITABLE_CUSTOM_HTML` :**
   - exiger au moins 1 `[data-tc-id]` ;
   - rejeter un unique conteneur `[data-tc-id]` couvrant `> 85 %` du stage s'il renferme `>= 2` sous-blocs visuels distincts ;
   - exiger que tout élément texte visible (`textContent.trim().length > 0`, `fontSize >= 14px`, `opacity > 0.05`) soit porté par ou contenu dans un `[data-tc-id]` de surface `< 70 %` du stage (ne jamais exiger d'attribut sur les `<path>` SVG purement décoratifs).

### 4.2 Auto-fallback non destructif côté UI (`resources/motion-runtimes/live-scene-runtime.js`)
Dans `indexSceneElements()` :
- Pour les scènes historiques déjà stockées sans `data-tc-id` sur un bloc texte ou carte de premier niveau visible, injecter en mémoire un attribut déterministe `data-tc-id="auto_node_<idx>"` (`data-tc-auto="1"`) à l'ouverture afin que l'humain puisse quand même déplacer, masquer ou recadrer l'élément à la souris.

### 4.3 Revue Avant/Après rapide dans `StudioAgentDiffBar.svelte`
- Ajouter dans `StudioAgentDiffBar.svelte` (en s'appuyant sur les checkpoints existants de `workspace_leases/snapshots.rs`) les raccourcis compacts `← Précédent` / `Suivant →` (qui déclenchent `studio.selectClip` + `revealClipInTimeline` + `seek`) ainsi qu'un bouton `Réinitialiser ce clip` pour une revue pas-à-pas fluide des apports agent.
