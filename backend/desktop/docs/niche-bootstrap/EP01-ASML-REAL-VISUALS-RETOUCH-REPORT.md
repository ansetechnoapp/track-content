# EP01-ASML-REAL-VISUALS-RETOUCH-REPORT

Date : 2026-12-15  
Projet : **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, `project/00000017/`)  
Composition Studio : `1d522a55-9f88-4975-a2a2-df9bc4761917`

---

## 1. Bilan des 87 Visuels & 3 Miniatures

| Catégorie | Nombre | Moteur / Source | Résolution |
|---|---|---|---|
| `visuals/archives/` (`archive_broll`) | **35** | Wikimedia Commons API (48 photos libres téléchargées : 12 par acte, licences `CC0` / `Public Domain` / `CC-BY` / `CC-BY-SA`, recadrage `cover` + étalonnage documentaire Pillow, 0 mot de texte) | `1920×1080` RGB PNG |
| `visuals/diagrams/` (`motion_vector`) | **31** | HTML/SVG/CSS rendu via **Microsoft Edge headless** (`msedge.exe --headless --screenshot`), style Vox / ColdFusion | `1920×1080` RGB PNG |
| `visuals/cards/` (`stage_25d`) | **21** | HTML/CSS rendu via **Microsoft Edge headless** (coupures de presse 2.5D inclinées, source discrète, ≤ 12 mots) | `1920×1080` RGB PNG |
| **Total visuels** | **87** | **Min : `52 648` octets · Médiane : `450 455` octets · Max : `4 424 762` octets** (`0` fichier manquant ou < 20 Ko) | `1920×1080` |
| `visuals/thumbnails/` | **3** | `thumb-A-monopole.png` (`21 147` o), `thumb-B-380m.png` (`25 489` o), `thumb-C-ia-stop.png` (`17 036` o) — fonds photo haute résolution + titrage fort | `1280×720` RGB PNG |

- Crédits juridiques complets mis à jour dans [ep01-asml-visual-credits.md](file:///c:/Users/kevin/Allproject/track_content/project/00000017/docs/ep01-asml-visual-credits.md).
- 4 frames de preuve exportées dans `project/00000017/docs/retouch-preview/` (`frame-01-hook.png`, `frame-02-euv.png`, `frame-03-geopolitics.png`, `frame-04-highna.png`).

## 2. Composition Studio & Piste `Script`

- Piste **`Script`** sur `1d522a55-9f88-4975-a2a2-df9bc4761917` : **`visible: false`** (confirmé via `editing-studio timeline show`).
- Piste `Visuels - ASML` : `visible: true` ; `Voix Off - ASML` et `Musique & Ambiance — ASML` : `muted: false`.
- `editing-studio text-audio check` : `structurally_valid: true`, `errors: 0`.

## 3. Plan, Skill & Nettoyage

- `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` : **`5 384` octets** (≤ `6 000` octets).
- Revue humaine (`ep01-asml-review-segments.md`) mise à jour sans auto-résolution de l'étape 16 (`waiting_human`).
- Dossier temporaire `$env:TEMP\tc-ep01-retouch\` supprimé intégralement (`Test-Path == False`).
- **0 modification de code source, 0 recompilation Cargo** pour cette tâche.

---

## Mise à jour ciblée (`s083.png` & Miniatures)
- **`visuals/archives/s083.png`** : remplacée par `File:CSIRO ScienceImage 11313 The CSIRO GPU cluster at the data centre.jpg` (`CC BY 3.0`, `1920×1080` RGB PNG, `3 782 110` octets, 0 texte) ; crédit mis à jour dans [ep01-asml-visual-credits.md](file:///c:/Users/kevin/Allproject/track_content/project/00000017/docs/ep01-asml-visual-credits.md).
- **Miniatures `1280×720`** régénérées via Edge headless sur fonds photo `visuals/archives/` (`s001.png`, `s012.png`, `s083.png`) : `thumb-A-monopole.png` (`21 147` o), `thumb-B-380m.png` (`25 489` o), `thumb-C-ia-stop.png` (`17 036` o).
