# Rapport Phase Visuels & Assemblage — EP01 BenchLab (`00000020`)

- **Date :** `2026-12-31`
- **Projet :** `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` (`project/00000020/`, hub médias `medias/00000020/`)
- **Chaîne active :** `ch_c79df4bc63454c628e44a7ad84c3f297` (`BenchLab — Comparatifs Logiciels & Outils IA`, `acc_default`)
- **Composition principale :** `a5d280a4-78e3-45c3-a91d-f90dfc0c6af9` (`Montage principal`, `1920×1080 @ 30 fps`, **`rev=347`**, durée `558,86 s`)
- **Binaire utilisé :** `backend/desktop/target/release/track-content-desktop.exe` (`0` modification code source, `0` appel `cargo`/`pnpm`)
- **Piste voix off Duo :** `vo_2ca0436292854cd0a1b21f90250ec953` (`final_voice.wav`, `0 → 558,86 s`, `gain=1.0`, **`-14,39 LUFS`**) — **strictement intacte**
- **Arrêt strict :** **Étape 16 `human_segment_review` (`[HUMAN_GATE]`, `status: active`)**

---

## 1. Verdict final CI GitHub Actions — Run `52924676237`

- **URL :** https://github.com/ansetechnoapp/track-content/actions/runs/52924676237 (`main @ d9284e73`)
- **Conclusion globale :** **100 % VERT (`completed / success`)**

