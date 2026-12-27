# EP01-ASML-REAL-VISUALS-RETOUCH-SPEC — Remplacement des 87 Cartes Debug par de Vrais Visuels Documentaires & Suppression du Double Texte

Date : 2026-12-15  
Chaîne active : **Business & Tech — Enquêtes & Stratégies** (`ch_0f59776a24104fa592f449b650392ae9`, compte `acc_default`)  
Projet actif : **EP01 — ASML : Le monopole invisible de l'IA** (`projet-495c77b5-9bb0-400f-a755-23a2c328536b`, dossier `project/00000017/`)  
Composition Studio active : **`1d522a55-9f88-4975-a2a2-df9bc4761917`** (16:9, 30 fps, `507,213 s`, `174` segments visuels sur `visuals-asml-master`, `voiceover-asml-master` `-14,22 LUFS`, `music-asml-ambient` `-32 LUFS`, monde `noir_investigation`)  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-REAL-VISUALS-RETOUCH-REPORT.md`

---

## 0. Diagnostic de la Revue Humaine (Pourquoi la Retouche est Bloquante)

Lors de l'inspection live de l'Étape 16 (`human_segment_review`) dans Track Content Desktop, 3 défauts majeurs ont été relevés sur le montage actuel d'EP01 ASML :

1. **Cartes storyboard/debug à la place de vrais visuels :** les 87 PNG actuels (`visuals/archives/s001.png`, `visuals/diagrams/s002.png`, `visuals/cards/s004.png`, …) sont des fonds noirs avec en-têtes techniques incrustés (`EP01 ASML · ACTE 1 · ARCHIVE_ROLL`), métadonnées de bas de cadre (`Timecode: 0.00s -> 6.00s | Camera: punch_in_zoom`) et la phrase brute du script au centre.
2. **Double texte superposé illisible :** la piste `Script` de la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` est restée visible (`visible: true`) et superpose en blanc la phrase du script par-dessus le texte déjà incrusté dans les images.
3. **Miniatures à rehausser au niveau YouTube CTR :** les 3 variantes `visuals/thumbnails/thumb-A/B/C.png` doivent s'appuyer sur de vrais fonds visuels photo/schéma haute résolution plutôt que des aplats synthétiques minimalistes.

---

## 1. Règles Impératives (Zéro Code Source, Zéro Placeholder Texte, 100 % Droits Libres)

1. **Zéro modification de code source, zéro recompilation Cargo :** utiliser uniquement `native/track-content-desktop/target/debug/track-content-desktop.exe` (commit `e308ece1`, déjà compilé), Python/Node/Chromium/Playwright/ffmpeg locaux et l'API publique libre Wikimedia Commons.
2. **Protection du rythme et de l'audio validés :**
   - Conserver strictement intacts la voix master `voiceover-asml-master` (`507,213 s`, `-14,22 LUFS`), la nappe `music-asml-ambient` (`-32 LUFS`, `gain: 0.35`), le monde `noir_investigation`, et les **174 segments visuels** (`max_static_span_sec <= 3,031 s`, `zero_clip_overlap: true`).
   - Remplacer les **87 fichiers PNG existants en place** (mêmes chemins exacts `visuals/archives/sXXX.png`, `visuals/diagrams/sXXX.png`, `visuals/cards/sXXX.png`, tous en `1920×1080` RGB PNG) puis rafraîchir/ré-enregistrer les métadonnées média si nécessaire afin que la Timeline et l'Aperçu chargent instantanément les nouveaux visuels sans casser aucun ID de clip.
3. **Interdiction absolue de tout texte debug / script dans les images :**
   - **INTERDIT** dans les 87 visuels : `EP01`, `ASML · ACTE`, `ACTE 1/2/3/4`, `ARCHIVE_ROLL`, `MOTION_VECTOR`, `STAGE_25D`, `Timecode:`, `Camera:`, `punch_in_zoom`, `callout_highlight`, ou toute phrase entière recopiée du script voix off.
   - **Les 36 plans `visuals/archives/sXXX.png` doivent contenir `0` mot de texte** (100 % photographie documentaire réelle, étalonnée sobrement en 16:9).
