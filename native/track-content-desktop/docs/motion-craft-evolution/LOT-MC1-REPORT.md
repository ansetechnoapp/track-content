# LOT-MC1-REPORT — Cœur Motion Craft 30 fps, Design Tokens, Priorité Faceless & SRT 16:9

- **Date :** 2026-12-22
- **Base Git :** `64a70d7d` (`main`)
- **Statut :** Validé
- **Périmètre de cette passe :** validation, configuration BenchLab, smoke tests et commit. Aucun code source modifié.

## 1. Porte qualité (`Invoke-MaintenanceGate.ps1`, 8 jobs sur 8 cœurs)

Exécution de 21:53:56 à 22:01:57, code de sortie 0. Sortie console :

| Porte | Statut | Résultat | Durée |
| :--- | :--- | :--- | ---: |
| 1. Workspace Hygiene | PASS | aucun résidu, `.ps1` ASCII | 3,7 s |
| 2. Modularity Budget | PASS | Rust > 200 Ko : 0 · UI v2 > 45 Ko : 0 · Rust 100-200 Ko : 15 | 0,3 s |
| 3. Cargo Check | PASS | 0 erreur (prouvé par la passe Clippy) | — |
| 4. Clippy `-D warnings` | PASS | 0 warning, 0 erreur | 19,5 s |
| 5. Cargo Test | PASS | 267 + 121 + 1057 + 348 + 348 + 7 réussis, 0 échec, 5 ignorés | 366,7 s |
| 6. UI v2 (`pnpm check` + `build`) | PASS | 0 erreur `svelte-check`, entrée 77,3 Ko (limite 205 Ko) | 88,0 s |

**6/6 PASS, FAIL : 0, WARN : 0.**

Réserve : le script n'a pas pu écrire `docs/maintenance-gate-report.md` (« user-mapped section open »). Le fichier resté sur disque (21:33:46) et sa copie vers le bridge Drive viennent d'une exécution antérieure ; les chiffres ci-dessus viennent de la console de cette passe.

Ensuite : `cargo build --bin track-content-desktop` (code 0, binaire daté 22:02:39) et `editing-studio skills sync-agent-standard` (code 0, `removedStale: 0`). La synchro a régénéré `.agents/skills/tc-visual-production-director/SKILL.md` avec le contenu Motion Craft ; ce fichier reste hors du commit MC1 (exclusion demandée de `.agents/skills/tc-*`), modification non indexée dans le worktree.

## 2. BenchLab (`ch_c79df4bc63454c628e44a7ad84c3f297`)

### Créateurs marqués faceless (`creators set-faceless … --faceless true`)

| Chaîne | `creatorId` | `isFaceless` |
| :--- | :--- | :--- |
| ByteByteGo | `cr_7f819c6e4d3d44abbe2c7044e76d747d` | `true` |
| Fireship | `cr_8a495bbef8be44fd996f24903c0b7882` | `true` |
| CodeHead | `cr_bcb69095e0b94eaaa6c88706be9c787b` | `true` |

### `creators references top3 --count 3 --window-days 180 --prefer-faceless`

`ready: true`, `preferFaceless: true`, `windowRelaxed: false`, `warnings: []`.

| Chaîne | Vidéo | Pôle | Score (calculé par l'outil, bonus faceless inclus) |
| :--- | :--- | :--- | ---: |
| Fireship | `sPGzM3ktJVE` — The wild world of tech in 2027... | `us_vanguard` | 94,07 |
| CodeHead | `OlYwBSixPJI` — Just Learn Backend... PLEASE | `rising_challengers` | 105,07 |
| ByteByteGo | `-7M4JuxdWwc` — 12 Must-Know Skills for Building AI Agents | `us_vanguard` | 82,05 |

Les trois chaînes faceless forment le Top 3.

### DesignTokens sauvegardés (`niche-forge style save`, version 2 → 3)

```json
{"canvasBgHex":"#111318","surfaceBgHex":"#1A1D24","borderSubtleHex":"#2A2F3A","textPrimaryHex":"#F8FAFC","textMutedHex":"#94A3B8","accentPrimaryHex":"#3B82F6","accentSecondaryHex":"#22C55E","accentDangerHex":"#EF4444","allowNeonGlow":false,"maxNestedBoxes":1,"whitespaceMinPct":50,"bottomSafeZonePx":110,"captionMode16x9":"srt_sidecar","captionMode9x16":"burned_kinetic","visualGrammarPreset":"bytebytego_codehead","preferFacelessReferences":true}
```

Ces valeurs sont aussi les valeurs par défaut : la persistance a donc été vérifiée par lecture seule de `niche_style_profiles.visual_grammar_json`. Comparaison du profil avant/après : seuls `version` et `updatedAtMs` diffèrent.

## 3. Smoke tests Motion Craft

### `editing-studio motion craft-catalog` (code 0)

`schemaVersion: 1`, `generatorVersion: mc1-v1`, 5 composants : `kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`.

### `craft-render --dry-run` sur `workflow_pipeline_flow` (code 0)

4 s, 1920×1080, 30 fps, 5 nœuds. `ok: true`, `htmlBytes: 18438`, `cacheKey: 8dc35e3ac5f56a5884334d5ceeef5e8d8f66bd0e95b4c27d2fe5496083caa239`, tokens BenchLab appliqués. 6 `sfxCues` : `sfx:click_ui` à 250, 794, 1338, 1882 et 2426 ms, `sfx:chime_insight` à 3120 ms.

### Rendu réel `clean_typo_punch` 1,5 s (code 0, 16,2 s au total)

- `cacheHit: false`, `codec: libopenh264`, `framesRendered: 45`, `cacheKey: 005a521185998622f432497fb3fea5e2119935aa162a8a0e514215122b42ce1a`.
- `DomPreRenderAudit` : `passed: true`, `issues: []`, instants 0,25 / 0,75 / 1,125 / 1,4 s.
- Contrôle `ffmpeg` : H.264 (Constrained Baseline), `yuv420p`, 1920×1080, 30 fps, 1,50 s, 45 images décodées, 177 335 octets.
- Image à 1,2 s inspectée : sur-titre et deux lignes centrés, « compteur » en bleu souligné, fond mat.
- Fichiers temporaires de `%TEMP%` supprimés.

## 4. Points à traiter (hors passe, code non modifié)

1. **Profil navigateur non nettoyé :** `studio-motion-craft-render.mjs` a laissé `%TEMP%\tc-mc-cdp-*` (437 fichiers, environ 17 Mo) après le rendu réel. Hypothèse non vérifiée : suppression tentée avant la sortie du navigateur, erreur ignorée. Dossier supprimé à la main.
2. **Écart à la spec sur l'audit :** le dernier instant contrôlé est `durationSec - 0,1` et non 95 % de la durée.
3. **Non couvert par les smoke tests :** rendu réel des quatre autres composants, `insertOnTimeline`, `autoPlaceSfx`, `captions export-srt`.
