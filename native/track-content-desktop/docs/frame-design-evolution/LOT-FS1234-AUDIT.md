# LOT-FS1234-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Bloquants avant Clôture FS1 → FS4

Date : 2026-12-19  
Périmètre audité : lecture directe ligne par ligne de `ops.rs`, `materialize.rs`, `cloud.rs`, `tests.rs`, `studio_frame_studio.rs`, `FrameReviewThumbnailComposer.svelte`, `StudioFrameReviewView.svelte`, `frameDesignStore.svelte.ts`, `FrameDesignStudioWorkspace.svelte`, `FrameDesignCanvasStage.svelte`, `FrameDesignLayersPanel.svelte`, `FrameDesignInspectorPanel.svelte` et `LOT-FS1234-REPORT.md`.  
Verdict : **NON VALIDÉ (CLÔTURE REFUSÉE) — 5 défauts majeurs bloquants constatés dans le code réel (coquille UI sans affichage `<img>`, `materialize.rs` factice qui n'écrit rien dans `Composition`, bug `sourceLocalPath` non utilisé, fonctionnalités Atelier manquantes, et tests incomplets).**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **Zéro IA locale & Politique 0 € :** `tools/frame-decompose-onnx.py` absent, 0 dépendance ONNX/LaMa/Python dans `frame_studio/`, verrou `BILLING_REQUIRED_BLOCKED` fonctionnel, 10 fichiers protégés intacts, 0 `#[allow(dead_code)]`, 0 `Command::new` brut.
- **Plomberie CLI / RPC / SSOT / Skills / Verifier :** 10 commandes `frame-studio` indexées, 4 schémas JSON v1, 35ᵉ skill `frame_design_parallax_studio`, 2 verrous `quality.rs`, `parity_contract_tests.rs`, `studio_frame_review.rs` (`cutout_subject` lu depuis params), `ops.rs::capture_real_frame_from_store` (extraction FFmpeg + `preview_capture`).

---

## Correctif 1 (CRITIQUE — `FrameDesignCanvasStage.svelte` n'affiche aucune image `<img>` et n'offre aucun outil interactif)

### Défauts constatés dans le code (`FrameDesignCanvasStage.svelte`, 53 lignes)
1. Les calques raster (`background_clean_plate`, `subject_cutout`, `midground_cutout`, `image_layer`) n'ont **aucune balise `<img>`** : le composant affiche littéralement `<div class="fd-status">{layer.name}</div>` (du texte brut `"Image de base"` sur un fond vide) !
2. Les calques `callout_component` affichent juste une pilule texte `{layer.name}` au lieu de leur rendu SVG ou carte structurée.
3. Aucun des outils interactifs promis dans `LOT-FS2-SPEC.md` (`V` Sélection/drag/poignées de redimensionnement, `W` Baguette Magique Chroma au clic sur pixel, `E` Gomme Magique pinceau-masque générant un PNG base64 → `remove_zone_inpaint`, `R`/`O`/`A`/`P` Formes/Flèches/Plume, cadre pointillé d'overscan) n'est câblé dans le canevas.

### Correction exacte
- Dans **`FrameDesignCanvasStage.svelte`** (`< 21 000 o`) + **`frameDesignHelpers.ts`** (`< 12 000 o`) :
  1. Importer `bridge` (`../../../lib/ipc`) et afficher réellement chaque calque ayant `layer.assetPath` avec `<img src={bridge.mediaUrl(layer.assetPath) + '&rev=' + frameDesign.activeDoc.revision} alt={layer.name} draggable="false" />` (`width: 100%; height: 100%; object-fit: cover` pour le fond ou `contain` pour les calques, avec filtres CSS issus de `layer.grade`: `brightness`, `contrast`, `saturate`, `blur` et `mix-blend-mode: {layer.blendMode}`, `transform` incluant `scale(scaleX, scaleY) rotate(rotationDeg)` + parallaxe souris si actif).
  2. Afficher les calques `vector_shape` en `<svg viewBox="0 0 100 100">` (`rect`, `ellipse`, `arrow`, `line`, `path` avec `fillHex`/`strokeHex`/`strokeWidth`) et les calques `callout_component` sous forme de vraie carte éditoriale visuelle (valeur/label/source issus de `layer.component.props`, stylée avec les couleurs de niche) ou `<img>` si `layer.assetPath` est présent.
  3. Implémenter les interactions directes sur le canevas :
     - **Outil `select` (`V`) :** clic sélectionne un calque, glisser-déposer met à jour `xNorm`/`yNorm` en direct puis commite `update_layer` au relâchement, plus 4 poignées d'angle de redimensionnement (`wNorm`/`hNorm`) + guides magnétiques centre (50 % X / 50 % Y).
     - **Outil `wand` (`W` — Baguette Magique Chroma Pur Rust) :** un clic sur un calque raster échantillonne la couleur du pixel cliqué sur un canvas 2D hors-écran et déclenche `frameDesign.patch([{ op: 'chroma_cutout_layer', layer_id, chroma_hex, tolerance }])`.
     - **Outil `eraser` (`E` — Gomme Magique Pur Rust) :** surcouche `<canvas>` de dessin au pinceau-masque (rayon réglable) qui trace les zones à effacer en rouge translucide, puis boutons **`Appliquer gomme`** (exporte le masque PNG base64 et appelle `remove_zone_inpaint`) / **`Effacer trait`**.
     - **Outils `rect` (`R`), `arrow` (`A`), `text` (`T`) :** clic sur le canevas crée le calque directement à l'endroit cliqué.
     - En mode **`Aperçu Parallaxe 3D`**, afficher un cadre pointillé subtil indiquant la zone de cadrage finale + l'état d'overscan (`overscanSafe`).

---

## Correctif 2 (CRITIQUE — `src/editing_studio/frame_studio/materialize.rs` est un stub factice qui n'écrit RIEN dans la timeline SQLite)

### Défaut constaté dans le code (`materialize.rs`, lignes 50–124)
`materialize_frame_document()` n'ouvre jamais `StudioStore`, ne charge jamais la `Composition` active, n'importe aucun asset, ne crée ni piste ni `ImageClip` ni `TextClip` ni `ClipStageMeta` ni `StageCameraKey`, et n'appelle jamais `subprojects::create_subproject_in_conn`. Il invente juste des chaînes factices `fd_...` et `sub_fd_...` : **rien n'est matérialisé sur la timeline !**

### Correction exacte (`src/editing_studio/frame_studio/materialize.rs`, `< 22 000 o`)
1. Ouvrir `let mut studio_store = crate::editing_studio::StudioStore::open()?;` et résoudre la composition cible (`doc.composition_id`, ou `comps.first()` si `"main"`/vide ; erreur claire si aucune composition n'existe).
2. En mode `dry_run == false` :
   - Créer/réutiliser les pistes ordonnées dans `comp.tracks` (`FD · Décor`, `FD · Plan moyen`, `FD · Sujet`, `FD · Titres/Callouts`).
   - Pour chaque calque visible du `FrameCanvasDocument` (du bas vers le haut) :
     - Si `TextLayer` (`layer.text` présent) : pousser un vrai `TextClip` dans `comp.text_clips` sur `[start_us, start_us + duration_us]` (avec `x_percent`, `y_percent`, `font_size_px`, `color_hex`, `bold`) + inscrire `ClipStageMeta { role, z_depth, ground_offset_y: 0.0, behind_characters, body_rig: None }` dans `comp.clip_stage_meta`.
     - Si `VectorShape` ou `CalloutComponent` sans fichier image : générer le fichier `.svg` dans `doc_dir` (via `components::render_component_svg` ou SVG de forme) et le traiter comme asset image importé.
     - Pour tout calque raster / SVG (`asset_path` existant sur disque) : importer l'asset dans la composition via `crate::editing_studio::composition::import_composition_asset_with_id_from_store(&studio_store, &doc.project_id, &comp.composition_id, Path::new(&path), CompositionAssetKind::Image, &asset_id)?`, l'ajouter à `comp.assets`, créer un vrai `ImageClip` sur `[start_us, start_us + duration_us]` dans `comp.image_clips`, inscrire `ClipStageMeta` dans `comp.clip_stage_meta`, et sur le fond (`Background`) ajouter un keyframe `Scale` (`>= required_overscan`) dans `comp.keyframes` pour garantir 0 bord noir !
   - Programmer 2 vrais keyframes `StageCameraKey` (début et fin de plage en frames `fps = comp.fps.max(1.0)`) dans `comp.stage_camera.keyframes` selon `req.camera_preset` (`parallax_push_in`, `parallax_drift_lr`, `rack_focus_subject` + `StageFocusMode::Clip`, `dramatic_reveal`, `static_clean`).
   - Sauvegarder la composition (`comp.revision = comp.revision.saturating_add(1); let saved = studio_store.save_composition(&comp)?;`).
   - Si `req.as_subproject == true` et `!created_clip_ids.is_empty()` : appeler le vrai `crate::editing_studio::subprojects::create_subproject_in_conn(&db.connection, &saved, None, &sub_name, &created_clip_ids)?` et récupérer le vrai `summary.subproject_id`.
   - Émettre `cli_notify` en CLI et `PushEvent::new("studio.composition.updated", ...)` en RPC (`studio_frame_studio.rs` doit émettre `studio.composition.updated` après `materialize` non `dry_run` !).
3. Extraire un helper testable `materialize_document_into_store(&mut StudioStore, &rusqlite::Connection, &mut FrameCanvasDocument, &MaterializeRequest)` afin de tester toute la matérialisation dans un répertoire temporaire isolé.

---

## Correctif 3 (CRITIQUE — Bug latent non corrigé dans `FrameReviewThumbnailComposer.svelte:380`)

### Défaut constaté
La prop `sourceLocalPath = null` a été déclarée mais **jamais utilisée** : la ligne 380 exécute toujours :
```ts
const srcPath =
  (frameReview as unknown as { selectedFrame?: { path?: string } }).selectedFrame?.path ?? '';
```
### Correction exacte
Dans `FrameReviewThumbnailComposer.svelte:379-382` :
```ts
const srcPath = sourceLocalPath?.trim() ?? '';
```
Et ajouter dans `StudioFrameReviewView.svelte` un bouton discret **`Retoucher dans l'Atelier`** sur les 3 onglets existants (`Images de la timeline`, `Planche de conception`, `Captures vidéo`) qui appelle `frameDesign.openAtTimecode(pid, cid, tcSec, itemPath)` et ouvre `designMode = true` (y compris lorsqu'un ancien `activeDoc` existait déjà — ne pas bloquer l'ouverture sur `!frameDesign.activeDoc` !).

---

## Correctif 4 (HAUT — Compléter l'ergonomie de l'Atelier Instant `t`, le Pont Google Flow CEF et le Keyring Gemini)

1. **`FrameDesignStudioWorkspace.svelte` (`< 16 000 o`) :**
   - Ajouter la barre d'outils directe (`V` Sélection · `W` Baguette Chroma · `E` Gomme Magique · `T` Texte · `R` Forme · `A` Flèche) + sélecteur des documents `Frame & Design` déjà créés dans le projet + bouton **`Capturer instant t courant`** + bouton **`Miniature 1280×720`** (appelle `inspect` standard pour rendre le composite puis ouvre `frameReview.thumbnailMode = true` avec ce rendu comme source !).
   - Afficher une **modale de prévisualisation de la Grille 3 vues** (`lastInspectPath` via `bridge.mediaUrl(...)`) dès que l'utilisateur clique sur **`Grille 3 vues`**, avec le verdict chiffré (`Overscan OK / Bords exposés`).
2. **`FrameDesignLayersPanel.svelte` (`< 14 000 o`) :**
   - Ajouter Monter / Descendre (`reorder_layers`), Supprimer (`remove_layer`), Verrouiller (`locked`), Écrêtage (`clip_to_below`), et boutons rapides `+ Texte`, `+ Forme`, `+ Flèche`, **`+ Importer calques PNG`**.
3. **`FrameDesignInspectorPanel.svelte` (`< 18 000 o`) :**
   - Pour **`Google Flow (CEF)`** : bouton **`Ouvrir Google Flow (CEF)`** (copie le prompt `flow-handoff-prompt.json` et appelle `app.openScreen('browser')`) + formulaire léger **`Importer calques Flow/PNG`** (chemins *clean plate* + calques RGBA + case *Auto-chroma* → appelle `studio.frame_studio.import_layers`).
   - Pour le calque sélectionné : édition directe du **texte / taille / couleur**, **opacité**, **mode de fusion**, **rôle sémantique**, **derrière personnages**, boutons d'ancrage 1-clic (`Derrière sujet`, `Centrer`, `Haut-Gauche`, `Bas-Droite`), **luminosité / contraste / saturation / flou bokeh**, et curseur **durée timeline** (`1.5–12 s`) + case **Sous-projet** + voyant d'overscan (`requiredScale`).
4. **`frameDesignStore.svelte.ts` (`< 16 000 o`) :**
   - Ajouter la méthode `importLayers(...)`, `selectDocument(docId)`, `inspectSingleComposite()` et l'écoute temps réel WebSocket `bridge.onEvent('studio.frame_studio.updated', ...)`.
5. **`src/editing_studio/frame_studio/cloud.rs` & `ops.rs` :**
   - Dans `cloud.rs::read_gemini_api_key()`, lire aussi la clé stockée dans le Keyring Windows via `crate::editing_studio::voice_studio::keyring_store` (ou le même service `TrackContentDesktop` utilisé par Voice Studio) en plus de `GEMINI_API_KEY`.
   - Dans `ops.rs::capture_real_frame_from_store`, exclure aussi `!comp.disabled_clip_ids.contains(&vc.clip_id)` dans le filtre `VideoClip`, et extraire `capture_real_frame_from_store_with(&StudioStore, ...)` pour les tests isolés.

---

## Correctif 5 (HAUT — Vrais Tests Unitaires Bout-en-Bout & Passe Unique Finale)

1. Dans **`src/editing_studio/frame_studio/tests.rs`** (passer de 7 à **>= 11 tests**) ajouter les 4 tests critiques manquants :
   - `open_without_source_captures_real_image_clip_pixel_from_composition` *(prouve qu'on capture le vrai pixel vert `[0, 200, 0]` d'un `ImageClip` à l'instant `t`, et PAS le fond uni `[15, 23, 42]`, et ignore un `VideoClip` désactivé/masqué)* ;
   - `materialize_writes_real_tracks_clips_stage_meta_camera_and_subproject` *(prouve que `comp.image_clips`, `comp.text_clips`, `comp.clip_stage_meta`, `comp.stage_camera.keyframes`, le keyframe overscan du fond et la table `studio_subprojects` sont réellement écrits dans SQLite !)* ;
   - `import_layers_ingests_external_pngs_and_updates_overscan` ;
   - `inspect_parallax_test_grid_writes_3_view_png_and_marks_verified`.
2. **Passe Unique de Vérification (une seule fois après les 5 correctifs, application fermée) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` → **`0 error`**
   - **1× `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`** → **`6/6 PASS (FAIL: 0, WARN: 0)`** (reconstruit `dist/index.html`, vérifie Clippy `-D warnings` et tous les tests Rust)
   - **1× `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`** + les 5 smoke tests CLI + mise à jour complète de `native/track-content-desktop/docs/frame-design-evolution/LOT-FS1234-REPORT.md` (section `## 5. Revalidation post-audit FS1–FS4`).
