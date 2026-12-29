# LOT-1-SPEC — Suppression Atomique d'« Éclater en calques », Retrait de `Recuire MP4` & Correctifs `LiveScene` Immédiats

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-29  
> **Plan parent :** `backend/desktop/docs/livescene-capcut-evolution/MASTER-PLAN.md`  
> **Base dépôt vérifiée :** `main` @ `272ec8c5`  
> **Rapport obligatoire en fin de lot :** `backend/desktop/docs/livescene-capcut-evolution/LOT-1-REPORT.md`  
> **Règle Git :** **NE PAS faire de `git commit`** en fin de lot (laisser l'arbre prêt pour audit Cloud via Auto-Bridge).

---

## 0. Objectif & Fichiers Cibles

### Objectif du Lot 1
1. **Retirer définitivement et atomiquement « Éclater en calques »** (Voie 1 : les 13 points d'accroche vérifiés — backend Rust, RPC, CLI, schéma JSON, registre SSOT, tests de parité, store Svelte et UI) sans laisser aucune référence orpheline.
2. **Retirer le bouton manuel `Recuire MP4`** de la barre flottante `PreviewFloatingContextBar.svelte` et proposer à la place deux actions claires et rassurantes : **`◈ Sous-timeline`** *(qui basculera in-place au Lot 2)* et **`Cadre global`** *(qui libère l'overlay d'éléments pour manipuler le cadre externe du clip)*.
3. **Corriger 3 bugs live qui dégradent l'édition directe `LiveScene` dès aujourd'hui :**
   - **Support `SVGElement`** (9 gardes `instanceof HTMLElement` dans `live-scene-runtime.js` et `motion-craft-stage.html`, ajout de `data-tc-id` + `data-mc-text-path` sur les nœuds `WorkflowPipelineFlow`, et édition texte inline compatible `<text>` SVG via mini-input HTML positionné).
   - **Transmission de `subElementId` au Chat intégré** dans `PreviewRetouchAsk.svelte:23`.
   - **Protection du bail humain (`touchHumanActivity`)** dès le début d'un geste interactif `LiveScene` (throttlé à 1 000 ms) pour empêcher toute course avec un agent concurrent.

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié)
- `backend/desktop/Cargo.toml`
- `backend/desktop/Cargo.lock`
- `frontend/desktop-ui/package.json`
- `frontend/desktop-ui/pnpm-lock.yaml`
- `backend/desktop/src/storage/mod.rs`
- `scripts/bridge-watch.ps1`

### Fichiers à supprimer (2)
1. `backend/desktop/src/editing_studio/motion_craft_unpack.rs`
2. `backend/desktop/schemas/studio-motion-craft-unpack-request.v1.schema.json`

### Fichiers à modifier (14)
**Backend & Schémas (8) :**
1. `backend/desktop/src/editing_studio/mod.rs`
2. `backend/desktop/src/ui_bridge/studio_motion_craft.rs`
3. `backend/desktop/src/workspace_leases/guard.rs`
4. `backend/desktop/schemas/ui-rpc-methods.v1.json`
5. `backend/desktop/src/agent_cli/schemas.rs`
6. `backend/desktop/src/agent_cli/editing_studio/motion_studio.rs`
7. `backend/desktop/src/agent_registry/catalog_cli_studio.rs`
8. `backend/desktop/src/ui_bridge/parity_contract_tests.rs`

**Runtimes Motion Craft (2) :**
9. `backend/desktop/resources/motion-runtimes/live-scene-runtime.js`
10. `backend/desktop/resources/motion-runtimes/motion-craft-stage.html`

**Frontend UI v2 (4) :**
11. `frontend/desktop-ui/src/lib/studio/motionCraftLive.svelte.ts`
12. `frontend/desktop-ui/src/components/studio/preview/PreviewFloatingContextBar.svelte`
13. `frontend/desktop-ui/src/components/studio/inspector/InspectorMotionCraftTab.svelte`
14. `frontend/desktop-ui/src/components/studio/preview/PreviewRetouchAsk.svelte`

*(Plus la mise à jour de tout test existant — par exemple `backend/desktop/tests/live-scene-engine-fidelity.test.mjs` ou tests Rust — si une assertion couvre les nouvelles garanties ou référençait `craft-unpack`.)*

---

## Tâche 1 — Suppression atomique des 13 points d'accroche d'« Éclater en calques »

Effectuer une suppression propre et complète aux emplacements vérifiés sur `main @ 272ec8c5` :

1. **Supprimer les 2 fichiers :**
   - `backend/desktop/src/editing_studio/motion_craft_unpack.rs`
   - `backend/desktop/schemas/studio-motion-craft-unpack-request.v1.schema.json`
2. **`backend/desktop/src/editing_studio/mod.rs:40` :** retirer `pub mod motion_craft_unpack;`.
3. **`backend/desktop/src/ui_bridge/studio_motion_craft.rs` :**
   - Retirer l'import `crate::editing_studio::motion_craft_unpack::{MotionCraftUnpackRequest, unpack_motion_craft_clip_on_timeline}` (lignes 13–15).
   - Retirer la branche `"studio.motion.craft.unpack_layers" => handle_unpack_layers(pid, params, events),` (ligne 34).
   - Retirer `fn handle_unpack_layers(...)` (lignes 216–231).
4. **`backend/desktop/src/workspace_leases/guard.rs:140` :** retirer `| "studio.motion.craft.unpack_layers"` du `match method`.
5. **`backend/desktop/schemas/ui-rpc-methods.v1.json:426` :** retirer la ligne `{"method":"studio.motion.craft.unpack_layers","params":["composition"],"gate":null},`.
6. **`backend/desktop/src/agent_cli/schemas.rs:99` :** retirer `schema!("studio-motion-craft-unpack-request.v1.schema.json"),`.
7. **`backend/desktop/src/agent_cli/editing_studio/motion_studio.rs` :**
   - Retirer `"editing-studio motion craft-unpack <request.json>",` dans `COMMANDS` (ligne 32).
   - Retirer `"studio.motion.craft.unpack_layers",` dans `capabilities()` (`motion_workspace_v2.rpc_methods`, ligne 162).
   - Retirer le bras `[sub, req_path] if sub == "craft-unpack" => { ... }` (lignes 644–648).
   - Retirer `craft-unpack|` du message `Usage: editing-studio motion <...>` (ligne 821).
8. **`backend/desktop/src/agent_registry/catalog_cli_studio.rs:273-281` :** retirer l'entrée complète `with_rpc(cli("cli.editing_studio.motion.craft_unpack", ...), &["studio.motion.craft.unpack_layers"])`.
9. **`backend/desktop/src/ui_bridge/parity_contract_tests.rs:87, 99` :** retirer `"src/editing_studio/motion_craft_unpack.rs",` et `"schemas/studio-motion-craft-unpack-request.v1.schema.json",`.
10. **`frontend/desktop-ui/src/lib/studio/motionCraftLive.svelte.ts` :**
    - Retirer `unpacking = $state<boolean>(false);` (ligne 52) et toute remise à `false` associée dans `reset()`.
    - Retirer la méthode `async unpackToNativeLayers(...)` (lignes 934–961).
11. **`frontend/desktop-ui/src/components/studio/inspector/InspectorMotionCraftTab.svelte` :**
    - Retirer `let keepSourceOnUnpack = $state<boolean>(true);` (ligne 20) et `const unpacking = $derived(motionCraftLive.unpacking);` (ligne 37).
    - Retirer le bloc `<details class="mc-details"><summary>Conversion en pistes natives (Voie 1)</summary> ... </details>` (lignes 390–401).
12. **Contrôle anti-résidus :** lancer `git grep -n "motion_craft_unpack\|unpack_layers\|craft-unpack\|craft_unpack\|unpackToNativeLayers\|Éclater en calques\|Éclater en pistes natives"` sur `backend/desktop/src`, `backend/desktop/schemas`, `backend/desktop/tests` et `frontend/desktop-ui/src` et nettoyer toute éventuelle référence résiduelle (hors `backend/desktop/docs/` historiques).

---

## Tâche 2 — Épurer `PreviewFloatingContextBar.svelte` (fin de `Recuire MP4` + `Cadre global`)

Dans `frontend/desktop-ui/src/components/studio/preview/PreviewFloatingContextBar.svelte:168-175` :
1. **Supprimer :**
   - Le bouton `Éclater en calques` (`onclick={() => void motionCraftLive.unpackToNativeLayers(true)}`).
   - Le bouton conditionnel `Recuire MP4` (`{#if motionCraftLive.mp4Dirty} ... bakeMp4(...) {/if}`).
   - *(La méthode interne `bakeMp4()` et `baking` peuvent rester dans `motionCraftLive.svelte.ts` uniquement si encore utilisées ailleurs — vérifier par `git grep bakeMp4` ; sinon garder uniquement ce qui sert à la cuisson silencieuse/auto.)*
2. **Afficher en mode `'scene'` (`{:else if mode === 'scene' && live}`) :**
   - Si `!inSceneWorkspace` : `<button type="button" class="ctx-btn" title="Ouvrir la sous-timeline et les calques de cette scène" onclick={() => motionWorkspace.openLiveScene(live.clipId)}>◈ Sous-timeline</button>` *(ce bouton basculera en Focus Scène in-place au Lot 2)*.
   - Bouton **`Cadre global`** (uniquement si `!inSceneWorkspace`) : permet de quitter temporairement la sélection interne LiveScene pour manipuler le rectangle externe du clip (position, échelle, recadrage natif) via `motionCraftLive.dismissLiveClip(live.clipId)` (ou helper dédié qui règle `selectedElementId = null` et `dismissedClipId = live.clipId`). Vérifier le comportement exact de `dismissedClipId` dans `StudioPreviewStage.svelte` / `PreviewMotionCraftLiveLayer.svelte` afin que le cadre natif `PreviewTransformOverlay` reprenne bien la main immédiatement.
   - Conserver le bouton `✦ Retoucher` en fin de barre.
3. **Vérifier le déroulé `Échap` :**
   - Si un sous-élément est sélectionné (`selectedElementId !== null`), `Échap` le désélectionne pour revenir au mode `'scene'`.
   - Si aucun sous-élément n'est sélectionné et que la scène est active, `Échap` ferme la barre / désélectionne proprement sans comportement inattendu.

---

## Tâche 3 — Corriger le bug `SVGElement` (9 gardes) & rendre `WorkflowPipelineFlow` cliquable et éditable

### 3.1 Helper `isSceneElement` dans `backend/desktop/resources/motion-runtimes/live-scene-runtime.js`
1. Définir en haut du runtime un helper unique :
   ```js
   function isSceneElement(el) {
     return el instanceof HTMLElement || el instanceof SVGElement;
   }
   ```
2. Remplacer **les 8 gardes** `!(el instanceof HTMLElement)` / `!(editNode instanceof HTMLElement)` (vérifiées aux lignes ~`134, 156, 323, 457, 521, 701, 807, 842` — vérifier toutes les occurrences de `instanceof HTMLElement` dans le fichier) par `!isSceneElement(...)`, en veillant à :
   - Dans `tagUnnamedBlocks()` (ligne ~134) : ne pas descendre dans les tags non visuels (`STYLE`, `SCRIPT`, `BR`, `DEFS`, `CLIPPATH`, `LINEARGRADIENT`, `RADIALGRADIENT`, `FILTER`, `MASK`, `METADATA`, `TITLE`, `DESC`), utiliser `(el.tagName || '').toUpperCase()`. Si un `<svg>` ou `<g>` possède déjà `data-tc-id` / `data-mc-box`, il est bien indexé par `indexSceneElements()`.
   - Lors de l'application des transforms (`dx`, `dy`, `scaleX`, `scaleY`, `rotation`) sur un `SVGElement` : appliquer `el.style.transformBox = 'fill-box'; el.style.transformOrigin = 'center';` afin que le redimensionnement et la rotation s'effectuent autour du centre réel du groupe SVG (et non du coin `(0,0)` du `viewBox` !).
   - Dans la lecture de style (`readComputedStyleSnapshot`) et application de couleur (`color`) sur un `SVGElement` : si `el instanceof SVGElement`, fallback de lecture/écriture vers `fill` (sur les `<text>` ou formes) quand `color` est sans effet visuel, sans casser `opacity` / `visibility`.
3. **Édition texte inline sur `<text>` SVG (double-clic, ligne ~842) :**
   - Dans Chromium/WebView2, `contentEditable = 'true'` **ne fonctionne pas** sur un `SVGTextElement` (`<text>` / `<tspan>`).
   - Quand `editNode instanceof SVGElement` lors d'un double-clic texte (`data-mc-text-path` ou `data-mc-num-path` ou `<text>` dans `custom_html`), ouvrir un `<input type="text">` HTML temporaire positionné en `position: fixed` sur `editNode.getBoundingClientRect()` (style propre héritant taille de police / alignement / contraste lisible), pré-rempli et sélectionné, qui sur `Enter` ou `blur` met à jour `editNode.textContent` et émet exactement le même message `ls-text-patch` (ou `ls-override-patch` en `custom_html`), et annule sur `Escape`.
   - De plus, élargir légèrement la détection double-clic : si l'utilisateur double-clique sur un conteneur `[data-tc-id]` qui contient un unique `[data-mc-text-path]` ou `[data-mc-num-path]` enfant (ou sur le `<rect>` d'un nœud `wf_node_i`), résoudre cet enfant texte éditable au lieu de ne rien faire.

