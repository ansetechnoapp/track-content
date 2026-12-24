# EP01-BENCHLAB-HOOK30-V2-PILOT-SPEC — Pilote Hook 0–30 s v2 100 % Natif Motion Craft (Calibre ByteByteGo + CodeHead)

- **Date :** 2026-12-23
- **Prérequis :** Micro-polish MC2.1 compilé dans le binaire debug (`track-content-desktop.exe` à jour).
- **Projet :** `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` (dossier `project/00000020/`) · **Chaîne :** `ch_c79df4bc63454c628e44a7ad84c3f297` (**BenchLab**) · **Composition :** `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`
- **Objectif strict :** valider en conditions réelles **toute la chaîne MC1 + MC2 + MC2.1** (zéro script HTML/CDP jetable, zéro PNG fixe, zéro bandeau noir de sous-titres brûlé en 16:9, vraies captures CEF ciblées `targetRectPx`, SFX v2 tactiles et vrai MP4 test `fast-preview`) sur les **30 premières secondes** d'EP01 *BenchLab* — **NE PAS monter 0:30 → 9:18** tant que ce pilote 30 s n'est pas validé visuellement et à l'oreille par l'utilisateur.

---

## 1. Export SRT Sidecar & Synchronisation Mot-à-Mot (Mode 16:9 Clean-Screen)

1. Avant de retirer les anciens sous-titres brûlés de 0–30 s, exécuter :
   `track-content-desktop --compact editing-studio captions export-srt --project projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38 --composition a5d280a4-78e3-45c3-a91d-f90dfc0c6af9`
   Vérifier la création du `.srt` et du compagnon `*_word_timings.json` (lire les timestamps exacts des mots clés de `0,00 s` à `30,50 s` pour caler chaque beat Motion Craft au mot exact).
2. Ne **jamais** toucher la piste `voiceover` (`558,86 s`, Duo Kore/Fenrir) ni `comp.text_audio.passages`.

---

## 2. Captures UI Officielles Ciblées via CEF (`browser capture-target`)

