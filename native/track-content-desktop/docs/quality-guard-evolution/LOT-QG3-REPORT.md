# LOT-QG3-REPORT — Verrous anti-diaporama, ordre Z des légendes, skills 30 fps, références faceless

- **Date :** 2026-12-22
- **Base Git :** `6fd6b673`
- **Spécification :** `LOT-QG3-SPEC.md`

## 1. Contenu livré

- `auto_captions.rs` : `ensure_captions_track` insère ou remonte `Légendes Auto` à l'index 0.
- `retention_audit.rs` : hotspots `SLIDESHOW_HOOK_NO_MOTION`, `CAPTIONS_OCCLUDED_BY_VISUAL`, `VISUAL_GAP_DETECTED` et 3 tests.
- Skills `visual_production_director` et `ypp_retention_anti_slop_audit` mis à jour.

## 2. Validation

- `Invoke-MaintenanceGate.ps1` (8 cœurs) : **6/6 PASS**, `FAIL: 0`, `WARN: 0`, 0 warning Clippy.
- `cargo test --workspace retention_audit` : 7 passés, dont les 3 tests QG3.
- `cargo build --bin track-content-desktop` (debug) : réussi.
- `editing-studio skills sync-agent-standard` : 36 skills, 2 écrits, 34 inchangés.

## 3. Audit EP01 (composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`)

`retentionScore` 96, `hookScore` 100, `pacingScore` 100, `captionsScore` 92, `hotspots: []`.

La spécification attendait une sanction du diaporama. La composition avait déjà été refaite en 6 clips MP4 30 fps avant cet audit (`EP01-BENCHLAB-HOOK30-30FPS-REPORT.md`). Cet audit montre donc l'absence de faux positif sur la version actuelle. La détection des 3 défauts n'est prouvée que par les tests unitaires, pas sur l'ancienne version d'EP01.

## 4. Références BenchLab (`ch_c79df4bc63454c628e44a7ad84c3f297`)

| Créateur | Pôle | Chaîne YouTube |
|---|---|---|
| ByteByteGo | `us_vanguard` | `UCZgt6AzoyjslHTC9dz0UoTw` |
| Fireship | `us_vanguard` | `UCsBjURrPoezykLs9EqgamOA` |
| CodeHead (`@codehead01`) | `rising_challengers` | `UCFVteOob_YXJHPaGTqlDV2Q` |

Écart à la spécification : `@CodeHead1` résout vers une autre chaîne (« codehead1 »). L'entrée a été retirée et remplacée par `@codehead01`, auteur de la vidéo étalon `_Wf0NikMyAA` (vérifié par oEmbed).

**Objectif non atteint :** après `creators sync`, `creators references top3` (90 j) renvoie AlegrIA, Tina Huang et Lukas Margerie. Aucun des 3 créateurs faceless n'apparaît, même avec `--count 8` (maximum). Leurs vidéos sont éligibles, mais leur outlier est plus faible et le score n'a aucun critère « faceless ». Les `durationSec` synchronisées valent 0, donc le filtre des 240 s ne s'applique pas à ces vidéos.

Suite possible (hors QG3) : un marqueur faceless sur le créateur, pris en compte par `select_niche_reference_pack`.

## 5. État Git hors lot

Non inclus dans le commit : `project/00000020/`, `EP01-BENCHLAB-*.md`, `.agents/skills/tc-*` (dont les 2 `SKILL.md` régénérés par la synchronisation) et `maintenance-gate-report.md`.
