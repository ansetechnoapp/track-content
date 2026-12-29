# Brief d'Architecture Cloud -> Agent Local — Sort de « Éclater en calques », Modèle CapCut (`Grouper / Séparer`) & Édition Directe des Scènes HTML/GSAP/Three.js (`LiveScene`)

- **Date :** 2026-12-29
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `272ec8c5` (`dirtyCount: 0`, `appRunning: false`).
- **Mode demandé à l'agent local :** **LECTURE SEULE STRICTE + AUDIT APPROFONDI + AVIS INDÉPENDANT** (0 modification de code source, 0 build `cargo`/`pnpm`, 0 `git commit` ; **seul fichier à créer** : `backend/desktop/docs/architecture-review/UNPACK-LAYERS-AND-LIVESCENE-LOCAL-OPINION.md`).

---

## 1. Contexte utilisateur & problème vécu (ce qui motive cette revue)

L'utilisateur a comparé en vidéo deux expériences réelles :
1. **Dans CapCut :** les éléments (vidéo, images, stickers, textes) sont **dès le départ** posés en calques natifs indépendants sur la timeline. Il n'existe aucun bouton « Éclater en calques » : la seule mécanique de structure quotidienne est **Grouper (`Ctrl+G`) ↔ Séparer / Dissocier (`Ctrl+Maj+G`)** (et optionnellement *Clip combiné*). Cliquer un élément sur le lecteur permet de le manipuler immédiatement sans conversion.
2. **Dans Track Content Desktop (test réel sur le pilote BenchLab EP01) :** en cliquant sur **`Éclater en calques`** (`PreviewFloatingContextBar.svelte:163` / `InspectorMotionCraftTab.svelte:397`) sur des scènes `proportional_bar_duel`, `clean_typo_punch` ou `workflow_pipeline_flow`, l'utilisateur subit **3 défauts majeurs** :
   - **Textes dédoublés / superposés à l'écran :** `PreviewFloatingContextBar.svelte:163` appelle `motionCraftLive.unpackToNativeLayers(true)` et `MotionCraftUnpackRequest.keep_source_clip` vaut `true` par défaut (`motion_craft_unpack.rs:36-45`). Le bloc source reste visible dessous pendant que les `TextClip` éclatés apparaissent par-dessus.
   - **Perte brutale de fidélité visuelle :** sur `proportional_bar_duel`, `workflow_pipeline_flow`, `split_verdict_matrix` ou `custom_html`, l'éclatement perd les barres animées, connecteurs, cartes CSS/SVG et courbes GSAP, pour ne poser que des `TextClip` plats (voire un unique texte fallback `"Scène HTML / GSAP Libre"` sur `CustomHtml`, `motion_craft_unpack.rs:1066-1085`) qui finissent parfois empilés au centre.
   - **Explosion de pistes éphémères :** `push_text()` (`motion_craft_unpack.rs:125-169`) crée une nouvelle piste par bloc nommée `MC · <10 premiers caractères>` et l'insère tout en haut (`prepend: true`), polluant la timeline de pistes jetables.

### Tension centrale exprimée par l'utilisateur
L'utilisateur se pose deux questions fondamentales :
1. **Pourquoi « Éclater en calques » existe-t-il ?** Ne vaudrait-il pas mieux le retirer et avoir directement les éléments accessibles dans la timeline avec un simple **Grouper / Séparer** comme CapCut ?
2. **Confusion sur HTML / GSAP / Three.js :** l'utilisateur pensait que les agents IA obtenaient leurs meilleurs résultats motion vidéo grâce à **HTML / CSS / SVG / GSAP / Three.js** (approche HyperFrames absorbée en natif) *tout en pouvant éditer ce travail facilement dans le Studio*. Face aux limites de « Éclater en calques », il se demande s'il s'est trompé et si l'édition humaine fluide de scènes HTML/GSAP/Three.js est réellement possible.

---

## 2. État vérifié du dépôt (`main @ 272ec8c5`)

Points vérifiés en lecture seule par le Cloud avant envoi :
- **Module d'éclatement (Voie 1) :**
  - `backend/desktop/src/editing_studio/motion_craft_unpack.rs` (57 599 o, 1 457 lignes) : `MotionCraftUnpackRequest` (`keep_source_clip: true` par défaut, `group_layers: false`), `allocate_free_track()` (`1..=16`), `push_text()` (`MC · <snippet>`, `prepend: true`), `unpack_recipe_into_composition()` (crée `ClipTransformGroup` si `group_layers`, **pas** `linked_clip_groups`), `unpack_motion_craft_clip_on_timeline()`.
  - `backend/desktop/src/ui_bridge/studio_motion_craft.rs` : route RPC `"studio.motion.craft.unpack_layers"` -> `handle_unpack_layers`.
  - `backend/desktop/src/agent_cli/editing_studio/motion_studio.rs` : commande CLI `"editing-studio motion craft-unpack <request.json>"` et `creative_ladder` (Niveau 1 Natif, Niveau 2 `VectorRig v1`, Niveau 3 `LiveScene / Motion Craft` 9 composants dont `custom_html`, `code_motion` gelé).
  - `backend/desktop/schemas/studio-motion-craft-unpack-request.v1.schema.json`.
