# Mission Exécutable — EP01 ASML : Phase Visuels Complète directement dans la Timeline Studio (Étapes 09 → 11)

Date : 2026-12-14  
Chaîne active : **Business & Tech — Enquêtes & Stratégies** (`ch_0f59776a24104fa592f449b650392ae9`, compte `acc_default`)  
Projet actif : **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, dossier `project/00000017/`)  
Composition Studio active : **`1d522a55-9f88-4975-a2a2-df9bc4761917`** (16:9, 30 fps, voix master `507,213 s` posée sur `voiceover-asml-master` à `start_us: 0`, révision `20`)  
Plan actif : `8 / 18` étapes `done`, étape courante = **`09 · visual_shot_list`**  
Périmètre strict : **CLI, médias & artefacts projet uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`), 0 recompilation Cargo.**

---

## 0. Règles Impératives « Studio-First & Skill-First »

1. **Binaire à utiliser :** `native/track-content-desktop/target/debug/track-content-desktop.exe` (déjà compilé).
2. **Contexte Workspace :** vérifier `workspace status` en début de mission ; si la chaîne active n'est pas `ch_0f59776a24104fa592f449b650392ae9`, exécuter `workspace channel activate ch_0f59776a24104fa592f449b650392ae9`.
3. **Fichiers temporaires :** écrire tous les JSON de requête CLI dans `$env:TEMP\tc-ep01-visuals\` et **supprimer intégralement ce dossier** avant de terminer.
4. **Boucle Skill-First obligatoire :** avant chaque étape (`09`, `10`, `11`), exécuter :
   - `track-content-desktop.exe active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` (vérifier taille `<= 6 000` octets et lire les `autoChecks` exacts),
   - `track-content-desktop.exe editing-studio skills list visual_research` (et `editing-studio script-visuals capabilities` pour connaître les champs exacts).
5. **Contraintes techniques du moteur `script-visuals` (vérifiées dans `src/agent_cli/editing_studio/script_visuals.rs`) :**
   - Plafonds par requête `import` : **`MAX_CANDIDATES = 100`**, **`MAX_PASSAGES = 100`**, **`MAX_PLACEMENTS = 200`**, taille max JSON `2 Mio`, image `<= 32 Mio`, vidéo `<= 512 Mio`.
   - Pour couvrir les **174 beats** de `project/00000017/docs/ep01-asml-beats-timed.json` sans dépasser `MAX_PASSAGES = 100` ni `MAX_CANDIDATES = 100`, **regrouper les beats consécutifs d'une même scène/plan** en `60 à 90` passages visuels structurés (ou découper en 2 imports/édits propres) tout en conservant un changement visuel ou de mouvement toutes les **`<= 4,0 s`** sur la Timeline.
6. **Conformité droits d'auteur & YouTube (non négociable) :**
   - **Zéro média sous copyright non libre.** Utiliser uniquement :
     - des médias libres de droits sourcés (Wikimedia Commons CC0 / CC-BY, Pexels, Pixabay, images officielles presse/domaine public sourcées dans `ep01-asml-sources-brief.md`),
     - des planches/schémas **SVG/PNG générés localement** (ex. schéma EUV 13,5 nm, carte Veldhoven–Zeiss–Trumpf–TSMC, graphiques financiers ASML, coupures de presse stylisées) sauvegardés dans `project/00000017/visuals/`.
   - **Zéro livrable hors Timeline :** tout média retenu doit être enregistré dans le catalogue média (`media save`) ou importé via `editing-studio script-visuals import` puis **transféré sur la Timeline Studio** (`editing-studio script-visuals transfer-all --confirm` ou `editing-studio timeline insert-media`) afin d'être visible dans **Studio → Visuels** et **Studio → Montage vidéo**.

---

## 1. Étape 09 — `visual_shot_list` (Plan de Plans Complet & Synchronisation Vue Visuels)

1. Appeler `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` et noter les `autoChecks` exacts de `09 · visual_shot_list`.
2. Lire `project/00000017/docs/ep01-asml-beats-timed.json` (174 beats recalibrés sur `507,213 s`, durée max `3,031 s`).
3. Produire `project/00000017/docs/ep01-asml-shot-list.json` (et son résumé lisible `project/00000017/docs/ep01-asml-shot-list.md`) structuré par **4 Actes** avec :
   - Répartition fidèle au Style v2 :
     - **~40 % `archive_broll`** (usines semi-conducteurs, salles blanches, wafers silicium, cargos, cartes géopolitiques Pays-Bas / Taïwan / USA / Chine),
     - **~35 % `motion_vector`** (dont la séquence clé **Vulgarisation EUV 13,5 nm en <= 45 s** : gouttelettes d'étain 50 000/s → laser CO₂ → plasma 13,5 nm → miroirs ZEISS sous vide → wafer ; + courbes de capitalisation/revenus ASML),
     - **~25 % `stage_25d`** (Plateau `noir_investigation` : coupures de presse annotées 1984 Philips/ASM, cofinancement 2012 Intel/TSMC/Samsung, restrictions export 2019–2024).
   - Pour chaque plan (`S001`..`S080`, `<= 90` passages) : `shotId`, `act`, `beatIds`, `startUs`, `endUs`, `durationSec`, `medium`, `visualPromptOrQuery`, `assetTargetPath`, `cameraMove` (`punch_in_zoom`, `pan_slow`, `callout_highlight`, `static_cut`).
4. Clôturer `09 · visual_shot_list` via `active-planner complete` :
   - `compositionId`: `"1d522a55-9f88-4975-a2a2-df9bc4761917"`
   - `artifacts`: `["docs/ep01-asml-shot-list.json", "docs/ep01-asml-shot-list.md"]`
   - Vérifier `passed: true`.

---

## 2. Étape 10 — `broll_and_archive_sourcing` (Production & Sourçage des Visuels dans `project/00000017/visuals/`)

1. Appeler `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` et lire les `autoChecks` de `10 · broll_and_archive_sourcing`.
2. Créer `project/00000017/visuals/` (sous-dossiers `archives/`, `diagrams/`, `cards/`).
3. Constituer le pack complet de médias locaux haute définition (`1920×1080`, 16:9, zéro watermark) couvrant **100 % des 4 Actes** (minimum **24 à 40 visuels distincts** combinant) :
   - **Archives & B-roll libres** (`visuals/archives/` : photos/clips libres sourcés ou planches documentaires propres, avec attribution consignée dans `project/00000017/docs/ep01-asml-visual-credits.md`).
   - **Schémas vectoriels & infographies 16:9** (`visuals/diagrams/` : générés proprement en SVG/PNG 1920×1080 haute lisibilité — schéma complet EUV 13,5 nm en 5 étapes, carte de la chaîne mondiale Veldhoven/Zeiss/Trumpf/Cymer/TSMC, frise 1984→2012→2024, graphique revenus/monopole ASML).
   - **Cartons & coupures de presse 2.5D** (`visuals/cards/` : planches haute résolution 1920×1080 style *noir_investigation* pour les dates clés, chiffres 380 M$ / 150 tonnes / 50 000 gouttelettes/s, citations sourcées).
4. Enregistrer les médias produits dans le catalogue média du projet (`media save`) et/ou importer les candidats + passages + placements dans la vue **Studio → Visuels** via :
   - `track-content-desktop.exe editing-studio script-visuals import <tmp>/visuals-import.json --composition-id 1d522a55-9f88-4975-a2a2-df9bc4761917`
   - Vérifier `editing-studio script-visuals check projet-495c77b5-9bb0-400f-a755-23a2c328536b --composition-id 1d522a55-9f88-4975-a2a2-df9bc4761917` (0 erreur critique).
5. Clôturer `10 · broll_and_archive_sourcing` via `active-planner complete` :
   - `compositionId`: `"1d522a55-9f88-4975-a2a2-df9bc4761917"`
   - `artifacts`: `["docs/ep01-asml-visual-credits.md", "docs/ep01-asml-shot-list.json"]` (plus un échantillon des chemins clés `visuals/...`).
   - Vérifier `passed: true`.

---

## 3. Étape 11 — Pose & Transfert des Visuels sur la Timeline Studio (Piste Visuelle Dédiée)

1. Appeler `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` pour lire la clé exacte et les `autoChecks` de l'étape `11`.
2. Lire l'état courant de la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` via `editing-studio timeline show` :
   - Vérifier qu'une piste visuelle déverrouillée existe (sinon créer `"Visuels — ASML"` via `editing-studio timeline edit` `add_track`).
   - **Ne jamais toucher** à la piste audio `"Voix Off - ASML"` (`voiceover-asml-master`, `507,213 s`).