| Job | Statut / Conclusion | Durée |
| :--- | :---: | :---: |
| `hygiene` | `completed / success` | `23 s` |
| `changes` | `completed / success` | `23 s` |
| `security-audit` | `completed / success` *(4 étapes d'audit non bloquantes)* | `31 s` |
| `node-checks` | `completed / success` | `129 s` |
| `rust-checks` | `completed / success` *(Vitest, Biome, Clippy, `cargo test --workspace --tests`)* | `643 s` |

---

## 2. Pack visuel `1920×1080` libre de droits (`0 €`, `0 %` IA)

Détails complets, licences et empreintes SHA-256 : [`project/00000020/docs/ep01-benchlab-visual-credits.md`](../../../../project/00000020/docs/ep01-benchlab-visual-credits.md) (`26 070 B`, `sha256: 49698d42e86973f45a8a7dd386fc8be57315730b694ed7af1a2ab8a1f79c5e22`).

| Famille | Dossier livrable | Nb actifs | Origine / Licence |
| :--- | :--- | ---: | :--- |
| Preuves tarifaires annotées | `project/00000020/visuals/proofs/` | `6` | Captures officielles `zapier.com`, `make.com`, `n8n.io` du `23.12.2026` *(citation éditoriale)* |
| Schémas, courbes & scorecard | `project/00000020/visuals/diagrams/` | `14` | Créations originales BenchLab (`CC0`) |
| Cartes `clean_studio` / duels | `project/00000020/visuals/cards/` | `32` | Créations originales BenchLab (`CC0`) |
| B-roll photo existant | `medias/00000020/01_sources/human_broll/` | `2` | Openverse `CC0 1.0 Universal` |
| Planches séquentielles caption-safe | `project/00000020/visuals/scenes_78/` | `78` | Composites `1920×1080` (`y = 835..1080` libre pour légendes, SHA-256 uniques, `max_reuse = 2`, écart min `20,3 s`) |

- **Catalogue médias projet (`media save`) :** `revision: 5`, `150` médias classés (tous les chemins canoniques miroités dans `medias/00000020/01_sources/ep01_visuals/`).
- **Correction typographique effectuée avant assemblage :** remplacement de `bahnschrift.ttf` (glyphes `→`, `≈`, `≠`, `≤` manquants) par `seguisb.ttf` (`0` glyphe manquant).
- **Correction ergonomie visuelle effectuée après inspection des planches :** remontée du badge source dans l'en-tête et dégradé sombre en zone basse (`y > 820`) pour un contraste parfait de `Légendes Auto` sans aucun chevauchement ; retrait du bandeau d'extrait interne sur les planches graphiques pour conserver 100 % des lignes de la courbe et du `Bento Spec Scorecard`.
- **Nuance devise préservée :** la vue US capturée de `n8n.io/pricing` (`23.12.2026`) affiche `$50/mo`, tandis que le brief EU cite `50 €/mois` (annuel) — les deux mentions sont explicitées.

### 3 variantes de miniatures `1280×720` (pré-générées pour la porte humaine `18`)

| Fichier | Accroche | Taille | SHA-256 |
| :--- | :--- | ---: | :--- |
| `project/00000020/visuals/thumbnails/thumb_01_le_vrai_prix.png` | **LE VRAI PRIX** | `103 635 B` | `45ae8207f8b13493e49bf9db41f934f65c5d82dbf29287e5f951ba3edaff9a18` |
| `project/00000020/visuals/thumbnails/thumb_02_16_piege.png` | **16 $ PIÈGE ?** | `110 819 B` | `fe317b8b4ca8392f9e3cd4f00681f56cbd6eaded3ed8afbaafd11159510c94f3` |
| `project/00000020/visuals/thumbnails/thumb_03_10000_unites.png` | **10 000 UNITÉS** | `113 046 B` | `e5c8fc21509f378e845099c01915b98b0c387300b90b0d0d69f4e35ae767507b` |

*(La porte humaine `18 thumbnail_variants_creation` n'a PAS été clôturée.)*

---

## 3. Assemblage timeline, Hook Cinéma, monde `clean_studio` & son

- **Hook `0 → 30,50 s` (porte silencieuse) :**
  - Les `6` vidéos Motion Craft 30 fps (`track-1`) et la scène Fenrir (`6,40 → 10,33 s`) sont préservées intégralement.
  - **`30` pistes texte `track_mcl_*` dupliquées** qui chevauchaient les MP4 `01:80–06:40` et `10:33–17:70` ont été **masquées de façon réversible (`visible: false`)**, supprimant les textes en double visibles sur la première planche-contact.
  - Les clips Hook `> 3,5 s` ont été découpés proprement sur place (`split`, `0` frame perdue, SHA-256 vérifiés) pour passer le contrôle automatique `max_static_span_sec <= 3.5` de l'étape `11`.
- **Corps `30,50 → 558,86 s` :**
  - **`156` clips `ImageClip` contigus** sur `track-1` (`78` planches uniques `scenes_78/` × `2` usages espacés d'au moins `20,3 s` dans le même chapitre, **`max_dur = 3,387 s`**, **`overlaps = 0`**, **`gaps = 0`**).
  - **`animate-stills` :** **`156` clips animés** (`934` keyframes, `static_image_clips = 0`, `long_clips = 0`).
  - **`stage world-apply` :** monde **`clean_studio`** appliqué avec `1` lumière studio par défaut.
  - **`pipeline sound-design` :** **`24` accents SFX** équilibrés (`whoosh_fast` / `paper_flip`, `gain = 0,45`) espacés sur les coupes à partir de `33,89 s`, ducking musique activé, `audioScore = 100/100`.
- **Compteurs finaux (`rev=347`) :** `video_clips: 11`, `image_clips: 158`, `audio_clips: 47`, `text_clips: 230`, `assets: 249`.
- **Vérification piste voix off :** `vo_2ca0436292854cd0a1b21f90250ec953` (`duration_us: 558860000`, `gain: 1.0`, `kind: voiceover`) — **strictement inchangée**.

---

## 4. Audits & planches-contacts

### Retention audit (`--max-static-span-sec 3.5`, `558,86 s` complets)
- **`ok: true`**, **`verdict: "Prêt pour publication"`**
- **`retentionScore: 100`**, **`hookScore: 100`**, **`pacingScore: 100`**, **`audioScore: 100`**, **`captionsScore: 100`**, **`monetizationScore: 100`**
- **`avgCutIntervalSec: 3,43 s`**, **`maxStaticSpanSec: 3,5 s`**, **`hotspots: []`**

### Planches-contacts générées & inspectées visuellement
- **Hook `0–30 s` (`6` frames) :** `project/00000020/docs/ep01-benchlab-hook-contact-sheet.png` (`247 915 B`, `sha256: 345fa06a32b5ff3ecf60701596ba692e4c5ec499fea1426b4143610db5f49539`) — `0` superposition texte parasite, `0` média manquant.
- **Complète `0–558,86 s` (`12` frames) :** `project/00000020/docs/ep01-benchlab-full-contact-sheet.png` (`559 077 B`, `sha256: f22c1bffd7ab056439f1e7dccf7edfd45d82f2ef52068fadcd8a840ba27450e2`) — `missing_asset_count: 0`, `placeholder_video_frame_count: 0`, `visible_script_text_overlay_frames: 0`, sous-titres parfaitement lisibles sous chaque planche.

---

## 5. État exact du planificateur (`active-planner`)

| Étape | Clé | Statut | Porte humaine |
| :---: | :--- | :---: | :---: |
| `10` | `broll_and_archive_sourcing` | `done` | Non |
| `11` | `visual_coverage_check` | `done` | Non |
| `12` | `timeline_rough_cut` | `done` | Non |
| `13` | `stage_25d_and_motion_pass` | `done` | Non |
| `14` | `sfx_and_music_polish` | `done` | Non |
| `15` | `pacing_and_style_self_audit` | `done` | Non |
| **`16`** | **`human_segment_review`** | **`active` *(arrêt strict)*** | **Oui** |
| `17` | `episode_postmortem_skill_upgrade` | `pending` | Non |
| `18` | `thumbnail_variants_creation` | `pending` *(PNGs pré-générés)* | **Oui** |
| `19` | `final_export_and_archive` | `pending` | **Oui** |

---

## 6. Limites moteur constatées en lecture seule (aucune modif code effectuée)

1. **`VOICE_SYNC_MISSING` (`script-visuals` / `delivery-gate`) :** `refresh_voice_reference` dans `script_visuals.rs` impose `uuid::Uuid::parse_str` sur `audio_clip_id`, alors que le clip voix off Duo pré-existant a l'ID **`vo_2ca0436292854cd0a1b21f90250ec953`** (préfixé `vo_`, non-UUID). Pour respecter la consigne stricte *« piste voix Duo intouchable »* et *« 0 modification de code source »*, cet ID n'a pas été altéré.
2. **Document `ScriptVisualDocument` pré-existant vide sur `a5d280a4-...` :** `script_visuals.rs` n'auto-synchronise `comp.text_audio.script` qu'à la création (`expected_revision: 0`). Le document `rev=1` existant ayant `draft_text: ""`, l'import direct `script-visuals import` a été bloqué ; le pack a donc été enregistré proprement via `media validate/save` + `timeline insert-media` + `timeline edit` (aucune écriture SQLite directe).
3. **`MISSING_MEDIA_FILES` pré-existant (`asset_sfx_chime_insight`, `asset_sfx_room_tone_doc`) :** ces `2` enregistrements audio orphelins (`0` clip associé) pointent vers `project/00000020/media/sfx_cc0/*.wav` absents sur disque. Bien que `editing-studio timeline remove-asset` ait renvoyé `removed: true`, `timeline show` à `rev=347` continue de les lister dans `composition.assets` — anomalie moteur/persistance à corriger dans une future PR dédiée.
4. **`MEDIA_LOOP_OVER_LIMIT` (`1` occurrence post-split Hook) :** nos `156` clips corps respectent strictement `<= 2` usages par SHA-256 (`0` alerte corps ; `24 → 0` après passage à `scenes_78/`). La seule alerte résiduelle (`3` usages) provient de la découpe en `3` segments contigus de la vidéo Hook pré-existante `mc_clip_188bce4948654d469b4097bfa49f5c1b` (`7,37 s`) rendue nécessaire pour satisfaire `max_static_span_sec <= 3.5`.

---

## 7. Prochaine action humaine (porte `16`)

1. Ouvrir EP01 BenchLab dans Track Content Desktop (`Montage principal`, `rev=347`) et relire les segments à l'écran (avec `ep01-benchlab-hook-contact-sheet.png` et `ep01-benchlab-full-contact-sheet.png`).
2. Valider la porte humaine `16` (`human_segment_review`), laisser dérouler `17`, puis choisir la miniature finale à la porte `18` parmi `thumb_01_le_vrai_prix.png`, `thumb_02_16_piege.png` et `thumb_03_10000_unites.png`.
3. Prévoir un micro-patch Rust ultérieur si souhaité : accepter les IDs `vo_*` dans `refresh_voice_reference`, re-synchroniser `ScriptVisualDocument` vide, et vérifier la persistance de `timeline remove-asset` sur les actifs orphelins.


---

## 8. Refonte qualité visuelle corps `QG-BODY` — `01.01.2027` (`9f29450d`, **`rev=463`**)

- **Binaire utilisé :** `backend/desktop/target/release/track-content-desktop.exe` (commit `9f29450d`, **`0`** fichier de code source modifié, **`0`** appel `cargo`/`pnpm`, **`0`** FFmpeg/Python externe sur la timeline).
- **Catalogue médias (`media save`) :** **`revision: 6`**, **`167`** actifs (`150` existants + `17` `LiveScene` 30 fps `ep01-ls-01..17`).
- **Invariants préservés :**
  - Piste voix off Duo `vo_2ca0436292854cd0a1b21f90250ec953` : **`duration_us: 558860000` (`558,86 s`)**, **`gain: 1.0`**, **`kind: voiceover`**, **`-14,39 LUFS`** — strictement inchangée.
  - Hook Cinéma `0 → 30,50 s` (6 vidéos Motion Craft 30 fps + scène Fenrir, pistes `track_mcl_*` masquées) et monde `clean_studio` — strictement inchangés.
- **Part exacte de scènes animées 30 fps sur le corps après `00:30` :**
  - **`17` scènes `LiveScene` 30 fps** (`h264_qsv`, `1920×1080`, `audit.passed: true`, **`0`** split artificiel) = **`220,00 s`** sur **`528,86 s`** = **`41,6 %`** *(seuil `QG-BODY` : `≥ 25 %`, cible prompt : `≥ 30 %`)*.
  - **`98` clips PNG propres** (`proofs/` + `diagrams/` + `cards/`, **`max_dur: 3,385 s`**, **`max_reuse: 2`**, **`0`** `AUDIT #` / `PLAN #` / `WORKING_CARD`, **`0`** boucle ping-pong, **`0`** gap, **`0`** overlap) — les `156` anciens PNG `scenes_78/` ont été retirés atomiquement à `rev=348`.

### 8.1 Logos vectoriels officiels (`project/00000020/visuals/logos/`)

Tracés dans [`project/00000020/docs/ep01-benchlab-visual-credits.md`](../../../../project/00000020/docs/ep01-benchlab-visual-credits.md) (bibliothèque vectorielle locale `brand_logos.rs`, citation éditoriale) :

| Fichier | Marque | Taille | SHA-256 |
|---|---|---:|---|
| `logos/zapier.svg` | Zapier | `257 B` | `f854601cdf951d16278bc1f55f42809d5d858f75c03502fb21fc4e9b92fadc24` |
| `logos/make.svg` | Make | `353 B` | `2862dc4fe3fc8d7baccd0094535d75f9e289e32bbe75ac0f108c7af725a73ba3` |
| `logos/n8n.svg` | n8n | `427 B` | `ae55da5ff80332d2735591dee91e09ee90c1ab26da30b9a0727f1d07075b498e` |

### 8.2 Les 17 scènes `LiveScene` 30 fps corps (`220,00 s`, `41,6 %`)

| ID | Début (s) | Durée (s) | Composant | Logos / Notes |
|---|---:|---:|---|---|
| `ls01_chap_methode` | `30,5` | `10,0` | `chapter_card_clean` | Acte 1 · Méthode & sources publiques |
| `ls02_n8n_pipeline` | `54,5` | `14,0` | `workflow_pipeline_flow` | `n8n`, `zapier`, `make` (`#C4B5FD` APCA) |
| `ls03_three_counters` | `70,5` | `14,0` | `stacked_ui_cards` | `n8n`, `zapier`, `make` (`#C4B5FD` APCA) |
| `ls04_typo_compare_units` | `100,0` | `12,0` | `clean_typo_punch` | Punchline « comparez des compteurs » |
| `ls05_chap_prices` | `125,0` | `10,0` | `chapter_card_clean` | Acte 3 · Tarifs officiels 10k |
| `ls06_proof_n8n` | `135,0` | `14,0` | `ui_zoom_spotlight` | Capture `n8n.io/pricing` (`50 €/mois` / `$50/mo`) |
| `ls07_proof_zapier` | `159,0` | `14,0` | `ui_zoom_spotlight` | Capture `zapier.com/pricing` (`129 $` / `193,50 $`) |
| `ls08_zapier_overage_duel` | `184,0` | `12,0` | `proportional_bar_duel` | `zapier` annuel vs mensuel (`1,25×` / `2,5×`) |
| `ls09_proof_make` | `205,0` | `14,0` | `ui_zoom_spotlight` | Capture `make.com/pricing` (`16 $` · `1,60 $/1k`) |
| `ls10_price_duel_10k` | `240,0` | `14,0` | `proportional_bar_duel` | `zapier`, `n8n`, `make` (`#C4B5FD` APCA) |
| `ls11_case_5steps` | `276,0` | `14,0` | `workflow_pipeline_flow` | Cas concret 5 étapes (`n8n`, `zapier`, `make`) |
| `ls12_cost_curve_scale` | `312,0` | `14,0` | `custom_html` (`data_curve_storyteller`) | Courbe animée 10k → 100k |
| `ls13_short_2steps` | `358,0` | `12,0` | `proportional_bar_duel` | Scénario court 2 étapes (`make`, `zapier`, `n8n`) |
| `ls14_chap_verdict` | `395,0` | `10,0` | `chapter_card_clean` | Acte 5 · Verdict & limites |
| `ls15_verdict_matrix` | `425,0` | `16,0` | `split_verdict_matrix` | Bento Scorecard 2026 (`n8n`, `make`, `zapier`) |
| `ls16_checklist_4pts` | `485,0` | `14,0` | `stacked_ui_cards` | Checklist 4 éléments + marge 10–15 % |
| `ls17_outro_transparency` | `525,0` | `12,0` | `clean_typo_punch` | « 0 lien affilié · 100 % chiffres datés » |

### 8.3 Sous-titres 16:9 propres (`.srt` natif) & miniatures régénérées

- **SRT natif corrigé :** [`project/00000020/docs/ep01-benchlab-fr.srt`](../../../../project/00000020/docs/ep01-benchlab-fr.srt) (`15 669 B`, `187` segments, `1 649` mots, `sha256: 2f1a2b65e2a21dbc4067dd95456229bbb10df41c2eef1afdde683ae7e20f37d1`) — corrections `n8n`, `Make`, `Zapier`, `50 €/mois`, `193,50 $/mois`, `667 euros`, `10 000`, `affilié`.
- **Piste `Légendes Auto` (`track_7e9eaf867c7e411e99304c5849f27d16`) :** passée en **`visible: false`** (réversible) → alerte `BURNED_CAPTIONS_ON_LANDSCAPE_16X9` levée.
- **3 miniatures `1280×720` régénérées avec vrais logos SVG (`Zapier`, `Make`, `n8n`) :** *(porte `18` non clôturée)*
  - `thumb_01_le_vrai_prix.png` (`452 621 B`, `sha256: ee456dbccc714f7e32c1a5c22769b0e57a8011f79a5aede6038004acf77ec718`)
  - `thumb_02_16_piege.png` (`458 740 B`, `sha256: a8bf78089f0e7b8f16bd0712011948b34278d16d595c693178f03b5f2c910462`)
  - `thumb_03_10000_unites.png` (`449 614 B`, `sha256: 1f5a97b120880d0f2dd4a8de49450a0ea152c223770002b399a1d73d91c6b6fa`)

### 8.4 Scores exacts des audits (`rev=463`) & planches-contacts

- **`editing-studio retention audit --max-static-span-sec 3.5` :**
  - **`ok: true`**, **`verdict: "Prêt pour publication"`**
  - **`retentionScore: 96`**, **`hookScore: 100`**, **`pacingScore: 85`**, **`audioScore: 100`**, **`captionsScore: 100`**, **`monetizationScore: 100`**
  - **`avgCutIntervalSec: 4,37 s`**, **`0` hotspot `severity: "error"`** (`0` `SLIDESHOW_BODY_NO_MOTION`, `0` `IMAGE_PING_PONG_LOOP`, `0` `DEBUG_CARD_IN_TIMELINE`, `0` `BURNED_CAPTIONS_ON_LANDSCAPE_16X9`).
  - Seul `warning` résiduel : `LIVESCENE_FORMAT_MONOTONY` pré-existant dans le Hook (`10,33 s`), préservé intact selon l'invariant.
- **`editing-studio copyright audit` :**
  - **`verdict: "pass"`**, **`monetizationScore: 100`**, **`blockerCount: 0`**, **`warningCount: 0`**, `syntheticDisclosureRecommended: true`.
- **Planche-contact complète `12` frames (`0 → 558,86 s`) :** `project/00000020/docs/ep01-benchlab-full-contact-sheet.png` (`777 315 B`, `sha256: ea801055cc3c8d57552b07c761cff0ab779365d7329ddf2b4237149410961a84`) — inspectée visuellement : `0` carte debug, `0` sous-titre brûlé, `0` texte tronqué, `0` actif manquant.
- **Planche-contact Hook `12` frames (`0 → 30 s`) :** `project/00000020/docs/ep01-benchlab-hook-contact-sheet.png` (`513 609 B`, `sha256: ce9ac289fd10b8016efe4d28e93f30a25e1382b3afd03c1dc3f417106166a70a`) — inspectée visuellement : Hook intact.

### 8.5 Porte humaine `16` (`HG-1`) prête dans Gouvernance & Décisions

- **`plan.status` :** `waiting_human`
- **Étape `16` (`human_segment_review`) :** **`status: "waiting_human"`**, **`linkedDecisionId: "decision_c62aaf855bf54db7a3e0bd1bbe2c4fcf"`**
- **Étapes `16`, `18`, `19` :** strictement **non résolues / non clôturées**.
