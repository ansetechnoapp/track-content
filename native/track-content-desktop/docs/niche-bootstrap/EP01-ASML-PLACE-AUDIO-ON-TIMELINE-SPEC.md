# Mission Exécutable — EP01 ASML : Pose Finale de la Voix Master sur la Timeline & Re-Validation Rust « Studio-First »

Date : 2026-12-13  
Prérequis : **Exécuter après `NATIVE-REVISION-BOOTSTRAP-SPEC.md`** avec le binaire debug fraîchement compilé `native/track-content-desktop/target/debug/track-content-desktop.exe` (**0 modification de code source, 0 recompilation Cargo**).  
Projet actif : **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, dossier `project/00000017/`)  
Composition Studio active : `1d522a55-9f88-4975-a2a2-df9bc4761917` (16:9, script déjà synchronisé)

---

## 0. Règles Impératives

1. **Dossier temporaire :** `$env:TEMP\tc-ep01-audio-clip\` — à **supprimer intégralement** en fin de mission.
2. **Non-destructif :** conserver la composition `1d522a55-9f88-4975-a2a2-df9bc4761917`, le script déjà synchronisé et tous les fichiers de `project/00000017/`.

---

## 1. Étape 1 — Auto-initialiser la Révision 1 & Enregistrer le Master Vocal dans le Catalogue Média

1. Exécuter `track-content-desktop media list projet-495c77b5-9bb0-400f-a755-23a2c328536b` :
   - Confirmer que le rattrapage révision 1 fonctionne sans erreur et noter `revision` (attendu `1`).
2. Vérifier la structure exacte attendue par `media save` (`track-content-desktop agent search "media save"` ou `track-content-desktop media --help`) puis enregistrer le fichier `project/00000017/audio/ep01-asml-voice-master.wav` (chemin absolu canonique) dans le catalogue média du projet.
   - Noter le `media_id` créé et la nouvelle `media_revision` (attendu `2`).

---

## 2. Étape 2 — Poser la Voix Master sur la Timeline Studio (`editing-studio timeline insert-media`)

1. Lire l'état courant de la composition via :
   `track-content-desktop editing-studio timeline show projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917`
   - Noter `revision` courante et le `track_id` de la piste audio (ou créer une piste dédiée `"Voix Off — ASML"` via `editing-studio timeline edit` `add_track` si seule une piste générique existe et que la piste voix n'est pas distincte).
2. Créer `<tmp>/insert-voice.json` conforme à `InsertMediaRequest` :
   ```json
   {
     "project_id": "projet-495c77b5-9bb0-400f-a755-23a2c328536b",
     "composition_id": "1d522a55-9f88-4975-a2a2-df9bc4761917",
     "expected_revision": <revision_courante>,
     "expected_media_revision": <media_revision_courante>,
     "media_id": "<media_id_du_master_vocal>",
     "track_id": "<track_id_audio>",
     "start_us": 0,
     "source_in_us": 0,
     "audio_kind": "voiceover",
     "gain": 1.0
   }
   ```
   Exécuter `track-content-desktop editing-studio timeline insert-media <tmp>/insert-voice.json`.
3. Vérifier par `editing-studio timeline show projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917` :
   - `audio_clips.len() >= 1`
   - Le clip voix commence à `start_us: 0`, `kind: "voiceover"`, `duration_us ~ 507212896` (~507,2 s).
   - Vérifier `editing-studio text-audio check projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917` → `structurally_valid: true`.

---

## 3. Étape 3 — Preuve Réelle Rust « Studio-First » sur l'Étape `08 · audio_lufs_mix`

1. Rouvrir `08 · audio_lufs_mix` via `active-planner reopen-step` (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`).
2. Mettre à jour ses `autoChecks` via `active-planner update-step` pour inclure les 3 vérifications Rust réelles :
   - `composition_exists` (`exists`, `true`, label `"Composition Studio présente"`)
   - `min_audio_clip_count` (`gte`, `1`, label `"Au moins 1 clip audio sur la Timeline"`)
   - `target_lufs_range` (`range`, `[-14.5, -13.5]`, label `"LUFS master dans [-14.5, -13.5]"`)
3. Re-clôturer `08 · audio_lufs_mix` via `active-planner complete` avec :
   - `compositionId`: `"1d522a55-9f88-4975-a2a2-df9bc4761917"`
   - `artifacts`: `["audio/ep01-asml-voice-master.wav", "audio/ep01-asml-voice-master.mp3"]`
   - `metrics`: `{ "measuredLufs": -14.22, "truePeakDb": -1.49, "durationSec": 507.213 }`
   - `previewMeta`: `{ "studioView": "audio_workshop", "timecodeSec": 0 }`
4. Vérifier :
   - Rust renvoie **`passed: true`** sur **3/3 checks** (`composition_exists`, `min_audio_clip_count`, `target_lufs_range`).
   - `active-planner show projet-495c77b5-9bb0-400f-a755-23a2c328536b` → **`8 / 18` étapes `done`**, étape courante = **`09 · visual_shot_list`**.
   - `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` → taille du Colis JSON **`<= 6 000` octets**.

---

## 4. Rapport & Propreté

1. Supprimer `$env:TEMP\tc-ep01-audio-clip\`.
2. Écrire le compte-rendu concis dans :
   `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-PLACE-AUDIO-ON-TIMELINE-REPORT.md`
   (statut `media list` / `media save` avec révision 1 -> 2, `clip_id` posé sur la Timeline, durée vérifiée, résultat exact des 3 checks Rust de `08 · audio_lufs_mix`, taille exacte du Colis `next` à l'étape `09`).