3. Transférer les placements visuels validés sur la Timeline Studio via :
   - `track-content-desktop.exe editing-studio script-visuals transfer-all projet-495c77b5-9bb0-4975-a2a2-df9bc4761917 --track-id <track_id_visuel> --composition-id 1d522a55-9f88-4975-a2a2-df9bc4761917 --confirm`
   - *(Ou par `editing-studio timeline insert-media` si certains médias sont posés directement depuis le catalogue média).*
4. **Contrôle qualité Timeline obligatoire :**
   - `editing-studio timeline show projet-495c77b5-9bb0-4975-a2a2-df9bc4761917 1d522a55-9f88-4975-a2a2-df9bc4761917` :
     - Couverture visuelle continue de `0 s` à `~507,2 s` sans trou noir prolongé ni chevauchement involontaire sur la même piste.
     - `image_clips.len() + video_clips.len() >= 24`.
     - Clip voix master `voiceover-asml-master` strictement intact (`start_us: 0`, `duration_us: 507212896`).
   - `editing-studio text-audio check projet-495c77b5-9bb0-4975-a2a2-df9bc4761917 1d522a55-9f88-4975-a2a2-df9bc4761917` → `structurally_valid: true`.
5. Clôturer l'étape `11` via `active-planner complete` avec `compositionId: "1d522a55-9f88-4975-a2a2-df9bc4761917"` et `previewMeta: { "studioView": "script_visuals", "timecodeSec": 0 }`.

---

## 4. Arrêt Propre avant Montage/Motion Fin & Rapport pour Audit Cloud

1. **S'arrêter dès que `11 / 18` étapes sont `done`** (ne pas démarrer l'étape `12`) afin que l'humain inspecte la galerie Visuels et la Timeline dans Track Content Desktop.
2. Vérifier :
   - `active-planner show projet-495c77b5-9bb0-400f-a755-23a2c328536b` → `11 / 18` étapes `done`.
   - `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` → taille du Colis JSON `<= 6 000` octets.
3. Supprimer `$env:TEMP\tc-ep01-visuals\` et vérifier `git status --short` (**0 fichier de code source modifié**).
4. Écrire le compte-rendu concis dans `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-VISUALS-PHASE-REPORT.md` contenant :
   - Tableau des étapes `09`, `10`, `11` (clé, statut, `autoChecks` Rust passés, artefacts générés).
   - Inventaire quantitatif des visuels produits (`archives`, `diagrams`, `cards`) + confirmation zéro copyright non libre.
   - État exact de la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` (`revision`, nombre de clips visuels posés, couverture temporelle `0 s → 507,2 s`, piste voix intacte).
   - Taille exacte du Colis `next` à l'étape `12`.