Capturer les **3 pages tarifaires officielles** dans `medias/00000020/01_sources/ui_captures_v2/` en `1920×1080` avec leurs compagnons `.meta.json` (`targetRectPx` mesuré automatiquement dans le viewport exact — **zéro contradiction entre la voix et l'image**) :

1. **Zapier (`zapier_10k.png` + `zapier_10k.meta.json`) :**
   - Ouvrir `https://zapier.com/pricing` dans CEF (`browser open`), basculer le sélecteur sur **10 000 tasks/mo** (via `browser eval` pour cliquer le sélecteur 10K tasks, et vérifier visuellement que le prix affiché correspond bien au palier 10 000 tâches cité par Kore, **jamais 750 tâches / $19.99**), puis exécuter `browser capture-target medias/00000020/01_sources/ui_captures_v2/zapier_10k.png --text "129" --label "Zapier · 10 000 tâches/mois"`.
2. **Make (`make_10k.png` + `make_10k.meta.json`) :**
   - Exécuter `browser capture-target medias/00000020/01_sources/ui_captures_v2/make_10k.png --url https://www.make.com/en/pricing --text "16" --label "Make · 10 000 crédits/mois"`.
   - *Règle honnête :* si Cloudflare affiche `human_verification_required` dans CEF, **ne jamais fabriquer de fausse carte** ; noter l'état dans le rapport et basculer `P07` sur les captures officielles disponibles en le signalant clairement à l'utilisateur.
3. **n8n (`n8n_10k.png` + `n8n_10k.meta.json`) :**
   - Exécuter `browser capture-target medias/00000020/01_sources/ui_captures_v2/n8n_10k.png --url https://n8n.io/pricing --text "50" --label "n8n Cloud Pro · 10 000 exécutions/mois"` (vérifier sur l'image que **`50 €`** / **`€50`** est parfaitement cadré et que `targetRectPx` l'entoure exactement, pas dans le vide).

---

## 3. Production des 7 Clips 30 fps 100 % Natifs (`editing-studio motion craft-render`)

**Interdiction absolue** d'écrire des scripts HTML/CDP jetables : utiliser exclusivement `editing-studio motion craft-render <request.json>` (avec `channelId: "ch_c79df4bc63454c628e44a7ad84c3f297"`, héritant automatiquement des `DesignTokens` mats `#111318`, `allowNeonGlow: false`, `bottomSafeZonePx: 110`). Si de vrais logos officiels SVG/PNG sont téléchargés dans `medias/00000020/01_sources/logos/`, les passer via `logoPath` ; sinon utiliser les glyphes intégrés.

Caler les plages exactes sur `*_word_timings.json` pour couvrir en continu **`0,00 s → 30,50 s`** (0 trou visuel) :

| Clip | Plage cible | Composant natif MC1/MC2 | Contenu & rythme (75 % ByteByteGo + 25 % CodeHead) |
| :--- | :--- | :--- | :--- |
| **P01** | `0,00 → 1,80 s` | `kinetic_stat_hero` | `eyebrow: "BENCHLAB · TEST 2026"`, `targetValue: 10000`, `unitLabel: "UNITÉS / MOIS"`, `sourceDate: "22.12.2026"`, `brands: [{name:"Zapier"}, {name:"Make"}, {name:"n8n"}]`. |
| **P02** | `1,80 → 6,50 s` | `proportional_bar_duel` | `sourceTag: "TARIFS AFFICHÉS · 22.12.2026"`, `title: "10 000 unités par mois"`, 3 barres révélées au mot exact de Kore (`Zapier · 129 $`, `n8n · 50 €`, `Make · 16 $`). |
| **P03** | `6,50 → 10,00 s` | `clean_typo_punch` | Relance de Fenrir (respiration typo pure sur fond mat nu, 0 boîte, 0 spoiler) : `kicker: "LE PIÈGE AFFICHÉ"`, `lines: ["16 $ chez Make…", "Match déjà plié ?"]`, `accentWord: "16 $"`, `accentColorHex: "#7C3AED"`. |
| **P04** | `10,00 → 16,80 s` | `stacked_ui_cards` | Réponse de Kore façon **CodeHead** (3 cartes inclinées qui claquent au mot exact, avec nom de marque visible + logo + badge + détail) : `Make` (`title: "Facturé par opération"`, `badge: "CRÉDITS"`, `metric: "16 $"`), `Zapier` (`title: "Facturé par action"`, `badge: "TÂCHES"`, `metric: "129 $"`), `n8n` (`title: "Facturé par workflow"`, `badge: "EXÉCUTIONS"`, `metric: "50 €"`). |
| **P05** | `16,80 → 23,00 s` | `workflow_pipeline_flow` | Schéma façon **ByteByteGo** : 5 nœuds (`Webhook → Filtre → IA / LLM → CRM → Slack`) avec flèches Trim Path et 3 compteurs live (`n8n` `fixed_one` → `1 exécution` vs `Zapier` `per_step` → `5 tâches` et `Make` `per_step` → `5 crédits`). |
| **P06** | `23,00 → 24,50 s` | `clean_typo_punch` | Rupture rythmique nette (0 collision) : `lines: ["1 exécution ≠ 1 tâche", "≠ 1 crédit."]`, `accentWord: "≠"`. |
| **P07** | `24,50 → 30,50 s` | `ui_zoom_spotlight` | Zoom caméra + curseur animé + surligneur exact sur les **vraies captures HD ciblées** (`zapier_10k.png`, `make_10k.png` si capturé, `n8n_10k.png`), auto-hydratées par leurs `.meta.json` jusqu'à `30,50 s` exact. |

---

## 4. Assemblage Timeline, Nettoyage 16:9 Clean-Screen & Mix Audio SFX v2

1. Remplacer les 6 anciens `VideoClip`s de `0–30,5 s` par **P01..P07** contigus sur la piste vidéo principale (`0,00 s → 30,50 s`).
2. **Mode 16:9 Clean-Screen :** supprimer les `TextClip`s brûlés de `"Légendes Auto"` sur la plage `0–30,5 s` (les `passages` synchronisés et le `.srt` exporté restent en place — 0 bandeau noir permanent collé sur les visuels).
3. **SFX v2 tactiles :** remplacer les anciens SFX v1 de `0–30,5 s` par les nouveaux `sfxCues` v2 (via `autoPlaceSfx: true` lors de l'insertion, ou posés depuis `sfx_pack` v2 fraîchement matérialisé) en dosant les gains pour viser **`sfxToVoicePeakDeltaDb` entre `-10` et `-4 dB`**, **0 `MIX_CLIPPING`** et **0 `SFX_TOO_QUIET`**. Conserver ou poser un léger lit d'ambiance discret (`room_tone_doc` v2 rose à gain `0,35` si souhaité, sans saturer le mix).

---

## 5. Auto-Audit Complet & Rendu du Pilote MP4 `fast-preview`

1. `editing-studio retention audit --project projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38 --composition a5d280a4-78e3-45c3-a91d-f90dfc0c6af9` :
   - Attendu : `retentionScore >= 90`, `hookScore >= 90`, `captionsScore == 92` (tolérance 16:9 clean-screen), **0** `SLIDESHOW_HOOK_NO_MOTION`, **0** `CAPTIONS_OCCLUDED_BY_VISUAL`, **0** `VISUAL_GAP_DETECTED`, **0** `MISSING_CAPTIONS`.
2. `editing-studio copyright audit` : `pass`, `monetizationScore == 100`, `blockerCount == 0`.
3. **Rendu réel du Pilote MP4 Test 0–30,5 s :**
   `track-content-desktop --compact editing-studio motion fast-preview --project projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38 --composition a5d280a4-78e3-45c3-a91d-f90dfc0c6af9 --start-sec 0 --end-sec 30.5 --width 1280 --height 720 --fps 30 --out medias/00000020/04_rendus/ep01_hook30_pilot_v2.mp4`
   - Vérifier `audioBusMetrics` : `voiceover.estimatedLufs`, `effect.peakDbfs`, `sfxToVoicePeakDeltaDb` dans `[-12, -3]`, **0 `SFX_TOO_QUIET`**, **0 `MIX_CLIPPING`**, **0 `MISSING_AUDIO_FILE`**.
   - Si un warning audio apparaît, ajuster le gain SFX/voix et relancer `fast-preview` jusqu'à 0 warning audio.
4. Extraire 6 frames de preuve depuis `ep01_hook30_pilot_v2.mp4` (`1s`, `4s`, `8s`, `14s`, `21s`, `28s`) dans `medias/00000020/qa/pilot_v2_frames/` et **les inspecter visuellement** (vérifier : noms de marques visibles sur `stacked_ui_cards`, vrais tarifs `129 $` / `16 $` / `50 €` sur `ui_zoom_spotlight`, zéro surligneur dans le vide, zéro bandeau noir de sous-titres en bas, zéro collision).
5. Vérifier **0 dossier `%TEMP%\tc-mc-cdp-*`** résiduel et rédiger le bilan complet dans `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-V2-PILOT-REPORT.md` (sans aucun commit de code source).
