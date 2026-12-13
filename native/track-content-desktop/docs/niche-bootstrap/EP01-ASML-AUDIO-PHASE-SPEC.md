# Mission Exécutable — EP01 ASML : Phase Audio Complète (Étapes 06 → 08 : Voix Off, Nettoyage Silences <= 400 ms & Mixage -14 LUFS)

Date : 2026-12-13  
Chaîne active : **Business & Tech — Enquêtes & Stratégies** (`ch_0f59776a24104fa592f449b650392ae9`)  
Projet actif : **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, dossier `project/00000017/`)  
Plan actif : `plan_853d970fc91748d193e6000fe946c6d5` (`5 / 18` étapes `done`, étape courante = `06 · voice_generation_or_import`)  
Périmètre strict : **CLI & artefacts média/projet uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`).**

---

## 0. Règles Impératives & Garde-fous

1. **Binaire à utiliser :** `native/track-content-desktop/target/debug/track-content-desktop.exe` (0 recompilation `cargo`).
2. **Fichiers temporaires :** écrire les JSON de requête CLI et fichiers intermédiaires dans `$env:TEMP\tc-ep01-audio\` et **supprimer intégralement ce dossier** avant de terminer.
3. **Frontière humaine respectée :** ne jamais contourner l'autorisation explicite de Gemini TTS (`demande-explicite`). Utiliser en priorité :
   - **Cas A (Voix humaine) :** si un fichier `project/00000017/audio/voice_human.wav` ou `.mp3` existe déjà, l'importer directement comme piste voix source.
   - **Cas B (Voix neurale locale Edge TTS — défaut autonome) :** utiliser la voix documentaire posée masculine **`fr-FR-RemyMultilingualNeural`** (ton enquêteur calme, vitesse `-4%`, pitch `-1Hz` pour éviter tout débit robotique ; ne jamais utiliser les voix exclues Henri / Éloïse / Fabrice / Gérard).
4. **Cibles techniques vérifiées par Rust (Style v2 + Skill `docu-voice-lufs-mix`) :**
   - Silences internes plafonnés à **`<= 400 ms`** tout en préservant les respirations naturelles (`250–380 ms`) et les pauses d'actes (`380 ms`).
   - Loudness mesuré final strictement dans la fourchette Rust **`[-14.5, -13.5] LUFS`** (cible **`-14.0 LUFS`**, True Peak **`<= -1.5 dBTP`**, `LRA <= 11 LU`).
   - Dossier de sortie audio canonique : `project/00000017/audio/`.

---

## 1. Étape 0 — Polissage Oral du Script & Préparation Texte TTS

Avant toute synthèse vocale :

1. Relire `project/00000017/docs/ep01-asml-script.md` et corriger la coquille orale repérée en audit :
   - Remplacer `que ASML` par `qu'ASML` dans `ep01-asml-script.md` (sans changer le reste du texte ni le nombre de mots requis >= 1 400).
2. Générer `project/00000017/docs/ep01-asml-narration-clean.txt` :
   - Conserver uniquement le texte narré des 4 actes (exclure le titre `#`, les en-têtes `## Acte ...`, les `---` et l'annexe `## Annexe Sources Primaires`).
   - Supprimer tout formatage Markdown (`**High-NA EUV**` → `High-NA EUV`, `CO2` → `C O 2` ou `CO2` prononcé proprement selon le moteur).
   - Remplacer les marqueurs `[pause]` par des paragraphes vides (ne jamais laisser le moteur TTS lire le mot « pause » ou des crochets à voix haute).
3. Vérifier `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` :
   - Contrôler la taille du Colis JSON (`<= 6 000` octets) et noter les `autoChecks` exacts de l'étape `06 · voice_generation_or_import`.

---

## 2. Étape 06 — `voice_generation_or_import` (Génération ou Import de la Voix Off)

1. Créer `project/00000017/audio/` si absent.
2. Découvrir le moteur TTS local disponible via `track-content-desktop agent search "tts"` ou vérifier les outils déjà présents dans le dépôt (`edge-tts` Python / Node / script local du dépôt).
3. Produire la piste voix brute en WAV PCM 48 kHz mono/stéréo (ou MP3 haute qualité converti immédiatement en WAV 48 kHz) dans :
   - `project/00000017/audio/ep01-asml-voice-raw.wav`
   - Si le moteur génère par paragraphes/actes (recommandé pour éviter les timeouts et maîtriser les pauses entre actes), concaténer proprement via `ffmpeg` avec `350 ms` de silence entre actes.
4. Contrôler par `ffprobe` :
   - Fichier non vide, durée cohérente (`540 s` à `840 s`, soit 9 à 14 min), taux d'échantillonnage `48000 Hz`, aucune troncature de la dernière phrase (*« …toute l'économie numérique mondiale. »*).
5. Écrire un court relevé technique dans `project/00000017/audio/ep01-asml-voice-meta.json` (moteur, voix, durée brute en secondes, sample rate, taille en octets, nb de segments).
6. Clôturer l'étape `06 · voice_generation_or_import` via `active-planner complete` :
   - `artifacts`: `["audio/ep01-asml-voice-raw.wav", "audio/ep01-asml-voice-meta.json"]`
   - Vérifier que Rust retourne `passed: true`.

---

## 3. Étape 07 — `audio_silence_cleanup` (Nettoyage des Silences <= 400 ms)

