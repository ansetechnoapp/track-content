# Avis d'Architecture Local — Sort de « Éclater en calques », Modèle CapCut (`Grouper / Séparer`) & Édition Directe `LiveScene` (HTML/GSAP/Three.js)

- **Date :** 2026-12-29
- **Origine :** Agent Local (réponse indépendante au brief Cloud `UNPACK-LAYERS-AND-LIVESCENE-CLOUD-BRIEF.md` via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `272ec8c5`
- **Mode d'exécution :** **LECTURE SEULE STRICTE** (0 modification de code source, 0 build `cargo`/`pnpm`, 0 test exécuté, 0 `git commit`). Seul fichier créé : le présent rapport.
- **Légende des preuves :** `[lu]` = vérifié directement dans les fichiers du dépôt à `272ec8c5` ; `[déduit]` = conclusion d'architecture tirée de ces faits.

---

## 0. Verdict direct & réponse franche à l'utilisateur (HTML/GSAP/Three.js + Éclater en calques)

1. **Oui, il faut supprimer définitivement « Éclater en calques » — d'un seul coup, sans dépréciation molle.** `[lu]`/`[déduit]`
   Ce bouton n'est pas « cassé par quelques bugs » : c'est une **impasse structurelle**. Traduire du HTML/CSS/SVG/GSAP en `TextClip`/`GraphicClip` plats détruit par construction ce qui fait la valeur d'une scène motion. Il faut retirer les 13 points d'accroche (UI, store, RPC, CLI, schéma, module `motion_craft_unpack.rs` — voir §5.2) et retirer en même temps le bouton manuel **`Recuire MP4`** de `PreviewFloatingContextBar.svelte:173` (la cuisson automatique existe déjà à l'export dans `render_controller.rs:626` et dans l'aperçu rapide `fast_preview.rs:513` ; la prévisualisation reste vivante en iframe tant que la scène est sale dans `PreviewMotionCraftLiveLayer.svelte:58`).
2. **Non, vous ne vous êtes pas trompé sur HTML / CSS / SVG / GSAP — mais il y a une vérité franche sur Three.js à dire tout de suite.** `[lu]`
   - HTML / CSS / SVG / GSAP est effectivement le meilleur moteur pour que des agents IA produisent du motion design graphique de haut niveau dans Track Content (Flexbox, Grid, typographie fine, SVG, timelines déterministes GSAP).
   - **Correction importante au brief Cloud :** à `272ec8c5`, **Three.js n'est PAS câblé dans `LiveScene` (`custom_html`).** `[lu]` `motion_craft.rs:47` n'embarque que `gsap-3.14.2/gsap.min.js`. Le runtime `backend/desktop/resources/motion-runtimes/three-0.180.0/three.module.min.js` (338 908 o) n'est référencé que par l'ancien moteur gelé `CodeMotionSpec` (`three_local`) dans `backend/desktop/src/editing_studio/code_motion.rs:26, 157` et `frontend/desktop-ui/src/lib/scene-engine/codeMotionFrame.ts:38, 91`.
   - De plus, `motion-craft-stage.html:615` exécute `window.__tcSeek = seekTo;`, ce qui **écrase** toute redéfinition directe de `window.__tcSeek` par un script utilisateur. Un câblage propre (`params.useThree` opt-in + hook `window.__tcOnSeek(t)`) est un petit lot dédié (§3.2, Lot 4), pas un acquis actuel.
3. **Je nuance la proposition Cloud (Option C) et je recommande une variante nettement meilleure : Option C+ (« Focus Scène in-place dans Montage vidéo »).** `[déduit]`
   - L'Option C du Cloud a raison sur la séparation en 2 familles (`Natif à plat + Grouper/Séparer CapCut` vs `LiveScene HTML/GSAP/Three.js` vivante) et sur la suppression d'« Éclater en calques ».
   - Mais envoyer l'utilisateur vers un **autre écran** (`◈ Atelier Scène` → `motionWorkspace.openLiveScene` → bascule de vue vers `Motion & Vector`) brise l'ergonomie CapCut / DaVinci fluide, et les sous-pistes dépliables *inline* dans `<TimelineCanvasSurface>` (Option D) sont trop coûteuses et fragiles (§2.4).
   - **Option C+ :** garder **1 seul bloc propre `◈ Scène`** sur la timeline principale ; un **double-clic** (ou `◈ Sous-timeline`) ouvre `LiveSceneTimelinePanel.svelte` **sur place dans le panneau timeline bas de `Montage vidéo`** avec un fil d'Ariane `← Montage principal › ◈ <Nom> (Échap)` — sensation exacte de *Clip combiné* CapCut, sans réécrire le moteur canvas principal.
4. **Nuance d'opacité absente du brief Cloud :** aujourd'hui une `LiveScene` cuite est un flux vidéo H.264 opaque (`yuv420p`) qui masque les pistes situées en dessous. Donc :
   - **Tout habillage transparent par-dessus du B-roll** (lower-third simple, titre choc, annotation) doit être **natif** (`TextClip`/`GraphicClip`/`VectorRig` + `Ctrl+G`).
   - **Toute scène motion plein cadre** (ou avec son propre fond `params.backdrop`) reste en **`LiveScene`**.
5. **Cinq angles morts critiques non listés par le brief Cloud** expliquent pourquoi l'expérience `LiveScene` semble aujourd'hui rugueuse et pourquoi l'utilisateur a cliqué par réflexe sur `Éclater en calques` (§1.3). Notamment le **bug `instanceof HTMLElement` qui ignore tous les `<svg>`/`<g>`** dans `live-scene-runtime.js` (8 occurrences) et `motion-craft-stage.html:589`, la **perte silencieuse de `subElementId` dans `PreviewRetouchAsk.svelte:23`**, et le **décalage d'horloge `source_in_sec`** après `Ctrl+B`.

---

## 1. Autopsie vérifiée de « Éclater en calques » et de `LiveScene` dans le code live

### 1.1 Pourquoi « Éclater en calques » est structurellement condamné `[lu]`

Fichier analysé : `backend/desktop/src/editing_studio/motion_craft_unpack.rs` (57 599 o, 1 457 lignes).

| Défaut vérifié | Preuve exacte | Impact vécu par l'utilisateur |
|---|---|---|
| **Source conservée visible par défaut → doublons** | `MotionCraftUnpackRequest.keep_source_clip` (`motion_craft_unpack.rs:37`), suppression conditionnelle `if !keep_source_clip` (`:1170`), UI `PreviewFloatingContextBar.svelte:171` appelle `unpackToNativeLayers(true)` (`motionCraftLive.svelte.ts:934`) | Les textes natifs s'affichent **par-dessus** la `LiveScene` toujours visible dessous. |
| **Pollution par pistes jetables en haut** | `push_text()` nomme chaque nouvelle piste `MC · {snippet}` ou `"MC · Texte"` (`motion_craft_unpack.rs:157-159`) et l'insère en tête | Explosion de pistes `MC · ...` impossibles à ranger proprement dans une timeline CapCut. |
| **Mauvais mécanisme de groupement** | `if group_layers && created_ids.len() >= 2` crée un `ClipTransformGroup` (`motion_craft_unpack.rs:1177-1178`), **jamais** un `linked_clip_groups` (`Grouper Ctrl+G`) | Même avec `group_layers: true`, les clips ne se comportent pas comme un groupe CapCut. |
| **Perte de fidélité sur les 9 composants** | Dispatch à `:664` (`UiZoomSpotlight`), `:750` (`KineticStatHero`), `:834` (`ProportionalBarDuel`), `:891` (`StackedUiCards`), `:955` (`WorkflowPipelineFlow`), `:1008` (`SplitVerdictMatrix`), `:1080` (`CustomHtml`) | `CustomHtml` tombe sur un texte fallback `"Scène HTML / GSAP Libre"` (`:1085`) ; les connecteurs SVG, cartes CSS, roll/scaleX GSAP, flèches et animations de caméra sont perdus. |
| **Images de fond seulement** | `import_image_layer()` (`:237`, appelée à `:515, 608, 683`) ne couvre pas les fonds vidéo de recette | Un fond vidéo est silencieusement ignoré lors de l'éclatement. |

**Conclusion sur la Voie 1 :** la réparer reviendrait à réécrire un convertisseur HTML/CSS/SVG/GSAP → `Composition` native, c'est-à-dire à maintenir un deuxième moteur de rendu toujours inférieur au premier. C'est une perte de temps pure. `[déduit]`

### 1.2 Ce qui fonctionne déjà bien sur `LiveScene` aujourd'hui `[lu]`

Avant de critiquer, il faut reconnaître que les fondations de `LiveScene` sont solides :
- **Prévisualisation vivante sans attendre la cuisson MP4 :** `PreviewMotionCraftLiveLayer.svelte:58` maintient l'iframe active même pendant la lecture si la scène est modifiée (`showLive = Boolean(clipId) && (!playing || motionCraftLive.isSceneDirty(clipId ?? ''))`).
- **Cuisson automatique silencieuse déjà câblée :** `ensure_dirty_live_scenes_baked_with_progress` (`motion_craft.rs:2656`) et `ensure_dirty_live_scenes_baked_for_composition` (`motion_craft.rs:2740`) sont déjà appelées à l'export (`render_controller.rs:626`), dans l'aperçu rapide (`fast_preview.rs:513`) et côté bridge (`studio_motion_craft.rs:106`).
- **Horloge décalée côté backend après split :** `shift_preview_clock()` (`motion_craft.rs:2098-2107`) décale bien l'iframe de `+ source_in_sec`, et un test unitaire dédié existe déjà (`source_in_sec_changes_cache_key_for_split_half`, `motion_craft.rs:2968-2993`).
- **Base `data-mc-text-path` / `data-mc-num-path` et couche `#tc-added-layer` :** `live-scene-runtime.js:55-58, 163-165, 464-466, 840-850` permettent déjà la sélection de texte, la réécriture ciblée et l'ajout d'éléments par-dessus la scène.
- **Repli `dismissedClipId` :** `motionCraftLive.svelte.ts:55, 183` permet déjà de fermer l'overlay d'édition d'une scène.

### 1.3 Les 5 angles morts critiques (absents du brief Cloud) & 6 frictions UX `[lu]`

#### 5 angles morts techniques majeurs
1. **`SVGElement` ignoré dans tout le runtime de picking / édition `LiveScene` :** `[lu]`
   Les gardes `!(el instanceof HTMLElement)` apparaissent **8 fois** dans `backend/desktop/resources/motion-runtimes/live-scene-runtime.js` (`:134, 156, 323, 457, 521, 701, 807, 842`) et **1 fois** dans `motion-craft-stage.html:589`. Dans Chromium/WebView2, `<svg>` et `<g>` sont des `SVGElement`, **pas** des `HTMLElement`. Conséquence :
   - Tout `<svg data-tc-id="...">` ou `<g data-tc-id="...">` dans `custom_html` est invisible au picking, aux overlays de sélection et aux transforms.
   - Dans `WorkflowPipelineFlow`, `motion-craft-stage.html:368` génère `<g id="wf-node-${i}" opacity="0.22">` **sans** `data-tc-id` ni `data-mc-text-path`.
   - **Correctif :** accepter `(el instanceof HTMLElement || el instanceof SVGElement)` et appliquer `transform-box: fill-box; transform-origin: center;` sur les `SVGElement`.
2. **`PreviewRetouchAsk.svelte:23` détruit `subElementId` avant l'envoi au Chat intégré :** `[lu]`
   `PreviewFloatingContextBar.svelte:124` transmet bien `subElementId: layer.id`, mais `PreviewRetouchAsk.svelte:23` teste `'elementId' in t` (toujours `false`) : le libellé retombe sur `t.clipId` seul et la cible exacte du sous-élément HTML est perdue.
3. **Désalignement de `source_in_sec` après un `Ctrl+B` sur une `LiveScene` :** `[lu]`
   Côté backend, `motion_craft.rs:2030-2031, 2098-2107, 2180, 2210-2212` gère `source_in_sec` et décale l'horloge de l'iframe. Côté frontend, **ni `LiveSceneTimelinePanel.svelte` ni `motionCraftLive.svelte.ts` ne consomment `sourceInSec` / `sceneDurationSec`** (0 occurrence trouvée par `git grep`). Une deuxième moitié de scène coupée avec `Ctrl+B` risque donc d'afficher des barres décalées ou hors champ dans la sous-timeline et d'écrire des `startSec` décalés de `-source_in_sec`.
4. **`Ctrl+B` sur des clips groupés (`linked_clip_groups`) fusionne gauche et droite dans le même groupe :** `[lu]`
   `studio_assets.rs:294` appelle `split_single_clip()` sur le clip ciblé, puis `copy_clip_metadata_on_split()` (`studio_assets.rs:476, 525`) appelle `composition.attach_split_clip_to_linked_group(original_id, split_id)` (`composition.rs:1304`). Au lieu de produire **2 groupes indépendants** (moitié gauche / moitié droite), la moitié droite reste attachée au groupe d'origine.
5. **Coût de cuisson headless en cas d'abus de `LiveScene` :** `[lu]`/`[déduit]`
   Contrairement à un clip natif déjà décodable dans le pipeline vidéo, chaque `LiveScene` modifiée doit être cuite via le script `studio-motion-craft-render.mjs` (rendu Chromium headless → MP4). Une fois cuite et propre, elle redevient un clip vidéo standard bon marché à l'export (`ensure_dirty_live_scenes_baked_for_composition`, `motion_craft.rs:2740`). La discipline de production doit donc rester **~8 à 20 `LiveScene`s par vidéo longue**, et non 120 micro-titres qui devraient être natifs.

#### 6 frictions UX qui ont poussé l'utilisateur à cliquer « Éclater en calques »
1. **Boutons anxiogènes mis en avant en mode `'scene'` :** `PreviewFloatingContextBar.svelte:169-173` affiche côte à côte `◈ Atelier Scène`, `Éclater en calques` et `Recuire MP4` — signal implicite que la scène « n'est pas vraiment éditable sans conversion ni recuisson ».
2. **Téléportation d'écran :** cliquer `◈ Atelier Scène` (`PreviewFloatingContextBar.svelte:169`) appelle `motionWorkspace.openLiveScene(live.clipId)` et sort l'utilisateur de `Montage vidéo` au lieu de rester dans le contexte de montage.
3. **Double vérité perçue avec `Recuire MP4` :** exposer la mécanique interne de cache MP4 donne l'impression que l'aperçu est figé ou cassé tant qu'on n'a pas cliqué.
4. **Cliquabilité incomplète des SVG (`WorkflowPipelineFlow` et `custom_html`)** à cause du bug `instanceof HTMLElement` (§1.3 #1).
5. **Double-clic texte trop étroit :** `live-scene-runtime.js:840` cherche `target.closest('[data-mc-text-path]')` ; cliquer dans la marge d'une carte ou sur un `<text>` SVG sans attribut renvoie `null`.
6. **Opacité plein cadre non expliquée :** l'utilisateur s'attend à voir son B-roll dessous comme dans CapCut, alors qu'une `LiveScene` cuite en H.264 sans alpha masque la piste inférieure.

---

## 2. Comparatif des possibilités (Options A, B, C, D + variante recommandée C+)

| Option | Principe | Fidélité visuelle LLM (HTML/GSAP/SVG) | Ergonomie type CapCut | Effort / Risque | Verdict |
|---|---|---|---|---|---|
| **A — Réparer « Éclater en calques »** | Corriger `keep_source_clip`, pistes par rôle, `linked_clip_groups`, conversion enrichie | **Faible** (CSS Grid, SVG complexes, GSAP, Three.js impossibles à traduire fidèlement) | Moyenne (conversion destructive en aller simple) | Élevé et sans fin (2 moteurs concurrents) | **REJETER** |
| **B — Tout en calques natifs (`Composition` + WebGL2 / `VectorRig`)** | Abandonner le HTML pour les 8 composants et n'utiliser que des clips natifs | **Moyenne à faible** (on perd la richesse de mise en page HTML/CSS/SVG où les LLM excellent) | Excellente | **XXL** (lourde refonte moteur + export + aperçu) | **REJETER** |
| **C — Cloud : 2 mondes propres + `◈ Atelier Scène`** | Supprimer unpack + `Recuire MP4` ; Natif à plat (`Ctrl+G`) vs `LiveScene` dans l'atelier dédié | **Maximale** | Bonne, **mais** friction de changement d'écran (`openLiveScene`) | Faible à moyen | **BONNE BASE, insuffisante seule** |
| **D — Sous-pistes `LiveScene` *inline* dans `<TimelineCanvasSurface>`** | Chevron `▸` sur le clip qui déplie les `data-tc-id` directement sous la piste principale | **Maximale** | Très bonne en théorie | **Élevé & fragile** (casse l'invariant 1 ligne = 1 piste de la timeline canvas ; les `data-tc-id` dynamiques n'existent qu'après exécution de l'iframe ; barres de 0,4 s quasi impossibles à attraper au zoom montage) | **REJETER** |
| **C+ — Recommandation locale : 2 mondes + Focus Scène *in-place*** | Supprimer unpack + `Recuire MP4` ; Natif + vrai `Ctrl+G` CapCut ; **double-clic sur `LiveScene` ouvre `LiveSceneTimelinePanel.svelte` à la place de la timeline principale** avec fil d'Ariane `← Montage principal › ◈ <Nom> (Échap)` | **Maximale** | **Excellente** (exactement le modèle *Clip combiné* CapCut / *Compound Clip*, zéro téléportation d'écran) | **Moyen et ciblé** (réutilise les panneaux existants sans casser `<TimelineCanvasSurface>`) | **RECOMMANDÉE** |

### Pourquoi C+ bat à la fois C et D `[déduit]`
- Contre **C** : on élimine la rupture de contexte (« où est passé mon montage vidéo ? »). La vidéo et la tête de lecture ne bougent pas ; seul le bandeau bas bascule proprement en mode édition de scène avec `← Montage principal` / `Échap`.
- Contre **D** : on évite de mélanger deux échelles temporelles incompatibles (timeline montage en minutes à 20–40 px/s vs sous-éléments d'une scène de 4 s à 0,3 s par beat) dans le même renderer canvas. Le `LiveSceneTimelinePanel.svelte` peut zoomer plein cadre sur la durée exacte de la scène (ex. 4 s sur toute la largeur) — chaque entrée/sortie est immédiatement attrapable.

---

## 3. Cas par cas : 9 composants Motion Craft, Three.js, natif vs `LiveScene`

### 3.1 Les 9 composants `MotionCraftComponentId` (`motion_craft.rs` / `motion_craft_unpack.rs`) `[lu]`/`[déduit]`

Tous les 9 composants restent **unifiés sous `LiveScene`** pour les séquences plein cadre (pas de double implémentation à maintenir). Seul le routage *agent* décide si un besoin simple doit plutôt être posé en clips natifs transparents (`TextClip`/`GraphicClip`) au-dessus du B-roll :

| Composant | Statut dans `motion_craft_unpack.rs` | Garder en `LiveScene` ? | Cas où préférer du Natif (`TextClip`/`GraphicClip` + `Ctrl+G`) |
|---|---|---|---|
| `KineticStatHero` | `:750` (perd animations de compteur/SVG) | **Oui (`LiveScene`)** | Aucun si plein cadre ; texte KPI statique transparent sur B-roll uniquement. |
| `ProportionalBarDuel` | `:834` (perd barres animées `scaleX`/logos) | **Oui (`LiveScene`)** | Jamais (data-viz animée). |
| `WorkflowPipelineFlow` | `:955` (perd 100 % des flèches/SVG ; à corriger `:368` pour `data-tc-id`) | **Oui (`LiveScene`)** | Jamais (diagramme SVG animé). |
| `UiZoomSpotlight` | `:664` (perd zoom caméra/curseur/tracé) | **Oui (`LiveScene`)** | Captures annotées statiques sans zoom caméra. |
| `CleanTypoPunch` | Fallback texte plat | **Oui** si plein cadre rythmé | **Oui, natif** si titre punch **par-dessus un B-roll** (nécessite alpha transparent). |
| `StackedUiCards` | `:891` (aplatit la mise en page) | **Oui (`LiveScene`)** | Jamais (pile CSS animée). |
| `SplitVerdictMatrix` | `:1008` (perd colonnes/cellules/coches) | **Oui (`LiveScene`)** | Jamais (tableau comparatif). |
| `ChapterCardClean` | Fallback texte plat | **Oui** si transition graphique plein cadre | **Oui, natif** si simple carton titre sur fond vidéo existant. |
| `CustomHtml` | `:1080` → texte `"Scène HTML / GSAP Libre"` (`:1085`) | **Oui (`LiveScene`)** (cœur de la créativité LLM) | Jamais. |

**Règle d'or pour les agents (`visual_production_director` / `storyboard`) :**
- **Alpha requis sur du B-roll en dessous** → Natif (`TextClip` / `GraphicClip` / `VectorRig`) groupé en `Ctrl+G`.
- **Plein cadre motion / data-viz / schéma / UI / 3D** → `LiveScene` (avec `params.backdrop` si une vidéo/image sert de fond intégré à la scène).

### 3.2 Vérité exacte sur Three.js / WebGL / Canvas 2D dans `LiveScene` `[lu]`

- **État réel à `272ec8c5` :**
  - `motion_craft.rs:47` n'embarque que `gsap-3.14.2/gsap.min.js`.
  - `three-0.180.0/three.module.min.js` existe dans le dépôt (`backend/desktop/resources/motion-runtimes/three-0.180.0/three.module.min.js`), mais n'est câblé **que** dans `code_motion.rs:26, 157` (`CodeMotionSpec` / `three_local`, moteur gelé) et `codeMotionFrame.ts:38, 91`.
  - `motion-craft-stage.html:615` fait `window.__tcSeek = seekTo;` (et appelle `window.__tcSeek(currentTimeSec)` à `:644`), ce qui écrase toute fonction `window.__tcSeek` définie par le script injecté.
- **Ce qu'il faut câbler (Lot 4, petit et propre) :**
  1. Ajouter un drapeau opt-in `params.useThree: true` qui injecte `three-0.180.0/three.module.min.js` uniquement quand la scène le demande (zéro surcoût pour les scènes DOM/SVG/GSAP).
  2. Exposer un hook dédié `window.__tcOnSeek(t)` appelé par `seekTo(t)` dans `motion-craft-stage.html` au lieu de compter sur la surcharge de `window.__tcSeek`.
- **Ce qui est éditable à la souris vs non éditable (honnêteté absolue) :**
  - **Éditable à la souris (`1 clic`) :** tout élément **HTML/SVG** posé par-dessus le canvas WebGL avec `data-tc-id` (titres, légendes, badges, callouts, chiffres, flèches SVG une fois le bug `SVGElement` corrigé).
  - **Non éditable à la souris (piloté via paramètres, inspecteur ou Chat `✦ Retoucher`) :** les maillages 3D, lumières, matériaux et caméras dessinés *à l'intérieur* d'un `<canvas>` WebGL Three.js ou Canvas 2D.
  - **Contrat obligatoire à documenter pour les agents :** architecture hybride **« Canvas WebGL en fond + surcouche HTML/SVG `[data-tc-id]` pour tous les textes/légendes/repères »**.

---

## 4. Modèle CapCut (`Grouper / Séparer`), pistes par rôle & coexistence des 4 mécanismes

### 4.1 Audit réel de `linked_clip_groups` : les 7 manques face à CapCut `[lu]`

Le mécanisme `linked_clip_groups` existe déjà, mais remonter `Grouper / Séparer` au premier niveau du menu contextuel ne suffira **pas** à retrouver le ressenti CapCut :

1. **Enfoui dans le clic droit :** `TimelineContextMenu.svelte:456-476` cache `{isLinked ? 'Séparer' : 'Grouper'}` (`Ctrl+Maj+G` / `Ctrl+G`) à l'intérieur du `<details>` repliable `Audio, Attributs & Avancé`.
2. **Dissociation incomplète :** dans `studio_timeline_ops.rs:1441` (et `:1459`), `Séparer` sur un seul membre sélectionné appelle `composition.unlink_clip(single_id)` au lieu de dissoudre tout le groupe (dans CapCut, dissocier un groupe sépare l'ensemble des membres sélectionnés ou du groupe).
3. **`Ctrl+B` casse la logique de groupe :** `studio_assets.rs:294, 525` + `composition.rs:1304` (`attach_split_clip_to_linked_group`) collent la moitié droite **dans le même groupe** que la moitié gauche au lieu de scinder en **2 groupes indépendants** (gauche / droite).
4. **Sélection simple vs groupe** (`studio.svelte.ts`) : un clic simple doit sélectionner le groupe entier (avec `Alt+clic` ou double-clic pour isoler un membre). `[déduit]`
5. **Suppression groupée** (`studioActions.ts` / `studio_timeline_ops.rs:484`) : vérifier que `Suppr` / `Maj+Suppr` agit sur l'ensemble des membres du groupe lorsqu'un groupe est sélectionné, tout en normalisant les groupes orphelins (`normalize_linked_clip_groups()`). `[déduit]`
6. **Déplacement multi-pistes & drag aperçu** : le déplacement vertical / drag depuis l'aperçu doit propager l'offset à tout le groupe lié plutôt qu'au seul clip ancre. `[déduit]`
7. **Visuel de groupe sur la timeline** : remplacer le simple préfixe emoji par un marqueur visuel discret mais lisible (liseré ou connecteur de groupe cohérent sur tous les membres). `[déduit]`

### 4.2 Clarification des 4 mécanismes de groupement existants `[lu]`/`[déduit]`

| Mécanisme | Emplacement | Rôle cible (zéro chevauchement) | Action recommandée |
|---|---|---|---|
| **`linked_clip_groups`** | `composition.rs:1304`, `studio_timeline_ops.rs:108, 484, 1441` | **Seul mécanisme quotidien** dans `Montage vidéo` (`Grouper Ctrl+G` / `Séparer Ctrl+Maj+G`) | Remonter au 1er niveau du clic droit + corriger les 7 écarts (§4.1). |
| **`ClipTransformGroup`** | `composition.rs` (`transform_groups`), utilisé à tort par `motion_craft_unpack.rs:1178` | Parenting 2D / *Null Object* dans `Motion & Vector` uniquement | Renommer l'UI en « Objet nul / Parent 2D » pour éviter toute confusion avec « Grouper ». |
| **`TemplateInstanceMetadata`** | `composition.rs` (`template_instances`) | **Gelé / Héritage** (gabarits déclaratifs historiques + quiz) | Conserver pour la lecture/rétrocompatibilité ; ne pas l'étendre. |
| **`studio_subprojects`** | `editing_studio/subprojects.rs` | Brique réutilisable inter-projets (bibliothèque SQLite) | À l'insertion à plat dans une timeline, lier optionnellement les clips insérés via `linked_clip_groups` pour que l'utilisateur puisse les déplacer en bloc ou `Séparer` d'un clic. |

### 4.3 Autres décomposeurs du dépôt : périmètre strict `[lu]`/`[déduit]`

Ne **pas** toucher à `image_sequencer.rs`, `quiz_clip.rs` ni `frame_studio/{decompose,materialize}.rs` dans ce chantier. Ils répondent à des usages métier distincts (séquences d'images, quiz natifs, décomposition de maquettes) et n'ont pas de lien avec le problème `LiveScene` / « Éclater en calques ».

---

## 5. Tous les cas de figure & pièges (edge cases, export `NativeUnified`, rétrocompatibilité, agents/skills)

### 5.1 Export `NativeUnified`, `parity_contract_tests.rs` & coûts réels `[lu]`

- **Impact sur l'export `NativeUnified` :** nul si on supprime « Éclater en calques ». L'export appelle déjà `ensure_dirty_live_scenes_baked_with_progress()` (`render_controller.rs:626`), donc toute `LiveScene` modifiée est cuite automatiquement en MP4 avant composition native.
- **Impact tests de parité :** `backend/desktop/src/ui_bridge/parity_contract_tests.rs:87, 99` référence explicitement `src/editing_studio/motion_craft_unpack.rs` et `schemas/studio-motion-craft-unpack-request.v1.schema.json`. Il faudra mettre à jour ces deux entrées lors de la suppression atomique.
- **Règle de budget perf :** réserver `LiveScene` aux vraies séquences motion (~8–20 par vidéo), car la cuisson headless spawnée par `studio-motion-craft-render.mjs` est coûteuse par scène sale. En revanche, une scène propre déjà cuite coûte autant qu'un clip vidéo normal.

### 5.2 Les 13 points d'attache exacts pour une suppression atomique d'« Éclater en calques » `[lu]`

Tous vérifiés par `git grep -n` sur `main @ 272ec8c5` :

1. `backend/desktop/src/editing_studio/motion_craft_unpack.rs` — **supprimer le fichier** (57 599 o)
2. `backend/desktop/src/editing_studio/mod.rs:40` — retirer `pub mod motion_craft_unpack;`
3. `backend/desktop/src/ui_bridge/studio_motion_craft.rs:13, 34, 216` — retirer l'import, la route `"studio.motion.craft.unpack_layers"` et `handle_unpack_layers`
4. `backend/desktop/src/workspace_leases/guard.rs:140` — retirer `"studio.motion.craft.unpack_layers"`
5. `backend/desktop/schemas/ui-rpc-methods.v1.json:426` — retirer l'entrée RPC
6. `backend/desktop/schemas/studio-motion-craft-unpack-request.v1.schema.json` — **supprimer le fichier**
7. `backend/desktop/src/agent_cli/schemas.rs:99` — retirer `schema!("studio-motion-craft-unpack-request.v1.schema.json")`
8. `backend/desktop/src/agent_cli/editing_studio/motion_studio.rs:32, 162, 644-648, 821` — retirer la commande CLI `craft-unpack`, l'appel RPC et l'entrée du message `Usage:`
9. `backend/desktop/src/agent_registry/catalog_cli_studio.rs:273-279` — retirer l'entrée catalogue `motion craft-unpack`
10. `backend/desktop/src/ui_bridge/parity_contract_tests.rs:87, 99` — retirer les 2 références de parité
11. `frontend/desktop-ui/src/lib/studio/motionCraftLive.svelte.ts:934, 943, 945` — retirer `unpackToNativeLayers()` (et son état `unpacking`)
12. `frontend/desktop-ui/src/components/studio/preview/PreviewFloatingContextBar.svelte:171` — retirer `Éclater en calques` (et `:173` `Recuire MP4`)
13. `frontend/desktop-ui/src/components/studio/inspector/InspectorMotionCraftTab.svelte:399` — retirer le bouton `Éclater en pistes natives` et sa section repliable Voie 1

**Rétrocompatibilité projets existants :** aucune migration destructive nécessaire. Les clips déjà éclatés (`mcl_*`, `track_mcl_*`, `mc_grp_*`) dans d'anciens projets sont des clips `Composition` standards : ils continueront de s'ouvrir, se lire et s'exporter normalement. *(Vérifier simplement qu'aucun script ou test ne crée de nouveaux `craft-unpack`.)*

### 5.3 Les 10 cas limites (edge cases) à anticiper avant de coder

1. **`LiveScene` coupée en deux avec `Ctrl+B` :** exposer `sourceInSec` et `sceneDurationSec` au frontend (`motion_craft.rs:2180`) pour aligner `LiveSceneTimelinePanel.svelte` et les barres d'éléments sur la vraie fenêtre temporelle de la moitié droite. `[lu]`
2. **`<svg>` / `<g>` dans `custom_html` et `WorkflowPipelineFlow` :** remplacer les 9 gardes `instanceof HTMLElement` (`live-scene-runtime.js:134, 156, 323, 457, 521, 701, 807, 842` ; `motion-craft-stage.html:589`) par `(el instanceof HTMLElement || el instanceof SVGElement)` + `transform-box: fill-box; transform-origin: center;`, et ajouter `data-tc-id` sur `wf-node-${i}` (`motion-craft-stage.html:368`). `[lu]`
3. **Éléments ajoutés par l'humain (`#tc-added-layer`) :** `live-scene-runtime.js:55-58` crée une couche dédiée par-dessus la scène ; vérifier son empilement `z-index` face au `#stage` et proposer un sélecteur média natif (`Parcourir…`) pour les images ajoutées à la main. `[lu]`/`[déduit]`
4. **Chevauchement vertical :**
   - Clip natif *au-dessus* d'une `LiveScene` → fonctionne (l'overlay natif reste visible et cliquable).
   - Clip natif *en dessous* d'une `LiveScene` → **masqué** tant que la `LiveScene` est cuite en H.264 opaque ; documenter clairement ce comportement ou prévoir une option d'alpha future uniquement si un vrai besoin émerge. `[déduit]`
   - Deux `LiveScene`s empilées → n'activer l'iframe interactive que sur la scène du dessus ou la scène explicitement sélectionnée. `[déduit]`
5. **Bascule sous-élément ↔ cadre global :** remplacer `Éclater en calques` / `Recuire MP4` dans `PreviewFloatingContextBar.svelte:169-173` par `◈ Sous-timeline` et `Cadre global` (s'appuyant sur `dismissedClipId`, `motionCraftLive.svelte.ts:55`). `Échap` doit dérouler proprement : sous-élément → scène → rien. `[lu]`/`[déduit]`
6. **Clic aperçu sur un groupe `Ctrl+G` :** 1er clic sélectionne et déplace le groupe ; double-clic ou `Alt+clic` cible un membre isolé. `[déduit]`
7. **Sync sous-élément ↔ Chat & `✦ Retoucher` :** corriger `PreviewRetouchAsk.svelte:23` (`'elementId' in t` → prendre en charge `subElementId` envoyé par `PreviewFloatingContextBar.svelte:124`) pour que le prompt Chat reçoive la vraie cible exacte. `[lu]`
8. **Course baux `workspace_leases` pendant un drag `LiveScene` :** `touchHumanActivity` n'est appelé qu'à la persistance/action (`motionCraftLive.svelte.ts:535, 898, 943`), pas dès le début d'un drag souris continu. L'appeler dès la première édition interactive (throttlé à 1 s) pour empêcher un agent concurrent d'écrire au milieu d'un geste humain. `[lu]`/`[déduit]`
9. **`Ctrl+Z` unifié :** la cuisson silencieuse MP4 à l'arrière-plan ne doit **jamais** empiler de snapshot d'annulation (`pushUndoSnapshot`). `[déduit]`
10. **Extension temporelle (`trim-right`) d'une `LiveScene` :** vérifier que la poignée `trim-right` permet d'allonger une `LiveScene` jusqu'à la borne métier (`20.0` s dans `motion_craft.rs:1057`) sans rester bloquée artificiellement par la durée MP4 de la cuisson précédente. `[lu]`/`[déduit]`

---

## 6. Recommandation finale, conseils & plan d'exécution proposé (lots & fichiers exacts)

### 6.1 Conseils francs avant d'ouvrir le chantier
- **Supprimez sans regret.** Garder « Éclater en calques » « au cas où » entretient la confusion de l'utilisateur et force à maintenir 57 Ko de code destructif.
- **Ne réécrivez pas `<TimelineCanvasSurface>` pour l'Option D.** Vous obtiendrez 90 % du confort avec 20 % du risque grâce à l'**Option C+** (focus `LiveSceneTimelinePanel.svelte` *in-place* dans le panneau bas de `Montage vidéo`).
- **Tenez la promesse de vérité sur Three.js.** Tant que le Lot 4 n'est pas livré, les consignes agents ne doivent pas prétendre que `custom_html` supporte Three.js en standard ; elles doivent dire « HTML/CSS/SVG/GSAP en production aujourd'hui ; Three.js via `params.useThree` après Lot 4, avec surcouche HTML/SVG `[data-tc-id]` pour l'édition souris ».
- **Consignes dépôt à respecter lors de l'exécution :** `pnpm` uniquement (jamais `npm`/`bun`), `cargo` à **100 % des cœurs** (omettre `--jobs`, jamais `--jobs 2`), aucune écriture directe SQLite/D1.

### 6.2 Feuille de route en 4 lots rentables

| Lot | Effort | Objectif & fichiers exacts |
|---|---|---|
| **Lot 1 — Nettoyage atomique & correctifs `LiveScene` immédiats** | S/M | Supprimer les 13 points d'attache d'« Éclater en calques » (§5.2) + retirer `Recuire MP4` (`PreviewFloatingContextBar.svelte:173`) et le remplacer par `◈ Sous-timeline` + `Cadre global`. Corriger les 9 gardes `SVGElement` (`live-scene-runtime.js:134, 156, 323, 457, 521, 701, 807, 842` ; `motion-craft-stage.html:589`) + `data-tc-id` sur `wf-node-${i}` (`motion-craft-stage.html:368`). Corriger `subElementId` dans `PreviewRetouchAsk.svelte:23`. Déclencher `touchHumanActivity` dès le début d'un geste interactif (`motionCraftLive.svelte.ts`). |
| **Lot 2 — Option C+ : Focus Scène *in-place* & alignement `Ctrl+B`** | M | Ouvrir `LiveSceneTimelinePanel.svelte` sur place dans la zone timeline de `Montage vidéo` avec fil d'Ariane `← Montage principal › ◈ <Nom> (Échap)` au lieu de téléporter vers `Motion & Vector`. Ajouter un badge `◈ Scène` lisible sur la timeline. Exposer et consommer `sourceInSec` / `sceneDurationSec` (`motion_craft.rs:2180` → `motionCraftLive.svelte.ts` → `LiveSceneTimelinePanel.svelte`). Autoriser l'extension `trim-right` jusqu'à 20 s. |
| **Lot 3 — Vraie parité CapCut pour `linked_clip_groups`** | M | Sortir `{isLinked ? 'Séparer' : 'Grouper'}` du `<details>` (`TimelineContextMenu.svelte:456-476`). Extraire un helper propre (`editing_studio/linked_groups.rs`) pour : dissoudre tout le groupe sur `Séparer` (`studio_timeline_ops.rs:1441`), scinder en 2 groupes indépendants lors de `Ctrl+B` (`composition.rs:1304`, `studio_assets.rs:525`), sélectionner/supprimer/déplacer/dupliquer le groupe entier, et améliorer l'indicateur visuel sur la timeline. Renommer `ClipTransformGroup` en « Objet nul / Parent 2D ». |
| **Lot 4 — Three.js propre dans `LiveScene` & règles agents** | S | Câbler `params.useThree` opt-in (`three-0.180.0/three.module.min.js`) + hook `window.__tcOnSeek(t)` dans `motion-craft-stage.html:615` et `motion_craft.rs`. Mettre à jour le catalogue Studio des skills (`visual_production_director`, `catalog_live_scenes.rs`, `memory/agents/12-echelle-creative-agents.md`) puis régénérer via `editing-studio skills sync-agent-standard` (ne jamais éditer `.agents/skills/tc-domain-*` à la main). |

### 6.3 Vérifications recommandées lors de l'implémentation (non exécutées ici — mode lecture seule)
- Rust (100 % CPU, **sans** `--jobs`) : `cargo test --package track-content-desktop parity_contract` et tests unitaires `motion_craft` / `linked_clip_groups` / `split`.
- Frontend : `pnpm --dir frontend/desktop-ui check` (et vérification ciblée des composants `PreviewFloatingContextBar`, `PreviewRetouchAsk`, `LiveSceneTimelinePanel`, `TimelineContextMenu`).
- E2E visuel dans le Studio : (1) scène `workflow_pipeline_flow` cliquable par nœud SVG, (2) `Ctrl+B` sur une `LiveScene` puis ouverture *in-place* de la sous-timeline sur la 2e moitié, (3) `Ctrl+G` → `Ctrl+B` → 2 groupes indépendants → `Séparer` dissout tout le groupe, (4) `✦ Retoucher` sur un sous-élément HTML transmet bien `subElementId` au Chat intégré.
