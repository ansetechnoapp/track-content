# Runbook d'Assainissement — Commits Propres & Restauration du Pilote `00000020` (BenchLab EP01)

- **Date :** 2026-12-24
- **Objectif :**
  1. Figer proprement dans Git le code moteur validé (`LS4-A` + `LS4-A.1` + `LS4-B`) séparément des documents et artefacts du pilote `00000020`, en retirant la sauvegarde géante de 12 715 lignes de l'index Git.
  2. Restaurer le hook validé du pilote `00000020` sans perdre l'état actuel (rév. 179), réparer la scène P03 abîmée et vérifier P01/P07.
  3. Recompiler **une seule fois** le binaire `debug` (`track-content-desktop.exe`) afin que `motion-craft-stage.html` + `live-scene-runtime.js` (`LS4-A`) et le stockage SSOT (`LS4-B`) soient actifs dans l'application.

---

## Étape 1 — Vérification préliminaire (app fermée, 0 session concurrente)
1. Confirmer qu'aucun processus `track-content-desktop.exe` ne tourne (sinon Windows verrouille l'exécutable).
2. Inspecter `git status --short` pour vérifier qu'aucune autre session n'a modifié de fichiers en parallèle.
   - Si `resources/ui-v2/src/lib/studio.svelte.ts` a un diff étranger à LS4-B, vérifier son contenu via `git diff native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` et le laisser de côté (ne pas l'écraser ni le mélanger dans le commit moteur LS4).

## Étape 2 — Commits Git propres et séparés
1. **Retirer l'indexation héritée en une fois** (`git reset`) sans perdre aucun fichier sur disque.
2. **Ne jamais commiter la sauvegarde géante** : laisser non suivis (ou déplacer hors suivi Git) `medias/00000020/qa/composition_backup_rev120_before_v3.json`, `composition_backup_rev97_before_pilot_v2.json` et `composition_rev111_before_passage_restore.json`.
3. **Commit 1 — Code moteur LiveScene (`LS4-A` + `LS4-A.1` + `LS4-B`) :**
   Indexer uniquement les fichiers code/tests/specs LS4 :
   - `native/track-content-desktop/resources/motion-runtimes/{motion-craft-stage.html,live-scene-runtime.js,studio-motion-craft-render.mjs}`
   - `native/track-content-desktop/src/editing_studio/{composition.rs,timeline_edit.rs,motion_craft_recipes.rs,motion_craft.rs,motion_craft_unpack.rs}`
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorMotionCraftTab.svelte`
   - `native/track-content-desktop/resources/ui-v2/dist/**` *(uniquement si reconstruit proprement sur ce code)*
   - `native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs`
   - `native/track-content-desktop/docs/motion-craft-evolution/{MASTER-PLAN.md,LOT-LS4A-SPEC.md,LOT-LS4A-REPORT.md,LOT-LS4B-SPEC.md,LOT-LS4B-REPORT.md,PILOT-00000020-CLEANUP-RUNBOOK.md}`
   - `native/track-content-desktop/docs/architecture-review/{THREE-PILLARS-CLOUD-BRIEF.md,THREE-PILLARS-LOCAL-OPINION.md}`
   Message : `feat(studio): LS4-A/A.1/B fidelite moteur LiveScene, isolation Edge et recettes SSOT dans Composition`
4. **Commit 2 — Production EP01 & Skills (séparé, sans les gros backups QA) :**
   Indexer `.agents/skills/**`, `medias/00000020/01_sources/**`, `project/00000020/**`, `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-*`.
   Message : `docs(pilot): artefacts EP01 BenchLab Hook30 et mise a jour skills`

## Étape 3 — Compilation unique du binaire `debug`
Exécuter **une seule fois** `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` afin que le binaire local embarque bien LS4-A + LS4-A.1 + LS4-B.

## Étape 4 — Restauration sécurisée du pilote `00000020` (sur la vraie base, avec sauvegarde avant)
1. **Sauvegarde de sécurité hors dépôt** : copier la base SQLite utilisateur vers `%TEMP%\tc-pilot-backup-20261224\` avant toute mutation.
2. **Dupliquer « Montage principal »** du projet `00000020` en une chronologie d'archive (ex. `Archive rev179 avant restauration`) via la CLI `editing-studio timeline` pour ne rien perdre des essais.
3. **Restaurer le checkpoint sain** `cp_53faec33a390499aa` (révision 128, 7 clips actifs, 0 fragment éclaté, 0 élément de test) sur « Montage principal ».
4. **Réparer et embarquer les 7 recettes LiveScene dans `Composition.motion_craft_recipes` :**
   - **P03 (`clean_typo_punch_7101e2eabf1b`) :** rétablir `hidden: false` (ou retirer le patch `hidden`) sur la 1ʳᵉ ligne, restaurer son texte exact (`16 $ chez Make…`) et corriger la 2ᵉ ligne (`Match déjà plié ?`).
   - **P01 et P07 :** relire leurs `params` et `sceneOverrides` pour vérifier qu'aucune faute ni retouche d'essai post-v3 ne subsiste.
   - Sauvegarder chaque recette via la nouvelle route LS4-B afin que les **7 recettes** soient désormais embarquées dans `Composition.motion_craft_recipes` (SSOT) sur « Montage principal ».
5. **Contrôle final :**
   - Vérifier que « Montage principal » contient exactement les 7 clips Motion Craft du hook (30,5 s), 0 élément de test (« TITRE PRINCIPAL », « test »), et `motion_craft_recipes.len() == 7`.
   - Consigner l'état restauré, les deux hashes de commits et les vérifications dans la section finale de `LOT-LS4B-REPORT.md`.