- **Entrées UI de « Éclater en calques » & « Recuire MP4 » :**
  - `frontend/desktop-ui/src/components/studio/preview/PreviewFloatingContextBar.svelte:159-167` : en mode `'scene'`, affiche `◈ Atelier Scène`, `Éclater en calques` (`unpackToNativeLayers(true)`), et `Recuire MP4` si `motionCraftLive.mp4Dirty`.
  - `frontend/desktop-ui/src/components/studio/inspector/InspectorMotionCraftTab.svelte:390-401` : section repliable `Conversion en pistes natives (Voie 1)` avec `keepSourceOnUnpack = true` et bouton `Éclater en pistes natives`.
  - `frontend/desktop-ui/src/lib/studio/motionCraftLive.svelte.ts` (38 022 o, 966 lignes) : `unpackToNativeLayers(keepSourceClip = true)` appelle `studio.motion.craft.unpack_layers` avec `groupLayers: false`.
- **Groupement & conteneurs existants (coexistence de 4 concepts) :**
  - `linked_clip_groups` (`Grouper Ctrl+G` / `Séparer Ctrl+Maj+G`), déjà présent dans `TimelineContextMenu.svelte:451-457` mais actuellement **enfoui** dans le sous-groupe repliable `<details>Audio, Attributs & Avancé</details>` !
  - `ClipTransformGroup` (parenting / Null Objects dans `composition.rs` et utilisé par `motion_craft_unpack.rs:1174`).
  - `TemplateInstanceMetadata` (gabarits déclaratifs repliables `is_collapsed` dans `composition.rs:85-115`).
  - `studio_subprojects` (`backend/desktop/src/editing_studio/subprojects.rs`) : snapshots réutilisables SQLite réinsérés à plat (pas de vrai clip combiné ouvrable en double-clic).

---

## 3. Décision & proposition préliminaire du Cloud (à challenger sans complaisance)

Le Cloud a clarifié auprès de l'utilisateur que **HTML/CSS/SVG/GSAP/Three.js reste bien le meilleur moteur pour que les agents produisent du motion design de haut niveau**, et que l'impasse n'est **pas** HTML/GSAP mais la rustine **« Éclater en calques »** (traduction destructive HTML → `TextClip`/`GraphicClip` plats).

