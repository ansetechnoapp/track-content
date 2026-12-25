# Contre-Analyse Locale Indépendante (Round 2) — Édition Humaine Sans Friction, Synchro Aperçu ↔ Timeline & Navigation Agent « Just-in-Time »

- **Date du relevé :** 2026-12-24 (15:16 – 15:30 CET)
- **Base dépôt vérifiée :** `main` @ `d72540a0` (`git status --short` : uniquement `?? native/track-content-desktop/docs/architecture-review/HUMAN-EDITING-AND-AGENT-NAV-CLOUD-BRIEF.md` avant écriture du présent avis).
- **Continuité :** prolonge `THREE-PILLARS-LOCAL-OPINION.md` (Round 1 sur `adc04b19`) après livraison de `7928eeac` (`LS4-A/A.1/B`), `9ade0fcb`, `7fbabda3` (`LS4-C`), `56ec482a` (correctifs boucles Studio & suite `desktop:e2e` 31/31) et `d72540a0`.
- **Mode strict respecté :** **LECTURE SEULE intégrale** sur le dépôt (aucun fichier source modifié, aucun build Cargo/pnpm lancé, aucune écriture SQLite, aucun commit Git ; seul fichier créé : le présent rapport).
- **Marqueurs de preuve :** **[E]** observé/exécuté en session réelle · **[B]** lu sur disque, métadonnées binaires ou historique Git · **[C]** vérifié dans le code source (chemins relatifs à `native/track-content-desktop/`, sauf mention racine) · **[R]** rapports `LOT-LS4A/B/C-REPORT.md` et mémoire du 24/12 · **[K]** calculé.
- **Principe directeur demandé par l'utilisateur :** partout où un écart, un bug ou un angle mort empêche d'atteindre **100 % de fiabilité et de fluidité**, ce rapport fournit la **spécification technique exacte** (fichiers, structures, fonctions, contrats d'événements et invariants) pour aller à 100 % sans tâtonnement.

---

## 1. Verdict global & contradictions factuelles avec le brief Cloud

### 1.1 Verdict d'ensemble

**Accord sur la vision produit (ressenti Canva × Figma × DaVinci + sobriété de contexte agent), mais désaccord net sur le diagnostic technique et sur l'ordre d'exécution.**

Le brief Cloud propose plusieurs briques pertinentes (`SelectionTarget`, `revealClipInTimeline`, mini-barre flottante contextuelle, condensation de `.agents/skills/`, lectures *Slice-First*), mais il **croit résolus des points critiques qui sont aujourd'hui cassés dans le code** (en particulier **`Ctrl+Z` sur `LiveScene`** et **l'export MP4 complet PixiJS/CEF**), **propose de recoder des mécanismes déjà livrés** (drag optimiste en mémoire, pré-chargement HTML des scènes adjacentes), et **interprète à contresens le commit `d72540a0`**.

Si l'on lançait les Lots 1 à 4 du Cloud maintenant — ou même le `LS4-FIELD-TEST-PROTOCOL.md` sans un **Micro-Lot 0 chirurgical** préalable — l'utilisateur se heurterait dès la minute 2 à un `Ctrl+Z` inopérant à la souris sur P03 et à un risque de crash code 2 de CEF au moment de l'export final.

### 1.2 Ce que je confirme

