# Plan Directeur — Transformation de la vue « Timeline » en Atelier Motion & Vector (After Effects × Illustrator)

Document de pilotage d'architecture pour l'évolution progressive de la vue **`Vues du Studio → Timeline`** (`app.studioView === 'timeline'`) dans Track Content Desktop (`--ui=v2`), inspirée du paradigme **DaVinci Resolve** (une seule base de données `Composition` + un seul `playheadUs` synchronisés en temps réel entre toutes les vues, avec une ergonomie dédiée par métier).

---

## 1. Positionnement produit & synchronisation inter-vues

| Vue du Studio | Métier | Rôle exact |
| :--- | :--- | :--- |
| **Texte · Audio · Visuels · Rythme** | Préparation & Sourcing | Script, voix, silences, B-rolls, séquenceur, teasers. |
| **Montage vidéo** | Cut / Edit (CapCut / Premiere) | Assemblage rapide, coupes, pistes magnétiques, templates prêts à l'emploi. |
| **Timeline** (`studioView === 'timeline'`) | **Motion & Vector (After Effects × Illustrator)** | **Création vectorielle native (`VectorRig` / SVG), masques (`clip_masks`), parenting / Null (`transform_groups`), Dope Sheet par propriété, Graph Editor Bézier, alignement, mode Fil de fer et pré-compositions.** |
| **Comparaison · Frame sélectionnée · Lecteur vidéo** | Contrôle & Validation | Comparaison 1–4 références, revue image par image et livraison. |

**Règle de synchronisation absolue :**
* Toute modification effectuée dans `Timeline` (calque graphique/vectoriel, masque, groupe parent, courbe Bézier, alignement, pliage de template) passe par `Composition` (schema v13+) en SQLite et émet `studio.composition.updated`.
* Tout rendu vectoriel (`VectorRig`), masque (`clip_masks`) et héritage parent (`transform_groups`) est intégré dans les modules partagés du lecteur (`StudioPreviewStage.svelte` + `previewVectorRig.ts` + `previewStageModel.ts`) afin que **`Montage vidéo`, `Timeline`, `Comparaison`, `Rythme` et `Aperçu agrandi` affichent exactement la même image**.
* L'identifiant de vue `'timeline'` et le libellé `'Timeline'` dans la sidebar sont conservés pour garantir 100 % de rétrocompatibilité avec `studioViewOverrides`, la CLI agent-first et `parity_contract_tests.rs`.

---

## 2. Protocole Architecte Cloud ↔ Agent Local

* **Architecte Cloud :** audit du dépôt, rédaction des spécifications exhaustives `LOT-MX-SPEC.md`, audit ligne par ligne post-implémentation (`LOT-MX-AUDIT.md`), validation des portes qualité avant passage au lot suivant.
* **Exécuteur Local :** implémentation stricte et littérale de `LOT-MX-SPEC.md` (ou `LOT-MX-AUDIT.md`), exécution des commandes de validation (`pnpm check`, `pnpm build`, `cargo check`, `cargo clippy -- -D warnings`, `cargo test`), puis rédaction du rapport `native/track-content-desktop/docs/motion-workspace-evolution/LOT-MX-REPORT.md`.

### Garde-fous techniques obligatoires sur tous les lots
1. **Budget de modularité strict (`Invoke-MaintenanceGate.ps1` Porte 2) :**
   * **0 fichier UI v2 > 45 Ko** (`46 080` octets). Attention particulière : `studio.svelte.ts` (~44,9 Ko) et `StudioTimelineStrip.svelte` (~40,6 Ko) et `StudioPreviewStage.svelte` (~37,6 Ko) sont proches du seuil — placer toute la logique Motion/Vector dans `src/lib/motionWorkspace.svelte.ts`, `src/components/studio/motion-workspace/*` et `src/components/studio/preview/previewVectorRig.ts`.
   * **0 fichier Rust > 200 Ko** — isoler les nouveaux handlers RPC dans `src/ui_bridge/studio_motion_ops.rs` plutôt que de gonfler `studio_timeline_ops.rs` ou `studio_data.rs`.
