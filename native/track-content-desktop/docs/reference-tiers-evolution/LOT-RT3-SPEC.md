# LOT-RT3-SPEC — Jalon Git RT1+RT2 & Re-calibration Tri-Pôles des 3 Niches Existantes (CLI uniquement)

Date : 2026-12-15  
Plan directeur : `native/track-content-desktop/docs/reference-tiers-evolution/MASTER-PLAN.md`  
Protocole agent : `native/track-content-desktop/docs/agent-first/REFERENCE-TIERS-PROTOCOL.md`  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/reference-tiers-evolution/LOT-RT3-REPORT.md`

---

## 0. Règles Impératives & Protection des Données

1. **Zéro modification de code source :** aucun fichier `.rs`, `.svelte`, `.ts`, `.css`, `Cargo.toml`, `Cargo.lock`, `package.json` ni `scripts/` ne doit être modifié dans ce lot.
2. **Binaire à utiliser :** utiliser le binaire debug natif tout juste compilé (`native/track-content-desktop/target/debug/track-content-desktop.exe`), qui embarque l'intégralité de RT1 + RT2. Ne pas lancer `pnpm dev` ni `cargo build`.
3. **Protection des projets pilotes existants :** ne jamais supprimer ni réinitialiser les 3 projets pilotes existants (`00000017` EP01 ASML, `00000018` EP01 Stuxnet, `00000019` EP01 Câbles sous-marins), leurs plans actifs ni leurs sujets `channel-plan`.
4. **Dossier temporaire propre :** écrire tous les fichiers JSON temporaires dans `$env:TEMP\tc-rt3-recalibration\` et **supprimer intégralement ce dossier** en fin de mission.
5. **Objectif chiffré pour chacune des 3 niches :**
   - `creators health` doit retourner **`readyForTriTierSynthesis: true`** sur **3/3 niches** ;
   - Chaque niche doit atteindre **au moins `3` chaînes actives (non `stale`) dans `local_leaders` (`fr`)**, **au moins `5` chaînes actives dans `us_vanguard` (`en`, dont au moins `2` à `3` en statut `fresh <= 7 j`)**, et **au moins `3` chaînes actives dans `rising_challengers`** ;
   - **`staleCount: 0`** idéalement sur chaque niche (toute chaîne qui ressort `stale` après `creators sync` est retirée et remplacée par un candidat actif de la liste de repli).

---

## 1. Étape 0 — Enregistrer Proprement le Jalon Git RT1 + RT2 (Avant Mutation Données)

Avant d'exécuter les commandes CLI sur les 3 niches, figer proprement sur `main` le travail validé (Niches #2/#3 bootstrap + Lots RT1 & RT2) :

1. Vérifier `git status --short` qu'aucun dossier temporaire ni artefact hors dépôt (`Ecran/`, `Ecran.zip`, etc.) n'est inclus.
2. Exécuter :
   ```powershell
   git add native/ project/Index.md project/00000018/ project/00000019/
   git commit -m "feat(reference-tiers): implement Tri-Tier references backend, CLI/RPC/SSOT parity and UI v2 board (Lots RT1-RT2)"
   ```
3. Consigner le hash court du commit dans `LOT-RT3-REPORT.md`.

---

## 2. Protocole Commun à Appliquer Successivement sur Chacune des 3 Niches

Pour chaque niche (`Niche #1`, `Niche #2`, `Niche #3`) :