### Proposition Cloud soumise à ton arbitrage (Option C — « CapCut × LiveScene »)
1. **Supprimer définitivement « Éclater en calques »** (UI + flux par défaut) et **retirer le bouton manuel `Recuire MP4`** de `PreviewFloatingContextBar.svelte` (cuisson 100 % silencieuse/auto à l'export et avant capture agent).
2. **Séparation stricte en 2 familles claires (zéro zone grise) :**
   - **Montage standard** *(B-roll, images, titres simples, sous-titres, voix, musique, SFX)* → posé **directement à plat en vrais clips natifs** sur des pistes stables par rôle (`Fond`, `Médias`, `Textes`, `Audio/SFX`), avec **Grouper (`Ctrl+G`) / Séparer (`Ctrl+Maj+G`)** remonté au 1er niveau du clic droit (façon CapCut).
   - **Motion Design / Data-Viz / Schémas / UI / 3D** *(généré par les agents en HTML/CSS/SVG/GSAP/Three.js)* → reste un **bloc `LiveScene` vivant** (jamais traduit en `TextClip` plats), manipulable en **1 clic dans l'aperçu** (`sceneOverrides`, 60 fps) et dépliable en **sous-pistes temporelles** calées sur la voix off (façon Clip Combiné).
3. **Verrouiller l'éditabilité à la source côté agent** (contrat `data-tc-id` / `data-tc-start` / `data-tc-duration` + `window.__tcSeek(t)` + survie des `sceneOverrides` humains).

---

## 4. Toutes les possibilités & cas de figure sur lesquels le Cloud demande ton avis

L'utilisateur demande explicitement d'étudier **toutes les possibilités, tous les cas de figure et les conseils francs** avant d'engager des travaux. Inspecte le dépôt en lecture seule et challenge notre proposition sur ces **7 axes précis** :

### Axe 1 — Comparatif honnête des 4 architectures possibles (avantages, limites réelles, coût, risques)
Évalue et compare franchement ces 4 options (ou propose une 5e voie si tu vois mieux dans le code réel) :
- **Option A — Garder & réparer « Éclater en calques » :** corriger `keepSourceClip` (masquer/désactiver ou remplacer la source), pistes par rôle, lier via `linked_clip_groups`, améliorer la conversion. *Est-ce viable ou structurellement condamné dès qu'il y a du SVG/CSS/GSAP/Three.js ?*
- **Option B — Tout basculer en calques natifs éclatés par défaut (`Composition` + WebGL 2 / `VectorRig`) :** enrichir `GraphicClip`/`TextClip`/animations déclaratives pour éliminer Motion Craft HTML sur les 8 composants (et ne garder le HTML que pour `custom_html`, ou plus du tout). *Quel effort réel dans `composition.rs`, `scene-engine/`, `webgl2Compositor.ts` et `native_export/` ? Est-ce réaliste sans nuire à la qualité visuelle des agents ?*
- **Option C — Recommandation Cloud : Supprimer « Éclater en calques » + 2 mondes propres (`Natif à plat + Grouper/Séparer CapCut` vs `LiveScene HTML/GSAP/Three.js` éditable en 1 clic + Atelier Scène).** *Quels sont les vrais points faibles ou frictions résiduelles de cette Option C dans le code actuel ?*
- **Option D — Option C + « Sous-pistes LiveScene dépliables inline dans la timeline principale » (`▸` sur le bloc dans `<TimelineCanvasSurface>`) :** au lieu d'obliger à changer d'écran vers `Motion & Vector` (`LiveSceneTimelinePanel.svelte`), un chevron `▸` directement sur le clip `LiveScene` dans `Montage vidéo` déplierait ses éléments `data-tc-id` comme des sous-lignes temporelles manipulables directement sous la piste principale (tout en gardant le rendu HTML/GSAP/Three.js 100 % intact !). *Faisabilité réelle dans `montageTimelineAdapter.ts` / `timelineCanvasRenderer.ts` / `timelineDrag.ts` ? Est-ce meilleur ou plus complexe qu'un tiroir / Atelier dédié ?*

### Axe 2 — Cas par cas des 9 composants Motion Craft (`motion_craft.rs`)
Inspecte les 9 composants réels (`KineticStatHero`, `ProportionalBarDuel`, `WorkflowPipelineFlow`, `UiZoomSpotlight`, `CleanTypoPunch`, `StackedUiCards`, `SplitVerdictMatrix`, `ChapterCardClean`, `CustomHtml`) :
- Lesquels doivent **impérativement** rester en `LiveScene` HTML/GSAP/Three.js ?
- Y en a-t-il parmi eux (ex. `CleanTypoPunch`, `ChapterCardClean`, ou `UiZoomSpotlight` simple) qui **mériteraient en réalité d'être générés nativement en clips groupés `Ctrl+G`** par défaut, ou vaut-il mieux garder les 9 unifiés sous `LiveScene` ?
- Comment se comporte **Three.js / WebGL / Canvas 2D** à l'intérieur d'un `custom_html` face à `live-scene-runtime.js` (sélection souris, `data-tc-id`, `sceneOverrides`, export `NativeUnified`) ? Dis franchement ce qui **est** éditable à la souris sur Three.js vs ce qui ne peut être édité que via paramètres/inspecteur/agent (`✦ Retoucher`).

### Axe 3 — Audit réel de l'état actuel de `LiveScene` à l'écran (pourquoi l'utilisateur n'a PAS ressenti que LiveScene suffisait)
Inspecte le code live (`PreviewMotionCraftLiveLayer.svelte`, `PreviewFloatingContextBar.svelte`, `PreviewTransformOverlay.svelte`, `StudioPreviewStage.svelte`, `motionCraftLive.svelte.ts`, `LiveSceneTimelinePanel.svelte`, `LiveSceneLayersPanel.svelte`, `LiveSceneElementInspector.svelte`, `live-scene-runtime.js`) :
- Qu'est-ce qui fonctionne **déjà très bien** aujourd'hui en 1 clic sur une `LiveScene` dans `Montage vidéo` ?
- Qu'est-ce qui **coince encore concrètement** (latence, double vérité MP4 vs iframe, `Recuire MP4`, détection de clics, sélection de groupe vs sous-élément, `Split`/`Trim`/`Ctrl+Z`, bascule vers `◈ Atelier Scène`, absence de chevron timeline) et qui a poussé l'utilisateur à cliquer sur `Éclater en calques` par réflexe ?

### Axe 4 — Modèle CapCut (`Grouper Ctrl+G / Séparer Ctrl+Maj+G`) & les autres mécanismes de décomposition/groupement
Inspecte `composition.rs`, `timeline_edit.rs`, `TimelineContextMenu.svelte`, `timelineShortcuts.ts`, `subprojects.rs`, `image_sequencer.rs`, `quiz_clip.rs`, `frame_studio/` :
- Comment fonctionne exactement `linked_clip_groups` aujourd'hui (déplacement, trim, split, suppression, sélection dans l'aperçu vs timeline, affichage visuel sur `<TimelineCanvasSurface>`) ? Qu'est-ce qu'il manque pour atteindre la simplicité exacte de CapCut ?
- Comment clarifier la coexistence entre `linked_clip_groups` (`Grouper`), `ClipTransformGroup` (Null / Parenting), `TemplateInstanceMetadata` et `studio_subprojects` (Clip combiné) sans casser l'existant ?
- Faut-il aussi toucher aux autres « décompositions » du repo (`image_sequencer`, `quiz_clip`, `frame_studio`) ou les laisser strictement hors périmètre ?