2. **Qualité statique & build :**
   * `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → 0 erreur.
   * `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → 0 erreur + `dist/index.html` synchronisé.
   * `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → 0 erreur.
   * `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → 0 warning.
   * `cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 2` → 0 échec.
3. **Design System UI v2 :** jetons exclusifs de `src/styles/tokens.css` (thèmes Sombre & Clair), îlots arrondis sans bordures 1px structurelles, icônes vectorielles exclusives via `Icon.svelte` (stroke `1.75`), infobulles instantanées `use:tooltip`.
4. **Zéro régression :** préserver tous les raccourcis, menus, drag & drop et comportements des autres vues du Studio.

---

## 3. Feuille de route des 5 Lots (M0 → M4)

| Lot | Périmètre principal | Spécification / Audit | Rapport local | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot M0** | **Assainissement transversal & Châssis dédié « Motion & Vector »** : module Rust `studio_motion_ops.rs` (`add_graphic`, `update_graphic`, `set_clip_mask`, `align_clips`, `toggle_template_collapse`), typage TS schema v13 (`VectorRig`, `clip_masks`, `transform_groups`), moteur de rendu partagé `previewVectorRig.ts` (VectorRig SVG + Masques + TransformGroups) dans `StudioPreviewStage.svelte` & capture PNG, correction menu `Panneaux` (`Effects`), pliage/dépliage 1-clic des gabarits + indicateur de pile dans `TimelineTrackHeaders`, nouveau châssis `StudioMotionWorkspace.svelte` (rail d'outils vectoriels `V/A/Y/U/P/T/M/H`, ruban d'alignement/fil-de-fer `Ctrl+Y`, inspecteur droit Design & Masques + Pile Calques Z, sélecteur `Pistes / Dope Sheet / Courbes` fonctionnel). | `LOT-M0-SPEC.md` | `LOT-M0-REPORT.md` | **Prêt pour implémentation** |
| **Lot M1** | **Socle After Effects complet** : Dope Sheet interactif dépliable (drag horizontal des clés, sélection multiple lasso, `Alt+glisser` étirement temporel proportionnel, `U` propriétés animées, `F9` Easy Ease, Copier/Coller clés), Graph Editor Bézier plein cadre (Valeur & Vitesse, poignées draggables), Solo (`●`), Shy, modes de fusion inline et gestion complète des `TransformGroup` / Null Objects (`upsert_transform_group`, `delete_transform_group`). | `LOT-M1-SPEC.md` | `LOT-M1-REPORT.md` | Planifié |
| **Lot M2** | **Socle Illustrator complet** : création directe par cliquer-glisser sur le canevas (formes paramétriques `U`, outil Plume Bézier `P`, sélection directe de nœuds `A` sur `VectorRig.Path`), éditeur d'Apparence avancé (dégradés, tirets, coins, Trim Paths animables), opérations booléennes et pont 1-clic **VTracer → Calque Vectoriel modifiable**. | `LOT-M2-SPEC.md` | `LOT-M2-REPORT.md` | Planifié |
| **Lot M3** | **Masques interactifs sur canevas, Motion Path spatial & Pré-compositions (Isolation)** : édition graphique des masques (`M`) sur le canevas (poignées, contour progressif, inversion), trajectoire spatiale (`Motion Path`) éditable sur l'image dès ≥ 2 clés Position, mode Isolation par double-clic sur un `template_instance` ou groupe avec fil d'Ariane (`Chronologie 01 › Quiz`). | `LOT-M3-SPEC.md` | `LOT-M3-REPORT.md` | Planifié |
| **Lot M4** | **Superpouvoirs Studio** : liaisons Audio-Réactives sur `peak_profile.rs`, Caméra 2.5D virtuelle (profondeur Z + parallaxe) et contrats JSON Agent-First pour co-édition directe de scènes vectorielles et courbes. | `LOT-M4-SPEC.md` | `LOT-M4-REPORT.md` | Planifié |
