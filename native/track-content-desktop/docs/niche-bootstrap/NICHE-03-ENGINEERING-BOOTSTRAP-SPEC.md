# Mission Exécutable — Bootstrap Complet Niche #3 : Ingénierie & Mégaprojets — Les Systèmes du Monde

Date : 2026-12-15  
Statut : **À exécuter par l'agent local (CLI Track Content Desktop uniquement)**  
Périmètre strict : **Données applicatives via CLI uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`).**

---

## 0. Règles d'Exécution Impératives

1. **Binaire à utiliser :** utiliser directement le binaire debug natif à jour `native/track-content-desktop/target/debug/track-content-desktop.exe` (compilé après `1731cdb4` — création projet 100 % Rust hors-ligne active, aucun `pnpm dev` requis). Ne recompiler avec `cargo` que si le binaire est absent.
2. **Protection des Niches #1 & #2 :** **ne jamais modifier ni supprimer** la Niche #1 (`Business & Tech — Enquêtes & Stratégies`, `ch_0f59776a24104fa592f449b650392ae9`, projet EP01 ASML) ni la Niche #2 (`Cyber-Enquêtes & Défense Numérique`, projet Stuxnet). Créer et activer une 3e chaîne indépendante dans le compte actif (`acc_default`).
3. **Fichiers temporaires :** écrire tous les fichiers JSON de requête dans `$env:TEMP\tc-niche03-bootstrap\` et **supprimer intégralement ce dossier** avant de terminer.
4. **Conformité stricte aux schémas :** lire les schémas JSON exacts du binaire (`agent schema ...`) avant toute écriture pour respecter les noms de champs, enums et bornes numériques exacts.
5. **Conformité monétisation YouTube & Rigueur Scientifique (règle non négociable) :**
   - Sources techniques primaires obligatoires (AIE/IEA, TeleGeography, Femern A/S, opérateurs de réseau, rapports d'ingénierie, NASA/NOAA/Wikimedia domaine public).
   - Vérification systématique des unités et ordres de grandeur (MW, GW, km, m³, milliards).
   - Tous les schémas techniques et coupes éclatées doivent être créés/composés en interne (jamais copiés depuis une autre chaîne YouTube).
   - Aucun plan statique supérieur à `4,0 s`, aucun sensationnalisme pseudo-scientifique, déclaration du label contenu synthétique dès qu'un visuel IA ou une voix de synthèse est utilisé.

---

## 1. Étape 1 — Création & Activation de la Chaîne #3 + Lecture des Schémas

1. Vérifier le compte actif et la liste des chaînes existantes :
   - `track-content-desktop workspace status`
   - Noter les `defaultWorldId` déjà utilisés par Niche #1 (`noir_investigation`) et Niche #2 (celui choisi dans `NICHE-02-CYBER-BOOTSTRAP-REPORT.md`).
2. Vérifier si la chaîne **`Ingénierie & Mégaprojets — Les Systèmes du Monde`** existe déjà :
   - Si oui, l'activer comme chaîne courante.
   - Sinon, créer la chaîne conforme à `workspace-channel-request.v1` avec :
     - `name` : `"Ingénierie & Mégaprojets — Les Systèmes du Monde"`
     - `nicheTopic` (ou champ équivalent du schéma) : `"Ingénierie, Énergie & Mégaprojets"`
     - `description` / `editorialPromise` : `"Expliquer en 11 à 15 minutes les défis d'ingénierie, d'énergie et de logistique derrière les infrastructures critiques et les mégaprojets qui font fonctionner le monde moderne."`
   - Basculer la chaîne active sur cette 3e chaîne et confirmer son `channelId` via `workspace status` et `niche-forge summary`.
3. Lister les **Stage Worlds** valides du moteur :
   - `track-content-desktop editing-studio stage world-list`
   - Choisir un `defaultWorldId` **strictement distinct** à la fois de `noir_investigation` (Niche #1) ET du monde choisi pour Niche #2, orienté style éditorial / blueprint / papier / grille technique propre. Documenter le choix exact dans le rapport.

---

## 2. Étape 2 — Import du Groupe de 6 Chaînes de Référence & Étude Croisée

1. Construire `<tmp>/channels-batch.json` conforme à `niche-forge-channels-batch.v1` avec `syncAfter: true` et ces **6 chaînes de référence** :

```text
https://www.youtube.com/@RealEngineering
https://www.youtube.com/@TheB1M
https://www.youtube.com/@MustardChannel
https://www.youtube.com/@RealLifeLore
https://www.youtube.com/@Lesics
https://www.youtube.com/@MonsieurBidouille
```

2. Exécuter `track-content-desktop niche-forge channels import-batch <tmp>/channels-batch.json`.
   - Ne pas bloquer sur un warning isolé tant qu'au moins **4 chaînes sur 6** ont des vidéos synchronisées (`readyForMultiCreatorSynthesis: true`), et consigner précisément tout avertissement dans le rapport.
3. Exécuter `track-content-desktop niche-forge study-pack --max-videos-per-creator 8`.
4. Extraire pour chaque créateur synchronisé son `creatorId`, son `youtubeChannelId` et 2 à 3 `studiedVideoIds` réels, avec des `adoptedStrengths` **distinctes** (synthèse anti-clone) :
   - **Real Engineering** : schémas vectoriels limpides, rigueur scientifique, ton documentaire maîtrisé.
   - **The B1M** : cadrage mégaprojets (budgets, délais, enjeux économiques), titres et miniatures à fort CTR.
   - **Mustard** : storytelling faceless cinématique sur des prouesses d'ingénierie, transitions propres.
   - **RealLifeLore** : cartes géographiques animées, comparaisons d'échelle, relances de rétention sur les infrastructures.
   - **Lesics** : pédagogie mécanique étape par étape (fonctionnement interne d'une machine complexe en 60 s).
   - **Monsieur Bidouille** : calibrage francophone, précision du vocabulaire énergétique et industriel (réseaux, barrages, nucléaire).

---

## 3. Étape 3 — Enregistrement du Style Personnalisé Multi-Créateurs (`niche-forge style save`)

Construire `<tmp>/style.json` conforme à `niche-forge-style-request.v1` (`status: "ready"`, min. 4 créateurs réels issus du `study-pack` dans `sourceCreators`) :

- `title` : `"Documentaire Ingénierie, Énergie & Mégaprojets"`
- `hookFormula` : `targetDurationSec: 20`, ouverture sur un paradoxe physique ou un ordre de grandeur vertigineux dès les 4 premières secondes, zéro intro générique.
- `pacingRules` : `targetCutIntervalSec: 3.8`, `maxStaticSpanSec: 4.0`, `maxSilenceMs: 450`, `chapterBeatIntervalSec: 95`.
- `visualGrammar` : `defaultWorldId` = monde blueprint/éditorial distinct choisi à l'Étape 1 ; répartition cible : **40 % coupes éclatées, schémas vectoriels & comparaisons d'échelle**, **35 % cartes d'infrastructures & B-roll industriel libre de droits (Wikimedia/NASA/NOAA/CC0)**, **25 % Plateau 2.5D style plan d'architecte annoté**.
- `audioSignature` : `targetLufs: -14.0`, `musicDuckingDb: -15.0`, `sfxDensity: "medium"`, troisième profil vocal distinct dans **Voice Studio V1** (voix chaleureuse, claire et pédagogique), nappes électro-ambient sobres et effets mécaniques/échelle discrets.
- `narrativeArc` : 4 actes (*Paradoxe & Ordre de Grandeur → Contrainte Physique → Solution d'Ingénierie → Coût, Limites & Avenir*), `rehookCadenceSec: 80`.
- `thumbnailFormula` : `maxWords: 4`, plan large spectaculaire d'une infrastructure + flèche/cote technique ou comparaison d'échelle immédiatement lisible.
- `avoidRules` (6 garde-fous stricts) :
  1. `"Sources techniques primaires obligatoires (AIE, opérateurs réseaux, études d'ingénierie, données constructeurs) ; vérifier chaque unité (MW, GW, km, milliards)."`
  2. `"Produire tous les schémas, coupes et cartes en interne ; ne jamais recopier de visuels explicatifs d'une autre chaîne YouTube."`
  3. `"Aucun plan visuel statique supérieur à 4,0 s ; zéro diaporama d'images fixes."`
  4. `"Aucun sensationnalisme pseudo-scientifique ni promesse futuriste non étayée."`
  5. `"Ne jamais copier la structure, la voix ou l'habillage d'un seul créateur source."`
  6. `"Activer systématiquement le contrôle de déclaration contenu synthétique YouTube en cas de voix de synthèse ou de visuels générés par IA."`

Exécuter `track-content-desktop niche-forge style save <tmp>/style.json`.

---

## 4. Étape 4 — Création du Niche Skill Pack (7 Skills Actifs + Cascade R1 `extendsGlobalSkills`)

Créer exactement **7 Niche Skills actifs** (`enabled: true`), un par phase `autopilot`, via `track-content-desktop niche-forge skills upsert <tmp>/skill-N.json` (4 à 6 règles impératives courtes par skill, poids compact pour maintenir le Colis `active-planner next` strictement `<= 6 000` octets) :

| # | `phase` | `slug` | `title` | `priority` | `extendsGlobalSkills` | `autoChecks` cibles |
| :-: | :--- | :--- | :--- | :-: | :--- | :--- |
| 1 | `ideation` | `eng-scale-sources` | Défi Technique Fort RPM & Sources Primaires | 90 | `broll_insert` | `non_empty_artifact` (`exists`, `true`) |
| 2 | `script` | `eng-paradox-hook-4acts` | Hook Paradoxe 20s & Arc Ingénierie 4 Actes | 90 | `audio_expressive_tags`, `punch_in_zoom` | `non_empty_artifact` (`exists`, `true`), `min_word_count` (`gte`, `1500`) |
| 3 | `audio` | `eng-voice-clarity-lufs` | Voix Pédagogique Dédiée, Timeline & -14 LUFS | 85 | `gemini_tts_voice`, `audio_normalization_lufs`, `audio_ducking_auto` | `composition_exists` (`exists`, `true`), `min_audio_clip_count` (`gte`, `1`), `target_lufs_range` (`range`, `[-14.5, -13.5]`) |
| 4 | `visuals` | `eng-blueprints-maps-shotlist` | Coupes Éclatées, Cartes & B-Roll Industriel | 85 | `broll_insert`, `split_screen_ab` | `non_empty_artifact` (`exists`, `true`) |
| 5 | `assembly` | `eng-stage-blueprint-pacing` | Montage Blueprint 2.5D, Coupes <= 4s & Zéro Overlap | 95 | `jump_cut_silence`, `punch_in_zoom`, `match_cut_transition` | `max_static_span_sec` (`lte`, `4.0`), `zero_clip_overlap` (`exists`, `true`), `has_world_applied` (`exists`, `true`), `min_clip_count` (`gte`, `14`) |
| 6 | `benchmark_audit` | `eng-units-and-pacing-audit` | Auto-Audit Unités, Lisibilité 720p & Rythme <= 4s | 80 | `audio_normalization_lufs`, `jump_cut_silence` | `max_static_span_sec` (`lte`, `4.0`), `zero_clip_overlap` (`exists`, `true`) |
| 7 | `delivery` | `eng-scale-thumb-packaging` | Miniature Échelle <= 4 Mots & Packaging Sourcé | 80 | `punch_in_zoom` | `non_empty_artifact` (`exists`, `true`) |

Exécuter ensuite :
1. `track-content-desktop niche-forge template compile` *(mode auto → 18 micro-étapes)*
2. `track-content-desktop niche-forge sync-dna`
3. `track-content-desktop niche-forge pack export`
4. `track-content-desktop niche-forge summary`

---

## 5. Étape 5 — Plan Éditorial de Chaîne (`channel-plan`) : 4 Piliers & 3 Sujets Fort RPM

### 5.1 Créer les 4 Piliers Éditoriaux (`channel-plan pillars upsert <tmp>/pillar-N.json`)

| # | `slug` | `title` | `defaultFormat` | `targetSharePct` | `priority` | `description` |
| :-: | :--- | :--- | :--- | :-: | :-: | :--- |
| 1 | `reseaux-invisibles` | Réseaux & Infrastructures Critiques | `deep_dive` | `35` | `95` | Câbles sous-marins, pipelines, logistique portuaire, satellites et systèmes invisibles qui soutiennent l'économie mondiale. |
| 2 | `energie-puissance` | Énergie, Nucléaire & Réseaux Électriques | `breakdown` | `30` | `90` | Physique des réseaux électriques, centrales nucléaires/SMR, hydroélectricité, stockage massif et défis énergétiques de l'IA. |
| 3 | `megaprojets-extremes` | Mégaprojets & Chantiers Impossibles | `case_study` | `20` | `85` | Tunnels immergés, ponts géants, barrages et chantiers hors normes analysés sous l'angle ingénierie, budget et délais. |
| 4 | `machines-records` | Machines & Transports de l'Extrême | `narrative` | `15` | `80` | Tunneliers, navires câbliers, turbines, aviation et engins industriels poussant les limites de la physique des matériaux. |

### 5.2 Créer les 3 premiers sujets vidéo (`channel-plan items upsert <tmp>/item-N.json`, `createdBy: "agent"`, `targetDurationSec: 780`)

1. **Épisode #1 — PILOTE (`status: "approved"`, `priority: 95`, pilier `reseaux-invisibles`)**
   - `title` : `"Les câbles sous-marins : L'artère de 1,4 million de km dont dépend tout Internet"`
   - `angle` : `"Plus de 98 % du trafic intercontinental ne passe pas par les satellites mais par des câbles optiques de la taille d'un tuyau d'arrosage posés jusqu'à 8 000 m de profondeur — comment on les fabrique, les pose, les répare en pleine mer et les sécurise."`
   - `hookSeed` : `"Si vous pensez que vos messages traversent l'océan par satellite, regardez ce qui repose à quatre kilomètres sous la surface de la mer."`
   - `targetAudiencePromise` : `"Comprendre en 13 minutes l'ingénierie extrême qui relie les continents et les points d'étranglement stratégiques d'Internet."`
   - `thumbnailConcept` : `"Coupe lumineuse d'un câble optique au fond de l'océan + bateau câblier en surface + texte 2 mots : 99% D'INTERNET"`
   - `projectSkillSeed` :
     - `title` : `"Brief EP01 Ingénierie — Câbles Sous-Marins"`
     - `objective` : `"Produire un documentaire technique rigoureux, sourcé et visuellement riche (<= 4,0 s/plan) sur l'ingénierie des câbles sous-marins."`
     - `rulesAdd` :
       - `"S'appuyer sur 5 sources primaires vérifiables (TeleGeography Submarine Cable Map, Alcatel Submarine Networks, ICPC, UIT/ITU, rapports opérateurs câbliers)."`
       - `"Construire un schéma vectoriel en coupe des couches d'un câble optique (fibres, tube cuivre, isolant polyéthylène, armure acier) et une carte des points d'étranglement mondiaux."`
       - `"Comparer avec des chiffres exacts la latence, le débit et la durée de vie câble sous-marin vs constellation satellite."`
       - `"Utiliser une voix pédagogique dédiée Ingénierie distincte des chaînes #1 et #2."`

2. **Épisode #2 (`status: "proposed"`, `priority: 90`, pilier `energie-puissance`)**
   - `title` : `"Pourquoi les data centers IA obligent à réinventer tout le réseau électrique"`
   - `angle` : `"La physique du réseau à 50/60 Hz face à la demande explosive de l'IA : pénurie de transformateurs haute tension, raccordements saturés, stockage et retour des petits réacteurs modulaires (SMR)."`
   - `hookSeed` : `"Le vrai plafond de l'intelligence artificielle n'est plus la puissance des puces — c'est le cuivre et les mégawatts."`
   - `targetAudiencePromise` : `"Comprendre en 13 minutes pourquoi l'énergie devient le goulot d'étranglement numéro un de la tech mondiale."`
   - `thumbnailConcept` : `"Data center relié à un pylône haute tension incandescent + texte 3 mots : LE MUR ÉLECTRIQUE"`
   - `projectSkillSeed` :
     - `title` : `"Brief EP02 Ingénierie — Réseau Électrique & IA"`
     - `objective` : `"Expliquer par les chiffres AIE et la physique du réseau la contrainte énergétique des data centers IA."`
     - `rulesAdd` :
       - `"Appuyer tous les ordres de grandeur (TWh, GW, délais de transformateurs) sur les rapports AIE (IEA), RTE/ENTSO-E et opérateurs réseaux."`
       - `"Vulgariser le transport haute tension et l'équilibrage fréquence 50 Hz avec un schéma vectoriel simple."`

3. **Épisode #3 (`status: "proposed"`, `priority: 85`, pilier `megaprojets-extremes`)**
   - `title` : `"Le tunnel de Fehmarn : Comment on coule une autoroute de 18 km sous la mer"`
   - `angle` : `"Au lieu de creuser sous la mer Baltique, les ingénieurs fabriquent 89 caissons géants en béton sur terre puis les immergent au millimètre près pour relier l'Allemagne au Danemark."`
   - `hookSeed` : `"Plutôt que d'envoyer un tunnelier sous la mer, les ingénieurs ont décidé de construire le tunnel à l'air libre… puis de le couler."`
   - `targetAudiencePromise` : `"Suivre étape par étape l'un des plus grands chantiers d'infrastructure d'Europe et sa physique d'étanchéité hydrostatique."`
   - `thumbnailConcept` : `"Caisson géant immergé par barges avec cotes techniques + texte 3 mots : 18 KM COULÉS"`
   - `projectSkillSeed` :
     - `title` : `"Brief EP03 Ingénierie — Tunnel Immergé de Fehmarn"`
     - `objective` : `"Décomposer les 4 phases d'immersion des caissons de Fehmarnbelt avec schémas de coupe et chiffres officiels Femern A/S."`
     - `rulesAdd` :
       - `"Détailler en schéma animé : dragage de tranchée → flottaison du caisson de 73 000 t → ballastage contrôlé → joint étanche par pression hydrostatique."`
       - `"Vérifier chaque dimension, tonnage et budget sur les données officielles Femern A/S et Sund & Bælt."`

---

## 6. Étape 6 — Lancement Atomique Plan Projet Épisode #1 (`channel-plan launch`) & Contrôle Portefeuille 3 Chaînes

1. Lancer l'Épisode #1 (*Câbles sous-marins*) via le créateur natif Rust hors-ligne :
   - `track-content-desktop channel-plan launch <item_id_cables> <tmp>/launch-eng-ep1.json`
   - Avec `projectTitle: "EP01 — Les câbles sous-marins : L'artère d'Internet"`, `agentId: "niche03-bootstrap"`.
2. Vérifier immédiatement toute la chaîne Plan Chaîne → Plan Projet → Studio :
   - `track-content-desktop channel-plan board` → confirmer **4 piliers**, **3 sujets** (`1 in_production`, `2 proposed`) et le `linkedProjectId`.
   - `track-content-desktop active-planner show <projectId>` → confirmer **18 étapes** instanciées (`0 / 18` done) et `4` jalons humains ◆.
   - `track-content-desktop active-planner project-skills list <projectId>` → confirmer le skill projet `topic-seed` injecté.
   - `track-content-desktop active-planner next --project-id <projectId>` → mesurer la **taille exacte en octets** du Colis JSON (exigé : **`<= 6 000` octets**) et vérifier la cascade `EffectiveStepSkill` (Global + Chaîne + `topic-seed`).
   - `track-content-desktop editing-studio media list --project-id <projectId>` → confirmer la révision 1 auto-initialisée.
3. **Contrôle final du portefeuille complet (3 niches étanches) :**
   - Vérifier la liste des chaînes du compte via `workspace status` / `workspace channels list` (selon `--help`) pour confirmer la coexistence propre des **3 chaînes** :
     1. `Business & Tech — Enquêtes & Stratégies` (Niche #1, intacte, EP01 ASML prêt pour validation humaine 16→18)
     2. `Cyber-Enquêtes & Défense Numérique` (Niche #2, EP01 Stuxnet initialisé)
     3. `Ingénierie & Mégaprojets — Les Systèmes du Monde` (Niche #3, EP01 Câbles sous-marins initialisé)
   - Rebasculer la chaîne active sur **Niche #1 (`ch_0f59776a24104fa592f449b650392ae9`)** en toute fin de mission afin que l'utilisateur retrouve directement **EP01 ASML** ouvert lorsqu'il lancera l'application pour ses 3 validations humaines, tout en pouvant basculer sur Niche #2 et Niche #3 en 1 clic depuis la capsule Titlebar.
4. **Nettoyage & contrôle propreté :**
   - Supprimer intégralement `$env:TEMP\tc-niche03-bootstrap\`.
   - Vérifier `git status --short` : **0 fichier source modifié** sous `native/track-content-desktop/src/` ou `resources/`.

---

## 7. Étape 7 — Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu complet et concis dans :
`native/track-content-desktop/docs/niche-bootstrap/NICHE-03-ENGINEERING-BOOTSTRAP-REPORT.md`

Le rapport doit inclure :
1. **Chaîne créée & contrôle 3 chaînes :** `channelId`, `name`, `accountId`, statut `sync-dna`, tableau comparatif final des 3 chaînes (ID, World distinct, nombre de créateurs, nombre de skills, sujets Plan Chaîne, projet pilote) et confirmation du retour de la chaîne active sur Niche #1.
2. **Import des 6 chaînes de référence :** tableau exact (`input`, `status`, `creatorId`, `title`, nombre de vidéos suivies/pack, warnings éventuels) + `readyForMultiCreatorSynthesis`.
3. **Style personnalisé (`niche_style_profiles`) :** `profileId`, `version`, `status`, `defaultWorldId` (confirmé distinct de Niche #1 et Niche #2), créateurs source retenus, 6 repères chiffrés et 6 `avoidRules`.
4. **Niche Skill Pack (7 skills) :** tableau `slug`, `phase`, `priority`, `extendsGlobalSkills`, nombre de règles, `autoChecks`, poids JSON unitaire.
5. **Gabarit compilé (`niche_plan_templates`) :** `templateId`, `version`, nombre total d'étapes (`18`) et jalons humains (`4`).
6. **Plan Chaîne (`channel-plan board`) :** 4 piliers (`pillarId`, `slug`, `targetSharePct`) et 3 sujets (`itemId`, `title`, `status`, `priority`).
7. **Plan Projet Épisode #1 (*Câbles sous-marins*) :** `projectId`, `planId`, `18` étapes instanciées, `topic-seed` vérifié, taille exacte en octets de `active-planner next` (`<= 6 000` octets), statut révision 1.
8. **Note Capability Lab (prochain test recommandé) :** rappel du pattern prioritaire à tester ultérieurement (*coupe éclatée / comparaison d'échelle 10–15 s* dans le Banc de Test Capacités).
9. **Contrôle propreté :** suppression du dossier temporaire et `git status --short`.