### Axe 5 — Impact Export (`NativeUnified`), Performances & Rétrocompatibilité
Inspecte `native_export/` (`span_compiler.rs`, `osr_composite.rs`, `mod.rs`), `preview_capture.rs`, `parity_contract_tests.rs`, `ui-rpc-methods.v1.json`, `agent_registry/` et les compositions/projets existants :
- Si on retire `Éclater en calques` de l'UI, faut-il supprimer complètement `motion_craft_unpack.rs` + RPC `studio.motion.craft.unpack_layers` + CLI `craft-unpack`, ou les **déprécier proprement** / les retirer partout d'un coup (impact sur `parity_contract_tests.rs`, `no_unprotected_commands.rs`, schémas, tests) ?
- Que deviennent les projets existants (notamment le pilote `00000020` BenchLab) qui contiennent déjà des pistes `MC · ...` ou des clips `mcl_*` ?
- Quel est le coût réel en RAM / latence / export d'une timeline contenant beaucoup de `LiveScene` vs des clips natifs, et quelles règles de routage donner aux agents (`visual_production_director`, `storyboard`, `creative_ladder`) ?

### Axe 6 — Tous les cas limites (edge cases) à anticiper avant de coder
Liste tous les cas pièges possibles (ex. : clip `LiveScene` coupé en deux avec `Ctrl+B` ; élément texte ajouté par l'humain dans une `LiveScene` ; chevauchement d'un clip natif *au-dessus* d'une `LiveScene` dans l'aperçu ; clic dans l'aperçu quand plusieurs clips sont groupés avec `Ctrl+G` ; sélection d'un sous-élément HTML et synchronisation avec le Chat `[@clip:...]` ; mode `Point-and-Prompt` `✦ Retoucher` ; pistes verrouillées / baux `workspace_leases` ; `Ctrl+Z` unifié).

### Axe 7 — Ta recommandation tranchée & feuille de route pragmatique
Donne **ton arbitrage franc** (même s'il contredit ou nuance le Cloud sur un point !), tes conseils directs à l'utilisateur, et le découpage en lots le plus rentable et sans régression (fichiers exacts, tailles actuelles, risques et garde-fous).

---

## 5. Format du Rapport de Retour Attendu

Écris ton rapport factuel et structuré dans :
`backend/desktop/docs/architecture-review/UNPACK-LAYERS-AND-LIVESCENE-LOCAL-OPINION.md`

Contraintes :
- **Mode LECTURE SEULE STRICTE** sur le code source (0 modification de fichier existant, 0 build, 0 test, 0 commit).
- Preuves sourcées `fichier:ligne` vérifiées directement sur `main @ 272ec8c5`.
- Structure recommandée :
  1. `## 0. Verdict direct & réponse franche à l'utilisateur (HTML/GSAP/Three.js + Éclater en calques)`
  2. `## 1. Autopsie vérifiée de « Éclater en calques » et de LiveScene dans le code live`
  3. `## 2. Comparatif des possibilités (Options A, B, C, D + éventuelle variante)`
  4. `## 3. Cas par cas : 9 composants Motion Craft, Three.js, natif vs LiveScene`
  5. `## 4. Modèle CapCut (Grouper / Séparer), pistes par rôle & coexistence des 4 mécanismes de groupement`
  6. `## 5. Tous les cas de figure & pièges (edge cases, export NativeUnified, rétrocompatibilité, agents/skills)`
  7. `## 6. Recommandation finale, conseils & plan d'exécution proposé (lots & fichiers exacts)`
