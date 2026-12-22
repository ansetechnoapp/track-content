# LOT-MC2-REPORT — Actifs réels, 8/8 composants, SFX v2, capture UI ciblée et mini-export test

- **Date :** 2026-12-22
- **Base Git :** `e20354f1` (`main`)
- **Statut :** Validé, avec les réserves de la section 5
- **Périmètre de cette passe :** validation, smoke tests et commit. Aucun fichier applicatif modifié.

## 1. Porte qualité (`Invoke-MaintenanceGate.ps1`, 8 jobs sur 8 cœurs)

Code de sortie 0. Rapport écrit à 23:53:56, à la fin de cette exécution.

| Porte | Statut | Résultat | Durée |
| :--- | :--- | :--- | ---: |
| 1. Workspace Hygiene | PASS | aucun résidu, `.ps1` ASCII | 3,7 s |
| 2. Modularity Budget | PASS | Rust > 200 Ko : 0 · UI v2 > 45 Ko : 0 · Rust 100-200 Ko : 15 | 0,3 s |
| 3. Cargo Check | PASS | 0 erreur (prouvé par la passe Clippy) | — |
| 4. Clippy `-D warnings` | PASS | 0 warning, 0 erreur | 126,0 s |
| 5. Cargo Test | PASS | 267 + 121 + 1061 + 349 + 349 + 7 réussis, 0 échec, 5 ignorés | 493,7 s |
| 6. UI v2 (`pnpm check` + `build`) | PASS | 0 erreur `svelte-check`, entrée 77,3 Ko (limite 205 Ko) | 87,8 s |

**6/6 PASS, FAIL : 0, WARN : 0.**

Ensuite : `cargo build --bin track-content-desktop` (code 0, binaire daté 23:58:20) et `editing-studio skills sync-agent-standard` (code 0, `removedStale: 0`). `.agents/skills/tc-visual-production-director/SKILL.md` porte une modification non indexée, laissée hors commit.

## 2. Catalogue et registre

- `editing-studio motion craft-catalog` (code 0) : `generatorVersion: mc2-v1`, **8 composants** (`kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`, `stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`) et **20 `availableBrandLogos`** (zapier, make, n8n, github, slack, openai, anthropic, google, stripe, notion, python, typescript, docker, aws, gmail, shopify, figma, vscode, discord, youtube).
- `agent search "capture-target" --limit 3` (code 0) : `cli.browser.capture_target` en premier résultat (score 555), `risk: read`, `executable_now: true`.

## 3. Rendu réel `stacked_ui_cards`, 1,5 s

- `cacheHit: false`, `codec: libopenh264`, `framesRendered: 45`, `cacheKey: 6ca56bd967f3a0ec7e6c42070a090f5436dad1d00d181af4f2ea121d12945c8c`.
- `DomPreRenderAudit` : `passed: true`, `issues: []`, instants 0,25 / 0,75 / 1,125 / **1,425 s** (95 % de 1,5 s).
- Contrôle `ffmpeg` : H.264 (Constrained Baseline), `yuv420p`, 1920×1080, 30 fps, 1,50 s, 45 images, 174 962 octets.
- Image à 1,42 s inspectée : trois cartes inclinées, un glyphe SVG coloré par carte (Zapier, Make, n8n).
- 3 `sfxCues` `sfx:pop_badge` à 100, 300 et 500 ms (gain 0,66).
- **Dossiers `%TEMP%\tc-mc-cdp-*` : 0 avant, 0 après.** JSON et MP4 temporaires supprimés.

## 4. Mesure audio EP01 BenchLab, état avant refonte (0–30 s)

`motion fast-preview --measure-audio-only`, composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`. Valeurs calculées par l'outil (analyse 16 kHz mono).

| Bus | Clips | Durée active | Crête | RMS | Échantillons saturés |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `voiceover` | 1 | 30,0 s | -1,50 dBFS | -14,90 dBFS | 0 |
| `effect` | 13 | 7,91 s | -8,74 dBFS | -24,04 dBFS | 0 |
| `music` | 0 | 0 s | — | — | 0 |
| `mix` | 14 | 30,0 s | -0,17 dBFS | -14,79 dBFS | 0 |

- `sfxToVoicePeakDeltaDb` : **-7,24 dB** (cible de l'outil : -12 à -3 dB).
- Alerte renvoyée : `MIX_CLIPPING: saturation détectée (0 échantillons > -0.2 dBFS).`
- Lecture SQLite seule : les 13 SFX (gains 0,22 à 0,54) et la voix (gain 1,0) sont tous comptés, aucun fichier manquant.
- Composition inchangée : révision 94 et même empreinte avant et après.

## 5. Réserves (code non modifié)

1. **Alerte `MIX_CLIPPING` contradictoire :** elle se déclenche sur la crête (> -0,2 dBFS) alors que le compteur affiché ne compte que les échantillons > 0,99 (environ -0,09 dBFS).
2. **Pas de LUFS :** la spec demande un « LUFS estimé », le rapport audio ne donne que crête et RMS.
3. **Mesure approchée :** somme des clips avec leur gain ; `fast_preview.rs` n'applique ni fondus, ni vitesse, ni le limiteur utilisé à l'export. Un fichier audio introuvable serait ignoré sans alerte.
4. **Logos :** les SVG de `brand_logos.rs` sont des tracés simplifiés écrits dans le code, pas les fichiers officiels des marques (le MASTER-PLAN dit « vrais logos »).
5. **Nom de marque absent des cartes :** dans `stacked_ui_cards`, `name` n'est affiché que si `title` est vide ; seul le glyphe identifie alors la marque.
6. **Non couvert par les smoke tests :** `split_verdict_matrix`, `chapter_card_clean`, `browser capture-target` en réel, lecture de `.meta.json`, rendu MP4 `fast-preview`, écoute des SFX v2.