4. **Dossier temporaire propre :** écrire tous les fichiers temporaires (scripts de rendu HTML/SVG, JSON CLI, cache téléchargement) dans `$env:TEMP\tc-ep01-retouch\` et **supprimer intégralement ce dossier** avant de terminer.
5. **Respect des portes humaines :** ne jamais auto-approuver ni résoudre de force l'étape 16 (`human_segment_review`) ni l'étape 17/18 ; laisser la carte de revue prête pour l'utilisateur une fois la retouche terminée.

---

## 2. Étape 1 — Sourcer & Étalonner de Vraies Photos Documentaires Libres (`visuals/archives/`, 36 plans)

Pour tous les plans `medium == "archive_broll"` de `project/00000017/docs/ep01-asml-shot-list.json` (`36` fichiers `visuals/archives/sXXX.png`) :

1. **Collecter un corpus d'au moins `20 à 36` photographies réelles haute définition (`>= 1280 px` de large)** sous licence libre vérifiée (**Wikimedia Commons API** `https://commons.wikimedia.org/w/api.php` — licences `CC0`, `Public Domain`, `PD-*`, `CC-BY`, `CC-BY-SA`, ou photos libres Pixabay/Pexels sans watermark) couvrant fidèlement les 4 actes :
   - **Acte 1 (Veldhoven, monopole & industrie) :** siège/campus ASML Veldhoven ou architecture high-tech Pays-Bas, salles blanches semi-conducteurs (`cleanroom semiconductor`), wafers de silicium (`silicon wafer`), puces/processeurs IA, data centers / racks serveurs, usines de gravure.
   - **Acte 2 (Physique EUV & précision) :** lasers de laboratoire, optiques/miroirs de précision, chambres à vide, microprocesseurs au microscope, ingénieurs en combinaison de salle blanche (`bunny suit`).
   - **Acte 3 (Chaîne mondiale & géopolitique) :** cargos porte-conteneurs / fret aérien (`cargo plane`, `container ship`), Taïwan / industrie semi-conducteurs, Allemagne / optique industrielle, Washington / institutions commerciales, cartes satellites nocturnes Europe–Asie.
   - **Acte 4 (High-NA EUV & futur IA) :** supercalculateurs, fermes de GPU IA, laboratoires de recherche avancée, wafers nouvelle génération.
2. **Traitement cinématique uniforme (`1920×1080`, 16:9, ZERO TEXTE) :**
   - Recadrage `cover` centré en `1920×1080` (sans déformation ni bandes noires, ni filigrane).
   - Léger étalonnage documentaire cohérent avec `noir_investigation` (contraste cinéma maîtrisé, légère désaturation froide, vignettage subtil sur les bords).
   - Si une photo source est réutilisée sur 2 plans non consécutifs d'actes différents, appliquer un cadrage distinct (plan large vs plan rapproché / décalage focal) afin qu'aucun plan consécutif ne soit identique.
   - **Interdiction absolue** d'y ajouter le moindre texte, bandeau, titre ou bordure debug.
3. **Traçabilité juridique complète :** mettre à jour `project/00000017/docs/ep01-asml-visual-credits.md` avec, pour chaque photo téléchargée, le fichier cible, le titre Wikimedia/source, l'auteur, la licence exacte (`CC0` / `CC-BY-4.0` / `CC-BY-SA` / `Public Domain`) et l'URL directe.

---

## 3. Étape 2 — Générer de Vrais Schémas Vectoriels & Infographies Éditoriales (`visuals/diagrams/`, ~29 plans)

Pour tous les plans `medium == "motion_vector"` de `ep01-asml-shot-list.json` (`visuals/diagrams/sXXX.png`) :

