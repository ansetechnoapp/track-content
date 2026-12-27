# Mission Exécutable — EP01 ASML : Déblocage Lancement Atomique & Exécution Phase Script (Étapes 01 → 05)

Date : 2026-12-13  
Chaîne active : **Business & Tech — Enquêtes & Stratégies** (`ch_0f59776a24104fa592f449b650392ae9`)  
Sujet Plan Chaîne : **`cpi_4fa7180e57a545bcbde6b224d8a60f75`** — *ASML : L'entreprise inconnue sans laquelle l'IA s'arrête demain*  
Périmètre strict : **CLI & artefacts projet uniquement — 0 modification de code source (`.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json`, `scripts/`).**

---

## 0. Prérequis & Règles d'Exécution Impératives

1. **Binaire à utiliser :** `native/track-content-desktop/target/debug/track-content-desktop.exe` (version R1–R4 compilée). Ne pas recompiler avec `cargo`.
2. **Prérequis de lancement projet (`pnpm dev`) :** lors du run précédent, `channel-plan launch` a retourné `project_create_failed : Les services projet requis ne sont pas prêts. Lance manuellement pnpm dev, ouvre /tools dans ton navigateur, puis réessaie.`
   - **Avant de lancer `channel-plan launch`**, vérifier que les services projet (`pnpm dev` + `/tools`) sont démarrés et prêts.
   - Si le service n'est pas encore actif, s'arrêter immédiatement et indiquer dans le rapport quelle URL/port est injoignable (ne jamais contourner `project_coordinator` en créant une fausse entrée SQLite à la main).