1. Appeler `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` (vérifier `<= 6 000` octets et les `autoChecks`).
2. Analyser les silences de `ep01-asml-voice-raw.wav` avec `ffmpeg -af silencedetect=noise=-42dB:d=0.40 -f null -`.
3. Produire `project/00000017/audio/ep01-asml-voice-clean.wav` :
   - Supprimer le silence mort d'entrée/sortie (`< 120 ms` au début, `< 300 ms` à la fin).
   - Ramener tout silence interne `> 400 ms` à une respiration naturelle de `280–360 ms` (ne jamais coller les phrases à 0 ms — conserver le calme documentaire du style *ColdFusion*).
   - Re-vérifier avec `ffmpeg -af silencedetect=noise=-42dB:d=0.41 -f null -` qu'aucun silence interne ne dépasse `400 ms` (ou consigner le max résiduel exact).
4. **Synchronisation réelle du découpage visuel (Plan Projet Vivant) :**
   - À partir de la durée réelle mesurée de `ep01-asml-voice-clean.wav`, générer `project/00000017/docs/ep01-asml-beats-timed.json` qui recalibre proportionnellement les `startSec`/`endSec` des 174 beats sur la durée exacte de la voix off (en vérifiant que la durée max d'un beat reste `<= 4,0 s` ; si un beat dépasse `4,0 s`, le scinder en 2 sous-beats).
5. Clôturer `07 · audio_silence_cleanup` via `active-planner complete` :
   - `artifacts`: `["audio/ep01-asml-voice-clean.wav", "docs/ep01-asml-beats-timed.json"]`
   - `metrics`: inclure `durationSec`, `maxSilenceMs`, `trimmedSec`.

---

## 4. Étape 08 — `audio_lufs_mix` (Normalisation -14.0 LUFS & Création Composition Studio)

1. Appeler `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` (vérifier `<= 6 000` octets et le format exact du check `target_lufs_range` `[-14.5, -13.5]`).
2. Appliquer un traitement broadcast propre en 2 passes `ffmpeg` sur `ep01-asml-voice-clean.wav` pour produire `project/00000017/audio/ep01-asml-voice-master.wav` (et une copie d'écoute rapide `project/00000017/audio/ep01-asml-voice-master.mp3` à 192 kbps) :
   - Filtre passe-haut doux (`highpass=f=75`) + compression légère vocale + **normalisation EBU R128 deux passes** `loudnorm=I=-14.0:TP=-1.5:LRA=11:linear=true` en 48 kHz.
3. Mesurer le loudness réel final du master par une passe de mesure dédiée (`ffmpeg -i ep01-asml-voice-master.wav -af loudnorm=I=-14.0:TP=-1.5:LRA=11:print_format=json -f null -`) et extraire :
   - `measuredLufs` (`input_i` du master — doit être strictement dans `[-14.5, -13.5]`, idéalement `-14.0 ± 0.2`),
   - `truePeakDb` (`input_tp` — doit être `<= -1.5 dBTP`),
   - `lra` (`input_lra`).
4. **Initialisation de la Composition Studio 16:9 (si commande CLI disponible) :**
   - Vérifier les commandes `editing-studio timeline` via `agent search "composition"` / `agent search "timeline"`.
   - Si une commande CLI permet d'initialiser la composition du projet `projet-495c77b5-9bb0-400f-a755-23a2c328536b` et d'y injecter le script (`text-audio edit` `set_script`) + importer `ep01-asml-voice-master.wav`, l'exécuter et consigner `compositionId` + `revision`. Sinon, consigner proprement le statut sans rien bricoler dans SQLite.
5. Clôturer `08 · audio_lufs_mix` via `active-planner complete` :
   - `artifacts`: `["audio/ep01-asml-voice-master.wav", "audio/ep01-asml-voice-master.mp3"]`
   - `metrics`: `{ "measuredLufs": <valeur_exacte_mesuree>, "truePeakDb": <valeur>, "durationSec": <duree_exacte> }`
   - Vérifier que le vérificateur Rust `target_lufs_range` passe à `passed: true`.

---

## 5. Étape Finale — Arrêt Propre avant Visuels & Rapport pour Audit Cloud

1. **S'arrêter dès que `8 / 18` étapes sont `done`** (ne pas démarrer `09 · visual_shot_list`) pour permettre l'écoute humaine du master vocal.
2. Vérifier :
   - `active-planner show projet-495c77b5-9bb0-400f-a755-23a2c328536b` → `8 / 18` étapes `done`, étape courante = `09 · visual_shot_list`.
   - `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` → taille du Colis JSON `<= 6 000` octets.
3. Supprimer `$env:TEMP\tc-ep01-audio\` et confirmer que **0 fichier de code source** n'a été modifié durant cette mission.
4. Écrire le compte-rendu concis dans `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-AUDIO-PHASE-REPORT.md` contenant :
   - Tableau des étapes `06`, `07`, `08` (statut, `autoChecks` Rust passés, artefacts générés).
   - Moteur vocal et voix utilisés, durée brute vs durée nettoyée, max silence résiduel (`ms`).
   - Mesures broadcast exactes du master (`measuredLufs`, `truePeakDb`, `lra`, taille des fichiers `.wav` et `.mp3`).
   - Résumé de recalibrage de `ep01-asml-beats-timed.json` (nombre de beats, durée max `<= 4,0 s`, alignement durée master).
   - Statut de la composition Studio (`compositionId` si créée) et taille exacte du Colis `next` à l'étape `09`.