### 3.2 `backend/desktop/resources/motion-runtimes/motion-craft-stage.html`
1. **Ligne ~368 (`workflow_pipeline_flow`) :**
   - Annoter chaque groupe de nœud `<g id="wf-node-${i}" ...>` avec :
     - `data-tc-id="wf_node_${i}"`
     - `data-tc-label="Étape ${esc(nd.label || String(i + 1))}"`
     - `data-tc-kind="card"`
     - `data-tc-start="${nodeTimes[i].toFixed(2)}"`
   - Annoter les deux `<text>` du nœud avec :
     - `data-mc-text-path="nodes.${i}.label"` sur le label principal,
     - `data-mc-text-path="nodes.${i}.sublabel"` sur le sous-libellé.
   - S'assurer que l'animation `seekImpl` de `workflow_pipeline_flow` respecte bien les éventuels overrides `sceneOverrides` (ne pas écraser une position/opacité forcée par le runtime après `seekTo`).
2. **Ligne ~589 (`custom_html` `timedNodes`) :**
   - Remplacer `if (!(el instanceof HTMLElement)) return;` par `if (!(el instanceof HTMLElement || el instanceof SVGElement)) return;` afin que `<svg data-tc-start="...">` et `<g data-tc-start="...">` respectent aussi leur fenêtre temporelle `data-tc-window-hidden`.