3. **Fichiers temporaires :** écrire tous les JSON de requête CLI dans `$env:TEMP\tc-ep01-script\` et **supprimer intégralement ce dossier** avant de terminer.
4. **Conformité monétisation YouTube (non négociable) :**
   - Script 100 % original en français, pensé pour l'oral (phrases courtes, rythme documentaire enquêteur calme, zéro remplissage, zéro lecture d'article).
   - Chaque fait technique ou financier majeur est appuyé par une source primaire publique vérifiable (rapport annuel ASML Form 20-F, TSMC, Reuters, Financial Times, communiqués officiels) — **ne jamais inventer un chiffre incertain**.
   - Découpage anti-diaporama : aucun beat visuel statique supérieur à **4,0 s** (cible **3,0 à 3,5 s**).

---

## 1. Étape 1 — Finaliser le Lancement Atomique (`channel-plan launch`)

1. Vérifier `channel-plan items get cpi_4fa7180e57a545bcbde6b224d8a60f75` :
   - Si `linkedProjectId` est déjà renseigné (lancement déjà réussi), réutiliser ce `projectId`.
   - Sinon, créer `<tmp>/launch-ep1.json` conforme à `channel-plan-launch-request.v1` :
     ```json
     {
       "channelId": "ch_0f59776a24104fa592f449b650392ae9",
       "projectTitle": "EP01 — ASML : Le monopole invisible de l'IA",
       "agentId": "ep01-script-agent"
     }
     ```
     et exécuter :
     `track-content-desktop channel-plan launch cpi_4fa7180e57a545bcbde6b224d8a60f75 <tmp>/launch-ep1.json`
2. Vérifier immédiatement :
   - `channel-plan board` → confirmer `cpi_4fa7180e57a545bcbde6b224d8a60f75` en statut `in_production` + noter `projectId` et `folderId`.
   - `active-planner show <projectId>` → confirmer 18 étapes instanciées.
   - `active-planner project-skills list <projectId>` → confirmer le skill projet `topic-seed` présent.
   - `active-planner next --project-id <projectId>` → mesurer la taille exacte en octets du Colis JSON (exigé : **`<= 6 000` octets**) et vérifier `effectiveSkill` (cascade Global + Chaîne + Projet).

---

## 2. Étape 2 — Clôturer la Phase Idéation (Étapes `01` & `02`)

Lire `active-planner next --project-id <projectId>` avant chaque clôture pour respecter les `autoChecks` exacts et le schéma `active-planner-complete-request.v1`.

### 2.1 Étape `01 · idea_angle_selection` (`requiresHumanGate: true`, `choice`)
- L'utilisateur a déjà validé le sujet pilote ASML dans le Plan Chaîne (`approved`).
- Si l'étape exige une décision humaine résolue côté Rust (`human_decision_resolved`) :
  - Vérifier `autopilot decisions list --project-id <projectId>`.
  - Si aucune décision n'existe encore pour cette étape, déclencher la carte `choice` via `active-planner block` (avec 3 variantes d'angle ASML : A = *Le goulot d'étranglement EUV à 380 M$ derrière toute l'IA* [Recommandé], B = *La guerre froide des puces entre USA, Pays-Bas et Chine*, C = *Comment un spin-off de Philips a écrasé Nikon et Canon*), puis **vérifier** si l'angle A est déjà pré-approuvé par l'utilisateur ou attendre la résolution humaine dans le Copilote si un blocage explicite est requis.
  - Si l'angle A est résolu/non bloquant, enregistrer le dossier de sources primaires dans `<project_dir>/docs/ep01-asml-sources-brief.md` (5 sources primaires vérifiables : ASML Form 20-F, TSMC Annual Report, Zeiss/Trumpf optical & laser supply chain, Reuters sur les contrôles export EUV/DUV, Financial Times sur High-NA EUV) et clôturer `idea_angle_selection` via `active-planner complete`.

### 2.2 Étape `02 · project_brief_lock`
- Écrire `<project_dir>/docs/ep01-asml-brief.md` figeant :
  - Titre de travail : *ASML : L'entreprise inconnue sans laquelle l'IA s'arrête demain*
  - Durée cible : `12 min` (`720 s`, ~1 750 mots parlés à ~145 mots/min)
  - Promesse : comprendre en 12 minutes la machine la plus complexe de l'histoire industrielle et le monopole absolu qui contrôle l'avenir de l'IA.
  - Mix visuel cible (Style v2) : `40 %` archives/B-roll sourcés, `35 %` schémas vectoriels & cartes animées, `25 %` Plateau 2.5D (`noir_investigation`, coupures de presse annotées).
  - Règles de conformité YouTube : 0 plan statique > 4 s, 0 extrait tiers non commenté, sources primaires en description, contrôle label contenu synthétique.
- Clôturer `project_brief_lock` via `active-planner complete` avec `artifacts: ["docs/ep01-asml-brief.md"]`.

---

## 3. Étape 3 — Exécuter la Phase Script (Étapes `03`, `04` & `05` — Skill `docu-hook-narrative-arc`)

### 3.1 Étape `03 · hook_draft` (Accroche 18 secondes)
- Appeler `active-planner next --project-id <projectId>` (vérifier `<= 6 000` octets).
- Écrire `<project_dir>/docs/ep01-asml-hook.md` contenant :
  - **Durée cible :** `18 s` (42 à 52 mots parlés maximum).
  - **Zéro intro générique** (pas de « Bienvenue sur la chaîne… »).
  - **Structure obligatoire en 4 beats (3 à 4,5 s chacun) :**
    1. `[00:00–00:04]` Tension immédiate : un bâtiment discret à Veldhoven, aux Pays-Bas, tient entre ses mains l'avenir de chaque centre de données IA de la planète.
    2. `[00:04–00:09]` Preuve chiffrée concrète : une seule de ses machines coûte près de 380 millions de dollars, pèse environ 150 tonnes et nécessite plusieurs avions cargo pour être livrée.
    3. `[00:09–00:14]` Enjeu de monopole : sans elle, Nvidia ne fabrique plus ses puces IA, Apple s'arrête, et TSMC ne peut plus graver le moindre processeur de pointe.
    4. `[00:14–00:18]` Question ouverte / promesse : comment une entreprise européenne presque inconnue du grand public a-t-elle bâti le monopole le plus inviolable du XXIe siècle ?
- Clôturer `hook_draft` via `active-planner complete` avec `artifacts: ["docs/ep01-asml-hook.md"]`.

### 3.2 Étape `04 · script_full_draft` (Script Complet 4 Actes — `min_word_count >= 1400`)
- Appeler `active-planner next --project-id <projectId>` (vérifier `<= 6 000` octets et les `autoChecks`).
- Rédiger le script narré complet en français dans `<project_dir>/docs/ep01-asml-script.md` en respectant impérativement :
  - **Volume :** **1 650 à 1 850 mots** (marge de sécurité au-dessus du vérificateur Rust `min_word_count >= 1400`).
  - **Ton :** enquêteur calme, précis, incarné (croisement *ColdFusion* × *How Money Works* × *L'Économie Expliquée*), phrases courtes de 10 à 18 mots prêtes pour la voix off, avec de légers repères de souffle/emphase compatibles `audio_expressive_tags` (ex. pauses marquées, accentuation des chiffres clés).
  - **Architecture stricte en 4 actes + relances de rétention toutes les ~75 secondes :**
    - **Acte 1 — Hook & Enjeu Chiffré (`00:00–02:15`, ~320 mots) :** Hook de 18 s validé + paradoxe du monopole (Nvidia vaut des milliers de milliards, TSMC fabrique les puces, mais les deux dépendent d'un seul fournisseur néerlandais : ASML). *Relance #1 à ~1:15* : pourquoi personne d'autre n'arrive à copier cette machine malgré des dizaines de milliards investis ?
    - **Acte 2 — Origines & Mécanisme Caché (`02:15–05:30`, ~480 mots) :** Naissance discrète en 1984 (coentreprise Philips + ASM International dans un hangar préfabriqué) face aux géants japonais Nikon et Canon. Modèle d'orchestration ouverte (ASML ne fabrique qu'une fraction des pièces et assemble le meilleur écosystème mondial : miroirs Zeiss en Allemagne, lasers Trumpf, source Cymer aux USA). **Vulgarisation EUV en <= 45 s** (gouttelettes d'étain fondu frappées 50 000 fois par seconde par un laser pour générer une lumière extrême ultraviolet de 13,5 nm guidée par les miroirs les plus lisses jamais créés). *Relance #2 à ~4:00 et #3 à ~5:15*.
    - **Acte 3 — Point de Bascule & Preuves (`05:30–09:15`, ~560 mots) :** Le pari insensé de l'EUV (années 2000–2012 : quand Intel, TSMC et Samsung ont cofinancé ASML à hauteur de plusieurs milliards en 2012 pour ne pas voir la technologie mourir). La bascule vers le **High-NA EUV** (~380 M$ l'unité) qui verrouille l'avance pour la prochaine décennie. L'arme géopolitique : comment les restrictions d'exportation vers la Chine depuis 2019 (puis DUV 2023–2024) ont transformé une entreprise industrielle en pivot de la souveraineté mondiale. *Relance #4 à ~6:45 et #5 à ~8:00*.
    - **Acte 4 — Impact Économique & Leçon Stratégique (`09:15–12:00`, ~390 mots) :** Le modèle économique de rente (vente de machines + contrats de maintenance/logiciels récurrents sur toute la durée de vie des usines). Les vraies limites et risques (dépendance à une chaîne de milliers de fournisseurs, concentration sur 3 clients majeurs, course chinoise aux alternatives). Conclusion forte sur la leçon business : les plus grands empires ne vendent pas l'or — ils contrôlent l'unique outil impossible à remplacer.
  - **Annexe Sources (fin de fichier, clairement séparée du texte narré) :** les 5 sources primaires vérifiées prêtes pour la description YouTube.
- **Injection dans le Studio (Texte & Audio) :** vérifier si une composition existe sur le projet (`editing-studio timeline` / `text-audio show`), et si oui, injecter le texte narré propre via `editing-studio text-audio edit` (`action: "set_script"`) puis vérifier `editing-studio text-audio check`.
- Clôturer `script_full_draft` via `active-planner complete` avec `artifacts: ["docs/ep01-asml-script.md"]` et `metrics: { "wordCount": <nombre_exact_mots_narres> }`.

### 3.3 Étape `05 · script_beat_segmentation` (Découpage Anti-Diaporama <= 4,0 s)
- Appeler `active-planner next --project-id <projectId>` (vérifier `<= 6 000` octets).
- Découper l'intégralité du script narré en **beats visuels de 2,5 à 4,0 secondes** (aucun beat > 4,0 s) dans `<project_dir>/docs/ep01-asml-beats.json` :
  - Chaque beat contient : `beatId` (`B001`..`Bxxx`), `act` (`1..4`), `startSec`, `endSec`, `durationSec` (`<= 4.0`), `narration`, `medium` (`archive_broll` ~40 % | `motion_vector` ~35 % | `stage_25d` ~25 %), `visualIntent`, `onScreenText` (court, optionnel), `cameraOrAccent` (`punch_in_zoom`, `pan_slow`, `callout_highlight`, `none`), `sfxCue`.
- **Plan Projet Vivant (Lot R1) :** utiliser `active-planner update-step` sur les étapes à venir `visual_shot_list` et `broll_and_archive_sourcing` pour préciser dans leur objectif le nombre exact de beats, la répartition `archive_broll / motion_vector / stage_25d` et le schéma vectoriel EUV de 45 s à produire.
- Clôturer `script_beat_segmentation` via `active-planner complete` avec `artifacts: ["docs/ep01-asml-beats.json"]`.

---

## 4. Étape 4 — Arrêt Propre avant Audio & Rapport pour Audit Cloud

1. **Ne pas démarrer la phase Audio (`06 · voice_generation_or_import`)** : s'arrêter dès que les étapes `01` à `05` sont validées (`done`) afin que l'humain relise le script et l'accroche.
2. Vérifier :
   - `active-planner show <projectId>` → `5 / 18` étapes `done`, étape courante = `voice_generation_or_import`.
   - `active-planner next --project-id <projectId>` → taille exacte en octets (`<= 6 000` octets).
3. Supprimer `$env:TEMP\tc-ep01-script\` et vérifier `git status --short` (0 fichier source modifié).
4. Écrire le compte-rendu dans `native/track-content-desktop/docs/niche-bootstrap/EP01-ASML-SCRIPT-PHASE-REPORT.md` contenant :
   - Statut du déblocage `channel-plan launch` (`projectId`, `planId`, `folderId`, statut `in_production`, taille du Colis `next` en octets).
   - Tableau des étapes `01` à `05` (statut, `autoChecks` Rust passés, artefacts générés).
   - Métriques du script : nombre exact de mots narrés, durée estimée, Hook intégral (18 s), résumé des 4 actes, liste des sources primaires.
   - Métriques de segmentation : nombre total de beats, durée maximale d'un beat (`<= 4,0 s`), répartition réelle `archive_broll / motion_vector / stage_25d`, et confirmation des `update-step` appliqués pour la phase Visuels.
   - Statut de l'injection `editing-studio text-audio` et contrôle propreté `git status`.
