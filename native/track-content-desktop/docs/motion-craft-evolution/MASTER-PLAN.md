# Plan Directeur — Motion Craft & LiveScene v1 : Agent HyperFrames × Expérience Humaine Canva · Figma · DaVinci Resolve (Lots MC1 → LS4)

Date : 2026-12-24  
Statut global : **MC1–MC4.1 & LS1–LS3.1 livrés · LS4-A VALIDÉ (7/7 PASS navigateur, 1 067 tests verts) · LS4-A.1 (Isolation Edge) livré sur disque · LS4-B & Runbook Pilote prêts pour exécution groupée**

---

## 1. Bilan de l'Architecture Livrée (MC1 → LS4-A.1)

| Lot | Périmètre exact | Statut |
| :--- | :--- | :--- |
| **MC1 → MC4.1** | 8 composants 30 fps, `DesignTokens`, 20 glyphes + `logoPath`, SFX v2.1, `browser capture-target`, `fast-preview`, recettes SQLite + `.recipe.json`, présence humaine, éclatement Voie 1. | **Validés (`54c8dea0`)** |
| **LS1 → LS3.1** | Moteur `LiveScene v1`, 1 seule vérité vivante 60 fps (`motionCraftLive.svelte.ts`), atelier `◈ Scène`, double-clic timeline et correctifs UX `LS3.1`. | **Livrés (`e7cbc271`)** |
| **Revue Croisée 2026-12-24** | Audit indépendant Cloud ↔ Local (`THREE-PILLARS-CLOUD-BRIEF.md` & `THREE-PILLARS-LOCAL-OPINION.md`) : confirme `sceneOverrides` séparés, rejette le bidirectionnel code ↔ canevas, diffère MCP, priorise la fidélité LiveScene. | **Clôturée** |
| **Lot LS4-A** *(Moteur & Fidélité navigateur)* | Préservation GSAP (`opacity` + `transform` + `autoRemoveChildren = false` + `seek(0)` + levée masque avant seek), idempotence d'opacité/fade, préservation du `transform` CSS, rejet explicite `custom_html_script_error` (code 3), avertissements non bloquants après retouche humaine, cache `ls4a-v1`, suite `tests/live-scene-engine-fidelity.test.mjs` (**7/7 PASS**, 15/15 déterminisme, 10/10 pilote recuites, 1 067 tests `tc-studio` verts). | **VALIDÉ (`LOT-LS4A-REPORT.md`)** |
| **Lot LS4-A.1** *(Isolation Edge & confidentialité)* | Livré directement par Auto-Bridge (`tc_v1.185.0`) dans `studio-motion-craft-render.mjs` : `seedIsolatedProfilePreferences`, drapeaux anti-connexion Microsoft/WAM, `removeDirWithRetries(..., 18)`, `sweepStaleTempProfiles`, support `sourceInSec`, et contrôle d'erreurs post-rendu. Validation réelle par le test #8 dans `LS4-B`. | **Livré sur disque (à vérifier via test #8)** |

---

## 2. Suite du Programme `LS4` (« Ce que je vois = Ce que j'exporte »)

| Étape / Lot | Périmètre & Livrables clés | Spécification | Statut |
| :--- | :--- | :--- | :--- |
| **Lot LS4-B** *(Recettes SSOT dans `Composition` + Voie 1 non destructive + Test #8 Edge — Taille M)* | Embarquer `motion_craft_recipes: BTreeMap<String, MotionCraftClipRecipe>` dans `Composition` (révision, Ctrl+Z, checkpoints, duplication, `Split` copiant la recette, cuisson respectant `source_in_us`), Voie 1 `keep_source_clip: true` par défaut + application de `sceneOverrides`, invalidation de cache sensible à la révision dans `motionCraftLive.svelte.ts`, et test #8 de non-connexion Edge. | `LOT-LS4B-SPEC.md` | **PRÊT POUR IMPLÉMENTATION** |
| **Assainissement Pilote `00000020` & Commits** | Commits séparés propres (Code LS4 vs EP01/Skills sans les sauvegardes JSON de 12 715 lignes), compilation unique `debug`, duplication « Montage principal », restauration `cp_53faec33a390499aa` (rév. 128), réparation P03 + relecture P01/P07 et embarquement SSOT des 7 recettes. | `PILOT-00000020-CLEANUP-RUNBOOK.md` | **PRÊT (juste après LS4-B)** |
| **Lot LS4-C** *(Cuisson asynchrone commune + Vraie planche contact — Taille M)* | Cuisson dans `render_controller.rs::start_on_workspace` (UI + Agent, progression & annulation, fin du timeout 25 s), vraies frames décodées dans `preview_capture.rs`, recalibrage `retention_audit.rs` (fin de la saturation à 96), mise à jour de `12-echelle-creative-agents.md` + gel `code_motion.rs`, protocole terrain LS3.1/LS4 et reprise d'EP01. | `LOT-LS4C-SPEC.md` *(après audit LS4-B)* | Planifié |

---

## 3. Anti-Priorités Verrouillées
1. **Pas de façade MCP** avant la clôture de `LS4-C` et l'extension des baux `workspace_leases` aux 10 commandes CLI restantes.
2. **Rejet du bidirectionnel code ↔ canevas** (`sceneOverrides` embarqués dans `Composition` restent la référence).
3. **Pas de grand découpage prématuré** de `composition.rs`, `timeline_edit.rs` ou `motionCraftLive.svelte.ts` avant clôture d'EP01.