- **Maintien de `sceneOverrides` dans `Composition.motion_craft_recipes` (`LS4-B`)** et rejet définitif de toute réécriture de code GSAP depuis la souris. **[C]**
- **Absence totale de `revealClipInTimeline` (auto-scroll X/Y + halo)** et de survol croisé Aperçu ↔ Timeline (`timelineCanvasTypes.ts` ne possède ni champ `hovered` ni halo temporel, et `PreviewTransformOverlay.svelte` n'émet aucun survol). **[C]**
- **Réalité des 3 défauts relevés dans `resources/ui-v2/src/lib/agentControlHandler.ts`** (`selected_clip_ids` tronqué à `ids[0]`, `step_frames` figé à 30 fps, `studio_script_visuals_control` muet) — auxquels s'ajoutent **4 autres bugs directs** dans le même périmètre (§3.1). **[C]**
- **Surcharge bien réelle du prompt système par `.agents/skills/`** : **22 347 octets** rien qu'en en-têtes YAML injectés à chaque tour, provoquant en direct dans cette session même l'éviction de skills globaux (`The following items were excluded due to context budget limits`, dont `media-use`). **[E][B][K]**

### 1.3 Huit contradictions factuelles majeures avec le brief Cloud

| # | Affirmation du brief Cloud | Réalité vérifiée sur le dépôt (`main` @ `d72540a0`) | Preuve |
| :--- | :--- | :--- | :---: |
| **1** | `d72540a0` a ajouté de *« nouvelles recettes `motion_craft` »* à variables qu'il faut indexer dans `agent_registry` | **Faux.** `git show --name-status d72540a0` montre que ce commit n'a ajouté **aucun gabarit produit** : il a commité les **7 sidecars `.recipe.json` du pilote `00000020`** (`medias/00000020/01_sources/motion_craft/*.recipe.json`) générés pendant la restauration LS4-B, **plus les 3 dumps QA géants** (`medias/00000020/qa/composition_backup_rev120_before_v3.json` = **12 715 lignes** !) que le Round 1 (§5) et `LOT-LS4B-REPORT.md` (§8.1) demandaient explicitement de **ne pas** mettre dans Git. | **[B]** |
| **2** | `LS4-B` a résolu l'annulation `Ctrl+Z` des scènes `LiveScene` (§1) | **Faux à l'écran (`Split-Brain` + piège de focus iframe).** `LOT-LS4B-REPORT.md §8.2` note *« Non essayé à l'écran : l'annulation (Ctrl+Z) d'une retouche »*. Dans le code : **(a)** dès qu'on clique/glisse un élément `LiveScene`, le focus clavier est dans l'`<iframe>` (`PreviewMotionCraftLiveLayer.svelte:102`) ; or `live-scene-runtime.js:750-782` n'intercepte ni ne relaie `Ctrl+Z`/`Ctrl+Y`/`Space`, donc `Ctrl+Z` est avalé par l'iframe sans atteindre `<svelte:window onkeydown>` ; **(b)** `motionCraftLive.saveRecipeNow()` (`motionCraftLive.svelte.ts:755-777`) appelle `bridge.call('studio.motion.craft.save_recipe')` **en contournant `studio.mutate()` et `studio.pushUndo()`**, puis `studio.replaceComposition(saved, { activate: false })`. En vue **Montage vidéo**, `timelineShortcuts.ts:154` appelle `studio.undo()` (pile client `Composition[]`), qui ignore donc 100 % des retouches `LiveScene` ou restaure un état antérieur en les écrasant ! Et dans `◈ Scène`, `motionCraftLive.undoStack` est vidée à chaque changement de clip (`l. 563, 581`). **Le test #3 du protocole terrain échouera en l'état.** | **[C][R]** |
| **3** | Il faut *« garantir un drag 100 % optimiste en mémoire (`postMessage` DOM, commit RPC uniquement au `pointerup`) »* et pré-charger les scènes suivantes (Volet A.1) | **Déjà en place à 90 %.** Pendant `pointermove`, `live-scene-runtime.js:585-652` mute `ov.dx/dy/scaleX/rotationDeg` en mémoire locale de l'iframe et appelle `wrappedSeek(currentTimeSec)` à 60 fps avec **zéro `postMessage` et zéro RPC** ; `emitOverridesChanged` ne part qu'au `pointerup` (`l. 654-663`), suivi d'un debounce RPC de 200 ms (`motionCraftLive.svelte.ts:734`). Idem sur les calques natifs (`PreviewTransformOverlay.svelte:120-265`). De plus, `prefetchAdjacentLiveScenes` (`motionCraftLive.svelte.ts:448-503`) pré-charge **déjà** le HTML de `[idx+1, idx+2, idx-1]` dans `sceneCache`. La micro-latence au cut vient uniquement du fait qu'une seule balise `<iframe srcdoc>` re-parse GSAP (~70 Ko inline) à chaque cut, **y compris pendant la lecture `studio.playing` sur des clips pourtant déjà cuits (`!mp4Dirty`)** (§2.1). | **[C]** |
| **4** | Seul `target/release` (21/12) est noté obsolète ; `target/debug` est présumé prêt avec tous les correctifs | **Nuance importante vérifiée par horodatage.** `target/release/track-content-desktop.exe` date bien du `2026-12-21 14:23:22` (obsolète de 3 jours). `target/debug/track-content-desktop.exe` date du `2026-12-24 14:11:26`, ce qui est **postérieur** aux dernières écritures Rust de `56ec482a` (`src/ui_bridge/handlers.rs` modifié à `13:54:28`, `src/storage/mod.rs` à `13:57:02`, commités à `14:50:51`) et le pont sert `resources/ui-v2/dist` depuis le disque (`src/ui_bridge/mod.rs:381-390`). `target/debug` est donc utilisable en dev, mais **aucun exécutable `release` débridé à jour n'existe**. | **[B][C]** |
| **5** | La chaîne d'export `LS4-C` est actée comme résolue de bout en bout (§1) | **Partiellement faux (risque bloquant tu).** `LS4-C` a bien livré la cuisson LiveScene asynchrone/annulable, **mais `LOT-LS4C-REPORT.md §3.2` signale noir sur blanc qu'aucun MP4 final de composition n'a pu être produit lors de l'essai réel** : après la cuisson LiveScene, le passage de relais au rendu PixiJS échoue avec *« Le processus CEF local s'est arrêté de façon inattendue (code de sortie 2) »*. Ce point doit être qualifié/corrigé avant tout chantier UX lourd. | **[R]** |
| **6** | `preview_capture.rs` seul pose la question des clips `LiveScene` *dirty* (Volet A.5) | **Double angle mort.** **(a)** `src/editing_studio/preview_capture.rs:172, 196-223, 355-372` décode via FFmpeg `asset.path` (c'est-à-dire **l'ancien MP4 sur disque**) et renseigne seulement `unbaked_live_scene_clip_ids` dans le JSON : le PNG généré montre donc de **faux pixels périmés** après une retouche souris. **(b) Non vu par le Cloud :** côté UI WebView2, `StudioPreviewStage.svelte:641` → `previewStageModel.ts:242-259` (`captureStageFramePng`, bouton photo de l'aperçu et `studio.capturePreviewPng()`) dessine `videoRefs[layer.clipId]` sur un `<canvas>` 2D et **ignore complètement l'`<iframe>` `PreviewMotionCraftLiveLayer`** ! Même depuis l'UI ouverte, le cliché PNG photographie l'ancien MP4 caché sous l'iframe. | **[C]** |
| **7** | `Alt+Clic` est proposé tel quel pour le picking multi-calques Z-order (Volet B.3) | **Conflit direct dans le code.** `StudioPreviewStage.svelte:133` (`if (e.button === 1 \|\| (e.button === 0 && (effectivePanTool \|\| e.altKey)))`) et `PreviewTransformOverlay.svelte:96` (`if (e.button !== 0 \|\| e.altKey) return;`) capturent **déjà** `Alt + bouton gauche` dès `pointerdown` pour le panoramique (pan) du viewport ! Sans séparation `Alt+Clic` (<= 3 px) vs `Alt+Glisser` (> 3 px), le picking Z-order est mort-né. | **[C]** |
| **8** | `/api/internal/notify` aurait besoin de patchs incrémentaux car il diffuse la `composition` complète (Volet B.5) | **Faux diagnostic du goulot.** Pousser 393 Ko sur un WebSocket loopback `127.0.0.1` prend `< 1,5 ms`. Le **vrai** gaspillage dans `src/ui_bridge/mod.rs:607-610` est que `/api/internal/notify` appelle `store.list_compositions(project_id)`, qui **lit, désérialise, migre et valide les 15 chronologies du projet en SQLite (~6 Mo)** à chaque notification d'une seule chronologie juste pour faire `.find(...)` ! | **[C][K]** |

### 1.4 Vérification précise de `motionCraftLive.svelte.ts` (44 970 octets)

- **Mesure exacte :** `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` pèse **44 970 octets** (1 222 lignes), soit **30 octets sous le seuil d'avertissement** de 45 000 octets (`packaging/Invoke-MaintenanceGate.ps1:171`). **[B][C]**
- **Autopsie structurelle :** le fichier n'est pas complexe à découper. Les lignes `1` à `247` (**~6 350 octets**) ne contiennent **aucune rune Svelte `$state`** : uniquement les interfaces TypeScript (`LiveElementOverride`, `LiveSceneOverrides`, `LiveSceneLayerInfo`), `MOTION_CRAFT_COMPONENTS`, `isMotionCraftHaystack`, `normalizeOverrides`, `defaultParamsForComponent` (105 lignes de JSON statique d'exemples !) et `setNestedValue`.
- **Solution à 100 % :** extraire ces types, constantes et fonctions pures dans `resources/ui-v2/src/lib/studio/motionCraftModel.ts` (avec ré-export depuis `motionCraftLive.svelte.ts` pour zéro casse d'import). `motionCraftLive.svelte.ts` redescend instantanément à **~38 600 octets**, dégageant plus de 6 Ko de marge propre.

---

## 2. Volet A — Manipulation humaine dans l'aperçu (réalité du code & solutions à 100 %)

### 2.1 Pool de 2 iframes pré-chauffées vs vrais goulots d'étranglement à la souris

#### A. Pourquoi un cut `LiveScene` clignote aujourd'hui (et comment tomber à 0 ms sans risque RAM/horloge)
Dans `StudioPreviewStage.svelte:418-428, 822-835` et `PreviewMotionCraftLiveLayer.svelte:47-53, 102-115` **[C]** :
1. `PreviewCanvasLayers` monte et synchronise **déjà** l'élément `<video>` du MP4 cuit en arrière-plan.
2. Par-dessus (`z-index: 42`), `StudioPreviewStage` monte `PreviewMotionCraftLiveLayer` **même pendant `studio.playing === true` et même lorsque le MP4 sur disque est parfaitement à jour (`!mp4Dirty`)**, en envoyant `postMessage({ type: 'ls-seek', timeSec })` à 60 fps.
3. À chaque cut entre deux clips `LiveScene` (ex. les 7 cuts en 30,5 s du hook EP01), `liveHtml` change : `PreviewMotionCraftLiveLayer.svelte:49` passe `iframeReady = false` (`opacity: 0`), détruit le DOM de l'iframe unique, re-parse `motion-craft-stage.html` (~50,5 Ko + GSAP 3.14.2 inline) et attend `onload` (75 à 180 ms).

**Évaluation RAM & horloge d'un pool de 2 iframes dans WebView2 :** deux `<iframe sandbox="allow-scripts" srcdoc="...">` sans isolation cross-origin partagent le processus renderer principal de WebView2 (~12 à 18 Mo par iframe chargée). Le risque RAM est négligeable **si et seulement si le pool est borné strictement à 2 slots** ; le risque d'horloge est nul **si le slot de veille ne reçoit aucun `ls-seek` continu**.

**Solution exacte pour atteindre 100 % (Zéro flash au cut, Zéro charge inutile en lecture) :**
1. **Flag `mp4_dirty: bool` O(1) dans `MotionCraftClipRecipe` (`src/editing_studio/motion_craft_recipes.rs` & `motion_craft.rs`) :**
   - Ajouter `#[serde(default)] pub mp4_dirty: bool` sur `MotionCraftClipRecipe`.
   - Mettre `mp4_dirty = true` dans `embed_saved_recipe` (`motion_craft.rs:2112`, sauvegarde rapide sans cuisson) ; mettre `mp4_dirty = false` dans `recipe_from_render` et `BakedLiveScene::apply_to` (`l. 2196`).
   - Exposer `mp4Dirty: rec.mp4_dirty` dans `list_composition_live_scenes` (`l. 2145`) → `LiveSceneIndexItem.mp4Dirty` côté UI.
2. **Règle d'affichage hybride `Video-when-Clean-Playing` (`StudioPreviewStage.svelte:418`) :**
   - Quand `studio.playing === true` **et** `!liveSceneIndex[clipId]?.mp4Dirty`, **ne pas afficher l'overlay iframe** (ou le garder `opacity: 0; pointer-events: none` sans `ls-seek`) : c'est la balise `<video>` native déjà décodée par WebView2 qui joue le MP4 à 60 fps à travers les cuts (**0 ms de transition**, parité pixel garantie à SSIM >= 0,9998 par `LS4-A`).
   - Dès que `!studio.playing` (pause / scrub / édition souris) **ou** que `mp4Dirty === true` (retouche humaine non encore cuite), l'iframe prend immédiatement le relais visuel.
3. **Double-buffer ping-pong à 2 slots (`[slot0, slot1]`) dans `PreviewMotionCraftLiveLayer.svelte` :**
   - Maintenir exactement 2 slots `{ clipId: string | null, html: string | null, ready: boolean }`.
   - Le slot actif affiche le clip courant ; le slot de veille pré-monte en `visibility: hidden; pointer-events: none` le `CachedSceneBundle.html` du prochain clip `LiveScene` dans les 5 s suivantes, calé une seule fois à `timeSec = 0` au `onload` (zéro timer, zéro `ls-seek` en veille). Au franchissement du cut sur une scène *dirty* ou au scrub, bascule `activeSlot = 1 - activeSlot` en **< 2 ms**.

#### B. Les 3 vrais blocages souris actuels dans l'aperçu (invisibles dans le brief Cloud) et leur solution à 100 %

1. **Blocage 1 — Double clic obligatoire pour saisir un élément `LiveScene` ET occultation totale des calques natifs supérieurs (`StudioPreviewStage.svelte:421-427, 883`) [C] :**
   - *Cause exacte dans le code :*
     - Ligne `425` : `interactive` exige `activeLiveSceneUnderPlayhead.isSelected`. Au 1er clic sur un titre `LiveScene`, l'iframe est `pointer-events: none` : c'est `PreviewTransformOverlay` qui capte le clic et sélectionne le `VideoClip` global. Il faut un **2e clic** pour enfin attraper le titre dans l'iframe.
     - Ligne `883` : `{#if ... && !activeLiveMotionCraft?.interactive} <PreviewTransformOverlay ... /> {/if}`. **Dès que la `LiveScene` est sélectionnée, `PreviewTransformOverlay` est intégralement démonté !** Conséquence grave : tout `TextClip` (sous-titre), `GraphicClip` ou B-roll posé sur une piste **au-dessus** de la `LiveScene` devient **impossible à cliquer ou déplacer à la souris**, car l'iframe plein cadre (`z-index: 42`, `inset: 0`) intercepte 100 % des clics et un clic dans le vide de l'iframe appelle seulement `selectElement(null)` (`live-scene-runtime.js:581`) sans jamais rendre la main aux calques natifs !
   - *Solution à 100 % :*
     - Dans `StudioPreviewStage.svelte`, calculer `liveSceneZ = trackZIndex(activeLiveSceneUnderPlayhead.trackId)` et positionner `.mc-live-overlay` à `z-index: {20 + liveSceneZ}` (même échelle que `.stage-hit-box` qui utilise `z-index: {20 + box.zIndex}` dans `PreviewTransformOverlay.svelte:475` !).
     - **Ne plus jamais démonter `PreviewTransformOverlay` quand `activeLiveMotionCraft?.interactive` est vrai** : lui passer `occludedBelowZ={activeLiveMotionCraft?.interactive ? liveSceneZ : null}` pour qu'il ne rende les `.stage-hit-box` que des calques natifs situés **au-dessus** de la `LiveScene` (`box.zIndex > liveSceneZ`), tout en gardant `selectedBox` actif si un calque natif est sélectionné.
     - Rendre la `LiveScene` sous la tête de lecture directement `interactive` à l'arrêt (`!studio.playing && !trackLocked && !selectedNativeOverlayAbove`). Dans `motionCraftLive.applyRuntimeMessage` (`l. 938`), quand l'iframe émet `{ type: 'ls-select', elementId }` avec `elementId !== null`, appeler automatiquement `if (studio.selectedClipId !== this.clipId) studio.selectClip(this.clipId)` (**sélection clip + élément interne en 1 seul clic** !). Si l'utilisateur clique une zone vide de l'iframe (`!target.closest('[data-tc-id]')`), émettre `{ type: 'ls-background-click', clientX, clientY }` pour que `StudioPreviewStage` teste s'il existe un calque natif inférieur sous ce point ou désélectionne proprement (`studio.selectClip(null)`).

2. **Blocage 2 — `Ctrl+Z` / `Ctrl+Y` / `Espace` avalés par l'iframe et double pile d'annulation divergente (`live-scene-runtime.js:750`, `motionCraftLive.svelte.ts:755`) [C] :**
   - *Solution à 100 % (Unification totale de l'historique sur `studio.undoStack`) :*
     - Dans `resources/motion-runtimes/live-scene-runtime.js:750`, avant `if (!selectedId) return;`, intercepter (hors `INPUT` / `TEXTAREA` / `contenteditable="true"`) :
       - `(e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'z'` → `e.preventDefault(); postParent({ type: 'ls-host-shortcut', action: 'undo' }); return;`
       - `(e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === 'y' || (e.shiftKey && e.key.toLowerCase() === 'z'))` → `e.preventDefault(); postParent({ type: 'ls-host-shortcut', action: 'redo' }); return;`
       - `e.code === 'Space'` → `e.preventDefault(); postParent({ type: 'ls-host-shortcut', action: 'toggle_play' }); return;`
     - Dans `PreviewMotionCraftLiveLayer.svelte:81`, traiter `data.type === 'ls-host-shortcut'` en appelant `studio.undo()`, `studio.redo()` ou `studio.togglePlay()`.
     - Dans `motionCraftLive.svelte.ts`, **supprimer le *split-brain* `this.undoStack` privé** : ajouter un booléen `pendingGestureUndoPushed = false`. Au premier patch d'un geste (`patchElementOverride`, `ls-override-patch`, `ls-text-patch`, `addElement`, `removeOrHideElement`, `setParamsFromInspector`), si `!this.pendingGestureUndoPushed`, appeler `studio.pushUndo()` (qui clone `studio.activeComp` **avec l'ancienne recette embarquée**) et poser `this.pendingGestureUndoPushed = true`, remis à `false` à la fin de `saveRecipeNow()`.
     - Dans `StudioMotionWorkspace.svelte:124-135`, remplacer `motionCraftLive.undo()/redo()` par `void studio.undo()` / `void studio.redo()`. Lorsque `studio.undo()` restaure la `Composition` précédente via `studio.composition.restore`, `motionCraftLive` reçoit la révision incrémentée, compare la signature `(component, params)` : si seuls `sceneOverrides` ont changé, il pousse `ls-set-overrides` à 60 fps **sans même recharger l'iframe** ; si `params` a changé, il rafraîchit `liveHtml`. **Résultat : 1 seule vérité `Ctrl+Z` fluide entre `Montage vidéo` et `◈ Scène`, qui survit aux changements de sélection de clip !**

3. **Blocage 3 — Conflit `Alt+Clic` entre Panoramique et Picking Z-order (`StudioPreviewStage.svelte:133`) [C] :**
   - *Solution à 100 % :* voir §3.1.C ci-dessous (différer le pan `Alt+Drag` au seuil `> 3 px` et affecter `Alt+Clic <= 3 px` + menu clic droit *« Calques sous le curseur »* au cycle Z-order).

---

### 2.2 Mini-barre flottante contextuelle & Pont « Pointer & Demander à l'agent » (*Point-and-Prompt*)

1. **Mini-barre flottante contextuelle (`PreviewFloatingContextBar.svelte`) — Feu vert :**
   - S'intègre très proprement dans `StudioPreviewStage.svelte` au-dessus du cadre sélectionné (`selectedCanvasBox` pour un clip natif, ou `motionCraftLive.selectedLayer.rect` converti via `iframeScale` pour un sous-élément `LiveScene`), avec retournement automatique *en dessous* si `topPx < 44` pour ne jamais sortir du cadre, et masquage automatique dès que `studio.playing || activeDragMode !== null || editingTextClipId !== null`.
   - **5 actions directes branchées sur l'existant (zéro nouvel endpoint requis) :**
     - *Texte / Sous-élément LiveScene :* Taille (`A−`/`A+`), Couleur rapide (pastilles tokens de la chaîne), Timing (`startSec`/`durationSec`), Réinitialiser l'élément (`motionCraftLive.resetElementOverride(id)`), Masquer/Supprimer (`removeOrHideElement(id)`).
     - *Bloc LiveScene global :* `◈ Atelier Scène`, `Éclater en calques` (`unpackToNativeLayers(true)`), `Recuire MP4` (si `mp4Dirty`), `✦ Retoucher`.
     - *Image / Vidéo / B-roll natif :* `Remplacer média`, `Cadrage (Fit/Fill/Blur)`, `Réinitialiser transform`, `Couper au curseur`, `✦ Retoucher`.

2. **Pont « Pointer & Demander à l'agent » (`✦ Retoucher`) — À ajuster impérativement (Zéro nouveau canal agent parallèle !) :**
   - **Réalité du code `[C]` :** Track Content Desktop n'embarque **aucun démon LLM conversationnel interne**. Les agents actifs tournent dans l'IDE / CLI / Auto-Bridge et consomment la CLI Rust (`editing-studio corrections next <project-id> --claim <agent-id>` existe **déjà** dans `src/agent_cli/editing_studio.rs:141` !), tandis que `studio.svelte.ts:721` possède déjà `copyClipContextJson(clipId)` et que `CopilotFloatingPill.svelte` + `WorkPanel.svelte` affichent déjà les files de décisions/gouvernance.
   - **Piège à éviter :** créer un mini-chat autonome dans l'aperçu qui attendrait un démon absent laisserait des requêtes mortes.
   - **Solution à 100 % (Pont unifié `CorrectionTicket` + Presse-papiers instantané) :**
     - Cliquer `✦ Retoucher` ouvre une bulle d'instruction d'une ligne (`input` focusé, `Entrée` pour valider, `Échap` pour fermer).
     - À la validation :
       1. Prend automatiquement une capture PNG locale de la scène courante (`desktop.screenshot --zone preview` → `project/<folderId>/docs/agent-captures/point-<reqId>.png` — **chemin fichier local**, jamais de base64 lourd en JSON !).
       2. Enregistre un lot dans la file **existante** `editing_studio_corrections` (RPC `studio.corrections.submit_targeted` → lisible immédiatement par tout agent via `editing-studio corrections next <project-id> --claim <agent-id>`) **et** écrit le dernier ticket dans `project/<folderId>/production/agent-inbox/latest-targeted-edit.json`.
       3. Copie dans le presse-papiers une amorce compacte de 2 lignes prête à coller dans n'importe quel agent ouvert (Terminal du `WorkPanel`, Claude Code, Codex, Antigravity) :
          `Applique le ticket de retouche ciblée project/00000020/production/agent-inbox/latest-targeted-edit.json (clip P03, élément line-0 @ 00:07.12 : "<instruction>")`
       4. Incrémente le badge visible sur `CopilotFloatingPill` / `WorkPanel`.
     - **Schéma exact du ticket (`<= 1,2 Ko`) :** `project_id`, `composition_id`, `expected_revision`, `clip_id`, `clip_kind`, `component`, `sub_element_id`, `sub_element_rect`, `playhead_us`, `local_time_sec`, `active_human_overrides` (uniquement les clés modifiées), `snapshot_png_path`, `user_instruction`.

---

### 2.3 Survie des `humanOverrides`, verrou « Zéro boîte noire » `data-tc-*` & vérité `preview_capture.rs`

1. **Survie des `humanOverrides` dans `src/editing_studio/motion_craft.rs` (`update_motion_craft_clip_on_timeline`, l. 1632-1810) :**
   - **Faille critique découverte dans le code actuel `[C]` :**
     - *Race condition de 50 s (`l. 1635` vs `l. 1800`) :* la fonction lit `comp` en SQLite **avant** `execute_headless_render` (20 à 55 s), puis appelle `store.save_composition(&comp)` sans relecture ni retry, et **sans prendre de `ScopedZoneLease`**. Si l'humain bouge un seul curseur pendant les 45 s de rendu, la sauvegarde échoue et jette 45 s de calcul !
     - *Écrasement ou orphelins silencieux (`l. 1705-1709`) :* `req.scene_overrides.or_else(|| existing.scene_overrides)` écrase 100 % des retouches humaines si l'agent renvoie un objet `sceneOverrides` (ex. relu plus tôt via `craft-recipe`), ou laisse des clés silencieusement orphelines si l'agent a renommé un `data-tc-id` en omettant `sceneOverrides`.
   - **Solution à 100 % en 3 points :**
     1. **Acquérir `ScopedZoneLease` (`TimelineAll`) + recharger `comp` en boucle de retry (3 essais) *après* `execute_headless_render`** avant `save_composition` (même patron exact que `save_motion_craft_clip_recipe_only` l. 2046).
     2. **Exposer `humanOverridesSummary` en tête de `get_motion_craft_clip_recipe` (`craft-recipe`, l. 1595)** : liste compacte des `data-tc-id` retouchés par l'humain (`modifiedElementIds`, `addedElementsCount`) avec consigne explicite de conserver ces `data-tc-id`.
     3. **Fusion par élément + réconciliation douce dans `craft-update` :** ajouter `#[serde(default)] pub override_policy: OverrideMergePolicy` (`PreserveHuman` par défaut | `MergePatch` | `ResetAll`). En mode `PreserveHuman`, fusionner `existing.scene_overrides.elements[id]` par-dessus la base, puis confronter les clés de `elements` à la liste `domElementIds` retournée par `studio-motion-craft-render.mjs` :
        - Si `old_id` a disparu du DOM, chercher parmi les nouveaux `data-tc-id` non surchargés un candidat unique de même `data-tc-kind` et même `data-tc-label` normalisé (ou texte identique >= 80 %). Si correspondance 1:1 unique → migrer l'override vers `new_id` (`migratedOverrides`).
        - Sinon → conserver l'entrée dans un champ `orphaned_elements` de la recette, renvoyer `warnings: ["ORPHANED_HUMAN_OVERRIDE:<old_id>"]` dans la sortie JSON CLI, et afficher dans `InspectorMotionCraftTab.svelte` une bannière compacte *« 1 retouche humaine non rattachée · [Supprimer l'orphelin] »*.

2. **Verrou d'éditabilité « Zéro boîte noire » (`data-tc-*`) — Coût faible si ciblé sur les feuilles sémantiques :**
   - Les 8 composants structurés posent déjà leurs `data-tc-id`. Le verrou ne doit viser que **`custom_html`**, sans forcer l'agent à annoter 50 `<path>` décoratifs d'un fond SVG.
   - **Solution à 100 % dans `studio-motion-craft-render.mjs` (`runDomPreRenderAudit`) + `live-scene-runtime.js` :**
     - **Audit pré-rendu (`custom_html` uniquement, bloquant code 2 pour l'agent) :**
       1. `DUPLICATE_TC_ID` : refuser tout `data-tc-id` présent plus d'une fois dans le DOM (corrige aussi la limite signalée dans `LOT-LS4A-REPORT.md §8.4`).
       2. `UNEDITABLE_CUSTOM_HTML` : exiger au moins 1 `[data-tc-id]`, refuser un unique conteneur `[data-tc-id]` couvrant `> 85 %` du stage s'il contient `>= 2` sous-blocs distincts, et exiger que tout élément texte visible (`textContent.trim().length > 0`, `fontSize >= 14px`, `opacity > 0.05`) soit porté par ou contenu dans un `[data-tc-id]` de surface `< 70 %` du stage.
     - **Auto-fallback non destructif côté UI (`live-scene-runtime.js::indexSceneElements()`) :** sur une scène historique déjà stockée où un bloc texte/carte de 1er niveau n'aurait pas de `data-tc-id`, lui injecter en mémoire un attribut déterministe `data-tc-id="auto_node_<idx>"` à l'ouverture pour que l'utilisateur puisse quand même le déplacer ou le masquer à la souris.

3. **Vérité pixel à 100 % de `preview_capture.rs` ET du snapshot UI sur les clips `LiveScene` *dirty* :**
   - **Côté CLI Rust (`src/editing_studio/preview_capture.rs:355-372`) :** lorsqu'une vignette de `preview capture` tombe sur un `VideoClip` listé par `find_dirty_live_scene_clip_ids`, **ne surtout pas** décoder l'ancien MP4 ni cuire 900 images MP4 (45 s) ! Appeler un mode rapide `--single-frame-sec <media_time_sec> --out-png <temp.png>` ajouté à `studio-motion-craft-render.mjs` (1 seul chargement + 1 `seekTo(t)` + `Page.captureScreenshot` CDP = **~0,6 s** par vignette *dirty*, réutilisable pour plusieurs vignettes d'une même scène en une seule session CDP !). Le PNG de la planche contact reflète alors **exactement** les `sceneOverrides` humains, et le rapport JSON distingue `live_rasterized_clip_ids` de `unbaked_live_scene_clip_ids`.
   - **Côté UI WebView2 (`StudioPreviewStage.svelte:641`) :** lorsqu'une `LiveScene` est active à l'écran avec `mp4Dirty === true`, `handleSnapshot` / `captureFramePngBase64` doit appeler le RPC `desktop.screenshot` (`zone: "preview"`) ou demander à l'iframe une capture, au lieu de dessiner le `<video>` obsolète dans `captureStageFramePng`.

---

## 3. Volet B — Synchro bidirectionnelle Aperçu ↔ Timeline ↔ Actions Projet

### 3.1 État exact du code & spécification à 100 % des 4 briques UI

#### A. `SelectionTarget` + `hoveredTarget` bidirectionnel à 60 fps sans ré-allocation de pistes
- **Fait marquant trouvé dans `TimelineTracksArea.svelte:191` `[C]` :**
  ```svelte
  onPointerHover={(_t, ev) => handleLanesPointerMove(ev)}
  ```
  `TimelineCanvasSurface.svelte:144` exécute **déjà** `const target = hitTest(event)` à chaque `pointermove` et transmet `target` à `onPointerHover`, mais `TimelineTracksArea.svelte` le jette dans `_t` !
- **Piège de performance critique à éviter :** `canvasTracks` (`TimelineTracksArea.svelte:72`) est un `$derived(projectMontageToCanvasTracks(...))` lourd qui parcourt tous les clips, waveforms et vignettes. Si `hoveredClipId` était injecté dans `projectMontageToCanvasTracks`, chaque mouvement de souris recréerait tous les objets `CanvasTimelineTrack[]` !
- **Solution à 100 % :**
  1. Créer `resources/ui-v2/src/lib/studio/studioSelectionSync.svelte.ts` (`~3 Ko`) :
     - `selection = $state<SelectionTarget | null>(null)` (`{ compositionId, trackId, clipId, subElementId: string | null, origin: 'preview' | 'timeline' | 'inspector' | 'agent_feed' | 'diff_bar' }`)
     - `hovered = $state<{ clipId: string; subElementId: string | null; origin: 'preview' | 'timeline' } | null>(null)` — muté **uniquement sur changement d'ID** (`if (prev?.clipId === nextId && prev?.subElementId === nextSub) return;`), soit 2 à 5 transitions/s maximum.
     - `revealHalo = $state<{ clipId: string; startedAtMs: number; untilMs: number } | null>(null)`.
  2. Passer `hoveredClipId={studioSelectionSync.hovered?.clipId ?? null}` et `revealHalo={studioSelectionSync.revealHalo}` en **props directes** à `TimelineCanvasSurface.svelte` → `renderTimelineCanvas` (`timelineCanvasRenderer.ts:105`) : `drawClip` dessine un contour clair `1.5px` si `clip.id === hoveredClipId` et une lueur `accent` amortie si `clip.id === revealHalo?.clipId` (boucle `rAF` locale au `<canvas>` bornée à `900 ms`, **zéro recalcul de `canvasTracks`**).
  3. En sens inverse (`Timeline -> Aperçu`), dans `PreviewTransformOverlay.svelte:466`, ajouter `onpointerenter` / `onpointerleave` sur `.stage-hit-box` (vers `studioSelectionSync.setHovered`) et afficher une classe `.is-hovered-from-timeline` (bordure `1.5px dashed var(--accent)`) quand `studioSelectionSync.hovered?.origin === 'timeline' && studioSelectionSync.hovered.clipId === box.clipId`. Pour un sous-élément `LiveScene`, `LiveSceneTimelinePanel` et `live-scene-runtime.js` échangent `{ type: 'ls-hover', elementId }` sur transition d'élément uniquement.

#### B. `revealClipInTimeline` (auto-scroll X/Y + halo) et sens inverse `Timeline -> Aperçu`
- **Calcul exact à implémenter dans `studioSelectionSync.revealClipInTimeline(clipId, opts)` :**
  1. `StudioTimelineStrip.svelte` (et `UnifiedTimelineSurface.svelte` pour Audio/Texte/Visuels) enregistre son conteneur `.tl-tracks-scroll` (`tracksScrollEl`) via `timelineViewport.registerScrollContainer(fn)`.
  2. **Axe Y (piste) :** résoudre `clip = studio.allClips.find(c => c.clipId === clipId)`. Si sa piste est masquée par un groupe template replié ou par `hideShyTracks`, déplier le groupe ou désactiver temporairement le filtre *Shy*. Calculer `visIdx = visibleTracks.findIndex(t => t.track_id === clip.trackId)`. `topPx = visIdx * MONTAGE_TRACK_HEIGHT_PX` (`44 px`), `botPx = topPx + MONTAGE_TRACK_HEIGHT_PX`. Scroller `tracksScrollEl.scrollTop` **uniquement si** `topPx < scrollTop` ou `botPx > scrollTop + clientHeight`.
  3. **Axe X (temps) :** `leftPx = (clip.startUs / 1_000_000) * pxPerSec`, `rightPx = ((clip.startUs + clip.durationUs) / 1_000_000) * pxPerSec`, `viewW = Math.max(200, tracksScrollEl.clientWidth - headW)`, `pad = 32`. Scroller `tracksScrollEl.scrollLeft` **uniquement si hors champ** (`rightPx < scrollLeft + pad || leftPx > scrollLeft + viewW - pad`) vers `Math.max(0, leftPx - viewW * 0.25)`, puis appeler `syncHScroll()`.
  4. Déclencher `revealHalo = { clipId, startedAtMs: performance.now(), untilMs: performance.now() + 900 }`.
  5. **Appeler automatiquement `revealClipInTimeline`** : au clic d'un calque dans `PreviewTransformOverlay`, à la sélection d'un élément `LiveScene`, dans `StudioAgentDiffBar.svelte::jumpToEntry`, dans `agentControlHandler.ts::handleStudioTimeline` et depuis le fil d'actions projet.
- **Sens inverse (`Timeline -> Aperçu` quand le clip cliqué est hors `playheadUs`) :**
  - **Ne surtout pas** forcer `studio.seek(clip.startUs)` sur un simple clic timeline (cela casserait le montage NLE où l'on clique un clip lointain pour le supprimer ou copier ses attributs sans perdre la position de sa tête de lecture !).
  - **Solution NLE sans friction :**
    1. Si `studio.selectedClip` existe mais n'est pas sous `studio.playheadUs`, afficher en bas de `StudioPreviewStage` une pilule discrète non bloquante : `Clip sélectionné hors curseur (01:14.08) · [Aller au clip (F)]`.
    2. Raccourci `F` (*Match/Focus Selection*) ou clic sur la pilule → `studio.seek(clip.startUs)`.
    3. **Correction bonus pour `LiveScene` :** dans `liveSceneDoubleClick.ts`, quand l'utilisateur double-clique un clip `LiveScene` sur la timeline pour ouvrir `◈ Scène` alors que `playheadUs` est hors `[clip.startUs, clip.startUs + clip.durationUs)`, placer automatiquement `studio.seek(clip.startUs)` pour ne pas ouvrir l'atelier sur une scène figée à `t = 0` hors fenêtre !

#### C. Picking multi-calques empilés Z-order (résolution du conflit `Alt+Clic`)
- Dans `StudioPreviewStage.svelte:133`, lorsque `e.button === 0 && e.altKey && !effectivePanTool` :
  - Ne démarrer `isPanning = true` **que si le pointeur bouge de `Math.hypot(dx, dy) > 3`**.
  - Si `pointerup` survient avec `Math.hypot(dx, dy) <= 3` (**vrai `Alt+Clic` sur place**), exécuter `cyclePickAtClientPoint(e.clientX, e.clientY)` :
    1. Construire la pile ordonnée du premier plan vers l'arrière-plan de toutes les cibles contenant `(xComp, yComp)` : boîtes natives supérieures (`PreviewTransformOverlay`), sous-éléments `motionCraftLive.layers` visibles à `localTimeSec` (via leur `rect` en coordonnées scène), puis boîtes natives inférieures.
    2. Sélectionner l'élément suivant l'élément actuellement sélectionné modulo `stack.length`, et afficher un toast HUD léger `Calque 2/3 : <label>`.
  - Ajouter en complément sur clic droit dans l'aperçu un mini-menu contextuel **« Calques sous le curseur (N) »** listant chaque calque avec son icône de type et le nom de sa piste.

#### D. Les 7 bugs exacts relevés dans `agentControlHandler.ts` et ses voisins (3 Cloud + 4 nouveaux)

| # | Fichier & ligne | Bug exact constaté dans le code `[C]` | Correctif exact à 100 % |
| :--- | :--- | :--- | :--- |
| **1** | `agentControlHandler.ts:100-109` | `selected_clip_ids` valide le tableau mais appelle `studio.selectClip(ids[0])`, et **ignore un tableau vide `[]`** (ne désélectionne rien). | Si `ids.length === 0` → `studio.selectClip(null)` ; sinon `studio.setSelection(ids)` + `revealClipInTimeline(ids[0])`. |
| **2** | `agentControlHandler.ts:180-182` | `step_frames` calcule `(frames * 1_000_000) / 30` en dur. | Appeler directement `studio.stepFrame(frames)` (`studio.svelte.ts:1079` utilise déjà `fps_num / fps_den`). |
| **3** | `agentControlHandler.ts:286` | `studio_script_visuals_control` renvoie `{ status: 'applied' }` sans rien exécuter. | Basculer sur la vue `app.setStudioView('script_visuals')` et appliquer l'action au store Visuels (ou rejeter avec `ack(requestId, false, ..., 'unsupported_script_visuals_action')`, jamais un faux `applied`). |
| **4** *(nouveau)* | `agentControlHandler.ts:238` | `handleStudioSkillsControl` affecte `studio.leftTab = 'skills'` en minuscule, alors que `StudioMontageView.svelte:513` teste `'Skills'` (majuscule) → **tiroir gauche blanc/vide**, et `skillGuideModal` n'est jamais ouvert ! | Affecter `studio.leftTab = 'Skills'`, charger `await studio.loadSkillsSection(section)` et ouvrir `studio.skillGuideModal = foundSkill`. |
| **5** *(nouveau)* | `agentControlHandler.ts:204-206` | `handleStudioPanels` affecte `studio.leftTab = cmd.composition_panel` brut (valeurs Rust snake_case : `media`, `audio`, `text`, `captions`, `transitions`, `effects`, `filters`, `adjustment`, `templates`, `sequences`, `skills`). | Mapper explicitement les clés snake_case Rust vers les 11 libellés français canoniques de `COMPOSITION_PANELS` (et `'library'` → `studio.setLeftTab('Bibliothèque')`). |
| **6** *(nouveau)* | `agentControlHandler.ts:40-57` | `open_dossier` (`active_document`) et `select_document` renvoient un faux ACK `{ document: doc }` sans jamais sélectionner le document dans le store `app` / `WorkPanelDossier` ! | Ajouter `app.activeDossierDocument = doc` lu réactivement par `WorkPanelDossier.svelte`. |
| **7** *(nouveau)* | `TimelineCanvasSurface.svelte:167` & `StudioAgentDiffBar.svelte:36` | `handlePointerCancel` ne prévient pas le parent (`timelineDragActive` peut rester bloqué à `true` en vues Audio/Texte/Visuels, gelant les pushs CLI). Et `StudioAgentDiffBar.svelte:36` écrit `studio.selectedClipId = entry.clipId` sans `selectedClipIds` ni scroll timeline. | Ajouter `onDragCancel?: () => void` appelé dans `handlePointerCancel` (qui remet `studio.setTimelineDragActive(false)`), et remplacer `l. 36` de `StudioAgentDiffBar` par `studio.selectClip(entry.clipId); revealClipInTimeline(entry.clipId);`. |

---

### 3.2 Transport WebSocket (`/api/internal/notify`), garde `revision` & baux `workspace_leases`

- **Rejet des patchs JSON incrémentaux sur WebSocket :** comme démontré au §1.3 (#8), sérialiser une `Composition` de 393 Ko sur loopback `127.0.0.1` coûte `< 1,5 ms` et garantit une convergence sans état partiel corrompu.
- **Correction à 100 % en 4 gestes simples et sûrs :**
  1. **Requête SQLite unitaire dans `/api/internal/notify` (`src/ui_bridge/mod.rs:607`) :** ajouter `StudioStore::get_composition(project_id, composition_id)` (1 seul `SELECT` par clé primaire au lieu de `list_compositions` qui désérialise les 15 chronologies du projet). Gain immédiat : **15× moins de lecture/JSON côté Rust** à chaque push CLI.
  2. **Garde monotone stricte par `revision` dans `studio.svelte.ts::replaceComposition` (`l. 585`) :** dans `src/editing_studio/composition_store.rs:459-477`, `save_composition_with_transaction` incrémente `revision` de `+1` de façon strictement monotone à chaque écriture (y compris lors d'un `studio.composition.restore` d'annulation !). Ajouter donc en tête de `replaceComposition` :
     ```ts
     if (prev && prev.composition_id === next.composition_id && next.revision < prev.revision) {
       return;
     }
     ```
     Toute réponse RPC ou notification WebSocket arrivée dans le désordre est mathématiquement éliminée en 1 ligne.
  3. **Ordre de dépilage de `deferredComposition` (`StudioTimelineStrip.svelte:206-210`) :** en cas de glissement actif sur la timeline, n'appeler `studio.setTimelineDragActive(false)` qu'**après** le retour de `commitClipDragAction(d, studio)` (dans un `finally`), jamais *avant*, pour éviter qu'un push CLI différé ne s'intercale à la milliseconde entre le relâchement souris et l'envoi de `studio.mutate`.
  4. **Couverture à 100 % des baux `workspace_leases` :** extraire `TimelineWriteGuard` / `begin_timeline_write` de `src/agent_cli/editing_studio/timeline.rs:27-89` vers un module partagé `src/editing_studio/write_guard.rs` et l'appliquer aux **11 modules d'écriture restants** : `editing_studio/motion_craft.rs` (`insert_rendered_clip_into_timeline`, `update_motion_craft_clip_on_timeline`, `motion_craft_unpack.rs`) + les 10 modules CLI de `src/agent_cli/editing_studio/` (`audio_captions`, `audio_ops`, `motion_studio`, `quiz`, `recap`, `stage_director`, `subject_reframe`, `supervision`, `template`, `visual_fx`). L'utilisateur verra alors `ZoneLockShield` et `StudioAgentDiffBar` sur **100 %** des écritures agents sans exception.

### 3.3 Emplacement idéal du fil d'actions projet cliquable (zéro encombrement)

- **Ne créer aucune colonne ni barre permanente supplémentaire.**
- Dans `resources/ui-v2/src/lib/studioLiveSync.svelte.ts`, conserver un tampon circulaire `activityHistory = $state<StudioAgentActivity[]>([])` (max 20 entrées par projet, alimenté aussi par un champ optionnel `affectedClipIds?: string[]` ajouté à `notify_composition_changed_with_focus`).
- Raccorder ce tampon à un **bouton-pastille compact `⚡ Activité (N)` directement à côté du bouton existant `Suivre l'agent` (`.stage-follow-btn`) dans `PreviewHeaderBar.svelte`**, ouvrant un popover léger de 320 px : un clic sur une entrée active la chronologie cible si nécessaire, exécute `studio.seek(entry.focusTimecodeUs)`, `studio.selectClip(entry.affectedClipIds[0])` et `revealClipInTimeline(entry.affectedClipIds[0])`. Reproduire la même liste cliquable dans la section `Activité récente` déjà présente dans `WorkPanel.svelte:242` !

---

## 4. Volet C — Désengorgement de l'agent (`Agent + Scripts à variables + Plan + Skills`)

### 4.1 Mesure exacte sur disque de `.agents/skills/` et impact réel

Mesure directe effectuée en lecture seule sur `.agents/skills/` **[B][K]** :
- **56 dossiers** au total (**498 196 octets** sur disque), contenant **55 fichiers `SKILL.md`** et **1 dossier vide orphelin** (`voicebooking-voiceover`, 0 octet).
- **36 dossiers `tc-*`** (**143 130 o**) marqués `source: track-content-desktop` — soit **3 de moins** que les 39 déclarés dans `src/editing_studio/skills_export.rs:300` (synchronisation disque non relancée).
- **20 dossiers sans préfixe `tc-`** (**355 066 o**, dont `hyperframes` 129 518 o, `native-ui-ux-motion` 61 737 o, `motion-design` 60 264 o, `google-gemini-tts` 24 296 o).
- **10 doublons exacts** présents **simultanément** avec et sans `tc-` : `audio-expressive-tags`, `script-to-video-pipeline`, `search-internet-archive`, `search-open-museums-science`, `search-stock-video-public`, `search-svg-vectors-icons`, `search-web-factcheck-press`, `search-wikimedia-archives`, `search-youtube-transcripts-clips`, `web-media-research-router`.
- **Coût permanent injecté dans le prompt système :** **22 347 octets** rien que pour les blocs frontmatter YAML des 55 `SKILL.md`, ce qui provoque dès l'ouverture de session le dépassement du budget `<skills>` et l'exclusion de 31 skills globaux **[E]**.

### 4.2 Faut-il condenser en 6 routeurs de domaine compatibles `agentskills.io` ? **OUI — voici l'architecture exacte à 100 %**

Exporter 39 micro-gestes de montage (`tc-punch-in-zoom`, `tc-jump-cut-silence`, `tc-broll-insert`…) comme 39 skills racines viole l'esprit de divulgation progressive `agentskills.io`. Or le standard `agentskills.io` prévoit nativement un sous-dossier **`references/`** à l'intérieur d'un skill : **seul le frontmatter de `SKILL.md` est chargé dans le prompt système permanent ; les fiches `references/<skill_id>.md` pèsent 0 octet tant que l'agent ne les lit pas !**

**Spécification exacte dans `src/editing_studio/skills_export.rs` :**
1. **Nettoyage des doublons et orphelins :**
   - Supprimer le dossier vide `.agents/skills/voicebooking-voiceover` et les **10 dossiers doublons sans `tc-`** (mettre à jour l'unique lien `.agents/skills/audio-expressive-tags/SKILL.md` de `AGENTS.md:21` vers le routeur audio).
   - Conserver intacts les **9 vrais skills d'outillage dépôt** non générés par le catalogue Studio (`google-flow-images`, `gimp-image-treatment`, `opentoonz-character-animation`, `quiz-video-generator`, `studio-montage-depannage`, `google-gemini-tts`, `motion-design`, `native-ui-ux-motion`, `hyperframes`) en leur ajoutant `metadata.source: track-content-repo` pour clarifier définitivement la frontière avec `source: track-content-desktop`.
2. **Remplacement des 39 dossiers `tc-*` par 6 Skills Routeurs `tc-domain-*` avec fiches `references/<id>.md` :**
   - `tc-domain-pipeline-and-audit` (`script-to-video-pipeline`, `duo-dialogue-script`, `ypp-retention-anti-slop-audit`, `skill-postmortem-evolution`)
   - `tc-domain-live-scene-and-motion` (`visual-production-director`, `webgl2-transitions-luts-grade`, `frame-design-parallax-studio`, `stage-director-25d-worlds`, `split-screen-title`)
   - `tc-domain-timeline-editing` (`jump-cut-silence`, `punch-in-zoom`, `broll-insert`, `match-cut-transition`, `speed-ramp-freeze`, `split-screen-ab`, `subject-mask-behind-reframe`, `studio-catalog-subprojects-intellisearch`, `organic-affiliate-sponsor-slot`)
   - `tc-domain-voice-and-audio` (`human-voice-direction`, `gemini-tts-voice`, `audio-expressive-tags`, `audio-ducking-auto`, `audio-normalization-lufs`, `audio-sfx-placement`, `audio-silence-cleaner`, `auto-captions-transcript-edit`)
   - `tc-domain-media-research` (`web-media-research-router`, `search-stock-video-public`, `search-wikimedia-archives`, `search-internet-archive`, `search-open-museums-science`, `search-svg-vectors-icons`, `search-youtube-transcripts-clips`, `search-web-factcheck-press`)
   - `tc-domain-packaging-and-niche` (`thumbnail-studio-subject-cutout`, `niche-bootstrap-factory`)
3. Chaque routeur génère :
   - `SKILL.md` (`~1,6 Ko`, frontmatter `< 240 o`) contenant une table Markdown compacte `| Skill ID | Quand l'utiliser | Commande CLI | Fiche |` ;
   - `references/<skill_id>.md` contenant la fiche complète (`Intention`, `Quand ne pas l'utiliser`, `Consigne agent`, `Procédure détaillée`) — lisible en 1 `read_file` **sans lancer de sous-processus** (tout en gardant `editing-studio skills show <section> <id>` fonctionnel côté CLI).
   - La passe `removed_stale` de `skills_export.rs:117-146` purgera automatiquement les 36 anciens dossiers `tc-*` marqués `source: track-content-desktop` ! *(Note §6 : mettre à jour les 4 tests unitaires de `skills_export.rs:286-388` qui assertent `total_exported == 39`.)*
   - **Gain immédiat vérifiable `[K]` :** passage de **56 dossiers (22,3 Ko de frontmatter permanent)** à **15 dossiers propres (0 doublon, ~3,6 Ko de frontmatter permanent = −84 % de charge système)**, avec **0 % de perte d'information**.

### 4.3 Vraie cause de surcharge agent sur ce dépôt & arbitrage `agent resolve` / Index Recettes / *Slice-First* / MCP

**Quelle est la vraie cause de surcharge vécue par un agent local aujourd'hui ?**
Ce n'est pas un manque de commandes de découverte (`agent context`, `agent search`, `agent suggest`, `editing-studio motion craft-catalog`, `editing-studio template search` et `desktop inspect --depth summary --domains ...` **existent déjà** dans `src/agent_cli/` ! **[C]**). Les 3 vraies causes de surcharge en production EP01 sont :
1. **Les sorties monolithiques non fenêtrées de `timeline show` et `agent schema show` :**
   - `editing-studio timeline show <project> <comp>` (`src/agent_cli/editing_studio/timeline.rs:285`) imprime l'intégralité de la `Composition` (**393 Ko** pour 30,5 s d'EP01, **> 1,5 Mo** pour 9 min 18 s).
   - `agent schema show desktop-command.v1` (`src/agent_cli/schemas.rs:226`) imprime **42 816 o** d'un bloc.
2. **Une contradiction résiduelle directe dans `editing-studio motion capabilities` (`src/agent_cli/editing_studio/motion_studio.rs:124, 167-184`) `[C]` :** alors que `LS4-C` a gelé `code_motion.rs`, la commande CLI `motion capabilities` recommande **encore** `GraphicClip.box_style.code_motion` au Niveau 3 et donne `code_motion: { engine: "gsap_local" }` comme **unique exemple JSON** !
3. **Les 4 appels CLI de démarrage à froid** nécessaires pour assembler `active-planner next-mission` + `agent context` (révision active) + `motion craft-catalog` + `agent search`.

**Décisions techniques précises à 100 % sur les 4 propositions Volet C du Cloud :**

1. **Index des recettes à variables dans `agent_registry` — À ajuster (Indexer uniquement LiveScene, PAS les 261 Ko gelés !) :**
   - `template_macro.rs` (`resources/motion-template-catalog.v1.json`, 260 986 o) est **gelé** depuis `LS4-C` (`memory/agents/12-echelle-creative-agents.md:27`), et dispose déjà de `editing-studio template search` indexé en SQLite (`template_catalog_db`). Réindexer ses manifestes dans `agent_registry` inciterait les agents à utiliser un moteur gelé !
   - **Solution à 100 % :** indexer dans `agent_registry` uniquement les **9 cartes compactes `< 350 o` de LiveScene** (`mc.kinetic_stat_hero`, `mc.proportional_bar_duel`, `mc.workflow_pipeline_flow`, `mc.ui_zoom_spotlight`, `mc.clean_typo_punch`, `mc.stacked_ui_cards`, `mc.split_verdict_matrix`, `mc.chapter_card_clean`, `mc.custom_html` avec `when`, `required_params`, `optional_params`, 1 commande `craft-render`), marquer `code_motion` et `template.apply` avec `[LEGACY/GELÉ — préférer LiveScene]`, et **corriger `motion_studio.rs:124, 167-184`** pour remplacer l'exemple `code_motion` par un exemple `LiveScene` !

2. **Principe *Slice-First* — Feu vert prioritaire (ROI maximal sur EP01) :**
   - **`editing-studio timeline show <project-id> <composition-id> [--summary] [--window-sec <start:end>] [--track <track-id>] [--clip <clip-id>] [--include-recipes]`** (`timeline.rs:285`) :
     - Mode `--summary` : renvoie `revision`, `duration_sec`, `tracks` (avec compteurs de clips) et une table plate `clips: [{ clip_id, track_id, kind, start_sec, end_sec, label, live_component?, mp4_dirty? }]` sans les blobs `assets`, `keyframes` ni `motion_craft_recipes` (**~3,5 Ko au lieu de 393 Ko = −99 %**).
     - Mode `--window-sec 30:60` : filtre uniquement les clips dont `[start_us, start_us + duration_us)` intersecte `[30s, 60s]` + leurs seuls `assets` et recettes référencés.
   - **`agent schema show <id> [--action <action_name> | --pointer </$defs/...>]`** (`schemas.rs:226`) : extrait uniquement la sous-branche demandée de `desktop-command.v1` (`~1,2 Ko` au lieu de `42,8 Ko`).
   - *(Rappel : `desktop inspect` supporte **déjà** `--depth summary` et `--domains <d1,d2>` dans `src/agent_cli/desktop.rs:64-95` — aucune réécriture nécessaire, simplement le documenter dans `agent resolve`.)*

3. **`agent resolve --task "<intention>" [--project-id <id>]` (`<= 4 Ko` JSON) — Feu vert :**
   - Implémenter en pur Rust déterministe (0 appel LLM, `< 25 ms`) par composition directe de :
     1. `RuntimeContext` (`project_id`, `active_composition_id`, `expected_revision`, baux actifs sur le projet) ;
     2. `ActivePlannerStore::next_mission` condensé (`current_step_key`, `objective`, `allowed_commands`, `auto_checks`) si un plan actif existe ;
     3. Top 3 commandes `executable_now` via `agent_registry::search::execute_search(&task)` ;
     4. Top 1–2 cartes `LiveScene` ou `agent-script` correspondantes + 1–2 chemins `.agents/skills/tc-domain-*/references/<id>.md`.

4. **Façade MCP à 5 méta-outils — Maintien ferme du verdict « À reporter (Plus tard) » :**
   - Même post-`LS4-C`, la situation objective n'a pas changé : **(a)** `0` ligne MCP dans le workspace Rust, **(b)** 11 modules CLI d'écriture sans bail `ScopedZoneLease`, **(c)** crash CEF OSR code 2 à l'export complet non élucidé (`LOT-LS4C-REPORT.md §3.2`), et **(d)** 100 % des agents actifs sur ce dépôt disposent du shell local et lisent `--compact` sans payer la taxe permanente de schémas MCP dans chaque tour de conversation. Réévaluer uniquement après livraison d'EP01 à 100 % et uniquement si un client externe *sans accès shell* est requis.

---

## 5. Ordre réel des priorités face au terrain (`00000020` / EP01) & Plan redécoupé

### 5.1 Arbitrage Terrain vs Lots 1–4 : pourquoi un Micro-Lot 0 doit précéder le Test Terrain LS4

1. **Il ne faut PAS lancer les 4 gros lots Cloud avant le test terrain LS4 et la reprise d'EP01** (EP01 stagne à `30,5 s / 558,9 s`, soit **5,5 %**, depuis cinq itérations).
2. **Mais il ne faut PAS non plus lancer `LS4-FIELD-TEST-PROTOCOL.md` à froid sur `d72540a0`** sans corriger d'abord en **Micro-Lot 0 (taille S)** les deux mines que l'audit du code vient de révéler : **`Ctrl+Z` muet/divergent sur `LiveScene`** (étape #3 du protocole garantie d'échouer au sortir d'un drag !) et **qualification/correctif du code de sortie 2 de CEF OSR** sur l'export final (étapes #4 et #5 du protocole), accompagnés de l'hygiène Git (`d72540a0` a commité 12 715 lignes de backup QA !) et du build `release` débridé.
3. **Inversion stratégique des Lots Cloud 3 et 4 :** le désengorgement Agent (*Slice-First* `timeline show --summary/--window-sec` + 6 routeurs `skills_export.rs` + `agent resolve`) doit passer **AVANT** le *Point-and-Prompt* et le réconciliateur d'overrides, car c'est lui qui va diviser par 10 la consommation de contexte des agents pendant le montage des **8 min 48 s restantes d'EP01** !

### 5.2 Plan recommandé en 4 Lots + 1 Porte Terrain (Tailles, dépendances, risques)

| Ordre | Lot recommandé | Taille | Contenu exact | Dépendances & Risques |
| :---: | :--- | :---: | :--- | :--- |
| **1** | **Lot 0 — Pré-vol Terrain & Hygiène Critique** | **S** | 1. Unification `Ctrl+Z`/`Ctrl+Y`/`Space` entre iframe `LiveScene` et `studio.undoStack` (§2.1.B.2).<br>2. Les 7 correctifs `agentControlHandler.ts` + `handlePointerCancel` + `StudioAgentDiffBar` (§3.1.D).<br>3. Diagnostic & correctif du code sortie 2 CEF OSR à l'export final (`LOT-LS4C-REPORT §3.2`).<br>4. Retrait de l'index Git (`git rm --cached`) des 3 dumps `medias/00000020/qa/*.json` commités par erreur dans `d72540a0` + règle `.gitignore`, purge `%TEMP%\tc-ui-v2-capture-*`, et build `release` débridé 100 % CPU (`CODEGEN_UNITS=16`, `LTO=off`, `INCREMENTAL=true`). | Aucune dépendance. Débloque à 100 % le protocole terrain. |
| **→** | **Porte Terrain LS4 + Reprise EP01 (Acte 1)** | **Terrain** | Exécution humaine de `LS4-FIELD-TEST-PROTOCOL.md` (5–8 min) sur `00000020` (rév. 188), preuve d'un vrai MP4 final exporté, puis lancement de la production d'EP01 au-delà de `0:30`. | Validé par l'utilisateur à l'écran. |
| **2** | **Lot 1 — Synchro Aperçu ↔ Timeline & Zéro Friction Souris/Z-order** | **M** | 1. Extraction `motionCraftModel.ts` (`motionCraftLive.svelte.ts` 44,9 Ko → ~38,6 Ko) + flag `mp4_dirty` + lecture hybride `<video>`/double-buffer 2 iframes (§2.1.A).<br>2. Sélection 1-clic `LiveScene` + préservation Z-order des calques natifs supérieurs + `Alt+Clic` / menu clic droit Z-order (§2.1.B.1 & §3.1.C).<br>3. `studioSelectionSync.svelte.ts` (`SelectionTarget`, `hoveredTarget` sans recalcul de `canvasTracks`, `revealClipInTimeline` X/Y + halo 900 ms + pilule `Aller au clip (F)`).<br>4. `/api/internal/notify` en `get_composition` unitaire + garde monotone `revision` + `write_guard.rs` sur les 11 modules CLI restants + popover cliquable `⚡ Activité (20)` dans `PreviewHeaderBar`.<br>5. Capture single-frame CDP (~0,6 s) des `LiveScene` *dirty* dans `preview_capture.rs` + `desktop.screenshot` côté UI (§2.3.3). | Dépend du Lot 0. Risque principal : boucles `$effect` Svelte (couvert par `desktop:e2e`). |
| **3** | **Lot 2 — Navigation Agent « Just-in-Time » & Slice-First** | **S/M** | 1. `skills_export.rs` → 6 routeurs `tc-domain-*` + sous-fichiers `references/<id>.md` + purge des 10 doublons sans `tc-` et du dossier vide `voicebooking-voiceover` (−84 % de frontmatter permanent).<br>2. *Slice-First* : `timeline show --summary / --window-sec / --track / --clip` + `agent schema show <id> --action <variant>`.<br>3. Correction de `motion_studio.rs` (`motion capabilities` sans exemple `code_motion` gelé) + 9 cartes LiveScene compactes dans `agent_registry` + `agent resolve --task` (`<= 4 Ko`). | Indépendant de l'UI (pur Rust/CLI + `.agents/skills/`). Accélère directement la suite d'EP01. |
| **4** | **Lot 3 — Mini-Barre Flottante, Ticket `✦ Retoucher` & Survie `humanOverrides`** | **M** | 1. `PreviewFloatingContextBar.svelte` (5 actions rapides natives / LiveScene).<br>2. Bouton `✦ Retoucher` déposant un `CorrectionTicket` dans `editing_studio_corrections` + `latest-targeted-edit.json` + presse-papiers + capture PNG locale (§2.2.2).<br>3. Correction de la race condition de 50 s dans `craft-update`, `humanOverridesSummary` dans `craft-recipe`, fusion/migration `PreserveHuman` + signalement d'orphelins, et verrou `UNEDITABLE_CUSTOM_HTML` / `DUPLICATE_TC_ID` (§2.3.1 & §2.3.2). | Dépend du Lot 1 (s'appuie sur `SelectionTarget` et le Z-order propre). |

### 5.3 Cinq Anti-Priorités absolues (ce qu'il ne faut SURTOUT PAS coder maintenant)

1. **NE PAS coder de patchs JSON différentiels sur `/api/internal/notify`** (`get_composition` unitaire + garde `revision` monotone + fin de drag propre règle 100 % du besoin sans risque de corruption d'état).
2. **NE PAS coder de serveur/façade MCP** tant qu'EP01 n'est pas terminé et qu'aucun client externe sans shell n'est branché.
3. **NE PAS indexer les 261 Ko de `motion-template-catalog.v1.json` dans `agent_registry`** (`template_macro.rs` est gelé ; seules les 9 cartes `LiveScene` doivent remonter).
4. **NE PAS créer un salon de chat LLM parallèle dans l'aperçu** pour le *Point-and-Prompt* (utiliser la file `editing_studio_corrections` existante + fichier inbox projet + presse-papiers).
5. **NE PAS lancer de découpage massif de `composition.rs` (153 Ko) ou `timeline_edit.rs` (137 Ko)** avant la livraison complète des 9 min 18 s d'EP01.

---

## 6. Risques de régression & garde-fous `desktop:e2e`

### 6.1 Fichiers et invariants les plus sensibles

1. **`StudioPreviewStage.svelte` & `StudioTimelineStrip.svelte` (risque n°1 : boucles réactives `$effect` et re-projections 60 fps) :**
   - *Invariant :* `hoveredTarget` ne doit **jamais** être lu à l'intérieur de `projectMontageToCanvasTracks` (`TimelineTracksArea.svelte:72`) ni déclencher d'appel RPC WebSocket. Tout `$effect` lisant et écrivant un store voisin doit isoler ses lectures sous `untrack` (leçon de `56ec482a` sur `InspectorProjectDetails.svelte`).
   - *Invariant pont Rust (`src/ui_bridge/handlers.rs`) :* toute nouvelle méthode RPC de lecture qui renvoie `composition` dans son payload **doit** se terminer par `.state` (ex. `studio.targeted_edits.state`), sinon le pont diffuse `studio.composition.updated` en boucle infinie (`memory/2026-12-24/studio-montage-bugs-e2e.md`).
2. **`motionCraftLive.svelte.ts` (44 970 o) :**
   - *Invariant :* extraire `motionCraftModel.ts` **avant** toute modification fonctionnelle ; conserver `hasUnsavedEdits` (`saving || saveTimer !== null`) qui protège la saisie en cours contre les relectures silencieuses (`l. 536`), et pousser `studio.pushUndo()` **une seule fois par rafale debouncée de 200 ms** (`pendingGestureUndoPushed`), jamais à chaque pixel de `pointermove` ni à chaque frappe clavier.
3. **`studio.svelte.ts` (`replaceComposition` & `deferredComposition`) :**
   - *Invariant :* la garde `next.revision < prev.revision` ne doit s'appliquer qu'à **égalité de `composition_id`** (`prev.composition_id === next.composition_id`), et `studio.composition.restore` (utilisé par `undo`/`redo`) passe bien car SQLite lui attribue `stored_revision + 1` (`composition_store.rs:471`).
4. **`src/editing_studio/skills_export.rs` :**
   - *Invariant de tests existants :* les 4 tests unitaires des lignes `286-388` assertent explicitement `report.total_exported == 39` et vérifient la présence des dossiers `tc-ypp-retention-anti-slop-audit` et `tc-thumbnail-studio-subject-cutout`. Le Lot 2 devra adapter ces tests au contrat `6 routeurs + 39 fichiers references/<id>.md` tout en préservant le test `sync_prunes_stale_tc_dirs_but_preserves_foreign_user_skills` (`l. 351`).

### 6.2 Six scénarios E2E à ajouter à `native/track-content-desktop/tests/ui-v2-studio.e2e.mjs` (au-dessus des 31/31 actuels)

1. **`e2e-ls-undo-unified` :** sélectionner un clip `LiveScene`, glisser un élément `[data-tc-id]` dans l'iframe, envoyer `Ctrl+Z` **sans quitter le focus de l'iframe** → vérifier que la position revient à l'origine, que `Composition.revision` avance proprement, puis cliquer l'en-tête de la timeline en vue `Montage vidéo` et envoyer `Ctrl+Y` → vérifier que la retouche est rétablie.
2. **`e2e-ls-zorder-native-above` :** poser une `LiveScene` sur Piste 1 et un `TextClip` natif sur Piste 2 au même timecode ; sélectionner la `LiveScene` (iframe interactive montée), puis cliquer le `TextClip` dans l'aperçu → vérifier que `studio.selectedClipId` bascule sur le `TextClip` (non occulté par l'iframe).
3. **`e2e-reveal-in-timeline-xy` :** créer 10 pistes et un clip à `45 s` sur la piste 9 (hors champ X et Y au scroll `(0, 0)`), cliquer le clip dans l'aperçu (ou via `studio_timeline`) → vérifier que `.tl-tracks-scroll.scrollTop > 0` et `.scrollLeft > 0` rendent le clip visible dans le viewport.
4. **`e2e-agent-control-7-fixes` :** sur une composition à `24 fps`, envoyer `selected_clip_ids: [c1, c2]`, `step_frames: 24`, `studio_panels: { composition_panel: 'effects' }` et `studio_skills_control: { action: 'open_guide', skill_id: '...' }` → vérifier `selectedClipIds.length === 2`, `playheadSec === 1.0`, l'ouverture de l'onglet `'Effets'` puis `'Skills'` (non vide) et de la modale guide.
5. **`e2e-revision-monotonic-and-pointercancel` :** déclencher `pointercancel` pendant un début de drag sur `TimelineCanvasSurface`, pousser une mise à jour CLI (`rev N+1`), puis injecter une réponse retardée (`rev N`) → vérifier que `rev N+1` s'affiche immédiatement (drag non bloqué) et n'est jamais écrasée par `rev N`.
6. **`e2e-hover-zero-rpc` :** balayer la souris sur 15 clips de la timeline et de l'aperçu pendant 2 secondes en écoutant `Network.webSocketFrameSent` → vérifier `0` appel RPC émis par le survol bidirectionnel.

---

## 7. Résumé exécutif — Tableau décisionnel final

| Brique proposée (ou correctif identifié par l'audit) | Verdict | Lot cible | Justification tranchée en 1 ligne |
| :--- | :---: | :---: | :--- |
| **Unification `Ctrl+Z` / `Ctrl+Y` / `Espace` iframe `LiveScene` ↔ `studio.undoStack`** | **Feu vert (Urgent)** | **Lot 0** | Aujourd'hui cassé à la souris (focus avalé par l'iframe + `saveRecipeNow` hors `studio.undoStack`), ferait échouer l'étape #3 du test terrain. |
| **Qualification & correctif crash CEF OSR (code 2) à l'export final + build `release` débridé** | **Feu vert (Urgent)** | **Lot 0** | Bloquant signalé dans `LOT-LS4C-REPORT §3.2` : à lever avant de valider les étapes #4 et #5 du test terrain. |
| **Nettoyage Git des 3 dumps QA `medias/00000020/qa/*.json` commités par `d72540a0`** | **Feu vert (Urgent)** | **Lot 0** | `d72540a0` a indexé par erreur 12 715 lignes de backup JSON dans Git (+ `.gitignore` à verrouiller). |
| **7 correctifs `agentControlHandler.ts` + `handlePointerCancel` + `StudioAgentDiffBar`** | **Feu vert (Urgent)** | **Lot 0** | Petits correctifs déterministes (multi-sélection, FPS réel, casse `'Skills'`, mapping panneaux FR, dossier, cancel drag). |
| **Extraction `motionCraftModel.ts` hors de `motionCraftLive.svelte.ts` (44 970 o)** | **Feu vert** | **Lot 1** | Déplace ~6,3 Ko de constantes/types purs sans `$state` et ramène le store à ~38,6 Ko avant évolution. |
| **Pool de 2 iframes `LiveScene` + drag optimiste** | **À ajuster** | **Lot 1** | Le drag est *déjà* 100 % optimiste ; ajouter `mp4_dirty` pour lire le `<video>` natif à 0 ms en lecture propre et limiter le ping-pong 2 iframes à la pause et aux scènes *dirty*. |
| **Sélection 1-clic `LiveScene` & respect du Z-order des calques natifs supérieurs** | **Feu vert** | **Lot 1** | Corrige le vrai goulot souris actuel où l'iframe plein cadre (`z-index: 42`) démontait `PreviewTransformOverlay` et bloquait les sous-titres/B-rolls supérieurs. |
| **`SelectionTarget` + `hoveredTarget` bidirectionnel 60 fps** | **À ajuster** | **Lot 1** | Brancher le `target` déjà calculé par `TimelineCanvasSurface` (ignoré en `_t`), mais passer `hoveredClipId` hors de `projectMontageToCanvasTracks` pour zéro ré-allocation. |
| **`revealClipInTimeline` (auto-scroll X/Y hors champ + halo 900 ms + pilule `Aller au clip`)** | **Feu vert** | **Lot 1** | Comble le manque majeur de navigation Aperçu ↔ Timeline sans déplacer brutalement la tête de lecture au simple clic timeline. |
| **Picking multi-calques empilés Z-order (`Alt+Clic` / menu clic droit)** | **À ajuster** | **Lot 1** | Différer le pan `Alt+Glisser` à `> 3 px` dans `StudioPreviewStage.svelte:133` pour libérer `Alt+Clic` sur place + ajouter le menu clic droit *« Calques sous le curseur »*. |
| **Vérité `preview_capture.rs` & snapshot UI sur clips `LiveScene` *dirty*** | **Feu vert** | **Lot 1** | Rasterisation single-frame CDP (~0,6 s) des seules vignettes *dirty* dans `preview_capture.rs` + `desktop.screenshot` côté UI (sans cuire un MP4 entier). |
| **Patchs JSON incrémentaux sur `/api/internal/notify` (`src/ui_bridge/mod.rs`)** | **À rejeter** | — | Over-engineering risqué (< 1,5 ms en loopback) ; remplacer `list_compositions` (15 chronologies) par `get_composition` unitaire + garde monotone `next.revision < prev.revision`. |
| **Extension des baux `workspace_leases` (`write_guard.rs`) aux 11 modules CLI restants** | **Feu vert** | **Lot 1** | Garantit le bouclier `ZoneLockShield` et les checkpoints `StudioAgentDiffBar` sur 100 % des écritures CLI (dont `motion_craft.rs`). |
| **Fil d'actions projet cliquable (`revealClipInTimeline` + `seek`)** | **À ajuster** | **Lot 1** | Aucun nouveau panneau permanent : anneau de 20 entrées dans `studioLiveSync` ouvert en popover depuis `PreviewHeaderBar` (`⚡ Activité`) et repris dans `WorkPanel`. |
| **Condensation `.agents/skills/` en 6 routeurs `tc-domain-*` + `references/<id>.md`** | **Feu vert** | **Lot 2** | Réduit le frontmatter permanent de 22,3 Ko (56 dossiers, 10 doublons) à ~3,6 Ko (15 dossiers propres, −84 %) en 100 % conformité `agentskills.io`. |
| **Indexation des recettes à variables dans `agent_registry`** | **À ajuster** | **Lot 2** | Indexer uniquement les 9 cartes `LiveScene` (`< 350 o`) et retirer l'exemple `code_motion` de `motion_studio.rs`, **sans** réindexer les 261 Ko de `template_macro` gelé. |
| **Lectures *Slice-First* (`timeline show --summary/--window-sec`, `agent schema --action`)** | **Feu vert** | **Lot 2** | Réduit une inspection timeline de 393 Ko–1,5 Mo à ~3,5 Ko (−99 %), gain immédiat pour monter les 8 min 48 s restantes d'EP01. |
| **Point d'entrée `agent resolve --task "<intention>"` (`<= 4 Ko`)** | **Feu vert** | **Lot 2** | Remplace 4 appels CLI à froid par 1 synthèse Rust déterministe (`< 25 ms`) croisant Plan actif, `RuntimeContext`, `LiveScene` et fiches `references/`. |
| **Mini-barre flottante contextuelle sur l'aperçu (`PreviewFloatingContextBar`)** | **Feu vert** | **Lot 3** | Forte accélération UX type Canva/Figma en réutilisant strictement les mutations existantes, surtout sur écrans `< 1220 px`. |
| **Pont « Pointer & Demander à l'agent » (*Point-and-Prompt* `✦ Retoucher`)** | **À ajuster** | **Lot 3** | Zéro nouveau canal de chat : déposer un ticket structuré + capture PNG locale dans la file `editing_studio_corrections` existante + presse-papiers + badge `WorkPanel`. |
| **Survie/réconciliation des `humanOverrides` + fix race 50 s de `craft-update`** | **Feu vert** | **Lot 3** | Recharger `comp` *après* le rendu headless sous bail, exposer `humanOverridesSummary` et fusionner/migrer `PreserveHuman` avec alerte explicite d'orphelins. |
| **Verrou d'éditabilité « Zéro boîte noire » (`data-tc-*`)** | **À ajuster** | **Lot 3** | Bloquer `DUPLICATE_TC_ID` et les textes visibles non annotés sur `custom_html` uniquement (sans exiger `data-tc-id` sur chaque `<path>` décoratif) + fallback `auto_node_<idx>` en UI. |
| **Façade MCP à 5 méta-outils** | **À reporter** | Plus tard | Maintien du verdict Round 1 : inutile pour les agents locaux à accès shell, à reconsidérer uniquement après clôture des baux CLI, de l'export CEF et d'EP01. |