---

## Tâche 4 — Corriger `subElementId` dans `PreviewRetouchAsk.svelte`

Dans `frontend/desktop-ui/src/components/studio/preview/PreviewRetouchAsk.svelte:17-36` :
1. `PreviewFloatingContextBar.svelte:124` construit un `TargetedEditTarget` portant `subElementId` (et éventuellement `component`, `localTimeSec`), **pas** `elementId`.
2. Corriger `submitToIntegratedChat()` :
   - Extraire proprement :
     ```ts
     const subId = typeof t.subElementId === 'string' && t.subElementId.trim() ? t.subElementId.trim() : null;
     ```
   - Construire `label: subId ? `${t.clipId} · ${subId}` : t.clipId`.
   - Enrichir `detail` pour que le Chat intégré et l'agent voient explicitement la cible exacte (ex. `subId ? `Retouche aperçu (${t.clipKind} · #${subId})` : `Retouche aperçu (${t.clipKind})``), et inclure le contexte de `subElementId` (et `localTimeSec` si disponible) dans le `promptText` ou les métadonnées envoyées à `sendEntityToChat` afin que l'agent dans le Chat reçoive la cible `data-tc-id` sans ambiguïté.
3. Vérifier les types dans `frontend/desktop-ui/src/lib/studio/targetedEdits.svelte.ts` (`TargetedEditTarget`) et `frontend/desktop-ui/src/lib/dragEntity.ts` pour `0` erreur `svelte-check`.

