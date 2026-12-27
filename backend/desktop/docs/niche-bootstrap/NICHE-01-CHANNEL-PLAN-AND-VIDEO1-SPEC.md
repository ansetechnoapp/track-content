# Mission Exécutable — Niche #1 : Mise à niveau Skills R1, Plan Éditorial de Chaîne (R2) & Lancement Vidéo #1 (ASML)

Date : 2026-12-13  
Statut : **À exécuter par l'agent local (CLI Track Content Desktop uniquement)**  
Prérequis validés :
- Bootstrap Niche #1 terminé (`NICHE-01-BUSINESS-TECH-REPORT.md` : chaîne `ch_0f59776a24104fa592f449b650392ae9`, 6 créateurs, 90 vidéos, 18 outliers, style v2 `ready`, 7 skills, gabarit 18 étapes).
- Lots R1–R4 validés (Architecture Unifiée Plans Vivants & Skills en Cascade active dans le binaire debug compilé).

Périmètre strict : **Données applicatives via CLI uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`).**

---

## 0. Règles d'exécution impératives

1. **Binaire à utiliser :** utiliser impérativement le binaire debug à jour `native/track-content-desktop/target/debug/track-content-desktop.exe` (compilé après R4 — ne pas utiliser un ancien binaire release sans `channel-plan`). Ne recompiler avec `cargo` que si le binaire debug est absent.
2. **Fichiers temporaires :** écrire tous les JSON de requête dans `$env:TEMP\tc-niche01-plan-v1\` et **supprimer intégralement ce dossier** avant la fin de la mission.
3. **Schémas stricts :** relire les schémas exacts du binaire (`agent schema ...`) en cas de doute sur un nom de champ ou la syntaxe exacte d'une sous-commande (`channel-plan --help` / `src/agent_cli/channel_plan.rs`).

---

## 1. Étape 1 — Vérification du contexte & Mise à niveau R1 des 7 Niche Skills (`extendsGlobalSkills`)

1. Vérifier que la chaîne active est bien `Business & Tech — Enquêtes & Stratégies` (`ch_0f59776a24104fa592f449b650392ae9`) via `workspace status` et `niche-forge summary`.
2. Lister les **Skills Outils Globaux** réels du Studio (lecture seule de `native/track-content-desktop/src/editing_studio/skill_catalog.rs` ou via `agent search --query "skill"`).
3. Relire `niche-forge skills list` et le schéma `niche-forge-skill-request.v1`.
4. Mettre à jour les **7 Niche Skills existants** (`docu-angle-sources`, `docu-hook-narrative-arc`, `docu-voice-lufs-mix`, `docu-archives-shotlist`, `docu-stage-25d-pacing`, `docu-monetization-audit`, `docu-thumbnail-packaging`) via `niche-forge skills upsert` en conservant leurs règles, `allowedCommands` et `autoChecks` validés, et en ajoutant **`extendsGlobalSkills`** (1 à 3 vrais IDs issus de `skill_catalog.rs` correspondant à chaque phase : script/hook, audio/LUFS, visuels/archives, montage/timeline/stage 2.5D, miniature/frame review).
5. Vérifier que l'auto-sync R1 maintient `ChannelDna` aligné, puis exécuter `niche-forge template compile` pour mettre à jour le gabarit (toujours 18 étapes).

*(Optionnel rapide : tenter une resynchronisation ciblée du créateur `cr_4d9409825a0c43e69640bea9fab0a168` (`How Money Works`) via `creators sync --creator-id cr_4d9409825a0c43e69640bea9fab0a168` ; ne pas bloquer si YouTube laisse le titre inchangé.)*

---

## 2. Étape 2 — Construction du Plan Éditorial de Chaîne (`channel-plan`)

### 2.1 Créer les 4 Piliers Éditoriaux (`channel-plan pillars upsert <tmp>/pillar-N.json`)
Schéma : `channel-plan-pillar-request.v1` (avec `channelId: "ch_0f59776a24104fa592f449b650392ae9"`).

| # | `slug` | `title` | `defaultFormat` | `targetSharePct` | `priority` | `description` |
| :-: | :--- | :--- | :--- | :-: | :-: | :--- |
| 1 | `monopoles-invisibles` | Monopoles Invisibles | `deep_dive` | `35` | `95` | Entreprises méconnues qui contrôlent un goulot d'étranglement mondial (puces, paiements, logistique, infrastructures). |
| 2 | `chutes-empires` | Chutes d'Empires | `case_study` | `25` | `85` | Autopsies chiffrées d'erreurs stratégiques ayant coûté des milliards à des géants jugés intouchables. |
| 3 | `guerres-economiques` | Guerres Économiques & IA | `breakdown` | `25` | `85` | Rivalités industrielles, géopolitique de l'IA, semi-conducteurs, énergie et souveraineté technologique. |
| 4 | `business-models-caches` | Business Models Cachés | `narrative` | `15` | `75` | Mécanismes économiques invisibles du quotidien (abonnements, marges cachées, verrouillage écosystème). |

Récupérer les `pillarId` retournés pour l'étape 2.2.

### 2.2 Créer les 3 premiers sujets vidéo à fort RPM (`channel-plan items upsert <tmp>/item-N.json`)
Schéma : `channel-plan-item-request.v1` (`createdBy: "agent"`, `targetDurationSec: 720`).

1. **Épisode #1 — PILOTE (`status: "approved"`, `priority: 95`, pilier `monopoles-invisibles`)**
   - `title` : `"ASML : L'entreprise inconnue sans laquelle l'IA s'arrête demain"`
   - `angle` : `"Comment une société néerlandaise discrète a bâti le seul monopole absolu sur la lithographie EUV, rendant Nvidia, Apple et TSMC dépendants d'une machine à 380 millions de dollars."`
   - `hookSeed` : `"Sans une usine discrète aux Pays-Bas que presque personne ne connaît, chaque centre de données IA de la planète cesse de progresser demain."`
   - `targetAudiencePromise` : `"Comprendre en 12 minutes le goulot d'étranglement technologique et géopolitique le plus stratégique du XXIe siècle."`
   - `thumbnailConcept` : `"Machine EUV sombre éclairée en contre-jour + puce IA dorée + texte max 3 mots : LE SEUL MONOPOLE"`
   - `projectSkillSeed` :
     - `title` : `"Brief Épisode #1 — ASML & Monopole EUV"`
     - `objective` : `"Produire une enquête documentaire 100 % originale, sourcée et visuellement dynamique sur ASML, conforme aux critères de monétisation YouTube."`
     - `rulesAdd` :
       - `"Appuyer chaque affirmation chiffrée sur 4 à 6 sources primaires vérifiables (rapport annuel ASML, TSMC, Reuters, Financial Times, données semi-conducteurs)."`
       - `"Vulgariser la lithographie EUV en 45 secondes maximum à l'aide d'un schéma vectoriel simple, sans jargon superflu."`
       - `"Rythmer le récit en 4 actes avec cartes géopolitiques (Pays-Bas, Taïwan, USA, Chine), coupures de presse 2.5D et chiffres clés toutes les 3,5 s max."`
       - `"Aucune séquence photoréaliste IA trompeuse ; si des visuels générés sont utilisés, activer le contrôle de déclaration contenu synthétique avant livraison."`

2. **Épisode #2 (`status: "proposed"`, `priority: 85`, pilier `business-models-caches`)**
   - `title` : `"Comment l'abonnement a remplacé la propriété (et pourquoi vous payez 3× plus)"`
   - `angle` : `"De la suite Adobe aux voitures connectées : comment les géants de la tech ont transformé l'achat unique en rente perpétuelle grâce à la psychologie des prix."`
   - `hookSeed` : `"En dix ans, vous avez cessé de posséder vos logiciels, votre musique et bientôt les options de votre voiture — et ce n'est pas un hasard."`
   - `targetAudiencePromise` : `"Décrypter la mécanique financière des modèles SaaS et calculer leur coût réel sur 5 ans."`
   - `thumbnailConcept` : `"Carte bancaire qui fuit des billets + cadenas sur icônes du quotidien + texte 3 mots : RIEN À VOUS"`
   - `projectSkillSeed` :
     - `title` : `"Brief Épisode #2 — Économie de l'Abonnement"`
     - `objective` : `"Démontrer par des comparaisons chiffrées avant/après le basculement vers l'abonnement récurrent."`
     - `rulesAdd` :
       - `"Comparer le coût cumulé sur 5 ans entre achat unique historique et abonnement actuel sur 3 cas concrets sourcés (Adobe, logiciels, automobile)."`
       - `"Utiliser des graphiques comparatifs animés lisibles et des coupures de rapports financiers trimestriels."`

3. **Épisode #3 (`status: "proposed"`, `priority: 80`, pilier `chutes-empires`)**
   - `title` : `"Comment Intel a perdu 200 milliards en ratant la révolution IA"`
   - `angle` : `"Comment le roi absolu du microprocesseur a enchaîné trois décisions industrielles et financières fatales pendant que TSMC et Nvidia prenaient le contrôle du marché."`
   - `hookSeed` : `"Pendant trente ans, Intel dictait le rythme de toute l'industrie informatique. Puis trois décisions en coulisses ont effacé deux cents milliards de dollars."`
   - `targetAudiencePromise` : `"Comprendre comment un leader mondial perd son avance technologique malgré des milliards de bénéfices."`
   - `thumbnailConcept` : `"Logo/puce fissurée face à courbe boursière en chute + texte 3 mots : L'ERREUR FATALE"`
   - `projectSkillSeed` :
     - `title` : `"Brief Épisode #3 — Chute Stratégique d'Intel"`
     - `objective` : `"Retracer chronologiquement la perte de leadership industriel d'Intel face à TSMC et Nvidia."`
     - `rulesAdd` :
       - `"Structurer le récit autour de 3 points de bascule datés (mobile, retard gravure 10nm/7nm, refus d'investissement GPU/IA) appuyés par les cours et parts de marché."`
       - `"Mettre en regard les chiffres Intel vs TSMC vs Nvidia dans des schémas comparatifs clairs."`

---

## 3. Étape 3 — Lancement Atomique de l'Épisode #1 (`channel-plan launch`) & Test Colis Petit Agent

1. Vérifier la syntaxe exacte de `channel-plan launch` dans `native/track-content-desktop/src/agent_cli/channel_plan.rs` (et `channel-plan-launch-request.v1.schema.json`).
2. Lancer l'Épisode #1 (`ASML`) via `channel-plan launch <item_id_asml> <tmp>/launch-ep1.json` (avec `projectTitle: "EP01 — ASML : Le monopole invisible de l'IA"`, `agentId: "architect-bootstrap"`).
3. Vérifier immédiatement la chaîne complète :
   - `channel-plan board` → confirmer 4 piliers, 3 sujets (`1 in_production`, `2 proposed`), et le `linkedProjectId` de l'Épisode #1.
   - `active-planner show <project_id>` → confirmer les 18 étapes instanciées et contextualisées.
   - `active-planner project-skills list <project_id>` → confirmer le skill `topic-seed` injecté.
   - `active-planner next --project-id <project_id>` → mesurer la taille exacte en octets du Colis de Mission JSON (exigé : **`<= 6 000` octets**) et vérifier la présence de la cascade `EffectiveStepSkill` (Global + Chaîne + `topic-seed`).
4. **S'arrêter là** (ne pas encore exécuter le script ni le montage : on attend le feu vert humain sur l'angle de la Vidéo #1).
5. Supprimer `$env:TEMP\tc-niche01-plan-v1\` et vérifier `git status --short` (zéro fichier source modifié par cette mission).

---

## 4. Étape 4 — Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu concis dans :
`native/track-content-desktop/docs/niche-bootstrap/NICHE-01-CHANNEL-PLAN-AND-VIDEO1-REPORT.md`

Le rapport doit contenir :
1. **Mise à niveau R1 des 7 Niche Skills :** tableau `slug` → `extendsGlobalSkills` renseignés + version du gabarit recompilé + confirmation auto-sync ADN.
2. **Plan Éditorial de Chaîne (`channel-plan board`) :** liste des 4 piliers (`pillarId`, `slug`, `targetSharePct`) et des 3 sujets vidéo (`itemId`, `title`, `status`, `priority`).
3. **Lancement Atomique Vidéo #1 (ASML) :** `projectId`, `planId`, nombre d'étapes instanciées (`18`), `contextualizedSteps`, `project_skill` `topic-seed` créé, et **taille exacte en octets** du Colis `active-planner next` (`<= 6 000` octets) + étape courante prête.
4. **Contrôle propreté :** confirmation que `$env:TEMP\tc-niche01-plan-v1\` est supprimé et qu'aucun fichier source n'a été touché par cette mission.
