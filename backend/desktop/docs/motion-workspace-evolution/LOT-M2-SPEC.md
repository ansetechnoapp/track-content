# Spécification d'implémentation — Lot M2 : Socle Illustrator complet (Dessin direct, Plume Bézier, Édition de nœuds, Apparence Vectorielle, Combinaison & Pont SVG/VTracer)

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Doté déjà du socle After Effects (Lot M1), l'atelier **Motion & Vector** (`Vues du Studio → Timeline`) acquiert désormais un véritable **socle de dessin vectoriel type Illustrator** reposant à 100 % sur le format natif `VectorRig v1` (compatible Rust `egui`, PixiJS, HyperFrames et `StudioPreviewStage`) :
> 1. **Dessin direct au cliquer-glisser** sur le canevas pour les formes paramétriques (`U`/`Alt+4`, contraintes `Maj` carré/cercle et `Alt` depuis le centre) et **outil Plume Bézier multi-points** (`Alt+5`, clics droits + glissés tangents + fermeture sur le 1er point).
> 2. **Sélection directe & édition de nœuds/poignées Bézier** (`Alt+2`) directement sur le canevas sur tout `VectorRig.Path`, avec conversion 1-clic des formes primitives (`rect`, `circle`, `line`) en tracé éditable.
> 3. **Éditeur d'Apparence Vectorielle avancé** (`MotionVectorAppearanceCard.svelte`) : gestion multi-éléments (`+ Rect`, `+ Cercle`, `+ Ligne`, `+ Tracé`, dupliquer/supprimer), couleurs & jetons sémantiques, terminaisons `line_cap`, `rx`, opacité `alpha`, **Trim Paths animables 1-clic** (`Statique` / `Intro 0→1` / `Outro 1→0` / `Onde`) et simplification de tracé (RDP).
> 4. **Combinaison vectorielle (`combine_graphics`)** : Fusionner (`merge`) et Soustraire (`subtract` en tracé composé `evenodd`) 2+ calques graphiques sélectionnés en 1 transaction atomique.
> 5. **Pont 1-clic SVG / VTracer → Calque Vectoriel modifiable (`import_svg_graphic`)** : convertir n'importe quel fichier `.svg` (ex. issu de VTracer ou importé comme `ImageClip`) en un `GraphicClip` `VectorRig` éditable point par point.
> **Rapport obligatoire à générer en fin de tâche :** `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M2-REPORT.md`

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers UI v2 (tous < 24 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionVectorHelpers.ts` *(fonctions pures : parseur/sérialiseur `d`, conversion primitive → `Path`, simplification RDP, calcul boîte englobante & normalisation `0..100`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionVectorCanvasOverlay.svelte` *(overlay SVG canevas pour cliquer-glisser Forme, Plume Bézier multi-points et édition directe des nœuds/poignées)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionVectorAppearanceCard.svelte` *(carte Apparence Vectorielle multi-éléments, Trim Paths animables, Combinaison & Simplification)*

### Fichiers Rust existants à modifier
1. `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs` *(2 nouveaux RPC `import_svg_graphic`, `combine_graphics` + fonctions pures `apply_*` + 4 nouveaux tests unitaires en mémoire → total **14 tests**)*
2. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router les 2 nouvelles méthodes RPC)*
3. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 3 nouveaux fichiers UI v2 M2 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` *(actions `createShapeRect`, `createPathGraphic`, `combineSelectedGraphics`, `importSvgGraphic`, état `selectedVectorElementIndex` & `liveVectorRigOverride`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewVectorRig.ts` *(respecter `view_box` sur `VectorRigElement::Path` et `fill-rule="evenodd"` pour les tracés composés)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(monter `<MotionVectorCanvasOverlay>` quand `motionWorkspaceMode` est actif, appliquer `liveVectorRigOverride` en live ; **rester strictement ≤ 43,5 Ko** — si besoin, déplacer le bloc `<style>` de `StudioPreviewStage.svelte` vers `studio-preview.css` pour gagner ~900 octets)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte` *(remplacer la carte inline Apparence Vectorielle par `<MotionVectorAppearanceCard />` + ajouter carte 1-clic **« Convertir SVG en Calque Vectoriel »** quand l'`ImageClip` sélectionné est un `.svg`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCanvasRibbon.svelte` *(ajouter boutons contextuels Fusionner / Soustraire quand ≥ 2 `GraphicClip`s sont sélectionnés)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` *(brancher la création Forme/Plume par glisser et passer `liveVectorRigOverride`)*
7. `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css` *(styles overlay dessin, poignées nœuds/Bézier, carte Apparence avancée, barre Pathfinder)*

### Garde-fous stricts
* **Zéro dépendance Cargo nouvelle** (ne pas toucher à `Cargo.toml`).
* **Respect strict de `#[serde(deny_unknown_fields)]` dans `vector_rig.rs`** : ne jamais émettre de champs absents de `VectorRigElement`.
* **Budget de modularité :** **0 fichier UI v2 > 45 Ko** (`46 080` octets) et **0 fichier `.rs` > 200 Ko** (`204 800` octets). Ne PAS modifier `studio.svelte.ts`.
* **Svelte 5 Runes :** toujours `structuredClone($state.snapshot(...))` avant de muter une copie d'un objet issu d'un store `$state`.

---

## 1. Backend Rust : `import_svg_graphic` & `combine_graphics` (`src/ui_bridge/studio_motion_ops.rs`)

### 1.1 `studio.composition.import_svg_graphic`
* **Paramètres :** `{ projectId, compositionId, svgPath?: string, svgMarkup?: string, label?: string, startUs?: number, durationUs?: number, xPercent?: number, yPercent?: number, widthPercent?: number, heightPercent?: number, trackId?: string }`
* **Logique (`parse_svg_markup_to_vector_rig(markup: &str) -> Result<VectorRigSpec, String>` + `apply_import_svg_graphic`) :**
  1. Si `svgMarkup` est absent/vide, lire `svgPath` (vérifier extension `.svg` insensible à la casse, vérifier `is_allowed_media_path` ou existence dans le dossier projet, taille max 512 Ko, UTF-8).
  2. Extraire le `viewBox="minX minY w h"` du tag `<svg ...>` (défaut `[0.0, 0.0, 100.0, 100.0]`, ou `width`/`height` numériques si `viewBox` absent).
  3. Parseur léger pur Rust sur le markup SVG (insensible aux retours à la ligne, ignore `<defs>`, `<metadata>`, `<script>`, `<style>`) qui extrait jusqu'à `MAX_VECTOR_RIG_ELEMENTS` (64) primitives dans l'ordre du document :
     * `<path ...>` : lit `d`, `fill`, `stroke`, `stroke-width`, `stroke-linecap`. Normalise les couleurs via `normalize_svg_color(raw)` (accepte `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(r,g,b)` → `#RRGGBB`, `"none"` / `"transparent"` → `"none"` ; repli `"#ffffff"` si omis sur `<path>` sans `stroke`). Garde uniquement les `d` valides passant `flatten_svg_path(&d).is_ok()` et `d.len() <= MAX_SVG_PATH_BYTES`. Stocke `view_box: Some([vb_x, vb_y, vb_w, vb_h])`.
     * `<rect ...>` : lit `x`, `y`, `width`, `height`, `rx`, `fill`, `stroke`, `stroke-width`, normalisés en coordonnées `0..100` relatives au `viewBox`.
     * `<circle ...>` : lit `cx`, `cy`, `r`, `fill`, `stroke`, `stroke-width`, normalisés en `0..100`.
     * `<line ...>` : lit `x1`, `y1`, `x2`, `y2`, `stroke`, `stroke-width`, normalisés en `0..100`.
  4. Si aucun élément valide n'est extrait : retourner `Err("Aucune primitive vectorielle exploitable trouvée dans ce SVG.".to_owned())`.
  5. Construire `VectorRigSpec { version: 1, elements }`, valider avec `validate_vector_rig(&rig)?`.
  6. Insérer le `GraphicClip` via `apply_add_graphic(...)` (`width_percent` par défaut `44.0`, `height_percent` ajusté au ratio du `viewBox` borné `12.0..85.0`).
  7. Le handler retourne `response` de `mutate_composition` avec `response["createdClipId"] = json!(clip_id)` et `response["elementCount"] = json!(element_count)`.

### 1.2 `studio.composition.combine_graphics`
* **Paramètres :** `{ projectId, compositionId, clipIds: string[], operation: "merge" | "subtract" }`
* **Logique (`apply_combine_graphics`) :**
  1. Vérifie qu'il y a au moins **2** `clipIds` distincts, tous présents dans `comp.graphic_clips`, et qu'aucune de leurs pistes n'est verrouillée.
  2. Calcule la boîte englobante commune sur le canevas `[min_l, min_t, max_r, max_b]` (en `%` du canevas, à partir de `x_percent`, `y_percent`, `width_percent.unwrap_or(28.0)`, `height_percent.unwrap_or(28.0)`).
  3. Projette chaque élément de chaque `GraphicClip` dans le nouveau repère local `0..100` de la boîte englobante :
     * Pour `operation == "merge"` : concatène les éléments projetés (`Rect`, `Circle`, `Line`, `Path` via transformation affine simple ou `view_box` ajusté) dans un unique `VectorRigSpec` (tronqué/vérifié ≤ 64 éléments).
     * Pour `operation == "subtract"` : convertit le 1er et les suivants en tracés SVG `d` projetés dans `0..100` (si un élément est un `Rect` → `M x y L x+w y L x+w y+h L x y+h Z`, si `Circle` → 2 arcs ou 4 cubiques, si `Path` → ré-échantillonné/transformé dans `0..100`), puis les concatène dans **un seul `VectorRigElement::Path`** (`view_box: Some([0.0, 0.0, 100.0, 100.0])`, héritant `fill`/`stroke` du 1er clip) pour un rendu troué `evenodd`.
  4. Crée le nouveau `GraphicClip` sur la piste du 1er clip (avec `start_us` = min, `duration_us` = max end - min start), retire les anciens clips source (ainsi que leurs entrées dans `clip_masks`, `clip_effects`, `clip_blend_modes`, `keyframes` et `transform_groups`), et appelle `comp.validate()?`.
  5. Le handler retourne `response` de `mutate_composition` avec `response["createdClipId"] = json!(new_clip_id)`.

### 1.3 Routage & Tests Rust
* Dans `src/ui_bridge/handlers/studio_dispatch.rs` :
  ```rust
  "studio.composition.import_svg_graphic" => {
      studio_motion_ops::handle_composition_import_svg_graphic(pid, params)
  }
  "studio.composition.combine_graphics" => {
      studio_motion_ops::handle_composition_combine_graphics(pid, params)
  }
  ```
* Dans `studio_motion_ops.rs`, ajouter **4 nouveaux tests unitaires en mémoire pure** (portant le total à **14 tests**) :
  1. `import_svg_graphic_parses_viewbox_paths_and_primitives`
  2. `import_svg_graphic_rejects_empty_or_invalid_svg`
  3. `combine_graphics_merges_two_vector_layers_atomically`
  4. `combine_graphics_subtract_builds_compound_evenodd_path`

---

## 2. Moteur de rendu `previewVectorRig.ts` (Parité `view_box` & `evenodd`)

Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewVectorRig.ts` :
1. Dans `renderElement` → `case 'path'`:
   * Ajouter `fill-rule="evenodd"` sur `<path ...>` (permettant les soustractions / tracés composés natifs).
   * Si `Array.isArray(el.view_box) && el.view_box.length === 4 && el.view_box[2] > 0 && el.view_box[3] > 0` :
     envelopper le `<path>` dans un `<svg x="0" y="0" width="100" height="100" viewBox="${vb[0]} ${vb[1]} ${vb[2]} ${vb[3]}" preserveAspectRatio="xMidYMid meet" overflow="visible">...</svg>` (et ajuster `stroke-width` proportionnellement à `Math.max(vb[2], vb[3]) / 100`) pour que tout SVG importé ou VTracer s'affiche exactement à l'échelle sans déformation !
2. Dans `renderVectorRigToSvgMarkup`: préserver `viewBox="0 0 100 100"`.

---

## 3. Helpers vectoriels purs (`motionVectorHelpers.ts`)

Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionVectorHelpers.ts` :
1. **Structures éditables :**
   ```ts
   export interface Vec2 { x: number; y: number }
   export interface EditableNode {
     x: number;
     y: number;
     inHandle: Vec2 | null;
     outHandle: Vec2 | null;
   }
   export interface EditableVectorPath {
     nodes: EditableNode[];
     closed: boolean;
     viewBox: [number, number, number, number];
   }
   ```
2. `parseEditableSvgPath(d: string, viewBox?: [number, number, number, number] | null): EditableVectorPath`
   * Parse `M/m`, `L/l`, `H/h`, `V/v`, `C/c`, `Q/q` (converti en cubique équivalent), `T/t`, `S/s`, `Z/z` en une liste propre de `EditableNode` (avec `inHandle` sur le nœud cible et `outHandle` sur le nœud précédent pour les segments `C`).
3. `serializeEditableSvgPath(path: EditableVectorPath): string`
   * Émet `M x y`, puis `C ...` si le segment a une poignée sortante/entrante ou `L x y` sinon, puis `Z` si `closed` (gère aussi le segment de fermeture courbe du dernier nœud vers le nœud 0). Arrondit à 2 décimales.
4. `convertElementToEditablePath(el: VectorRigElement): VectorRigElement`
   * Convertit `rect` (avec `rx` arrondi en cubiques si `rx > 0`), `circle` (4 cubiques `k = 0.55228475`), `line` (`M x1 y1 L x2 y2`) en `VectorRigElement` de `kind: 'path'` (et retourne `el` inchangé si déjà `path`).
5. `simplifyEditablePathRdp(path: EditableVectorPath, epsilon = 1.6): EditableVectorPath`
   * Algorithme Ramer-Douglas-Peucker sur les ancres (utile pour alléger les tracés VTracer) en préservant les extrémités et la fermeture.
6. `buildNormalizedPathClipFromCanvasPoints(nodes: EditableNode[], closed: boolean, strokeColor: string, fillColor: string | null, strokeWidth: number): { xPercent: number; yPercent: number; widthPercent: number; heightPercent: number; vectorRig: VectorRigSpec }`
   * Prend des nœuds en coordonnées canevas (`0..100` % X/Y), calcule leur boîte englobante avec une marge de sécurité (min 6 % × 6 %), renormalise tous les nœuds et poignées dans `0..100` (`view_box: [0, 0, 100, 100]`), et retourne la géométrie prête pour `studio.composition.add_graphic`.
7. `buildDragShapeSpec(preset: MotionShapePreset, start: Vec2, end: Vec2, opts: { shiftKey: boolean; altKey: boolean; aspectRatio: number; colorHex: string; strokeColor: string; strokeWidth: number })`
   * Calcule `{ xPercent, yPercent, widthPercent, heightPercent, label, boxStyle }` pour un dessin par cliquer-glisser (contraint carré/cercle si `shiftKey`, centré sur `start` si `altKey`, gère la direction réelle pour `line` et `arrow`).

---

## 4. Overlay Canevas Illustrator (`MotionVectorCanvasOverlay.svelte`)

Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionVectorCanvasOverlay.svelte` :
* Monté dans `StudioPreviewStage.svelte` quand `motionWorkspaceMode && interactiveCanvas && ['shape', 'pen', 'node'].includes(activeCanvasTool)` (et `PreviewTransformOverlay` reste masqué sur ces 3 outils).
* **Mode `shape` (Cliquer-glisser) :**
  * `onpointerdown` enregistre `start` (`xPercent`, `yPercent`).
  * `onpointermove` affiche un aperçu SVG fantôme en direct (`buildDragShapeSpec`) + pilule de dimensions (`L × H %`).
  * `onpointerup` : si déplacé `> 1.5%`, appelle `motionWorkspace.createDrawnShape(...)` avec la géométrie exacte ; sinon (clic simple), appelle `motionWorkspace.createShapeAt(start.x, start.y, ...)`.
* **Mode `pen` (Plume Bézier multi-points) :**
  * Maintient `penNodes: EditableNode[]` et `hoverPt: Vec2 | null`.
  * `onpointerdown` :
    * Si clic à `< 1.8%` du nœud 0 et `penNodes.length >= 2` → ferme (`closed = true`) et commit immédiatement via `motionWorkspace.createDrawnPath(...)`.
    * Sinon ajoute un nouveau nœud ; si l'utilisateur glisse avant `pointerup`, tire des poignées tangentes symétriques (`outHandle` = pointeur, `inHandle` = symétrique).
  * Affiche en direct le tracé cyan, le segment élastique vers le pointeur, tous les nœuds carrés et les poignées tangentes + une mini-barre flottante en bas du canevas : **`Terminer (Entrée)`** · **`Fermer`** · **`Annuler (Échap)`**.
  * Raccourcis clavier (uniquement quand `penNodes.length > 0`) : `Enter` = valider ouvert, `Backspace` = annuler dernier nœud, `Escape` = annuler le tracé.
* **Mode `node` (Sélection directe & Édition de nœuds `Alt+2`) :**
  * Inspecte le `GraphicClip` sélectionné (`studio.selectedClipId`) et son élément actif (`motionWorkspace.selectedVectorElementIndex`).
  * Si c'est un `Path` : projette ses `EditableNode` dans le repère de la boîte du clip sur le canevas (en tenant compte de `x_percent`, `y_percent`, `width_percent`, `height_percent`, et `view_box`).
  * Affiche le contour de guidage + les **points d'ancrage carrés** (sélectionnables au clic, déplaçables au glisser) + les **poignées Bézier rondes** (déplaçables ; symétrie miroir par défaut, cassée si `Alt` maintenu).
  * En cours de drag, met à jour `motionWorkspace.liveVectorRigOverride = { clipId, rig }` pour un rendu 60 fps instantané dans `StudioPreviewStage`, puis commit via `motionWorkspace.updateGraphic(clipId, { vectorRig })` au `pointerup` et nettoie l'override.
  * Double-clic sur un nœud : bascule entre angle droit (`inHandle = null, outHandle = null`) et courbe lisse (tangentes automatiques).
  * Touche `Delete` / `Backspace` (hors inputs) : supprime le nœud sélectionné (si ≥ 3 nœuds restants).
  * Si l'élément actif est une primitive (`rect`, `circle`, `line`), affiche une pilule centrée **« Convertir en tracé éditable »** qui convertit l'élément via `convertElementToEditablePath` et sauvegarde immédiatement.

---

## 5. Éditeur d'Apparence Vectorielle, Pathfinder & Pont VTracer (`MotionVectorAppearanceCard.svelte`, `MotionRightInspector.svelte`, `MotionCanvasRibbon.svelte`)

1. **`MotionVectorAppearanceCard.svelte` :**
   * Affiche :
     * **Liste compacte des primitives** du `VectorRig` (`#1 Rect`, `#2 Path`, …) sélectionnable (`motionWorkspace.selectedVectorElementIndex`) + boutons `+ Rect`, `+ Cercle`, `+ Ligne`, `+ Tracé`, `Convertir`, `×`.
     * **Couleurs & Contour** : sélecteurs `<input type="color">` + chips jetons (`accent`, `surface`, `text`, `none`) pour `fill` et `stroke`, `stroke_width`, `rx` (si `rect`), `line_cap` (`Arrondi` / `Plat` / `Carré` si `path`), et `alpha` (0..1).
     * **Trim Paths animables (si `kind === 'path'`)** : sélecteur de mode 1-clic :
       * `Statique` (`trim_start: 0..1`, `trim_end: 0..1` constants)
       * `Tracé Intro (0 → 1)` (`trim_end: { from: 0, to: 1, phase: 'intro', easing: 'ease_out' }`)
       * `Effacement Outro (1 → 0)` (`trim_start: { from: 0, to: 1, phase: 'outro', easing: 'ease_out' }`)
       * `Onde (Wave)` (`trim_end: { base: 0.65, amp: 0.3, freq: 1, phase_offset: 0 }`)
       * Sélecteur `easing` (`linear`, `ease_out`, `snappy`, `spring`) quand en mode `Intro` / `Outro`.
     * **Outils Tracé** (si `kind === 'path'`) : bouton **`Simplifier (RDP)`** + bouton **`Éditer les nœuds (Alt+2)`**.
2. **`MotionRightInspector.svelte` :**
   * Remplace l'ancien bloc Apparence Vectorielle inline par `<MotionVectorAppearanceCard {selectedGraphic} />`.
   * Quand un `ImageClip` est sélectionné et que son asset a un `path` finissant par `.svg` (ex. sortie VTracer), affiche une carte **« Source SVG / VTracer »** avec le bouton 1-clic **`Convertir en Calque Vectoriel modifiable`** qui appelle `motionWorkspace.importSvgGraphic({ svgPath: asset.path, label: asset.name, startUs: selectedImage.start_us, durationUs: selectedImage.duration_us })`.
3. **`MotionCanvasRibbon.svelte` :**
   * Quand ≥ 2 `GraphicClip`s sont présents dans `studio.selectedClipIds`, affiche dans le ruban central les 2 boutons compacts **`Fusionner`** (`combineSelectedGraphics('merge')`) et **`Soustraire`** (`combineSelectedGraphics('subtract')`).
   * Si un seul `GraphicClip` est sélectionné, affiche un bouton rapide **`Nœuds`** qui bascule `motionWorkspace.activeTool = 'node'`.
4. **`StudioPreviewStage.svelte` & `StudioMotionWorkspace.svelte` :**
   * Dans `StudioPreviewStage.svelte`, ajouter le prop optionnel `liveVectorRigOverride?: { clipId: string; rig: VectorRigSpec } | null` et l'utiliser dans le rendu de `activeGraphics` (`liveVectorRigOverride?.clipId === g.clip_id ? liveVectorRigOverride.rig : g.box_style?.vector_rig`).
   * Monter `<MotionVectorCanvasOverlay {comp} {stageFrameEl} activeTool={activeCanvasTool} />` dans `.stage-frame` quand `motionWorkspaceMode && interactiveCanvas && ['shape', 'pen', 'node'].includes(activeCanvasTool)`.
   * Sur `isDrawToolActive`, exclure `'shape'` / `'pen'` / `'node'` du `onpointerdown` direct de `.stage-frame` (désormais gérés par `MotionVectorCanvasOverlay`), tout en conservant `text` et `mask` sur `.stage-frame`.
   * Garder `PreviewTransformOverlay` masqué lorsque `['shape', 'pen', 'node', 'text', 'mask'].includes(activeCanvasTool)`.

---

## 6. Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et consigner les résultats exacts (codes retour, compteurs de tests, tailles des fichiers clés) dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M2-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 14 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** (en particulier `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `studio.svelte.ts`) et **0 fichier `.rs` > 204 800 octets**.
