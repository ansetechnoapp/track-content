# EP01-BENCHLAB-HOOK30-30FPS-SPEC — Refonte Hook 0–30 s en Vrais Clips Animés 30 fps (Niveau ByteByteGo / Fireship / CodeHead)

- **Date :** 2026-12-22
- **Prérequis strict :** Lot `QG3` commité et binaire debug recompilé (verrous `SLIDESHOW_HOOK_NO_MOTION`, `CAPTIONS_OCCLUDED_BY_VISUAL`, `VISUAL_GAP_DETECTED` actifs).
- **Projet :** `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` (dossier `project/00000020/`) · **Chaîne :** `ch_c79df4bc63454c628e44a7ad84c3f297` (BenchLab) · **Composition :** `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`
- **Règle absolue :** 0 modification de code source, 0 commande `cargo`/`pnpm`, **0 diapositive PNG fixe** pour les scènes graphiques/schémas.

---

## 1. Inspiration Faceless Réelle (Lookbook v2)

1. Exécuter `creators references top3 --channel-id ch_c79df4bc63454c628e44a7ad84c3f297 --count 3 --window-days 180` et s'appuyer sur les 3 vidéos **100 % faceless** (ByteByteGo `-7M4JuxdWwc`, Fireship `bS9R6aCVEzw`, CodeHead `_Wf0NikMyAA`).
2. Mettre à jour `project/00000020/docs/visual-lookbook.v1.md` avec une section `## Lookbook v2 — Références 100 % Faceless 30 fps` codifiant :
   - **Mouvement interne continu (30 fps) :** chaque scène est un vrai clip vidéo MP4 (`1920×1080`, `30 fps`, H.264 `yuv420p`) animé avec `gsap-3.14.2` local (embarqué dans `native/track-content-desktop/resources/motion-runtimes/gsap-3.14.2/gsap.min.js`) et capturé image par image en 30 fps puis encodé par le `ffmpeg.exe` embarqué.
   - **Zéro frame gelée > 1,5 s :** les chiffres roulent, les barres poussent en temps réel, les flèches SVG se tracent en `stroke-dashoffset` (Trim Path), les nœuds s'allument un par un à l'instant exact où la voix les prononce.
   - **Fond profond & cohérent :** `#090D16` avec grille de points subtile animée lentement + halos radiaux doux aux couleurs de marque (`Zapier #FF4F00`, `Make #7C3AED`, `n8n #EA4B71`).

---

## 2. Captures Réelles des 3 Pages Tarifaires (y compris Make via CEF si Cloudflare)

- Conserver les vraies captures HD déjà réussies de `zapier.com/pricing` et `n8n.io/pricing`.
- Pour `https://www.make.com/en/pricing` (bloqué par Cloudflare en Edge headless) : **interdiction de fabriquer une fausse carte violette**. Utiliser le navigateur intégré CEF du Studio (`browser` / capture réelle) pour obtenir une **vraie capture 1920×1080 lisible** de la page tarifaire officielle Make (ou si impossible sans action humaine, créer une décision `◆ provide_asset` demandant la capture, sans jamais simuler une fausse page).

---

## 3. Découpage des 6 Clips MP4 30 fps Animés (Couverture Continue `0,00 s → 30,50 s`)

Chaque clip est stocké dans `medias/00000020/01_sources/hook_30fps/` et calé exactement sur les timestamps Whisper de la voix Duo déjà posée (`558,86 s`, ne pas toucher la piste `voiceover`) :

