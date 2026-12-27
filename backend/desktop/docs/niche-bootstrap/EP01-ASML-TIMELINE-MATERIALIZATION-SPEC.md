# Mission Exécutable — EP01 ASML : Matérialisation dans la Timeline Studio & Mise à Niveau « Studio-First » des Skills Niche #1

Date : 2026-12-13  
Prérequis : **Exécuter après `STUDIO-FIRST-SKILL-GOVERNANCE-SPEC.md`** (utilise le binaire debug fraîchement compilé `native/track-content-desktop/target/debug/track-content-desktop.exe`, 0 modification de code source durant cette mission).  
Chaîne active : **Business & Tech — Enquêtes & Stratégies** (`ch_0f59776a24104fa592f449b650392ae9`)  
Projet actif : **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, dossier `project/00000017/`)

---

## 0. Règles Impératives

1. **Zéro modification de code source**, **0 recompilation Cargo**.
2. **Dossier temporaire :** `$env:TEMP\tc-ep01-timeline-sync\` — à **supprimer intégralement** en fin de mission.
3. **Non-destructif :** ne jamais supprimer ni écraser les fichiers déjà générés dans `project/00000017/audio/` et `project/00000017/docs/`.

---

## 1. Étape 1 — Appliquer la Loi « Skill-First » (Lecture réelle avant d'agir)

Exécuter ces lectures réelles pour ancrer le workflow dans les vrais skills du logiciel :
1. `track-content-desktop editing-studio skills list audio`
2. `track-content-desktop editing-studio skills show audio audio_normalization_lufs`
3. `track-content-desktop editing-studio skills show audio audio_silence_cleaner`
4. `track-content-desktop agent search "timeline create import-asset insert-media" --limit 8`

---

## 2. Étape 2 — Mettre à niveau les 7 Niche Skills de la Chaîne #1 (« Studio-First » + « Skill-First »)

Relire `niche-forge skills list`, puis mettre à jour les skills clés de la chaîne `ch_0f59776a24104fa592f449b650392ae9` via `niche-forge skills upsert` (tout en restant compact pour le budget Colis <= 6 000 octets) :

1. **`docu-voice-lufs-mix` (`phase: "audio"`)** :
   - Ajouter la règle impérative : `"Toujours consulter editing-studio skills list/show audio avant d'agir, puis poser la voix finale sur une Composition Studio (timeline create + import-asset + insert-media ou audio voice) pour lecture/commentaire humain."`
   - Mettre à jour `allowedCommands` avec les vraies commandes vérifiées : `editing-studio skills list audio`, `editing-studio skills show audio`, `editing-studio audio voice status`, `editing-studio timeline list`, `editing-studio timeline create`, `editing-studio timeline import-asset`, `editing-studio timeline insert-media`, `editing-studio audio duck`.
   - Ajouter les **2 nouveaux `autoChecks` Rust Studio-First** en plus de `target_lufs_range`:
     - `composition_exists` (`exists`, `true`, label `"Composition Studio présente"`)
     - `min_audio_clip_count` (`gte`, `1`, label `"Au moins 1 clip audio sur la Timeline"`)
2. **`docu-hook-narrative-arc` (`phase: "script"`)** :
   - Ajouter la règle impérative : `"Consulter les skills text_motion avant rédaction et synchroniser le script propre dans le Studio via editing-studio text-audio edit (set_script) dès qu'une composition existe."`
   - Ajouter `editing-studio text-audio edit` et `editing-studio text-audio check` dans `allowedCommands`.
3. **`docu-archives-shotlist` (`phase: "visuals"`)** et **`docu-stage-25d-pacing` (`phase: "assembly"`)** :
   - Ajouter la règle impérative : `"Toujours rechercher et lire les skills Studio (skills list/show + agent search) avant montage, importer les médias sur la Timeline active et vérifier composition_exists + max_static_span_sec <= 4.0s."`
   - Ajouter `composition_exists` (`exists`, `true`) dans `autoChecks` de `docu-stage-25d-pacing`, et les vraies commandes (`editing-studio skills list`, `editing-studio timeline import-asset`, `editing-studio timeline insert-media`, `editing-studio stage world-apply`, `editing-studio stage compose-shot`).
4. **`docu-monetization-audit` (`phase: "benchmark_audit"`)** :
   - Ajouter la règle impérative : `"Présenter le montage dans le Studio pour revue horodatée (editing-studio present/comments) et convertir chaque retour humain durable en Skill Projet (project-skills upsert) puis en Skill Chaîne (promote)."`
5. Recompiler le gabarit (`niche-forge template compile`) et vérifier que le Colis `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` reste **`<= 6 000` octets**.

---

## 3. Étape 3 — Matérialiser EP01 ASML directement dans la Timeline Studio

Exécuter dans cet ordre exact sur `projet-495c77b5-9bb0-400f-a755-23a2c328536b` :

1. **Vérifier / Créer la Composition 16:9 :**
   - `track-content-desktop editing-studio timeline list projet-495c77b5-9bb0-400f-a755-23a2c328536b`
   - Si aucune composition n'existe, créer `<tmp>/create-comp.json` :
     ```json
     {
       "project_id": "projet-495c77b5-9bb0-400f-a755-23a2c328536b",
       "name": "EP01 — ASML : Le monopole invisible de l'IA",
       "aspect_ratio": "16:9"
     }
     ```
     et exécuter `track-content-desktop editing-studio timeline create <tmp>/create-comp.json`. Noter `composition_id` et `revision`.
2. **Importer et poser le Master Vocal sur la Timeline (à `00:00:00`) :**
   - Vérifier la structure exacte de `editing-studio timeline import-asset` (ou lire en lecture seule `src/agent_cli/editing_studio/timeline.rs` autour de `pub fn import_asset` / `pub fn insert_media`) pour respecter chaque champ requis (`expected_revision`, `source_path` vers le chemin absolu de `project/00000017/audio/ep01-asml-voice-master.wav`, `audio_kind: "voiceover"`, `start_us: 0`).
   - Importer `project/00000017/audio/ep01-asml-voice-master.wav` dans la composition puis placer le clip voix sur la piste audio appropriée à `start_us: 0`, `gain: 1.0`.
   - Vérifier via `editing-studio timeline show projet-495c77b5-9bb0-400f-a755-23a2c328536b <composition_id>` que `audio_clips.len() >= 1` et que la durée correspond à ~`507,2 s`.
3. **Synchroniser le Script Propre dans Texte & Audio (`editing-studio text-audio`) :**
   - Vérifier `editing-studio text-audio show projet-495c77b5-9bb0-400f-a755-23a2c328536b <composition_id>` (noter la `revision` exacte après l'insertion audio).
   - Injecter le texte propre de `project/00000017/docs/ep01-asml-narration-clean.txt` via `editing-studio text-audio edit` (`action: "set_voiceover_script"` sur le `clip_id` du voiceover posé à l'étape précédente — ou `set_script` si plus adapté — afin de lier directement le script au clip audio sans polluer la timeline de dizaines de blocs texte bruts).
   - Contrôler via `editing-studio text-audio check projet-495c77b5-9bb0-400f-a755-23a2c328536b <composition_id>`.
4. **Appliquer le Monde de la Niche (`noir_investigation`) dès maintenant (optionnel si propre) :**
   - Vérifier `editing-studio stage world-apply` ou laisser à l'étape `13 · stage_25d_and_motion_pass` selon la propreté du rendu sur timeline vide.
5. **Re-valider l'étape `08 · audio_lufs_mix` avec les nouveaux vérificateurs Rust Studio-First (preuve réelle) :**
   - Rouvrir brièvement `audio_lufs_mix` via `active-planner reopen-step`, mettre à jour ses `autoChecks` via `active-planner update-step` pour inclure `composition_exists` + `min_audio_clip_count >= 1` + `target_lufs_range [-14.5, -13.5]`, puis la re-clôturer via `active-planner complete` en passant `compositionId: "<composition_id>"` et `metrics: { "measuredLufs": -14.22, "truePeakDb": -1.49, "durationSec": 507.213 }` + `previewMeta: { "studioView": "audio_workshop", "timecodeSec": 0 }`.
   - Vérifier que Rust retourne **`passed: true`** sur les 3 checks (dont `composition_exists` et `min_audio_clip_count`), que le plan repasse à **`8 / 18` étapes `done`** avec étape courante **`09 · visual_shot_list`**, et que le Colis `active-planner next` reste `<= 6 000` octets.

---

## 4. Rapport d'Exécution & Propreté

1. Supprimer `$env:TEMP\tc-ep01-timeline-sync\`.
2. Écrire le compte-rendu dans `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-TIMELINE-MATERIALIZATION-REPORT.md` contenant :
   - Les skills Studio consultés (`skills list/show`) et les Niche Skills mis à jour (avec nouveaux checks Studio-First).
   - Les identifiants exacts de la composition créée (`compositionId`, `revision`, `aspectRatio`, nombre d'`audio_clips`, durée totale en secondes, état `text-audio check`).
   - La preuve de re-validation Rust de `08 · audio_lufs_mix` (`composition_exists: PASS`, `min_audio_clip_count: PASS`, `target_lufs_range: PASS`).
   - La taille exacte en octets du Colis `active-planner next` à l'étape `09 · visual_shot_list` (`<= 6 000` octets).
