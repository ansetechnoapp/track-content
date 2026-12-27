# EP01-ASML-FINAL-ASSEMBLY-SPEC — Lot Final 2 : Finalisation EP01 ASML (Étapes 11 → 15 + Préparation Portes Humaines 16 → 18)

**Destinataire :** Agent d'exécution local (CLI & médias projet uniquement).  
**Date :** 2026-12-15  
**Chaîne active :** `Business & Tech — Enquêtes & Stratégies` (`ch_0f59776a24104fa592f449b650392ae9`, compte `acc_default`)  
**Projet actif :** **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, dossier `project/00000017/`)  
**Composition Studio active :** `1d522a55-9f88-4975-a2a2-df9bc4761917` (16:9, 30 fps, `revision: 108`, 87 clips visuels sur `visuals-asml-master`, master voix `507,213 s` sur `voiceover-asml-master`)  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-FINAL-ASSEMBLY-REPORT.md`

---

## 0. Règles Impératives (Zéro Code Source, Respect Absolu des Portes Humaines)

1. **Zéro code source modifié, zéro recompilation Cargo :** utiliser directement `native/track-content-desktop/target/debug/track-content-desktop.exe` (déjà compilé au Lot Final 1).
2. **Contexte Workspace :** vérifier `workspace status` ; si la chaîne active n'est pas `ch_0f59776a24104fa592f449b650392ae9`, exécuter `workspace channel activate ch_0f59776a24104fa592f449b650392ae9`.
3. **Dossier temporaire :** `$env:TEMP\tc-ep01-final\` — **à supprimer intégralement** avant de terminer.
4. **Boucle Skill-First avant chaque étape :** lire `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` (vérifier `<= 6 000` octets et lire les `autoChecks` exacts) et consulter les commandes exactes via `agent search` si besoin.
5. **Respect absolu des portes humaines (`16`, `17`, `18`) :** ne **jamais** auto-approuver ni résoudre une décision humaine (`autopilot decisions resolve` interdit). Préparer tous les livrables et ouvrir la carte de décision humaine de l'étape `16 · human_segment_review` puis s'arrêter proprement.

---

## 1. Étape 11 — Débloquer `visual_coverage_check` (`max_static_span_sec <= 4.0 s`)

Cause du blocage actuel : les 87 clips sur `visuals-asml-master` durent ~5,8–6,0 s, dépassant le vérificateur Rust `max_static_span_sec <= 4.0`.

1. Lire l'état courant de la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` via `editing-studio timeline show`.
2. Pour chaque clip visuel actif sur `visuals-asml-master` dont `duration_us > 3_800_000` (3,8 s) :
   - Le découper proprement en 2 segments consécutifs de durée `<= 3,8 s` (via `editing-studio timeline edit` avec `split_clip` au point médian — ou en ajustant/dupliquant proprement sans chevauchement ni trou noir) de façon à ce que **100 % des segments visuels sur `visuals-asml-master` aient `duration_us <= 3_800_000`** et couvrent toujours `0,00 s → 507,213 s` sans chevauchement.
   - Appliquer un léger changement visuel/cadrage sur la seconde moitié (ex. variation `slow_zoom` ou zoom léger `1.04–1.08` si pris en charge par `timeline edit`, afin d'éviter tout ressenti statique).
3. Clôturer `11 · visual_coverage_check` via `active-planner complete` :
   - `compositionId`: `"1d522a55-9f88-4975-a2a2-df9bc4761917"`
   - `artifacts`: `["docs/ep01-asml-shot-list.json", "docs/ep01-asml-visual-credits.md"]`
   - `previewMeta`: `{ "studioView": "script_visuals", "timecodeSec": 0 }`
   - Vérifier que Rust retourne **`passed: true`** sur `max_static_span_sec` (`<= 4.0 s`).

---

## 2. Étape 12 — `timeline_rough_cut` (Assemblage Propre & `zero_clip_overlap`)

1. Lire `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b`.
2. Vérifier `editing-studio timeline show` :
   - Si l'ancien clip voix court de 13,8 s (`vo_a1d931e0e3e441cdac0daa33ef9db97a`) existe encore sur l'ancienne piste `voiceover` en doublon du master `voiceover-asml-master` (`507,213 s`), le supprimer ou le désactiver proprement afin qu'il n'y ait aucune double voix sur les 14 premières secondes.
   - Confirmer qu'il n'y a **0 chevauchement** sur chaque piste (`zero_clip_overlap`) et que tous les clips visuels restent `<= 3,8 s`.
   - Vérifier `editing-studio text-audio check` → `structurally_valid: true`.
3. Clôturer `12 · timeline_rough_cut` via `active-planner complete` avec `compositionId: "1d522a55-9f88-4975-a2a2-df9bc4761917"`, `artifacts: ["docs/ep01-asml-shot-list.json"]`, `previewMeta: { "studioView": "montage_video", "timecodeSec": 0 }`. Vérifier `passed: true`.

---

## 3. Étape 13 — `stage_25d_and_motion_pass` (Monde `noir_investigation` & Passe Motion)

1. Lire `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` et vérifier la valeur attendue par `has_world_applied` (attendu `"noir_investigation"`).
2. Consulter `track-content-desktop.exe agent search "stage apply"` ou `agent schema stage-director-patch.v1` pour appliquer le monde de scène `noir_investigation` sur la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` via la CLI `editing-studio stage`.
3. Appliquer des mouvements caméra / effets légers sur au moins les 3 temps forts clés (Hook `00:00–00:18`, séquence EUV 13,5 nm Acte 2, chiffres clés Acte 3) via `editing-studio stage` ou `editing-studio motion` (sans créer de chevauchement ni de clip > 4 s).
4. Clôturer `13 · stage_25d_and_motion_pass` via `active-planner complete` avec `compositionId: "1d522a55-9f88-4975-a2a2-df9bc4761917"`, `previewMeta: { "studioView": "timeline", "timecodeSec": 0 }`. Vérifier que `has_world_applied` retourne **`passed: true`**.

---

## 4. Étape 14 — `sfx_and_music_polish` (Nappe Musicale Libre, SFX & Ducking)

1. Lire `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` et `editing-studio skills list audio`.
2. Produire localement dans `project/00000017/audio/` un habillage sonore 100 % original / CC0 (zéro risque Content ID YouTube) via `ffmpeg` :
   - `project/00000017/audio/ep01-asml-ambient-bed.wav` (`507,2 s`, 48 kHz, nappe documentaire grave/calme très douce de type enquête tech, filtrée passe-bas `< 900 Hz` pour ne jamais masquer la voix, normalisée à `-32 LUFS` soit ~18 dB sous la voix master `-14,22 LUFS`).
   - Documenter la provenance 100 % originale dans `project/00000017/docs/ep01-asml-audio-credits.md`.
3. Enregistrer `ep01-asml-ambient-bed.wav` dans le catalogue média (`media save`), créer la piste dédiée `"Musique & Ambiance — ASML"` (`add_track`) et poser le clip sur la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` à `start_us: 0`, `audio_kind: "music"`, `gain: 0.35` (sans toucher à `voiceover-asml-master`).
4. Clôturer `14 · sfx_and_music_polish` via `active-planner complete` avec `compositionId: "1d522a55-9f88-4975-a2a2-df9bc4761917"`, `artifacts: ["audio/ep01-asml-ambient-bed.wav", "docs/ep01-asml-audio-credits.md"]`, `previewMeta: { "studioView": "audio_workshop", "timecodeSec": 0 }`. Vérifier `passed: true`.

---

## 5. Étape 15 — `pacing_and_style_self_audit` (Auto-Audit Rythme, Style & Métadonnées YouTube)

1. Lire `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b`.
2. Exécuter l'audit complet de la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` (`editing-studio timeline show` + `text-audio check`) et rédiger 2 documents prêts à l'emploi :
   - `project/00000017/docs/ep01-asml-pacing-audit.md` : durée totale (`~507,2 s`, > 8 min mid-roll YouTube), nombre de clips visuels, durée max d'un plan statique (`<= 3,8 s`), monde appliqué (`noir_investigation`), pistes audio (`voiceover-asml-master` `-14,22 LUFS` + `ambient-bed`), conformité droits d'auteur (100 % CC0 / production originale) et contrôle déclaration contenu synthétique.
   - `project/00000017/docs/ep01-asml-youtube-metadata.md` : 3 propositions de titres YouTube, description complète structurée avec chapitres horodatés (`00:00`, Actes 1→4) et les 5 sources primaires vérifiées.
3. Clôturer `15 · pacing_and_style_self_audit` via `active-planner complete` avec `compositionId: "1d522a55-9f88-4975-a2a2-df9bc4761917"`, `artifacts: ["docs/ep01-asml-pacing-audit.md", "docs/ep01-asml-youtube-metadata.md"]`. Vérifier **`15 / 18` étapes `done`**.

---

## 6. Préparation des Portes Humaines (`16`, `17`, `18`) & Arrêt Propre

1. **Étape `16 · human_segment_review` (`review_segment`) :**
   - Écrire `project/00000017/docs/ep01-asml-review-segments.md` listant les 3 passages clés à vérifier par l'humain dans le Studio (`00:00–00:18` Hook Veldhoven, séquence EUV 13,5 nm en Acte 2, conclusion en Acte 4).
   - Ouvrir la carte de décision humaine via `active-planner block` sur `human_segment_review` (pour que la carte apparaisse immédiatement dans le Copilote → Boîte de Décisions).
2. **Préparation anticipée des 3 variantes de miniatures (`17 · thumbnail_variants_creation`) :**
   - Créer `project/00000017/visuals/thumbnails/` et générer **3 variantes 1280×720 PNG haute lisibilité** (Style v2, max 3 mots) :
     - `thumb-A-monopole.png` — *« LE SEUL MONOPOLE »* (machine EUV sombre + puce dorée)
     - `thumb-B-380m.png` — *« 380 MILLIONS $ »* (échelle industrielle / miroir EUV + contraste fort)
     - `thumb-C-ia-stop.png` — *« L'IA S'ARRÊTE »* (tension géopolitique Pays-Bas / Taïwan)
   - Rédiger `project/00000017/docs/ep01-asml-thumbnails-brief.md` présentant les 3 variantes prêtes pour le choix humain dès l'étape 17.
3. **Arrêt propre :**
   - Confirmer `active-planner show projet-495c77b5-9bb0-400f-a755-23a2c328536b` → **`15 / 18` étapes `done`**, étape `16 · human_segment_review` en `waiting_human` avec carte Copilote active.
   - Supprimer `$env:TEMP\tc-ep01-final\` et vérifier `git status --short` (**0 fichier de code source modifié**).
   - Écrire le rapport final complet dans `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-FINAL-ASSEMBLY-REPORT.md` (tableau `11 → 18`, métriques Timeline finales, chemins des 3 miniatures, ID de la carte de décision humaine ouverte, taille du Colis `next`).