| Clip MP4 (30 fps) | Plage exacte | Chorégraphie interne 30 fps (au mot exact) |
| :--- | :--- | :--- |
| `H01_open_10k.mp4` | `0,00 s → 1,80 s` | Grille tech animée + compteur qui roule rapidement **`0 → 10 000`** (`UNITÉS / MOIS`), date `21.12.2026`, apparition étagée des 3 pastilles de marque (`Zapier`, `Make`, `n8n`) en bas. |
| `H02_bars_prices.mp4` | `1,80 s → 6,50 s` | Grille Bento asymétrique : les **3 barres horizontales proportionnelles poussent en temps réel** au mot exact où Kore cite chaque prix (`Zapier 129 $` barre pleine orange → `Make 16 $` barre courte violette → `n8n 50 €` barre moyenne rose), chiffres qui montent, étiquette `AFFICHÉ`. |
| `H03_make_challenge.mp4` | `6,50 s → 10,00 s` | Bascule dynamique (pastille **`Pragmatique`** qui s'allume) : la carte `Make 16 $` passe plein cadre en léger 3D tilt, un curseur animé survole le `16 $`, un halo violet pulse et un badge **`?`** rebondit — **AUCUN spoiler de la réponse de Kore**. |
| `H04_three_units.mp4` | `10,00 s → 16,80 s` | Pastille **`Analyste`** s'allume ; la carte `16 $` pivote/glisse pour révéler les **3 colonnes d'unités** qui s'illuminent une par une au mot exact : `Make → CRÉDITS` (icône jetons animée) → `Zapier → TÂCHES` (icône checklist animée) → `n8n → EXÉCUTIONS` (icône nœud animée). |
| `H05_workflow_5nodes.mp4` | `16,80 s → 24,50 s` | **Vrai schéma animé façon ByteByteGo :** 5 nœuds de workflow reliés par des flèches SVG qui se tracent (`Trim Path`) une par une de gauche à droite ; une impulsion lumineuse traverse chaque nœud et incrémente en direct les 3 compteurs sous le schéma (`n8n : 1` reste fixe en vert pendant que `Zapier : 1→2→3→4→5` et `Make : 1→2→3→4→5` montent en temps réel !), puis bandeau net `EXÉCUTION ≠ TÂCHE ≠ CRÉDIT` sans aucune collision. |
| `H06_official_pages_zoom.mp4` | `24,50 s → 30,50 s` | **Vraies captures HD des 3 pages officielles** qui défilent en plein cadre lisible (pas en timbres-poste) : caméra virtuelle qui zoome sur le chiffre officiel de Zapier (`129 $`) avec surligneur jaune animé, puis Make (`16 $`), puis n8n (`50 €`), avec cartel source daté `21.12.2026` et **couverture continue jusqu'à 30,50 s (zéro écran vide à 29–30 s)**. |

---

## 4. Assemblage Studio, Ordre Z des Sous-titres & Mixage SFX Audible

1. Retirer les 12 anciens `ImageClip` PNG fixes de `0–30 s` et importer les 6 nouveaux `VideoClip` MP4 30 fps contigus (`0,00 s → 30,50 s`, zéro trou, zéro chevauchement) sur la piste vidéo principale.
2. Vérifier que `"Légendes Auto"` est bien à l'**index `0`** de `comp.tracks` (strictement au-dessus de tous les visuels) et que les sous-titres de `0–30 s` sont visibles de `00:00` à `00:30` sans mot orphelin ni tiret parasite.
3. Poser et doser les **SFX tactiles réellement audibles** (`gain` entre `0,45` et `0,65` selon la crête de chaque SFX, jamais étouffés à `0,28`) synchronisés sur les beats clés (`sfx:hit_editorial` à `0,0 s`, `sfx:pop_badge` aux 3 barres, `sfx:click_ui` aux 5 nœuds du workflow, `sfx:whoosh_soft` sur les bascules d'acte, `sfx:camera_shutter` sur les vraies pages tarifaires, `sfx:chime_insight` sur la chute), plus un léger lit sonore/ambiant CC0 ducké sous la voix (`-30` à `-28 LUFS`).

---

## 5. Auto-Audit Obligatoire (3 Preuves avant de rendre la main)

1. `editing-studio retention audit --project projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38 --composition a5d280a4-78e3-45c3-a91d-f90dfc0c6af9` :
   - **0** `SLIDESHOW_HOOK_NO_MOTION`
   - **0** `CAPTIONS_OCCLUDED_BY_VISUAL`
   - **0** `VISUAL_GAP_DETECTED`
   - **0** `SLOW_OPENING_HOOK`
   - `retentionScore >= 90` et `hookScore >= 90`.
2. `editing-studio copyright audit` : `pass`, `blockerCount == 0`.
3. `editing-studio preview capture --project-id projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38 --composition-id a5d280a4-78e3-45c3-a91d-f90dfc0c6af9 --contact-sheet 12 --start-sec 0 --end-sec 30` **ET** inspection visuelle d'au moins 3 frames extraites des MP4 (dont `H05_workflow_5nodes.mp4` à `t+1s`, `t+3s`, `t+6s` pour prouver que le schéma progresse réellement) + vérification que les sous-titres apparaissent en bas de chaque vignette.
4. Écrire le rapport final dans `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-30FPS-REPORT.md` et nettoyer `%TEMP%\tc-ep01-hook30-30fps\`.