---

## Tâche 5 — Protection du bail humain (`touchHumanActivity`) dès le début d'un drag `LiveScene`

1. Dans `backend/desktop/resources/motion-runtimes/live-scene-runtime.js` :
   - Au démarrage d'un drag / resize / rotation / édition texte sur un élément de la scène (`pointerdown` qui enclenche un geste ou début d'édition inline), émettre un message léger `{ source: 'tc-live-scene', type: 'ls-gesture-active' }` (throttlé côté iframe à au plus 1 message / 800 ms pendant un drag continu).
2. Dans `frontend/desktop-ui/src/lib/studio/motionCraftLive.svelte.ts` :
   - Ajouter un helper privé `touchHumanLeaseThrottled()` (intervalle minimum `1000 ms`, basé sur `Date.now()`) qui appelle :
     ```ts
     const pid = app.activeProject.projectId;
     if (pid) {
       workspaceLeases.touchHumanActivity(pid, 'timeline_all', studio.activeCompId || '*');
     }
     ```
   - Appeler `this.touchHumanLeaseThrottled()` dès réception de `ls-gesture-active`, `ls-override-patch`, `ls-text-patch`, `ls-target-rect-patch`, ainsi que dans les mutations interactives de l'inspecteur (`patchElementOverride`, `setParamsFromInspector`, `addElement`, `removeOrHideElement`, `resetElementOverride`).
   - Garantir **0 régression** sur `Ctrl+Z` (`pendingGestureUndoPushed`) et **0 appel RPC synchrone bloquant** dans la boucle 60 fps du drag.

