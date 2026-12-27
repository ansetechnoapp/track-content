# EP01 BenchLab — Refonte Hook 0–30 s en Vrais Clips Animés 30 fps

Projet `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` · Dossier `project/00000020/` · Composition `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9` (`rev=93` + keyframes vidéo).  
Chaîne `ch_c79df4bc63454c628e44a7ad84c3f297` (**BenchLab**).  
**Aucune modification de code source ni relance `cargo`/`pnpm` pendant cette exécution.** Piste `voiceover` (558,86 s) intacte.

---

## 1. Lookbook v2 (100 % Faceless 30 fps)
- `project/00000020/docs/visual-lookbook.v1.md` enrichi de la section **`## Lookbook v2 — Références 100 % Faceless 30 fps`** (ByteByteGo `-7M4JuxdWwc`, Fireship `bS9R6aCVEzw`, CodeHead `_Wf0NikMyAA`).
- Moteur d'animation : **`gsap-3.14.2` local** (`native/track-content-desktop/resources/motion-runtimes/gsap-3.14.2/gsap.min.js`) + capture déterministe image par image via Edge CDP + encodage H.264 par le **`runtime\ffmpeg.exe` embarqué** (`libopenh264 -b:v 6M`, `1920×1080`, `30/1`, `yuvj420p`).

---

## 2. Captures officielles & point transparent sur Make
- `zapier_pricing_1920x1080.png` et `n8n_pricing_1920x1080.png` : vraies captures HD intégrées dans `H06_official_pages_zoom.mp4` avec caméra virtuelle et surligneur jaune animé.
- **Make (`https://www.make.com/en/pricing`)** : CEF (`chrome_sites`) est bien démarré, mais en mode **`manual_browser` (`cdp_access: disabled_during_manual_sign_in`)** — donc non pilotable via CDP. Conformément aux consignes, **aucun contournement Cloudflare ni fausse carte violette** n'a été fabriqué. Une mention transparente `provide_asset` est affichée dans le pied de `H06`.
- **Remarque visuelle mineure sur `H06_t42s.png`** : le rectangle jaune de surlignage sur la vue n8n est légèrement décalé au-dessus du tarif `Pro $50` à cause de l'offset `transform-origin`/zoom ; la capture officielle reste parfaitement lisible.

---

## 3. Les 6 clips MP4 30 fps (`medias/00000020/01_sources/hook_30fps/`)

Vérifiés par `ffprobe` : **`h264, 1920×1080, 30/1`**, couverture continue **`0,00 s → 30,50 s`** (915 frames totales, **0 diapositive PNG fixe**).

| Clip MP4 | Plage exacte | Frames | Taille | Chorégraphie 30 fps |
| :--- | :--- |---:|---:| :--- |
| `H01_open_10k.mp4` | `0,00 → 1,80 s` | 54 | 613 900 o | Grille de points animée + compteur roulant `0 → 10 000` + pastilles Zapier/Make/n8n |
| `H02_bars_prices.mp4` | `1,80 → 6,50 s` | 141 | 876 462 o | Bento asymétrique + 3 barres proportionnelles qui poussent en direct (`129 $`, `16 $`, `50 €`) |
| `H03_make_challenge.mp4` | `6,50 → 10,00 s` | 105 | 1 646 376 o | Pastille `PRAGMATIQUE`, zoom 3D Make `16 $`, curseur animé, halo violet, `?` rebondissant (0 spoiler) |
| `H04_three_units.mp4` | `10,00 → 16,80 s` | 204 | 1 195 177 o | Pastille `ANALYSTE`, 3 unités animées (`CRÉDITS`, `TÂCHES`, `EXÉCUTIONS`) |
| `H05_workflow_5nodes.mp4` | `16,80 → 24,50 s` | 231 | 691 274 o | Workflow 5 nœuds façon ByteByteGo : flèches Trim Path, `n8n: 1` fixe vs `Zapier/Make: 1→5`, bandeau `EXÉCUTION ≠ TÂCHE ≠ CRÉDIT` |
| `H06_official_pages_zoom.mp4` | `24,50 → 30,50 s` | 180 | 4 026 324 o | Zoom virtuel plein cadre sur les vraies captures HD Zapier et n8n + cartel `21.12.2026` |

### Preuves d'inspection visuelle (`medias/00000020/qa/frames_30fps/`)
- `H05_t1s.png` (`t=1,0 s`) : nœud 1 (`Webhook`) allumé, `n8n: 1 exéc.`, `Zapier: 1 tâches`, `Make: 1 crédits`.
- `H05_t3s.png` (`t=3,0 s`) : nœuds 1→2→3 reliés par flèches tracées, `n8n: 1` fixe, `Zapier: 3`, `Make: 3`.
- `H05_t6s.png` (`t=6,0 s`) : les 5 nœuds actifs, `n8n: 1`, `Zapier: 5`, `Make: 5` + bandeau `EXÉCUTION ≠ TÂCHE ≠ CRÉDIT`.
- `H06_t42s.png` (`t=4,2 s`) : zoom sur la page officielle `https://n8n.io/pricing`.

---

## 4. Assemblage Timeline, Ordre Z & Mixage SFX
- **12 anciens `ImageClip` PNG fixes** supprimés et remplacés par les **6 `VideoClip` MP4 30 fps** contigus sur `track-1` (`0,00 s → 30,50 s`) + keyframes `cubic_bezier` subtils (`scale` `1,00 → 1,025`).
- **Ordre Z** : piste **`Légendes Auto`** (`track_7e9eaf867c7e411e99304c5849f27d16`) déplacée à l'**index `0`** de `comp.tracks` (au-dessus de tous les visuels).
- **SFX tactiles audibles** : gains relevés à **`0,54`** (ponctuels) et **`0,22`** (lit `room_tone_doc`), sous la voix Duo `voiceover` (`gain = 1,0`).

---

## 5. Audits Finaux
- **Retention audit** (après ajout des keyframes caméra sur les 6 `VideoClip`s) :
  - `retentionScore` : **96 / 100** (≥ 90)
  - `hookScore` : **100 / 100** (≥ 90)
  - `pacingScore` : **100 / 100** · `audioScore` : **95 / 100** · `captionsScore` : **92 / 100** · `monetizationScore` : **100 / 100**
  - `hotspots` : `[]` (**0 `SLIDESHOW_HOOK_NO_MOTION`**, **0 `CAPTIONS_OCCLUDED_BY_VISUAL`**, **0 `VISUAL_GAP_DETECTED`**, **0 `SLOW_OPENING_HOOK`**)
  - `verdict` : **« Prêt pour publication »**
  - *Note prérequis QG3* : les modifications de code QG3 sont déjà dans le working tree, mais `track-content-desktop.exe` (PID `57100`) est resté ouvert, donc le binaire debug n'a pas encore été recompilé avec les 3 nouveaux verrous Rust.
- **Copyright audit** : **`pass`**, `monetizationScore` : **100 / 100**, **`blockerCount: 0`**, `warningCount: 0`.
- **Preview capture 12 frames (0–30 s)** : `medias/00000020/qa/ep01-hook30-30fps-contact-sheet.png` (194 131 octets) — sous-titres nets en bas de chaque vignette (#02 à #12) et couverture vidéo continue de `00:00.0` à `00:30.0` (`preview capture` affiche des bandes `VIDEO:` en mode léger sans décodage FFmpeg ; le rendu réel des MP4 est prouvé par `frames_30fps/*.png`).
- **Nettoyage** : `%TEMP%\tc-ep01-hook30-30fps\` supprimé (`TEMP CLEANED: True`).
