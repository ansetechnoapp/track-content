# EP01 BenchLab — Refonte Pro du Hook 0–30 s

Projet `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` · Dossier `project/00000020/` · Composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9` · Chaîne `ch_c79df4bc63454c628e44a7ad84c3f297` (**BenchLab — Comparatifs Logiciels & Outils IA**).  
Binaire utilisé : `native/track-content-desktop/target/debug/track-content-desktop.exe` (commit `6fd6b673`).  
**Aucun fichier de code source modifié, aucun `cargo`/`pnpm` relancé.** Piste `voiceover` de 558,86 s intacte.

---

## 1. Phase A — Inspiration visuelle (3 vidéos de référence, 90 jours)

Commande : `creators references top3 --channel-id ch_c79df4bc63454c628e44a7ad84c3f297 --count 3 --window-days 90`.

| Pôle | Créateur | Titre | YouTube ID | Vues | Outlier | Score |
|---|---|---|---|---:|---:|---:|
| `local_leaders` | AlegrIA \| L'IA pour les non-techs | *Harvard vient de découvrir que l'IA ne marche pas vraiment* | `-yrp8KElQh4` | 53 255 | 14,00× | 81,96 |
| `us_vanguard` | Tina Huang | *Local AI In 19 Minutes* | `evmxl4KGqbY` | 275 835 | 7,57× | 80,97 |
| `rising_challengers` | Lukas Margerie | *GPT-6.3 Astra vs Claude Fable 5.2: I Built a Game, a Site, and a Commercial* | `KBvXCKVskD0` | 13 098 | 10,23× | 80,02 |

- **Frames d'étude** (non importées dans le montage) : 18 frames (6 par vidéo) dans `medias/00000020/qa/ref_study/`.
- **Planche Lookbook** : `medias/00000020/qa/ref-lookbook-3videos.png` (2618×932 px, inspectée visuellement).
- **Guide formalisé** : `project/00000020/docs/visual-lookbook.v1.md`.

---

## 2. Phase B — Captures officielles & 12 planches graphiques 1920×1080

### Captures officielles (`medias/00000020/01_sources/ui_captures/`)
- `zapier_pricing_1920x1080.png` — capture HD réelle de `https://zapier.com/pricing` (149 508 octets).
- `n8n_pricing_1920x1080.png` — capture HD réelle de `https://n8n.io/pricing` (86 477 octets, Pro `$50 /mo`, 10k exécutions).
- `make.com/en/pricing` — bloquée par une vérification anti-bot Cloudflare (`Performing security verification`) en Edge headless ; **conformément aux consignes de sécurité, aucun contournement n'a été tenté**. Une fiche source honnête issue du relevé officiel du 21.12.2026 (`16 $ / 10 000 crédits`) est affichée entre les vraies captures Zapier et n8n.

### Planches 1920×1080 (`medias/00000020/01_sources/hook_plates/`, insérées en `ImageClip` sur `track-1`)

| # | Fichier | Timecode | Contenu |
|---:|---|---|---|
| 01 | `01_open_10k.png` | 0,00 → 1,80 s | Ouverture `10 000 UNITÉS PAR MOIS`, grille tech, halo émeraude, date `21.12.2026`, pastilles Zapier/Make/n8n |
| 02 | `02a_zapier_bar.png` | 1,80 → 4,35 s | Grille Bento asymétrique + barres proportionnelles — **Zapier `129 $`** allumé |
| 03 | `02b_make_bar.png` | 4,35 → 5,35 s | Allumage **Make `16 $`** |
| 04 | `02c_n8n_bar.png` | 5,35 → 6,44 s | Allumage **n8n `50 €`** (les 3 barres visibles) |
| 05 | `03_make_zoom_fenrir.png` | 6,44 → 10,36 s | Zoom sur Make `16 $`, pastille `PRAGMATIQUE`, badge `?` (**sans spoiler « Pas si vite »**) |
| 06 | `04a_credits_make.png` | 10,36 → 13,60 s | Bascule unités — **Make `CRÉDITS`** + pastille `ANALYSTE` |
| 07 | `04b_tasks_zapier.png` | 13,60 → 15,60 s | Allumage **Zapier `TÂCHES`** |
| 08 | `04c_execs_n8n.png` | 15,60 → 16,80 s | Allumage **n8n `EXÉCUTIONS`** |
| 09 | `05a_workflow_5nodes.png` | 16,80 → 21,80 s | Vrai schéma de workflow à **5 nœuds** (`n8n ×1 exéc.` vs `Zapier 5 tâches` vs `Make 5 crédits`) |
| 10 | `05b_workflow_verdict.png` | 21,80 → 24,50 s | Transition propre « `1 unité ≠ 1 unité · Pas du tout la même chose` » |
| 11 | `06a_official_pages_intro.png` | 24,50 → 27,20 s | Vraies captures Zapier & n8n + fiche Make vérifiée en cadres navigateur arrondis datés `21.12.2026` |
| 12 | `06b_official_pages_focus.png` | 27,20 → 30,00 s | Focus progressif jusqu'à **30,00 s exact** (zéro écran vide à 29–30 s) |

