# Plan Directeur — Transformation de la vue « Timeline » en Atelier Motion & Vector (After Effects × Illustrator)

Document de pilotage d'architecture pour l'évolution progressive de la vue **`Vues du Studio → Timeline`** (`app.studioView === 'timeline'`) dans Track Content Desktop (`--ui=v2`), inspirée du paradigme **DaVinci Resolve** (une seule base de données `Composition` + un seul `playheadUs` synchronisés en temps réel entre toutes les vues, avec une ergonomie dédiée par métier).

---

## 1. Positionnement produit & synchronisation inter-vues

| Vue du Studio | Métier | Rôle exact |
| :--- | :--- | :--- |
| **Texte · Audio · Visuels · Rythme** | Préparation & Sourcing | Script, voix, silences, B-rolls, séquenceur, teasers. |
| **Montage vidéo** | Cut / Edit (CapCut / Premiere) | Assemblage rapide, coupes, pistes magnétiques, templates prêts à l'emploi. |
| **Timeline** (`studioView === 'timeline'`) | **Motion & Vector (After Effects × Illustrator)** | **Création vectorielle native (`VectorRig` / SVG), masques (`clip_masks`), parenting / Null (`transform_groups`), Dope Sheet par propriété, Graph Editor Bézier, alignement, mode Fil de fer, pré-compositions, Audio-Réactivité, Caméra 2.5D et co-édition Agent-First.** |
| **Comparaison · Frame sélectionnée · Lecteur vidéo** | Contrôle & Validation | Comparaison 1–4 références, revue image par image et livraison. |

---

## 2. Protocole Architecte Cloud ↔ Agent Local

* **Architecte Cloud :** audit du dépôt, rédaction des spécifications exhaustives `LOT-MX-SPEC.md`, audit ligne par ligne post-implémentation (`LOT-MX-AUDIT.md`), validation des portes qualité avant passage au lot suivant.
* **Exécuteur Local :** implémentation stricte et littérale de `LOT-MX-SPEC.md` / `LOT-MX-AUDIT.md`, exécution séquentielle des vérifications (`pnpm check` = **0 erreur**, `pnpm build`, `cargo check`, `cargo clippy -- -D warnings`, `cargo test`), puis rédaction de `LOT-MX-REPORT.md`.

### Garde-fous techniques obligatoires
1. **Budget de modularité strict :** **0 fichier UI v2 > 45 Ko** (`46 080` octets) et **0 fichier `.rs` > 200 Ko** (`204 800` octets).
2. **Svelte 5 Runes :** toujours envelopper dans `$state.snapshot(...)` avant tout `structuredClone(...)` sur un objet issu d'un store `$state`.
3. **Qualité statique & tests :** `pnpm check` = 0 erreur, `pnpm build` = code 0 (`dist/index.html` synchronisé), `cargo check` = code 0, `cargo clippy -- -D warnings` = 0 warning, `cargo test` = 0 échec.

---

## 3. Feuille de route des 5 Lots (M0 → M4)

| Lot | Périmètre principal | Spécification / Audit | Rapport local | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot M0** | **Assainissement transversal & Châssis dédié « Motion & Vector »** : module Rust `studio_motion_ops.rs`, typage TS schema v13 aligné (`VectorRig`, `clip_masks`, `transform_groups`), moteur de rendu partagé `previewVectorRig.ts`, correctif `add_text` (`xPercent`), pliage/dépliage 1-clic des gabarits + Solo dans `TimelineTrackHeaders`, nouveau châssis `StudioMotionWorkspace.svelte`. | `LOT-M0-SPEC.md` / `LOT-M0-AUDIT.md` / `LOT-M0-AUDIT-FINAL.md` | `LOT-M0-REPORT.md` | **Validé (0 erreur TS, Clippy & 5/5 tests)** |
| **Lot M1** | **Socle After Effects complet** : 3 micro-finitions M0, déblocage keyframes `TransformGroup`, 3 RPC Rust (`upsert_transform_group`, `delete_transform_group`, `batch_update_keyframes`), Dope Sheet interactif (drag, multi-sélection/lasso, `Alt+glisser` étirement, Copier/Coller, `F9` groupé), Graph Editor Bézier interactif (poignées P1/P2 draggables + modes Courbe & Vitesse + Pic `×`), Null Objects / Parenting, Fusion `studio.data.blendModes` et pistes Shy. | `LOT-M1-SPEC.md` / `LOT-M1-AUDIT.md` | `LOT-M1-REPORT.md` | **Validé (0 erreur TS, Clippy & 10/10 tests)** |
| **Lot M2** | **Socle Illustrator complet** : dessin par cliquer-glisser sur le canevas (formes paramétriques `U` avec `Maj`/`Alt`, outil Plume Bézier `P` multi-points), sélection directe & édition de nœuds/poignées (`Alt+2`) sur `VectorRig.Path` + conversion primitives → tracé, éditeur d'Apparence avancé multi-éléments + Trim Paths animables 1-clic (`Intro`/`Outro`/`Onde`), combinaison vectorielle (`combine_graphics` Fusion & Soustraction) + simplification RDP, et pont 1-clic **SVG / VTracer → Calque Vectoriel modifiable** (`import_svg_graphic`). | `LOT-M2-SPEC.md` / `LOT-M2-AUDIT.md` | `LOT-M2-REPORT.md` | **Validé (0 erreur TS, Clippy & 15/15 tests)** |
| **Lot M3** | **Masques interactifs sur canevas, Motion Path spatial & Pré-compositions (Isolation)** : édition graphique directe des masques sur le canevas (dessin par glisser, 8 poignées, rayon coin, inversion, contour progressif 60 fps), trajectoire spatiale (`Motion Path`) éditable sur l'image dès ≥ 2 clés Position (courbe échantillonnée + points de vitesse + drag des clés sur l'image), et mode **Isolation / Pré-composition** sur un `template_instance` ou groupe Null avec fil d'Ariane cliquable (`Chronologie 01 › Quiz`). | `LOT-M3-SPEC.md` / `LOT-M3-AUDIT.md` | `LOT-M3-REPORT.md` | **Validé (0 erreur TS, Clippy & 15/15 tests)** |
| **Lot M4** | **Superpouvoirs Studio** : liaisons **Audio-Réactives** basées sur `peak_profile.rs` (`bake_audio_reactive` vers keyframes natifs), **Caméra 2.5D virtuelle** (profondeur Z par piste + parallaxe live 60 fps + bake atomique `apply_camera_25d`), et **Contrats JSON Agent-First** (`motion-scene-patch.v1.schema.json`, `export_motion_scene_json`, `apply_motion_scene_json` + découverte CLI `motion_studio.rs`). | `LOT-M4-SPEC.md` / `LOT-M4-AUDIT.md` | `LOT-M4-REPORT.md` | **Validé** (0 erreur TS, Clippy, 21/21 tests & schéma CLI indexé) |
