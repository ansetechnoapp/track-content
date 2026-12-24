# EP01 BenchLab - Pilote Hook 0-30 s v3 (présence humaine, recettes ré-éditables)

- Date : 2026-12-23
- Projet `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38`, composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`, révision 120 -> 129.
- MP4 : `medias/00000020/04_rendus/ep01_hook30_pilot_v3_human.mp4` (1280x720, 30 i/s, 30,5 s).
- Sauvegarde avant modification : `medias/00000020/qa/composition_backup_rev120_before_v3.json`.
- Frames inspectées : `medias/00000020/qa/pilot_v3_frames/` (10 instants). L'écoute et la validation à l'oeil restent à faire par l'utilisateur.

## Code (Lot MC3)

- `3041e313` : les 20 fichiers du lot, plus 6 tests d'audit de rétention rétablis (le dépôt les avait retirés).
- Second commit : `motion_craft_recipes.rs`. La reconnaissance des clips Motion Craft ne marchait sur aucun clip importé (`assets/<uuid>.mp4`) ; elle lit maintenant `source_path`, avec un test.
- `pnpm check` : 0 erreur, 3 avertissements a11y hors lot. `pnpm build`, `cargo build`, `clippy --workspace --bins --tests -D warnings` : OK.
- Tests ciblés `--workspace` : 72 réussis avant le correctif ; `motion_craft` + `retention_audit` : 12 réussis après.
- Porte de maintenance non lancée.

## Clips

| Clip | Plage (s) | Ajout v3 | SFX liés |
|---|---|---|---|
| P01 | 0 -> 1,8 | recette, `organicMotion` | 2 |
| P02 | 1,8 -> 6,4 | recette, `organicMotion` | 4 |
| P03 | 6,4 -> 10,333 | backdrop développeur, overlay Fenrir avec onde | 1 |
| P04 | 10,333 -> 17,7 | overlay Kore discret (sans onde) | 3 |
| P05 | 17,7 -> 21,8 | recette, `organicMotion` | 5 |
| P06 | 21,8 -> 25,167 | backdrop mains au clavier, overlay Kore avec onde | 1 |
| P07 | 25,167 -> 30,5 | `hand_drawn` + `handNote` sur les 3 captures (non refaites) | 6 |

Les 28 keyframes d'échelle factices du v2 sont retirées. Les 22 SFX ont été reposés et liés aux recettes, aux gains du v2 (cue x 0,45).

## Mesures (affichées par les outils)

- Rétention : 96. Hook 100, rythme 100, audio 95, légendes 92, monétisation 100, 0 hotspot, 0 keyframe.
- Audio : 0 avertissement, 0 écrêtage, 0 fichier manquant ; voix -14,82 LUFS (estimé), SFX/voix -11,01 dB, crête mix -0,33 dBFS.
- Audit DOM de chaque rendu `craft-update` : réussi.

## Médias humains

Dans `medias/00000020/01_sources/human_broll/` (960x640, CC0 selon les métadonnées Openverse ; la page StockSnap a répondu 403, licence non revue à la source).

| Fichier | Titre, auteur | Source |
|---|---|---|
| `dev_code_over_shoulder_cc0.jpg` | Coding Programming, Tirza van Dijk | https://stocksnap.io/photo/coding-programming-MJZPCHLERD |
| `hands_laptop_desk_cc0.jpg` | Business Working, Direct Media | https://stocksnap.io/photo/business-working-V8SXASKPBO |

## À trancher avant publication

1. **n8n** : la capture affiche `$50`, la voix, les cartes et la note manuscrite disent `50 €`. La note entoure donc `$50` avec `50 €`.
2. **Note Make** : posée `16 $ / 10K crédits` au lieu de `16 $ / crédit`, qui annonçait 16 $ par crédit.
3. **P07** : les notes manuscrites recouvrent en partie le prix de la colonne voisine (169, 800).
4. **P04** : seul le surtitre est visible pendant les 1,7 premières secondes (timing repris du v2).