---

## 3. Phase C — Nettoyage, Sous-titres, Mouvement & Design Sonore

- **Anciens `TextClip`s filaires** : tous supprimés (24 clips résiduels supprimés, `remaining hook text_clips = 0`).
- **Sous-titres corrigés** :
  - Mot orphelin `« euros. »` (`clip_9d5da030710d47818e574a235e973977`) fusionné dans `clip_bb6b9912e71c441ba97a6f5fa1e261ba` (`« 10 000 unités par mois. Zapier affiche 129 dollars, Make 16, n8n 50 euros. »`).
  - Tiret parasite `« - Et moi »` retiré dans `clip_ceb9639fd632431194ae24a64250f9d9`.
- **Keyframes fluides** : 63 opérations `cubic_bezier` (`scale_x`, `scale_y`, `position_y`, `opacity`) appliquées sur les 12 `ImageClip`s (`rev=72`), lumière/monde `clean_studio` conservés.
- **SFX tactiles natifs** (`editing-studio catalog apply`, gains abaissés de `0,85` à `0,28` sous la voix Duo Kore/Fenrir) :
  - `sfx:hit_editorial` @ 0,00 s
  - `sfx:whoosh_soft` @ 1,80 s, 6,44 s, 16,80 s
  - `sfx:pop_badge` @ 2,16 s, 4,35 s, 5,35 s
  - `sfx:click_ui` @ 10,36 s, 13,60 s, 15,60 s
  - `sfx:chime_insight` @ 21,80 s
  - `sfx:camera_shutter` @ 24,50 s
  - `sfx:room_tone_doc` @ 0,00 s

---

## 4. Phase D — Auto-Audit Visuel & Audits Chiffrés

- **Planche contact 12 frames (0–30 s)** : `medias/00000020/qa/ep01-hook30-pro-contact-sheet.png` (1 002 078 octets, inspectée visuellement).
  - Zéro collision de texte, zéro boîte filaire, zéro écran vide à 29–30 s, hiérarchie typo nette, Test Muet validé.
- **Retention audit** :
  - `retentionScore` : **96 / 100** (cible ≥ 90)
  - `hookScore` : **100 / 100** (cible ≥ 90, contre 75 avant refonte)
  - `pacingScore` : **100 / 100** (`avgCutIntervalSec` : **2,5 s**)
  - `audioScore` : **95 / 100** · `captionsScore` : **92 / 100** · `monetizationScore` : **100 / 100**
  - `hotspots` : `[]` (**0 hotspot**) · verdict : **« Prêt pour publication »**
- **Copyright audit** :
  - `verdict` : **`pass`** · `monetizationScore` : **100 / 100**
  - `blockerCount` : **0** · `warningCount` : **0** (`info` : déclaration voix synthétique YouTube Studio).
- **Nettoyage** : `%TEMP%\tc-ep01-hook30-pro\` et `%TEMP%\top3.json` supprimés (`TEMP CLEANED: True`).

### `git status --short`
```text
 M .agents/skills/tc-web-media-research-router/SKILL.md
MM native/track-content-desktop/docs/maintenance-gate-report.md
A  native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-REPORT.md
M  native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-SCRIPT-REPORT.md
M  project/00000020/docs/ep01-benchlab-beats.json
M  project/00000020/docs/shot-list.v1.json
?? project/00000020/docs/visual-lookbook.v1.md
?? native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-PRO-REPORT.md
```