1. **Moteur de rendu éditorial haute qualité :** rendre des pages **HTML/SVG/CSS `1920×1080`** via **headless Chromium / Microsoft Edge** (ex. `msedge --headless --screenshot` ou Playwright/Puppeteer déjà présents sur la machine, ou Cairo/Resvg/Pillow haute résolution si aucun navigateur headless n'est disponible — consigner le moteur utilisé dans le rapport).
2. **Direction artistique Vox / ColdFusion / PolyMatter (zéro texte de script) :**
   - Fond ardoise sombre texturé (`#0b111b` → `#121c2c`) avec micro-grille technique discrète, typographie sans-serif propre (Inter / Segoe UI / Arial) et accents **cyan EUV (`#38bdf8`)**, **or monopole (`#f59e0b`)** et **corail géopolitique (`#fb7185`)**.
   - **Règle d'or :** chaque planche illustre **un vrai diagramme, une vraie carte, une vraie courbe ou une vraie architecture visuelle** — avec des **étiquettes ultra-courtes (2 à 5 mots max)**, jamais une phrase complète du script.
3. **Séquences visuelles obligatoires par Acte :**
   - **Acte 1 :** carte Pays-Bas / Veldhoven reliée aux hubs mondiaux (Taïwan, Corée, USA), jauge de monopole **100 % EUV (ASML)**, fiche gabarit machine (**380 M$ · 150 t · 100 000 pièces · 3 Boeing 747**).
   - **Acte 2 — Chaîne physique EUV 13,5 nm (séquence progressive en 5 schémas distincts) :**
     1. Générateur de gouttelettes d'étain (**50 000 / s · 30 µm**),
     2. Double tir laser CO₂ TRUMPF (pré-impulsion + impulsion principale),
     3. Plasma extrême (**220 000 °C → 13,5 nm**),
     4. Miroirs ZEISS multicouches sous vide (réflexion Bragg, planéité atomique),
     5. Projection photolithographique sur wafer silicium (gravure 3 nm / 2 nm).
   - **Acte 3 :** réseau des 4 maillons critiques (**ZEISS** Allemagne · **TRUMPF** Allemagne · **Cymer** USA · **ASML** Pays-Bas → **TSMC / Samsung / Intel**), courbe de croissance revenus & capitalisation ASML, schéma des restrictions d'exportation EUV / DUV.
   - **Acte 4 :** comparaison visuelle **EUV `0.33 NA` vs High-NA EUV `0.55 NA`** (résolution, taille, coût), dépendance mondiale de l'IA générative.

---

## 4. Étape 3 — Générer de Vraies Fiches Presse & Cartes Chiffres 2.5D (`visuals/cards/`, ~22 plans)

Pour tous les plans `medium == "stage_25d"` de `ep01-asml-shot-list.json` (`visuals/cards/sXXX.png`) :

1. Rendre en `1920×1080` (même moteur HTML/CSS/SVG haute qualité) de vraies **planches éditoriales 2.5D style dossier d'enquête** :
   - Coupures de presse stylisées légèrement inclinées (`rotate(-1.5deg)`), ombre portée réaliste, marqueur surligneur jaune/cyan sur **1 chiffre ou 1 date clé**, source discrète en pied de carte (ex. *ASML Annual Report*, *BIS US Dept. of Commerce*, *TSMC Technology Symposium*).
   - **Exemples de cartes clés :** `1984 · PHILIPS × ASM`, `2012 · 5 MILLIARDS $ (INTEL · TSMC · SAMSUNG)`, `380 MILLIONS $`, `50 000 GOUTTELETTES / SEC`, `13,5 NANOMÈTRES`, `100 % MONOPOLE EUV`, `HIGH-NA · 0.55 NA`.
   - **Maximum 12 mots par carte** (jamais un paragraphe de script, jamais d'en-tête technique ni de timecode).

---

## 5. Étape 4 — Masquer la Piste `Script`, Nettoyer les Médias & Rehausser les 3 Miniatures

1. **Éliminer le double texte sur la composition `1d522a55-9f88-4975-a2a2-df9bc4761917` :**
   - Inspecter les pistes exactes via `editing-studio timeline show projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917`.
   - Identifier l'ID exact de la piste **`Script`** (celle contenant les segments de texte verts qui se superposaient au lecteur) et la passer à **`visible: false`** via `editing-studio timeline edit` (`set_track_state`, vérifier la syntaxe exacte via `agent schema`).
   - Confirmer que `visuals-asml-master` reste `visible: true`, `voiceover-asml-master` et `music-asml-ambient` restent `muted: false`, et que la piste `Script` est désormais `visible: false`.
2. **Contrôler les 174 clips visuels & rafraîchir le catalogue média :**
   - Vérifier que `editing-studio text-audio check` renvoie toujours `structurally_valid: true`, `max_static_span_sec <= 4.0` (`~3,031 s`), `zero_clip_overlap: true`, `has_world_applied: "noir_investigation"`.
   - Si le catalogue média stocke des empreintes `sha256` / métadonnées pour les 87 PNG remplacés, rafraîchir/mettre à jour les entrées média propres (et nettoyer si un doublon de `ep01-asml-voice-master.wav` non référencé encombre le hub média, sans toucher au clip posé sur `voiceover-asml-master`).
3. **Rehausser les 3 variantes de miniatures `1280×720` (`project/00000017/visuals/thumbnails/`) :**
   - Recomposer `thumb-A-monopole.png`, `thumb-B-380m.png` et `thumb-C-ia-stop.png` en utilisant les **vraies photos haute résolution** sourcées à l'Étape 1 (wafer / salle blanche / machine industrielle) + traitement contraste fort + **2 à 3 mots géants ultra-lisibles** (`LE SEUL MONOPOLE`, `380 MILLIONS $`, `L'IA S'ARRÊTE`) avec zone libre en bas à droite pour le badge durée YouTube.

---

## 6. Étape 5 — Contrôle Automatique Anti-Debug, Apprentissage Skill Permanent & Mise à Jour Revue Humaine

1. **Audit programmatique obligatoire des 87 visuels + 3 miniatures :**
   - Vérifier sur les 87 PNG (`s001.png`..`s087.png`) + 3 miniatures :
     - Dimensions exactes `1920×1080` (et `1280×720` pour les 3 miniatures), taille fichier `> 20 Ko` pour les photos `archives/` (preuve qu'il ne s'agit pas de fonds noirs quasi vides).
     - Vérifier dans le script de génération et dans `ep01-asml-visual-credits.md` qu'**aucune chaîne interdite** (`Timecode:`, `ARCHIVE_ROLL`, `STAGE_25D`, `punch_in_zoom`, `EP01 ASML · ACTE`) n'a été rendue dans aucun visuel.
     - Exporter **4 frames de preuve** dans `project/00000017/docs/retouch-preview/` (`frame-01-hook.png`, `frame-02-euv.png`, `frame-03-geopolitics.png`, `frame-04-highna.png`) ou vérifier les 4 planches clés correspondantes.
2. **Ancrer la règle définitivement (Projet + Niche #1) :**
   - Vérifier `active-planner project-skills list projet-495c77b5-9bb0-400f-a755-23a2c328536b` ; créer ou mettre à jour le Skill Projet `no-debug-visual-cards` (scope `phase: visuals` ou `project`) interdisant les cartes texte/debug et imposant `Script.visible = false` avant revue/export, puis le **promouvoir vers la Chaîne #1** (`active-planner project-skills promote`) dans `docu-archives-shotlist` pour que les prochains épisodes n'aient plus jamais ce défaut.
3. **Mettre à jour la revue humaine sans l'auto-valider :**
   - Mettre à jour `project/00000017/docs/ep01-asml-review-segments.md` pour refléter les nouveaux visuels propres (`0` texte debug, piste `Script` masquée, 3 miniatures photo/contraste mises à jour).
   - Vérifier que le plan reste proprement à `15 / 18` étapes `done` avec `16 · human_segment_review` en `waiting_human` (et la carte de décision ouverte pour l'utilisateur dans le Copilote — **ne jamais la résoudre**).
   - Vérifier que `active-planner next --project-id projet-495c77b5-9bb0-400f-a755-23a2c328536b` reste strictement `<= 6 000` octets.
4. **Nettoyage & Rapport :**
   - Supprimer intégralement `$env:TEMP\tc-ep01-retouch\` (`Test-Path == False`).
   - Vérifier `git status --short` : **0 fichier de code source modifié** sous `native/track-content-desktop/src/` ou `resources/`.
   - Écrire `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-REAL-VISUALS-RETOUCH-REPORT.md` contenant :
     - Nombre exact de vraies photos libres téléchargées (avec sources/licences), nombre de schémas vectoriels rendus (moteur utilisé), nombre de cartes presse 2.5D rendues, et tailles min/médiane/max des 87 PNG + 3 miniatures.
     - Preuve que la piste `Script` est `visible: false` sur `1d522a55-9f88-4975-a2a2-df9bc4761917`, `174` segments visuels intacts (`<= 3,031 s`), `voiceover-asml-master` et `music-asml-ambient` intacts, `noir_investigation` actif.
     - Preuve de la promotion du Skill anti-placeholder vers Niche #1 et taille exacte du Colis `active-planner next`.