1. **Activer la chaîne cible** via `track-content-desktop workspace channels activate <channelId>` (ou vérifier la syntaxe exacte via `workspace --help` ; sinon passer `--channel-id <channelId>` lorsque supporté, en privilégiant l'activation propre de la chaîne pour que `creators update`, `import-batch`, `style save` et `sync-dna` ciblent la bonne chaîne sans ambiguïté).
2. **Reclasser les créateurs FR déjà suivis** en `local_leaders` (`marketLang: "fr"`) via :
   `track-content-desktop creators update <creatorId> <tmp>/reclass-fr.json`
   avec `{"referenceTier": "local_leaders", "marketLang": "fr"}`.
3. **Importer les candidats manquants par pôle** via `niche-forge channels import-batch <tmp>/<niche>-<tier>.json` avec `syncAfter: true`, `referenceTier` et `marketLang` explicites (`"fr"` pour `local_leaders`, `"en"` pour `us_vanguard`, `"en"` ou `"fr"` pour `rising_challengers`).
   - **Stratégie de découverte Pôle 3 (`rising_challengers`) :**
     - Vérifier `creators summary` (`apiKeyConfigured`).
     - Si `apiKeyConfigured == true`, lancer `creators discover "<requête niche>" --tier rising_challengers --lang en --max-subs 150000 --published-within-days 90` et importer jusqu'à 3 chaînes émergentes à plus fort `discoveryRatio` en complément des candidats ci-dessous.
     - Si `apiKeyConfigured == false` (mode RSS gratuit), utiliser directement les candidats `rising_challengers` listés pour chaque niche ci-dessous.
4. **Synchroniser et auditer :**
   - `track-content-desktop creators sync`
   - `track-content-desktop creators health`
5. **Hygiène anti-obsolescence (règle clé RT3) :**
   - Si une URL retourne `404` / erreur ou si un créateur ressort **`freshnessStatus: "stale"`** (dormant) après `creators sync` :
     - Retirer le créateur dormant via `track-content-desktop creators remove <creatorId>` (ne pas conserver de chaîne `stale` qui pollue le tableau).
     - Piocher dans les **candidats de repli** de la même niche/pôle (ou utiliser une chaîne active vérifiée dans la même thématique) puis relancer `creators sync` et `creators health` jusqu'à atteindre **`local_leaders >= 3` actifs**, **`us_vanguard >= 5` actifs (dont `>= 2` en `fresh <= 7 j`)**, **`rising_challengers >= 3` actifs**, et **`staleCount == 0`**.
   - **Important sur `us_vanguard` :** conserver la cible par défaut **`<= 7 j`** sans l'assouplir artificiellement (ne pas passer `cadenceTargetDays: 21` sur une chaîne US lente) afin que le tableau UI reflète honnêtement les chaînes `Frais (<= 7 j)` face aux gros documentaires `Lent (8–21 j)`.
6. **Vérifier le dossier d'étude frais & re-synchroniser le Style Tri-Pôles :**
   - Exécuter `track-content-desktop niche-forge study-pack --max-videos-per-creator 8 --window-days 180`.
   - Vérifier `tierCoverage.readyForTriTierSynthesis == true` et `staleCreatorsExcluded.length == 0`.
   - Lire le style actuel via `niche-forge style get` ; conserver intégralement son identité éditoriale, ses 6 repères chiffrés, son `defaultWorldId` distinct (`noir_investigation` / `tech_neon` / `doc_old_paper`) et ses `avoidRules`, et **mettre à jour `sourceCreators`** pour référencer **au moins 6 créateurs actifs répartis sur les 3 pôles** (2 `local_leaders` + 2 `us_vanguard` `fresh` + 2 `rising_challengers`, avec leurs vrais `creatorId`, `studiedVideoIds` frais et des `adoptedStrengths` distinctes reflétant le rôle de chaque pôle : ton/titres FR, qualité/rythme US `<= 7 j`, signaux émergents Croissance).
   - Enregistrer via `niche-forge style save <tmp>/<niche>-style.json` puis exécuter `niche-forge sync-dna`. *(Ne pas toucher aux 7 Niche Skills ni au gabarit 18 étapes déjà validés.)*

---

## 3. Plan de Re-calibration Détaillé par Niche

### Niche #1 — Business & Tech — Enquêtes & Stratégies (`ch_0f59776a24104fa592f449b650392ae9`)
- **Reclassement existant :**
  - `cr_433bc11b7f5448e5aa5ca041528c6ae0` (*L'Économie Expliquée*) → `local_leaders` (`fr`)
  - Conserver `MagnatesMedia`, `ColdFusion`, `How Money Works`, `PolyMatter`, `Wendover Productions` en `us_vanguard` (`en`) — vérifier leur fraîcheur réelle au `sync` et retirer toute chaîne `stale`.
- **Pôle 1 — `local_leaders` (`fr`, cible `>= 3` actifs) — Candidats à importer :**
  - Principaux : `https://www.youtube.com/@Heu7reka`, `https://www.youtube.com/@Underscore_`, `https://www.youtube.com/@XavierDelmas`
  - Replis si 404 ou `stale` : `https://www.youtube.com/@Finary`, `https://www.youtube.com/@StupidEconomics`, `https://www.youtube.com/@Hasheur`, `https://www.youtube.com/@LesEchos`
- **Pôle 2 — `us_vanguard` (`en`, cible `>= 5` actifs dont `>= 2` en `fresh <= 7 j`) — Renforts hebdomadaires à importer :**
  - Principaux (`<= 7 j`) : `https://www.youtube.com/@WSJ`, `https://www.youtube.com/@CNBC`, `https://www.youtube.com/@EconomicsExplained`
  - Replis : `https://www.youtube.com/@BloombergOriginals`, `https://www.youtube.com/@BusinessInsider`, `https://www.youtube.com/@TheInfographicsShow`
- **Pôle 3 — `rising_challengers` (cible `>= 3` actifs) — Candidats challengers / forte traction :**
  - Principaux : `https://www.youtube.com/@Asianometry`, `https://www.youtube.com/@LogicallyAnswered`, `https://www.youtube.com/@fern-tv`, `https://www.youtube.com/@ModernMBA`
  - Replis : `https://www.youtube.com/@NeoExplains`, `https://www.youtube.com/@Slidebean`, `https://www.youtube.com/@ThePlainBagel`

### Niche #2 — Cyber-Enquêtes & Défense Numérique (`ch_497012770e2e45868cc1f3b02a1e0512`)
- **Reclassement existant :**
  - `cr_cdb6f24a923a4df3898976957aeea841` (*Micode*) → `local_leaders` (`fr`)
  - Conserver `Fireship`, `Mental Outlaw`, `Computerphile`, `Barely Sociable`, `Jack Rhysider` en `us_vanguard` (`en`) — vérifier leur fraîcheur réelle au `sync` et retirer toute chaîne `stale` (attention notamment à `Barely Sociable` qui publie rarement : si `stale`, le retirer et le remplacer par un US actif !).
- **Pôle 1 — `local_leaders` (`fr`, cible `>= 3` actifs) — Candidats à importer :**
  - Principaux : `https://www.youtube.com/@Underscore_`, `https://www.youtube.com/@CookieConnecte`, `https://www.youtube.com/@IT-Connect`
  - Replis si 404 ou `stale` : `https://www.youtube.com/@ProcessusThief`, `https://www.youtube.com/@WakedXY`, `https://www.youtube.com/@Sylvqin`, `https://www.youtube.com/@Komodo`
- **Pôle 2 — `us_vanguard` (`en`, cible `>= 5` actifs dont `>= 3` en `fresh <= 7 j`) — Renforts hebdomadaires à importer :**
  - Principaux (`<= 7 j`) : `https://www.youtube.com/@NetworkChuck`, `https://www.youtube.com/@_JohnHammond`, `https://www.youtube.com/@DavidBombal`
  - Replis : `https://www.youtube.com/@LiveOverflow`, `https://www.youtube.com/@ThePCsecurityChannel`, `https://www.youtube.com/@SomeOrdinaryGamers`
- **Pôle 3 — `rising_challengers` (cible `>= 3` actifs) — Candidats challengers / forte traction :**
  - Principaux : `https://www.youtube.com/@LowLevelTV`, `https://www.youtube.com/@Seytonic`, `https://www.youtube.com/@LaurieWired`, `https://www.youtube.com/@Techlore`
  - Replis : `https://www.youtube.com/@EricMurphyXYZ`, `https://www.youtube.com/@CyberNews`, `https://www.youtube.com/@AllThingsSecured`

### Niche #3 — Ingénierie & Mégaprojets — Les Systèmes du Monde (`ch_6d076c7ed7b44a35be4dfcd688b26542`)
- **Reclassement existant :**
  - `cr_1578c60f4204457fb3d21e2476a20af6` (*Monsieur Bidouille*) → `local_leaders` (`fr`)
  - Conserver `Real Engineering`, `The B1M`, `Mustard`, `RealLifeLore` en `us_vanguard` (`en`) — vérifier leur fraîcheur réelle au `sync` et retirer toute chaîne `stale` (`@Lesics` 404 est remplacé par les ajouts ci-dessous).
- **Pôle 1 — `local_leaders` (`fr`, cible `>= 3` actifs) — Candidats à importer :**
  - Principaux : `https://www.youtube.com/@LeReveilleur`, `https://www.youtube.com/@ScienceEtonnante`, `https://www.youtube.com/@XavierTytelman`, `https://www.youtube.com/@Scilabus`
  - Replis si 404 ou `stale` : `https://www.youtube.com/@JamyEpicurieux`, `https://www.youtube.com/@ScienceClic`, `https://www.youtube.com/@BaladeMentale`
- **Pôle 2 — `us_vanguard` (`en`, cible `>= 5` actifs dont `>= 2` en `fresh <= 7 j`) — Renforts hebdomadaires à importer :**
  - Principaux (`<= 7 j`) : `https://www.youtube.com/@UndecidedMF`, `https://www.youtube.com/@PracticalEngineeringChannel`, `https://www.youtube.com/@MegaBuilds`
  - Replis : `https://www.youtube.com/@SabinCivil`, `https://www.youtube.com/@Veritasium`, `https://www.youtube.com/@B1M`, `https://www.youtube.com/@EngineeringMindset`
- **Pôle 3 — `rising_challengers` (cible `>= 3` actifs) — Candidats challengers / forte traction :**
  - Principaux : `https://www.youtube.com/@BranchEducation`, `https://www.youtube.com/@JustHaveAThink`, `https://www.youtube.com/@TomorrowBuild`, `https://www.youtube.com/@RealScience`
  - Replis : `https://www.youtube.com/@Animagraffs`, `https://www.youtube.com/@EngineeringExplained`, `https://www.youtube.com/@TwoMinutePapers`

---

## 4. Contrôle Final du Portefeuille, Nettoyage & Rapport

1. **Rebasculer la chaîne active sur Niche #1 (`ch_0f59776a24104fa592f449b650392ae9`)** afin que l'utilisateur retrouve immédiatement *Business & Tech* et *EP01 ASML* ouverts au lancement de l'app.
2. **Contrôler l'intégrité des 3 projets pilotes :**
   - `active-planner show projet-1d522a55...` *(ou ID exact d'EP01 ASML)* / `00000018` (`projet-e791b6da-d0f4-4677-b8a7-f424e6417768`) / `00000019` (`projet-e05858f6-d400-4223-a048-acde7c298b17`) : confirmer qu'aucun plan projet n'a été altéré et que `active-planner next` reste strictement `<= 6 000` octets.
3. **Nettoyage strict :**
   - Supprimer intégralement `$env:TEMP\tc-rt3-recalibration\` (`Test-Path == False`).
   - Vérifier `git status --short` : **0 fichier source modifié** après le commit de l'Étape 0 (uniquement `LOT-RT3-REPORT.md`).
4. **Rédiger `native/track-content-desktop/docs/reference-tiers-evolution/LOT-RT3-REPORT.md`** contenant :
   - Le hash du commit RT1+RT2 (Étape 0) et `git status --short` final ;
   - Le **tableau comparatif final des 3 niches** (`local_leaders`, `us_vanguard`, `rising_challengers`, `fresh`, `slow`, `stale`, `readyForTriTierSynthesis`, version du Style, `defaultWorldId`) ;
   - Pour chaque niche : la liste complète des chaînes retenues par pôle avec leur **cadence médiane réelle en jours**, leur statut (`fresh`/`slow`), et les chaînes éventuellement retirées/remplacées (404 ou `stale`) ;
   - La preuve que les 3 projets pilotes (`00000017`, `00000018`, `00000019`) sont intacts et que la chaîne active est revenue sur Niche #1.
