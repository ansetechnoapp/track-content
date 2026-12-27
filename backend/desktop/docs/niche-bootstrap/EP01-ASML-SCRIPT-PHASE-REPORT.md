# Rapport d'Exécution — EP01 ASML : Phase Script (Étapes 01 → 05)

Date : 2026-12-13  
Binaire utilisé : `native/track-content-desktop/target/debug/track-content-desktop.exe` (100 % Rust natif, sans `pnpm dev`)  
Périmètre : CLI & artefacts projet uniquement — **0 modification de code source**.

## 1. Déblocage Lancement Atomique (`channel-plan launch`)

- **Item Plan Chaîne :** `cpi_4fa7180e57a545bcbde6b224d8a60f75` → statut **`in_production`**
- **`projectId` :** `projet-495c77b5-9bb0-400f-a755-23a2c328536b`
- **`folderId` :** `00000017` (`project/00000017/`)
- **`planId` :** `plan_853d970fc91748d193e6000fe946c6d5` (`18` étapes instanciées)
- **Skill projet (`topic-seed`) :** `pskl_5f6db51a6f3942e898a0684572c092ce`
- **Taille du Colis `active-planner next` :** `4 274` octets à l'étape 01 (`<= 6 000` octets), `5 434` octets à l'étape 06 (`<= 6 000` octets).

## 2. Tableau des Étapes 01 → 05

| # | Clé d'étape | Statut | `autoChecks` Rust passés | Artefacts générés |
|---|---|---|---|---|
| 01 | `idea_angle_selection` | `done` | `non_empty_artifact`, `human_decision_resolved` (`decision_776f33718018420fbe931d1b2d2d3c37`) | `project/00000017/docs/ep01-asml-sources-brief.md` |
| 02 | `project_brief_lock` | `done` | `non_empty_artifact` | `project/00000017/docs/ep01-asml-brief.md` |
| 03 | `hook_draft` | `done` | `non_empty_artifact`, `min_word_count` | `project/00000017/docs/ep01-asml-hook.md` |
| 04 | `script_full_draft` | `done` | `non_empty_artifact`, `min_word_count` (`1455` mots >= `1400`) | `project/00000017/docs/ep01-asml-script.md` |
| 05 | `script_beat_segmentation` | `done` | `non_empty_artifact`, `min_word_count` | `project/00000017/docs/ep01-asml-beats.json` |

**Arrêt propre avant Audio :** `5 / 18` étapes `done`, étape courante = `06 · voice_generation_or_import`.

## 3. Métriques du Script

- **Nombre exact de mots narrés :** `1 455` mots (seuil `>= 1 400` validé).
- **Durée estimée :** `~10–12 min` (`632,6 s` segmentés).
- **Hook intégral (18 s, 49 mots, 4 beats) :**
  > Un bâtiment discret à Veldhoven, aux Pays-Bas, tient entre ses mains l'avenir de chaque centre de données IA de la planète. Une seule de ses machines coûte près de 380 millions de dollars, pèse environ 150 tonnes et mobilise plusieurs avions cargo. Sans elle, Nvidia s'arrête, Apple bloque, et TSMC ne grave plus aucune puce de pointe. Comment une entreprise presque inconnue a-t-elle bâti le monopole le plus inviolable du XXIe siècle ?
- **Résumé des 4 actes :**
  1. **Acte 1 — Hook & Enjeu Chiffré :** Paradoxe Nvidia/TSMC face au monopole absolu d'ASML à Veldhoven.
  2. **Acte 2 — Origines & Mécanisme Caché :** Coentreprise Philips/ASM (1984), orchestration ouverte (ZEISS, TRUMPF, Cymer) et vulgarisation EUV en `<= 45 s` (50 000 gouttelettes d'étain/s, laser CO₂, lumière 13,5 nm sous vide).
  3. **Acte 3 — Point de Bascule & Preuves :** Cofinancement Intel/TSMC/Samsung (2012), bascule High-NA EUV (~380 M$), restrictions d'exportation vers la Chine (2019–2024).
  4. **Acte 4 — Impact Économique & Leçon Stratégique :** Double rente (machines + maintenance récurrente), risques (concentration client, ZEISS, géopolitique) et leçon business.
- **Sources primaires (5) :** ASML Annual Report (Form 20-F), TSMC Annual Report, ZEISS SMT & TRUMPF, Reuters (2019–2024), Financial Times.

## 4. Métriques de Segmentation & Plan Projet Vivant

- **Nombre total de beats :** `174` beats (`B001`..`B174`).
- **Durée maximale d'un beat :** `3,78 s` (`<= 4,0 s` respecté).
- **Répartition cible appliquée :** `40 %` `archive_broll` / `35 %` `motion_vector` / `25 %` `stage_25d`.
- **`active-planner update-step` :** appliqué sur `visual_shot_list` et `broll_and_archive_sourcing` pour préciser la répartition et le schéma vectoriel EUV de 45 s.

## 5. Studio (`editing-studio text-audio`) & Propreté

- `editing-studio timeline` sur `projet-495c77b5-9bb0-400f-a755-23a2c328536b` : aucune composition Studio ouverte à ce stade (phase Script uniquement).
- Dossier temporaire `$env:TEMP\tc-ep01-script\` supprimé.
- **0 modification de code source** effectuée durant cette phase.
