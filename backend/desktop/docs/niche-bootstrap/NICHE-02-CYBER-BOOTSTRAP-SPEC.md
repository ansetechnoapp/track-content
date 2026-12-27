# Mission Exécutable — Bootstrap Complet Niche #2 : Cyber-Enquêtes & Défense Numérique

Date : 2026-12-15  
Statut : **À exécuter par l'agent local (CLI Track Content Desktop uniquement)**  
Périmètre strict : **Données applicatives via CLI uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`).**

---

## 0. Règles d'Exécution Impératives

1. **Binaire à utiliser :** utiliser directement le binaire debug natif à jour `native/track-content-desktop/target/debug/track-content-desktop.exe` (compilé après `1731cdb4` — création projet 100 % Rust hors-ligne active, aucun `pnpm dev` requis). Ne recompiler avec `cargo` que si le binaire est absent.
2. **Protection de la Niche #1 :** **ne jamais modifier ni supprimer** la chaîne #1 (`Business & Tech — Enquêtes & Stratégies`, `ch_0f59776a24104fa592f449b650392ae9`) ni son projet EP01 ASML (`00000017`). Créer et activer une nouvelle chaîne dédiée dans le compte actif (`acc_default`).
3. **Fichiers temporaires :** écrire tous les fichiers JSON de requête dans `$env:TEMP\tc-niche02-bootstrap\` et **supprimer intégralement ce dossier** avant de terminer.
4. **Conformité stricte aux schémas :** lire les schémas JSON exacts du binaire (`agent schema ...`) avant toute écriture pour respecter les noms de champs, enums et bornes numériques exacts.
5. **Conformité monétisation YouTube & CGU Cybersécurité (règle non négociable) :**
   - **100 % défensif, analytique et journalistique** : aucun tutoriel pratique de piratage, aucun code d'exploit reproductible, aucun lien vers un outil offensif ou malveillant.
   - S'appuyer exclusivement sur des rapports publics et officiels (ANSSI, CISA, CERT, DOJ, post-mortems éditeurs, presse tech établie).
   - Aucun diaporama statique (`maxStaticSpanSec: 3.5`), aucun extrait tiers non transformé, déclaration du label contenu synthétique dès qu'un visuel IA ou une voix de synthèse est utilisé.

---

## 1. Étape 1 — Création & Activation de la Chaîne #2 + Lecture des Schémas

1. Vérifier le compte actif et les chaînes existantes :
   - `track-content-desktop workspace status`
   - `track-content-desktop workspace --help`
   - Si le compte est verrouillé, signaler clairement le blocage dans le rapport sans contourner l'authentification.
2. Vérifier si la chaîne **`Cyber-Enquêtes & Défense Numérique`** existe déjà :
   - Si oui, l'activer comme chaîne courante.
   - Sinon, lire `track-content-desktop agent schema workspace-channel-request.v1`, créer la chaîne avec :
     - `name` : `"Cyber-Enquêtes & Défense Numérique"`
     - `nicheTopic` (ou champ équivalent du schéma) : `"Cybersécurité & Enquêtes Numériques"`
     - `description` / `editorialPromise` : `"Décrypter en 10 à 13 minutes les grandes failles informatiques, les cyberattaques historiques et les mécaniques d'ingénierie sociale — et expliquer comment les systèmes et les citoyens s'en protègent."`
   - Basculer la chaîne active sur cette nouvelle chaîne et confirmer son `channelId` via `workspace status` et `niche-forge summary`.
3. Lire les schémas JSON stricts :
   - `track-content-desktop agent schema niche-forge-channels-batch.v1`
   - `track-content-desktop agent schema niche-forge-style-request.v1`
   - `track-content-desktop agent schema niche-forge-skill-request.v1`
   - `track-content-desktop agent schema channel-plan-pillar-request.v1`
   - `track-content-desktop agent schema channel-plan-item-request.v1`
   - `track-content-desktop agent schema channel-plan-launch-request.v1`
4. Lister les **Stage Worlds** valides du moteur :
   - `track-content-desktop editing-studio stage world-list`
   - Choisir un `defaultWorldId` **strictement distinct** de `noir_investigation` (déjà utilisé par Niche #1), orienté ambiance cyber / tech / sombre / grille / scanlines / néon contrôlé (ex. le preset le plus proche de cyber/tech/slate/neon réellement présent dans la sortie de `world-list`). Si un doute existe, documenter le choix exact dans le rapport.

---

## 2. Étape 2 — Import du Groupe de 6 Chaînes de Référence & Étude Croisée

1. Construire `<tmp>/channels-batch.json` conforme à `niche-forge-channels-batch.v1` avec `syncAfter: true` et ces **6 chaînes de référence** :

```text
https://www.youtube.com/@Micode
https://www.youtube.com/@BarelySociable
https://www.youtube.com/@JackRhysider
https://www.youtube.com/@Fireship
https://www.youtube.com/@Computerphile
https://www.youtube.com/@MentalOutlaw
```

2. Exécuter `track-content-desktop niche-forge channels import-batch <tmp>/channels-batch.json`.
   - Si une URL `@handle` retourne une erreur réseau ponctuelle ou un titre partiel côté YouTube, ne pas bloquer tant qu'au moins **4 chaînes sur 6** ont des vidéos synchronisées (`readyForMultiCreatorSynthesis: true`), et consigner précisément tout avertissement dans le rapport.
3. Exécuter `track-content-desktop niche-forge study-pack --max-videos-per-creator 8`.
4. Extraire pour chaque créateur synchronisé son `creatorId`, son `youtubeChannelId` et 2 à 3 `studiedVideoIds` réels, en lui associant des `adoptedStrengths` **distinctes** (synthèse anti-clone) :
   - **Micode** : calibrage francophone, narration d'enquête cyber/arnaques, preuves visuelles grand public.
   - **Barely Sociable** : mise en scène faceless 2.5D, ambiance tension documentaire, chapitrage cinématique.
   - **Darknet Diaries (`@JackRhysider`)** : arc dramatique d'incident (intrusion → propagation → détection → défense).
   - **Fireship** : densité visuelle sans temps mort, schémas techniques digestes en quelques secondes.
   - **Computerphile** : crédibilité technique, vulgarisation rigoureuse des protocoles et failles sans jargon superflu.
   - **Mental Outlaw** : angles vie privée, sécurité du quotidien et sujets à très fort RPM annonceurs IT/VPN.

---

## 3. Étape 3 — Enregistrement du Style Personnalisé Multi-Créateurs (`niche-forge style save`)

Construire `<tmp>/style.json` conforme à `niche-forge-style-request.v1` (`status: "ready"`, min. 4 créateurs réels issus du `study-pack` dans `sourceCreators`) :

- `title` : `"Documentaire Cyber-Enquêtes & Défense Numérique"`
- `hookFormula` : `targetDurationSec: 15`, ouverture directe sur l'incident concret + impact chiffré dès la 2e seconde, zéro intro générique.
- `pacingRules` : `targetCutIntervalSec: 3.0`, `maxStaticSpanSec: 3.5`, `maxSilenceMs: 350`, `chapterBeatIntervalSec: 80`.
- `visualGrammar` : `defaultWorldId` = monde cyber/tech distinct choisi à l'Étape 1 ; répartition cible : **40 % schémas réseau / flux animés & reconstitutions d'UI anonymisées**, **35 % archives/B-roll sourcés & cartes de propagation**, **25 % Plateau 2.5D (dossiers, alertes, coupures de presse annotées)**.
- `audioSignature` : `targetLufs: -14.0`, `musicDuckingDb: -17.0`, `sfxDensity: "high"`, profil vocal dédié distinct de Niche #1 dans **Voice Studio V1** (voix posée, tendue et incisive), SFX discrets (clics terminaux, alertes douces, impulsions de données).
- `narrativeArc` : 4 actes (*Incident & Impact Chiffré → Point d'Entrée & Mécanisme → Propagation & Enquête → Défense & Leçons*), `rehookCadenceSec: 65`.
- `thumbnailFormula` : `maxWords: 3`, fond sombre haut contraste + accent cyan ou rouge alerte, 1 objet focal (cadenas brisé, serveur, clé USB, écran bleu) + 1 chiffre choc.
- `avoidRules` (6 garde-fous stricts) :
  1. `"100 % défensif et analytique : jamais de tutoriel de piratage, de commande d'exploit reproductible ni de lien vers un outil malveillant."`
  2. `"S'appuyer exclusivement sur des rapports publics vérifiables (ANSSI, CISA, CERT, DOJ, post-mortems officiels) ; aucune donnée privée non publique."`
  3. `"Aucun plan visuel statique supérieur à 3,5 s ; zéro diaporama d'images fixes."`
  4. `"Aucun extrait tiers non transformé ni lecture mot à mot d'un article."`
  5. `"Ne jamais copier la structure, la voix ou l'habillage d'un seul créateur source."`
  6. `"Activer systématiquement le contrôle de déclaration contenu synthétique YouTube en cas de voix de synthèse ou de visuels générés par IA."`

Exécuter `track-content-desktop niche-forge style save <tmp>/style.json`.

---

## 4. Étape 4 — Création du Niche Skill Pack (7 Skills Actifs + Cascade R1 `extendsGlobalSkills`)

Créer exactement **7 Niche Skills actifs** (`enabled: true`), un par phase `autopilot`, via `track-content-desktop niche-forge skills upsert <tmp>/skill-N.json` (4 à 6 règles impératives courtes par skill, poids compact pour maintenir le Colis `active-planner next` strictement `<= 6 000` octets).

Utiliser uniquement des `allowedCommands` vérifiées (ex. `niche-forge study-pack`, `editing-studio text-audio check`, `editing-studio script-visuals check`, `editing-studio stage world-list`, `editing-studio stage world-apply`, `editing-studio timeline edit`, `editing-studio frame-review thumbnail-export`), des `extendsGlobalSkills` réels de `skill_catalog.rs`, et les `autoChecks` validés par `src/active_planner/verifier.rs` :

| # | `phase` | `slug` | `title` | `priority` | `extendsGlobalSkills` | `autoChecks` cibles |
| :-: | :--- | :--- | :--- | :-: | :--- | :--- |
| 1 | `ideation` | `cyber-angle-compliance` | Angle Cyber Fort RPM & Filtre Défensif | 90 | `broll_insert` | `non_empty_artifact` (`exists`, `true`) |
| 2 | `script` | `cyber-hook15-chronology` | Hook 15s & Chronologie d'Incident 4 Actes | 90 | `audio_expressive_tags`, `punch_in_zoom` | `non_empty_artifact` (`exists`, `true`), `min_word_count` (`gte`, `1350`) |
| 3 | `audio` | `cyber-voice-tension-lufs` | Voix Cyber Dédiée, Timeline & -14 LUFS | 85 | `gemini_tts_voice`, `audio_normalization_lufs`, `audio_ducking_auto` | `composition_exists` (`exists`, `true`), `min_audio_clip_count` (`gte`, `1`), `target_lufs_range` (`range`, `[-14.5, -13.5]`) |
| 4 | `visuals` | `cyber-diagrams-ui-shotlist` | Schémas Réseau, UI Anonymisées & B-Roll | 85 | `broll_insert`, `split_screen_ab` | `non_empty_artifact` (`exists`, `true`) |
| 5 | `assembly` | `cyber-stage-pacing-35` | Montage Cyber 2.5D, Coupes <= 3,5s & Zéro Overlap | 95 | `jump_cut_silence`, `punch_in_zoom`, `match_cut_transition` | `max_static_span_sec` (`lte`, `3.5`), `zero_clip_overlap` (`exists`, `true`), `has_world_applied` (`exists`, `true`), `min_clip_count` (`gte`, `15`) |
| 6 | `benchmark_audit` | `cyber-policy-pacing-audit` | Auto-Audit Rythme <= 3,5s & CGU Cyber | 80 | `audio_normalization_lufs`, `jump_cut_silence` | `max_static_span_sec` (`lte`, `3.5`), `zero_clip_overlap` (`exists`, `true`) |
| 7 | `delivery` | `cyber-thumb-3words-packaging` | Miniature <= 3 Mots & Packaging Sourcé | 80 | `punch_in_zoom` | `non_empty_artifact` (`exists`, `true`) |

*(Si le schéma réel rejette un check ou un champ, adapter strictement au validateur Rust et consigner l'ajustement dans le rapport.)*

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
| 1 | `anatomie-cyberattaques` | Anatomie de Grandes Cyberattaques | `case_study` | `35` | `95` | Reconstitution chronologique et défensive des attaques historiques ayant transformé la sécurité informatique mondiale. |
| 2 | `arnaques-ingenierie-sociale` | Arnaques & Ingénierie Sociale | `breakdown` | `30` | `90` | Décryptage des manipulations psychologiques, deepfakes et fraudes numériques modernes, avec méthodes concrètes de protection. |
| 3 | `failles-infrastructures` | Failles d'Infrastructures & Cloud | `deep_dive` | `20` | `85` | Pannes planétaires, vulnérabilités critiques de noyau, chaînes logicielles et résilience des infrastructures numériques. |
| 4 | `vie-privee-defense` | Vie Privée & Défense Numérique | `narrative` | `15` | `80` | Hygiène numérique, chiffrement, authentification forte et coulisses de la collecte de données à grande échelle. |

### 5.2 Créer les 3 premiers sujets vidéo (`channel-plan items upsert <tmp>/item-N.json`, `createdBy: "agent"`, `targetDurationSec: 690`)

1. **Épisode #1 — PILOTE (`status: "approved"`, `priority: 95`, pilier `anatomie-cyberattaques`)**
   - `title` : `"Stuxnet : L'arme numérique qui a franchi un mur sans Internet"`
   - `angle` : `"Comment un ver informatique d'une précision chirurgicale a détruit des centrifugeuses isolées du réseau mondial et ouvert l'ère de la cybersécurité industrielle moderne."`
   - `hookSeed` : `"En 2010, une usine ultra-sécurisée et totalement coupée d'Internet s'est mise à s'autodétruire — à cause d'une simple clé USB."`
   - `targetAudiencePromise` : `"Comprendre en 11 minutes le mécanisme du premier ver cyber-physique de l'histoire et pourquoi l'isolation air-gap ne suffit plus."`
   - `thumbnailConcept` : `"Clé USB illuminée cyan face à une salle industrielle sombre + texte max 3 mots : L'ARME INVISIBLE"`
   - `projectSkillSeed` :
     - `title` : `"Brief EP01 Cyber — Stuxnet & Air-Gap"`
     - `objective` : `"Produire une enquête documentaire 100 % défensive, sourcée et rythmée (<= 3,5 s/plan) sur Stuxnet, conforme aux règles YouTube."`
     - `rulesAdd` :
       - `"S'appuyer sur 5 sources publiques vérifiables (rapports Symantec W32.Stuxnet Dossier, Ralph Langner, Wired/Kim Zetter, ICS-CERT, rapports industriels)."`
       - `"Vulgariser le saut air-gap et la différence entre réseau IT et automate industriel PLC en 40 secondes max via un schéma vectoriel propre."`
       - `"Zéro code d'exploit, zéro vulnérabilité exploitable décrite étape par étape ; conclure par les 3 principes de défense industrielle actuels."`
       - `"Conserver un rythme soutenu (<= 3,5 s par plan statique) et une voix dédiée Cyber distincte de la chaîne Business & Tech."`

2. **Épisode #2 (`status: "proposed"`, `priority: 90`, pilier `arnaques-ingenierie-sociale`)**
   - `title` : `"Comment un simple appel cloné par IA a détourné 25 millions en 10 minutes"`
   - `angle` : `"Autopsie de l'arnaque au faux dirigeant par deepfake en visioconférence (affaire publique de Hong Kong 2024) et les 3 protocoles de vérification hors-bande qui la bloquent."`
   - `hookSeed` : `"Un employé participe à une visioconférence avec son directeur financier et quatre collègues — aucun d'eux n'était humain."`
   - `targetAudiencePromise` : `"Savoir repérer une fraude par clonage vocal/vidéo IA et appliquer les règles anti-fraude des grandes banques."`
   - `thumbnailConcept` : `"Écran visioconférence pixellisé qui se fissure + accent rouge + texte 2 mots : FAUX VISAGES"`
   - `projectSkillSeed` :
     - `title` : `"Brief EP02 Cyber — Fraude Deepfake 25M$"`
     - `objective` : `"Analyser l'affaire publique de fraude par visio IA sans montrer de visages réels et livrer 3 protocoles défensifs actionnables."`
     - `rulesAdd` :
       - `"S'appuyer sur les communiqués de la police de Hong Kong, Reuters, CNN et les recommandations anti-fraude bancaire."`
       - `"Utiliser exclusivement des schémas anonymisés de visioconférence et présenter 3 règles de vérification hors-bande en Acte 4."`

3. **Épisode #3 (`status: "proposed"`, `priority: 85`, pilier `failles-infrastructures`)**
   - `title` : `"La panne CrowdStrike : Comment un fichier de 40 Ko a paralysé la planète"`
   - `angle` : `"Pourquoi une mise à jour défectueuse d'un seul outil de sécurité a cloué au sol des milliers d'avions et bloqué des hôpitaux en juillet 2024, révélant la fragilité du noyau Windows."`
   - `hookSeed` : `"Il n'a fallu ni pirate ni rançongiciel : un fichier minuscule a suffi à afficher des millions d'écrans bleus en moins d'une heure."`
   - `targetAudiencePromise` : `"Comprendre en 11 minutes le rôle du mode noyau et comment l'industrie sécurise désormais les mises à jour critiques."`
   - `thumbnailConcept` : `"Carte mondiale d'écrans bleus + avion immobilisé + texte 3 mots : 40 KO FATALS"`
   - `projectSkillSeed` :
     - `title` : `"Brief EP03 Cyber — Post-Mortem CrowdStrike"`
     - `objective` : `"Vulgariser la panne mondiale de juillet 2024 à partir du Root Cause Analysis officiel CrowdStrike et des rapports aviation/cloud."`
     - `rulesAdd` :
       - `"Expliquer la différence kernel mode vs user mode avec un schéma clair à deux étages en 30 secondes maximum."`
       - `"S'appuyer exclusivement sur le rapport post-mortem officiel CrowdStrike, Microsoft et les bilans publics sectoriels."`

---

## 6. Étape 6 — Lancement Atomique Plan Projet Épisode #1 (`channel-plan launch`) & Contrôles

1. Lancer l'Épisode #1 (*Stuxnet*) via le créateur natif Rust hors-ligne :
   - `track-content-desktop channel-plan launch <item_id_stuxnet> <tmp>/launch-cyber-ep1.json`
   - Avec `projectTitle: "EP01 — Stuxnet : L'arme numérique sans Internet"`, `agentId: "niche02-bootstrap"`.
2. Vérifier immédiatement toute la chaîne Plan Chaîne → Plan Projet → Studio :
   - `track-content-desktop channel-plan board` → confirmer **4 piliers**, **3 sujets** (`1 in_production`, `2 proposed`) et le `linkedProjectId`.
   - `track-content-desktop active-planner show <projectId>` → confirmer **18 étapes** instanciées (`0 / 18` done) et `4` jalons humains ◆.
   - `track-content-desktop active-planner project-skills list <projectId>` → confirmer le skill projet `topic-seed` injecté.
   - `track-content-desktop active-planner next --project-id <projectId>` → mesurer la **taille exacte en octets** du Colis JSON (exigé : **`<= 6 000` octets**) et vérifier la cascade `EffectiveStepSkill` (Global + Chaîne + `topic-seed`).
   - `track-content-desktop editing-studio media list --project-id <projectId>` (ou syntaxe exacte vérifiée par `--help`) → confirmer la révision 1 auto-initialisée.
3. **S'arrêter ici** (ne pas encore lancer le script ni la voix sur Stuxnet : la chaîne est prête pour l'audit Cloud et le pilotage dans le Cockpit 3 modes).
4. **Nettoyage & contrôle propreté :**
   - Supprimer intégralement `$env:TEMP\tc-niche02-bootstrap\`.
   - Vérifier `git status --short` : **0 fichier source modifié** sous `native/track-content-desktop/src/` ou `resources/`.

---

## 7. Étape 7 — Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu complet et concis dans :
`native/track-content-desktop/docs/niche-bootstrap/NICHE-02-CYBER-BOOTSTRAP-REPORT.md`

Le rapport doit inclure :
1. **Chaîne créée & active :** `channelId`, `name`, `accountId`, statut `sync-dna` et confirmation que Niche #1 est intacte.
2. **Import des 6 chaînes de référence :** tableau exact (`input`, `status`, `creatorId`, `title`, nombre de vidéos suivies/pack, warnings éventuels) + `readyForMultiCreatorSynthesis`.
3. **Style personnalisé (`niche_style_profiles`) :** `profileId`, `version`, `status`, `defaultWorldId` (confirmé distinct de `noir_investigation`), créateurs source retenus, 6 repères chiffrés et 6 `avoidRules`.
4. **Niche Skill Pack (7 skills) :** tableau `slug`, `phase`, `priority`, `extendsGlobalSkills`, nombre de règles, `autoChecks`, poids JSON unitaire.
5. **Gabarit compilé (`niche_plan_templates`) :** `templateId`, `version`, nombre total d'étapes (`18`) et jalons humains (`4`).
6. **Plan Chaîne (`channel-plan board`) :** 4 piliers (`pillarId`, `slug`, `targetSharePct`) et 3 sujets (`itemId`, `title`, `status`, `priority`).
7. **Plan Projet Épisode #1 (*Stuxnet*) :** `projectId`, `planId`, `18` étapes instanciées, `topic-seed` vérifié, taille exacte en octets de `active-planner next` (`<= 6 000` octets), statut révision 1.
8. **Note Capability Lab (prochain test recommandé) :** rappel du pattern prioritaire à tester ultérieurement (*schéma d'attaque réseau animé 10–15 s* dans le Banc de Test Capacités).
9. **Contrôle propreté :** suppression du dossier temporaire et `git status --short`.