---

## Tâche 6 — Tests & Vérifications de Clôture (obligatoires avant rapport)

### Tests à ajouter / mettre à jour
1. **Rust :**
   - Vérifier que `parity_contract_tests` passe à 100 % après suppression de `motion_craft_unpack.rs` et `studio-motion-craft-unpack-request.v1.schema.json`.
   - Vérifier `agent_registry` et `schemas` (aucune référence cassée à `craft_unpack` / `unpack_layers`).
   - Vérifier `no_unprotected_commands`.
2. **LiveScene fidélité (`backend/desktop/tests/live-scene-engine-fidelity.test.mjs` ou test unitaire dédié) :**
   - Ajouter un cas vérifiant que :
     - un `<svg>` / `<g data-tc-id="...">` dans `custom_html` est bien indexé dans `layers`, respecte `data-tc-start` / `data-tc-duration` (`data-tc-window-hidden`), et reçoit `transform-box: fill-box` lors d'un override `dx`/`dy`/`scaleX` ;
     - `workflow_pipeline_flow` expose des nœuds `wf_node_0..N` avec `data-tc-id` et `data-mc-text-path` dans `layers`.
3. **Frontend :**
   - Vérifier `pnpm --dir frontend/desktop-ui check` (`0 error`, `0 warning`) et `pnpm --dir frontend/desktop-ui build`.

### Portes de validation à exécuter séquentiellement (100 % CPU, SANS `--jobs`)
1. Contrôle `git grep` anti-résidus (`unpack_layers`, `craft-unpack`, `motion_craft_unpack`, `unpackToNativeLayers`) → **0 hit** dans `src/`, `schemas/`, `tests/`, `frontend/desktop-ui/src/`.
2. Contrôle des tailles de fichiers modifiés (`0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`).
3. `pnpm --dir frontend/desktop-ui check` → **0 error, 0 warning**.
4. `pnpm --dir frontend/desktop-ui build` → **PASS**.
5. `cargo clippy --workspace --bins --tests -- -D warnings` (sans `--jobs`) → **0 warning**.
6. Suites ciblées (`cargo test` sans `--jobs`) : `parity_contract`, `agent_registry`, `schemas`, `motion_craft`, `workspace_leases`, `no_unprotected_commands` → **100 % PASS**.
7. Test fidélité LiveScene (`node --test backend/desktop/tests/live-scene-engine-fidelity.test.mjs`) → **PASS**.
8. `Invoke-MaintenanceGate.ps1` → **6/6 PASS (FAIL: 0, WARN: 0)**.

---

## Format du Rapport de Clôture Attendu

Rédiger `backend/desktop/docs/livescene-capcut-evolution/LOT-1-REPORT.md` contenant :
1. Liste exacte des fichiers supprimés et modifiés avec leurs tailles finales en octets.
2. Preuve du `git grep` anti-résidus (`0 hit`).
3. Détail des correctifs `SVGElement` (dont l'édition texte SVG par mini-input overlay), `WorkflowPipelineFlow`, `PreviewFloatingContextBar`, `PreviewRetouchAsk` (`subElementId`) et `touchHumanLeaseThrottled`.
4. Résultats exacts de toutes les portes de validation (Portes 1 à 8).
5. `git status --short` final (sans commit Git).
