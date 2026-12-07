# Audit Architecte & Correctifs Chirurgicaux — Lot M2

- **Date :** 2026-12-07
- **Verdict d'audit :** **CORRECTIONS CHIRURGICALES REQUISES (5 défauts concrets détectés à la relecture ligne par ligne)**
- **Destinataire :** Agent d'implémentation local.

L'implémentation du Lot M2 compile proprement (`pnpm check` = 0 erreur, `pnpm build` OK, `cargo clippy -- -D warnings` = 0 warning, `studio_motion_ops` 14/14, `parity_contract_tests` 3/3, 0 fichier hors budget < 45 Ko / < 200 Ko), mais l'audit ligne par ligne a mis en évidence **5 défauts concrets** (dont **2 bugs critiques d'interaction/géométrie** : lecture vidéo déclenchée à chaque clic Plume/Nœud et non-projection des `Path`/`Line` dans `combine_graphics`).

Appliquer **strictement dans l'ordre** les 5 correctifs ci-dessous, puis exécuter séquentiellement les validations de la Section 6 et ajouter `## 3. Revalidation post-audit M2` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M2-REPORT.md`.

---

## Correctif 1 (CRITIQUE — Lecture parasite au clic Plume/Nœud & Ratio SVG imbriqué) : `StudioPreviewStage.svelte` + `previewVectorRig.ts`

### Problèmes constatés
1. **`StudioPreviewStage.svelte` :** `onclick` et `ondblclick` sur `.stage-frame` ne testent pas `isVectorOverlayActive`. Conséquence : **chaque clic avec la Plume (`Alt+5`), Forme (`U`) ou Nœuds (`Alt+2`) lance/met en pause la lecture vidéo**, et un double-clic sur un nœud ouvre le mode Aperçu agrandi !
2. **`previewVectorRig.ts` :** l'élément `<svg>` imbriqué dans `case 'path'` utilise `preserveAspectRatio="xMidYMid meet"` à l'intérieur d'un `<svg>` racine `100×100` qui a `preserveAspectRatio="none"`. Comme `apply_import_svg_graphic` ajuste déjà la boîte du clip (`width_percent`/`height_percent`) au ratio du `viewBox`, cela provoque un **double écrasement** sur tout SVG importé non carré et un décalage entre le tracé affiché et les poignées de `MotionVectorCanvasOverlay.svelte` (`vbToCanvas`).

### Correction exacte
1. **Dans `StudioPreviewStage.svelte`** *(rester strictement ≤ 44 Ko)* :
   * Dans `onclick` de `.stage-frame` : ajouter `|| isVectorOverlayActive` à la garde `if (effectivePanTool || suppressNextFrameClick || editingTextClipId || isDrawToolActive || isVectorOverlayActive) return;`.
   * Dans `ondblclick` de `.stage-frame` : ajouter `|| isDrawToolActive || isVectorOverlayActive` à la garde.
2. **Dans `previewVectorRig.ts` :**
   * Dans `case 'path'`, remplacer `preserveAspectRatio="xMidYMid meet"` par `preserveAspectRatio="none"`.

---

## Correctif 2 (CRITIQUE — Rust : Sécurité `import_svg_graphic` & Projection `Path`/`Line` dans `combine_graphics`) : `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs`

### Problèmes constatés
1. `handle_composition_import_svg_graphic` lit `svg_path` directement via `std::fs::read_to_string` sans passer par `crate::project_media_paths::resolve_existing_media_path` ni vérifier `is_allowed_media_path`.
2. `parse_svg_markup_to_vector_rig` ne filtre pas chaque `<path>` par `crate::editing_studio::svg_path::flatten_svg_path(&d)` (`Ok(sp) if sp.len() <= MAX_PATH_SUBPATHS`), donc une seule balise `<path>` dégénérée dans un SVG VTracer fait échouer tout l'import. De plus `parse_svg_viewbox` est sensible à la casse sur `<svg`.
3. **Bug géométrique critique dans `apply_combine_graphics` :**
   * En mode `merge`, `other => combined_elements.push(other.clone())` ne projette ni `Line` ni `Path` dans la boîte englobante commune (`ox, oy, sx, sy`).
   * En mode `subtract`, `element_to_projected_path_d` retourne `Some(d.clone())` tel quel sur `VectorRigElement::Path` sans projeter ses coordonnées ni normaliser son `view_box` ! Deux tracés Plume ou convertis se superposent donc en plein cadre au lieu de conserver leurs positions relatives.

### Correction exacte
1. **Dans `handle_composition_import_svg_graphic` :**
   ```rust
   let resolved = crate::project_media_paths::resolve_existing_media_path(svg_path);
   if !crate::project_media_paths::is_allowed_media_path(&resolved) {
       return Err((
           "forbidden_media_path",
           "Le fichier SVG doit résider dans le hub projet autorisé.".to_owned(),
       ));
   }
   ```
   puis vérifier l'extension `.svg`, `metadata(&resolved)` (≤ 512 Ko) et lire `read_to_string(&resolved)`.
2. **Dans `parse_svg_markup_to_vector_rig` :**
   * Importer `MAX_PATH_SUBPATHS` depuis `vector_rig` et `flatten_svg_path` depuis `crate::editing_studio::svg_path`.
   * Pour chaque `<path>`, vérifier `let Ok(subpaths) = flatten_svg_path(&d) else { continue; }; if subpaths.is_empty() || subpaths.len() > MAX_PATH_SUBPATHS { continue; }`.
   * Dans `normalize_svg_color`, supporter aussi `"black" => Some("#000000")`, `"white" => Some("#ffffff")`, `"currentcolor" => Some("accent")`.
   * Dans `parse_svg_viewbox`, rechercher `<svg` via `markup.to_ascii_lowercase().find("<svg")`.
3. **Dans `apply_combine_graphics` et `element_to_projected_path_d` :**
   * Ajouter un helper `project_path_d_to_100(d: &str, view_box: Option<[f32; 4]>, ox: f32, oy: f32, sx: f32, sy: f32) -> Option<String>` utilisant `flatten_svg_path(d)` :
     * Prend `let [vx, vy, vw, vh] = view_box.unwrap_or([0.0, 0.0, 100.0, 100.0]);` (avec garde `vw > 0.0 && vh > 0.0`).
     * Pour chaque `subpath` non vide, projette chaque point `[px, py]` vers `nx = ox + ((px - vx) / vw) * 100.0 * sx`, `ny = oy + ((py - vy) / vh) * 100.0 * sy` et sérialise `M ... L ...` (+ `Z` si `subpath.closed`).
   * Utiliser `project_path_d_to_100` dans `element_to_projected_path_d` pour `VectorRigElement::Path` **et** dans `merge` pour `VectorRigElement::Path` (avec `view_box: Some([0.0, 0.0, 100.0, 100.0])`), et projeter `x1, y1, x2, y2` pour `VectorRigElement::Line` !
   * Si un clip source a `vector_rig: None`, synthétiser un `VectorRigElement::Rect` plein (`0,0,100,100`, `fill: Some(g.color_hex.clone())`) afin d'éviter un rig vide.
4. **Ajouter 1 test unitaire dans `studio_motion_ops.rs` (total : 15 tests) :**
   * `combine_graphics_projects_lines_and_paths_preserving_relative_positions` : combine 2 `GraphicClip` contenant chacun un `VectorRigElement::Path` (à `x = 25%` et `x = 75%`) en mode `merge` puis vérifie que le 1er tracé reste dans la moitié gauche (`x < 50`) et le 2e dans la moitié droite (`x > 50`).

---

## Correctif 3 (FONCTIONNEL — `S/s/T/t`, `aspectRatio`, tous les presets, Double-clic nœud & Poignées Plume) : `motionVectorHelpers.ts` & `MotionVectorCanvasOverlay.svelte`

### Problèmes constatés
1. `parseEditableSvgPath` ne gère pas `S/s` ni `T/t` : le preset `path_wave` (`M 6 65 Q 28 15 50 50 T 94 35`) **perd son dernier point** dès qu'on passe en mode `Nœuds`.
2. `buildDragShapeSpec` ignore `opts.aspectRatio` sous `Maj` (un carré/cercle en 16:9 sort en rectangle 16:9), ignore les presets `arrow` / `viewfinder` / `path_wave` (remplacés par un rectangle), et ignore la direction réelle de `line`.
3. `convertElementToEditablePath` ignore `rx` sur un `rect` arrondi.
4. `MotionVectorCanvasOverlay.svelte` :
   * Utilise `motionWorkspace.selectedVectorElementIndex` sans clamp dans `startNodeDrag`, `handleKeyDown` et `Convertir`.
   * N'a pas le **double-clic sur un nœud** pour basculer angle droit ↔ courbe lisse.
   * Ne rend ni le contour guide du tracé en mode `node`, ni les poignées tangentes de `penNodes` en mode `pen`, ni la pilule `L × H %` + prévisualisation fidèle en mode `shape`, ni `onclick={(e) => e.stopPropagation()}` sur `.motion-vector-overlay`.
   * Passe `keepTool: dragShift` sur `createDrawnShape` (conflit avec `Maj` = carré/cercle).

### Correction exacte
1. **Dans `motionVectorHelpers.ts` :**
   * Dans `parseEditableSvgPath` : suivre le dernier point de contrôle (`lastQuadCp`, `lastCubicCp`, `lastCmd`) et implémenter `S/s` (reflet cubique) et `T/t` (reflet quadratique converti en cubique).
   * Dans `buildDragShapeSpec` :
     * Sous `opts.shiftKey` : calculer `const ar = Math.max(0.2, opts.aspectRatio || 1); const sizeNorm = Math.max(Math.abs(dx) * ar, Math.abs(dy)); dx = (dx >= 0 ? 1 : -1) * (sizeNorm / ar); dy = (dy >= 0 ? 1 : -1) * sizeNorm;`.
     * Supporter tous les `MotionShapePreset` : `rect`, `rounded_rect`, `circle`, `line` (orientée selon le signe réel de `dx`/`dy` entre les coins du cadre), `arrow` (2 éléments `line` + pointe `path`), `viewfinder`, `path_wave`.
   * Dans `convertElementToEditablePath` : pour `rect` avec `rx > 0`, émettre les 4 coins arrondis en courbes cubiques (`r = Math.min(rx, w / 2, h / 2)`, `k = r * 0.55228475`).
2. **Dans `MotionVectorCanvasOverlay.svelte` :**
   * Ajouter `const safeElIdx = $derived(activeRig && activeRig.elements.length > 0 ? Math.max(0, Math.min(activeRig.elements.length - 1, motionWorkspace.selectedVectorElementIndex)) : 0);` et l'utiliser partout (y compris dans `activeElement`, `startNodeDrag`, `handleKeyDown`, et le bouton `Convertir`).
   * Ajouter `onclick={(e) => e.stopPropagation()}` et `ondblclick={(e) => e.stopPropagation()}` sur `.motion-vector-overlay`.
   * Passer `keepTool: false` à `createDrawnShape` (réserver `Maj` à la contrainte carré/cercle).
   * En mode `shape` (pendant le drag) : calculer le spec live via `buildDragShapeSpec(...)`, afficher l'aperçu géométrique fidèle (`<ellipse>` si `circle`, `<line>` si `line`, `<rect>` sinon) et une pilule `.motion-drag-dims` affichant `{spec.widthPercent.toFixed(0)}% × {spec.heightPercent.toFixed(0)}%`.
   * En mode `pen` : dessiner les tangentes et poignées rondes (`n.inHandle` / `n.outHandle`) de chaque `penNodes`.
   * En mode `node` : dessiner le tracé guide en pointillés cyan (`<path>` projeté) et ajouter `ondblclick={(e) => toggleNodeSmooth(e, idx)}` sur chaque `.motion-node-anchor` (si le nœud a déjà des poignées → les passe à `null` ; sinon calcule des tangentes automatiques à 25 % de la corde `prev → next` et sauvegarde).

---

## Correctif 4 (COMPLÉTUDE SPEC — Éditeur d'Apparence complet) : `MotionVectorAppearanceCard.svelte`

Compléter `MotionVectorAppearanceCard.svelte` selon la Section 5 de `LOT-M2-SPEC.md` :
1. **Suppression d'élément :** si `elements.length > 1`, afficher un bouton `×` pour retirer l'élément actif (en mettant à jour `motionWorkspace.selectedVectorElementIndex`).
2. **Couleurs & Jetons sémantiques :** pour `fill` et `stroke`, afficher un `<input type="color">` synchronisé (si valeur `#RRGGBB`) à côté du champ texte + 4 mini-chips cliquables (`accent`, `surface`, `text`, `none`).
3. **Propriétés manquantes :**
   * Si `activeEl.kind === 'rect'` : champ `rx` (Rayon coins).
   * Si `activeEl.kind === 'path'` : sélecteur `line_cap` (`round` / `butt` / `square`).
   * Si `'alpha' in activeEl` et `typeof activeEl.alpha === 'number' || activeEl.alpha === undefined` : champ numérique `Opacité (0–1)` (pas `0.05`).
4. **Trim Paths complets (si `activeEl.kind === 'path'`) :**
   * En mode Statique (`typeof activeEl.trim_start === 'number' && typeof activeEl.trim_end === 'number'`) : ré-exposer les 2 champs numériques `Trim Début` et `Trim Fin` (`0..1`, pas `0.05`).
   * Si `trim_start` ou `trim_end` est un objet `Range` (`'from' in ...`) : afficher un `<select>` `Easing` (`linear`, `ease_out`, `snappy`, `spring`).

---

## Correctif 5 (NETTOYAGE) : `StudioMotionWorkspace.svelte`

Dans `handleCanvasToolPointerDown`, retirer les branches mortes `if (tool === 'shape')` et `else if (tool === 'pen')` (désormais gérées intégralement par `MotionVectorCanvasOverlay.svelte`), en conservant uniquement `text` et `mask`.

---

## Section 6 — Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et ajouter `## 3. Revalidation post-audit M2` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M2-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 15 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. Vérifier les tailles exactes : **0 fichier UI v2 > 46 080 octets** (notamment `StudioPreviewStage.svelte`) et **0 fichier `.rs` > 204 800 octets**.
