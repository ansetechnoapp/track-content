# Plan Directeur — Motion Craft & LiveScene v1 : Agent HyperFrames × Expérience Humaine Canva · Figma · DaVinci Resolve (Lots MC1 → LS4)

Date : 2026-12-24  
Statut global : **MC1–MC4.1, LS1–LS3.1, LS4-A, LS4-A.1, LS4-B & Restauration Pilote `00000020` VALIDÉS (`7928eeac` / `9ade0fcb`) · Lot final `LS4-C` VALIDÉ (`LOT-LS4C-REPORT.md`)**

---

## 1. Bilan de l'Architecture Livrée & Validée (MC1 → LS4-B)

| Lot | Périmètre livré & vérifié | Statut |
| :--- | :--- | :--- |
| **MC1 → MC4.1** | 8 composants 30 fps, `DesignTokens`, 20 glyphes + `logoPath`, SFX v2.1, `browser capture-target`, `fast-preview`, recettes SQLite + `.recipe.json`, présence humaine, éclatement Voie 1. | **Validés (`54c8dea0`)** |
| **LS1 → LS3.1** | Moteur `LiveScene v1`, 1 seule vérité vivante 60 fps (`motionCraftLive.svelte.ts`), atelier `◈ Scène`, double-clic timeline et correctifs UX `LS3.1`. | **Livrés (`e7cbc271`)** |
| **Revue Croisée 2026-12-24** | Audit indépendant Cloud ↔ Local (`THREE-PILLARS-CLOUD-BRIEF.md` & `THREE-PILLARS-LOCAL-OPINION.md`) : confirme `sceneOverrides` séparés, rejette le bidirectionnel code ↔ canevas, diffère MCP, priorise la fidélité LiveScene. | **Clôturée** |
| **Lot LS4-A** *(Moteur & Fidélité navigateur)* | Préservation GSAP (`opacity` + `transform` + `autoRemoveChildren = false` + `seek(0)` + levée masque avant seek), idempotence d'opacité/fade, préservation du `transform` CSS, rejet explicite `custom_html_script_error` (code 3), avertissements non bloquants après retouche humaine, cache `ls4a-v1`, suite navigateur `tests/live-scene-engine-fidelity.test.mjs`. | **VALIDÉ (`7928eeac`)** |
| **Lot LS4-A.1** *(Isolation Edge & confidentialité)* | Profil Edge 159 strictement isolé (`--guest` + `msImplicitSignin` + `Preferences` + `removeDirWithRetries(..., 18)` + `sweepStaleTempProfiles`), **0 compte / 0 jeton / 0 cookie / 0 adresse / 0 favori / 0 dossier orphelin** (test #8 navigateur 8/8 PASS). | **VALIDÉ (`7928eeac`)** |
| **Lot LS4-B** *(Recettes SSOT dans `Composition` & Voie 1 non destructive)* | `Composition.motion_craft_recipes` (révision, Ctrl+Z, checkpoints, duplication, `Split` avec `source_in_sec` + `scene_duration_sec` prouvé à 46–49 dB PSNR), Voie 1 `keep_source_clip: true` + application de `sceneOverrides`, cache UI v2 sensible à la révision (`motionCraftLive.svelte.ts` à 44 970 o), 1 071 tests `tc-studio` + 267 tests `tc-agent-cli` + 0 warning Clippy. | **VALIDÉ (`7928eeac`)** |
| **Assainissement Pilote `00000020`** | Commits séparés propres (`7928eeac` moteur + `9ade0fcb` EP01/skills, sans les gros backups QA), binaire `debug` compilé, « Montage principal » restauré (rév. 188, 7/7 clips 0 → 30,5 s, 7/7 recettes embarquées, P03 réparée, archive rév. 179 préservée). | **VALIDÉ (`LOT-LS4B-REPORT.md` §8)** |

---

## 2. Lot Final de Clôture `LS4-C` (« Export Fiable & Yeux Réels »)

| Étape / Lot | Périmètre & Livrables clés | Spécification | Statut |
| :--- | :--- | :--- | :--- |
| **Lot LS4-C** *(Cuisson asynchrone commune + Vraie planche contact + Rétention + Matrice Agent — Taille M)* | Cuisson LiveScene annulable & observable dans `render_controller.rs` (partagée UI + Agent + sous-rendu, progression `studio.render.changed`, `liveSceneWarnings`, suppression du bloc synchrone de `studio_dispatch.rs`), vrai décodage FFmpeg des frames vidéo dans `preview_capture.rs` (`decoded_video_frame_count` / `placeholder_video_frame_count` / `unbaked_live_scene_clip_ids`), recalibrage `retention_audit.rs` (plafond réel 100) + blocage `SLIDESHOW_HOOK_NO_MOTION` dans `quality.rs`, mise à jour de `memory/agents/12-echelle-creative-agents.md` + gel `code_motion.rs`, et 0 modification UI v2. | `LOT-LS4C-SPEC.md` | **VALIDÉ (`LOT-LS4C-REPORT.md`)** |
| **Test Terrain `00000020` & Suite EP01** | Exécution du protocole `LS4-FIELD-TEST-PROTOCOL.md` (6 scénarios à l'écran sur chronologie jetable `Test Terrain LS4`), puis reprise du montage des 8 min 48 s restants d'EP01 (`0:30 → 9:18`). | `LS4-FIELD-TEST-PROTOCOL.md` | **PRÊT (après LS4-C)** |

---

## 3. Anti-Priorités Verrouillées (Inchangées)
1. **Pas de façade MCP** avant la clôture de `LS4-C`, la fin d'EP01 et l'extension des baux `workspace_leases` aux 10 commandes CLI restantes.
2. **Rejet du bidirectionnel code ↔ canevas** (`sceneOverrides` embarqués dans `Composition` restent la référence).
3. **Pas de retouche dans `motionCraftLive.svelte.ts`** (44 970 o / 45 000 o) sans extraction préalable d'un sous-module helper.
