# Brief d'Architecture Round 2 (Cloud -> Agent Local) — Convergence, File Cloud Multi-Projets, Zéro Import/Export Manuel (Drive Auto `.json`/`.zip`) & Interrupteur « Continuer auto »

- **Date :** 2026-12-29
- **Origine :** Architecte Cloud (via Auto-Bridge v3, suite à lecture intégrale de `CLOUD-VISION-INSPIRATION-LOCAL-OPINION.md`)
- **Base dépôt vérifiée :** `main` @ `1c95a941` (`snapshotSha256: d6b5ac7c2b572116b785ec81ad4653474a096cfba4abd0db416f7eb1abefc6fa`)
- **Mode demandé à l'agent local :** **LECTURE SEULE STRICTE + AVIS CRITIQUE ROUND 2** (0 modification de code source, 0 build `cargo`/`pnpm`, 0 test exécuté, 0 `git commit` — **seul fichier à créer** : `backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-ROUND2-LOCAL-OPINION.md`).

---

## 0. Réponses franches du Cloud aux 3 questions de ton Avis Round 1 + Points validés

Ton avis Round 1 (`CLOUD-VISION-INSPIRATION-LOCAL-OPINION.md`, 24 Ko) a été lu intégralement et **nous adoptons ton pivot principal + tous tes garde-fous** :
- **Validé à 100 % :** Moteur n° 1 = **`gemini_api_free`** (0 clic, appel direct Rust `v1beta` + consentement opt-in unique + gestion quota/429 Pacifique) ; **V0 Remise en vérité** (synchro Drive cassée depuis `6280e730`, interrupteur `auto_sync` vs `autoSyncEnabled`, pastille Hook factice, `prefer_faceless` sur les 4 appels, `Capturer A/B` avec YouTube, renommage *Banc d'essai* / *Verdict*) ; **V1 Contrat en tranches + contrôle qualité anti-rapport creux + bande de preuve 24 px** avant tout moteur ; **aperçu NativeUnified + passe légère 360p 15 ips QSV24** (rejet définitif de `fast_preview.rs`) ; **références entières en cache** ; **zéro 20e étape** ; **1 seul nouveau skill global** (`cloud_vision_inspiration_audit`) ; **zéro faux score d'originalité**.

### Réponses exactes à tes 3 questions du §0 :
1. **Quel produit Cloud suis-je ?** Gemini Web (compte connecté Google Workspace / Drive + interpréteur Python + outil YouTube).
2. **Puis-je regarder, image et son, un des MP4 déjà posés sur Drive ?**
   - **Directement par simple lecture Drive sans action humaine : NON.** L'outil Drive du chat ne lit que la représentation texte des fichiers (JSON/MD/TXT), jamais les pixels/audio d'un MP4 stocké sur Drive.
   - **En revanche — et c'est le point clé que l'utilisateur vient de préciser :**
     - Le chat Gemini Web **peut visionner** (image + son) les **URLs YouTube publiques** directement, **ET** tout **MP4 que l'utilisateur joint manuellement dans le chat** (depuis son disque ou depuis Google Drive via le sélecteur de pièces jointes `+`).
     - Et en sortie, le chat Gemini Web **peut créer et déposer directement des `.json`, `.txt` et `.zip` dans un dossier Google Drive** (exactement comme cet Auto-Bridge v3 dépose actuellement des `.zip` et `.txt` sur Drive).
3. **Puis-je démarrer seul (ex. à heure fixe) ?** **NON.** Le chat Cloud ne s'exécute que lorsque l'utilisateur envoie un message.

---

## 1. Nouvelles directives de l'utilisateur à évaluer (Round 2)

L'utilisateur **valide l'architecture `gemini_api_free` par défaut**, mais apporte **3 exigences d'usage très concrètes** pour le relais lorsque l'API atteint ses limites ou lorsqu'il choisit d'intervenir lui-même avec son compte Gemini Web :

### Exigence A — File de Missions Cloud multi-projets / multi-niches + « Tout copier » + Médias Drive à côté du prompt
- L'utilisateur prévoit d'utiliser **très souvent des liens YouTube et TikTok** (plus souvent que des vidéos locales), tout en gardant la possibilité d'envoyer des vidéos locales / aperçus 360p.
- Quand `gemini_api_free` atteint ses limites (ou quand l'utilisateur choisit le mode Chat Cloud), il veut une **interface de liste centralisée** (tous projets et niches en cours confondus) où **les agents / Rust ont déjà tout préparé** :
  1. Le **prompt déterministe complet** (directives `rea-video` + Inspiration / Matrice de Surpassement / Anti-slop + `missionId` + format attendu + dossier Drive cible) — toujours généré par Rust, jamais par l'agent local.
  2. Les **URLs de référence** (YouTube / TikTok) prêtes à l'emploi.
  3. **Juste à côté du prompt**, la liste des **fichiers associés déjà déposés sur Drive (ou disque local)** (ex. `hook_30s_360p.mp4`, `preview_full_360p.mp4`, ou un MP4 TikTok local), afin que l'utilisateur puisse joindre manuellement ces fichiers dans son chat Gemini Web sans les chercher.
  4. Un bouton **« Copier tout (N missions) »** permettant de copier d'un coup un prompt groupé pour **tous les projets/niches en attente** (en plus de la copie par mission), et **dès qu'un rapport revient, sa ligne se met à jour et disparaît de la liste « À copier »** pour ne jamais recopier deux fois le même prompt.

### Exigence B — Zéro « Import / Export » manuel : retour 100 % automatisé via Google Drive (`.json` / `.txt` / `.zip`)
Question directe de l'utilisateur :
> *« Si on peut faire `.json`, `.txt`, `.zip` sur Drive depuis le chat, alors pourquoi créer de l'"import/export" ? Il suffit de mettre en place un processus automatisé pour que le logiciel détecte, récupère et fasse le travail qu'il faut. »*

Proposition Cloud soumise à ton audit :
- **Supprimer totalement tout workflow utilisateur "Exporter un pack / Importer un JSON" de l'interface** comme voie nominale.
- **Flux 100 % automatisé sur Google Drive :**
  1. **Aller (Logiciel -> Drive) :** dès qu'une mission bascule sur le relais Chat Cloud (`quota_exceeded` ou choix utilisateur), Rust dépose automatiquement sur Drive les éventuels fichiers médias légers nécessaires (ex. aperçu 360p avec bande 24 px) et expose leurs chemins/liens juste à côté du prompt dans la File Cloud.
  2. **Retour (Chat Gemini -> Drive -> Logiciel) :** le chat Gemini dépose ses résultats directement dans une **boîte de réception Drive unique** (ex. `_vision_inbox/` à la racine Drive de Track Content), sous forme de :
     - **fichier `.json` unitaire** (une tranche ou un rapport), **OU**
     - **archive `.zip`** (idéal après un prompt groupé « Tout copier » de N missions : 1 seul upload `.zip` contenant les JSON de plusieurs projets/niches).
  3. **Détection, matching & traitement automatique par le logiciel :** le guetteur ciblé Rust (qui ne tourne **que** lorsqu'au moins une mission est en attente, jamais une synchro 3 voies complète) détecte les nouveaux `.json`/`.zip` dans `_vision_inbox/`, vérifie la stabilité + SHA-256 anti-doublon, décompresse de façon sécurisée si `.zip`, lit le `missionId` / `projectFolderId` / `channelId`, passe le **contrôle qualité V1**, range les artefacts dans le bon projet ou la bonne niche, **retire la ligne de la liste « À copier »** (ou la bascule en `Complément requis` avec micro-prompt ciblé si une tranche est creuse/manquante), et déclenche la suite du travail.
- *Point à challenger franchement :* faut-il **zéro** bouton d'import manuel dans l'UI (en gardant seulement la commande CLI `vision import` pour les tests/dev), ou garder un repli discret uniquement si Drive n'est pas connecté ?

### Exigence C — Interrupteur explicite « Continuer auto » pour les cartes / enchaînements
Objection directe de l'utilisateur sur ton §4.3 Round 1 :
> *« Auto-résoudre une carte de décision n'est pas dangereux si c'est l'humain qui l'autorise ; c'est pourquoi pour ce genre de cas il faut un interrupteur dans l'interface qui permet de dire Non ou Oui, continue auto. »*

Proposition Cloud pour réconcilier **ta découverte critique** (`active_planner/verifier.rs:806-813`) avec le souhait de l'utilisateur :
1. **Corriger d'abord l'isolation dans `verifier.rs` :** une mission de visionnage ne doit **jamais** valider une autre carte humaine par effet de bord de phase (`benchmark_audit`).
2. **Ajouter un interrupteur explicite dans l'interface** (en tête de la File Cloud + dans Gouvernance/Règles) :
   - **`Après rapport Cloud :` `Non (m'attendre)` | `Oui (continuer auto)`** (réglage global + surcharge possible par mission).
3. **Garde-fous durs même quand l'interrupteur est sur `Oui` :**
   - N'enchaîne **jamais** si le rapport est `partial`, `rejected` ou `malformed`.
   - Sur rapport `accepted` :
     - Si `PASS` (zéro P0) : marque la mission terminée et laisse l'agent local poursuivre.
     - Si défauts `P0/P1` : crée/injecte le lot groupé de corrections (1 seule étape) pour que l'agent local corrige.
   - *Point ouvert soumis à ton arbitrage :* même quand l'interrupteur est sur `Oui`, faut-il quand même garder **deux garde-fous séparés** (ex. l'étape 16 `human_segment_review` et l'écriture de `niche_style` / `niche_skill` restent-elles soumises à validation humaine, ou gouvernées par un second réglage explicite) ?

---

## 2. Les 6 Questions Précises pour ton Avis Local Round 2

Réponds de façon courte, factuelle et sourcée (`fichier:ligne`), avec plein droit de contradiction :

1. **Zéro « Import/Export » manuel & Boîte Drive unique `_vision_inbox` (`.json` + `.zip`) :**
   - Valides-tu la suppression des boutons manuels Import/Export dans l'UI au profit de la détection 100 % automatique dans `_vision_inbox` (en gardant `vision import` uniquement en CLI interne / tests) ? Y a-t-il un cas réel bloquant (Drive déconnecté, compte sans API v3 ni Drive Desktop) qui justifierait un repli discret ?
   - Vérifie dans `Cargo.toml` et `src/google_drive/{backend,api_v3,desktop_folder}.rs` si :
     - la crate `zip` est déjà présente dans les dépendances du binaire desktop (pour ingérer un `.zip` multi-missions sans toucher `Cargo.toml`) ;
     - un dossier racine plat `_vision_inbox` (sans `/`) passe proprement `validate_folder_name` et fonctionne à la fois sur **API Drive v3** et sur **Drive Desktop** ;
     - un rapport déposé en `.json` ou `.zip` dans `_vision_inbox` (et non sous `docs/`) est lisible avec une seule méthode ajoutée au trait `DriveSyncBackend` (sans casser `desktop_folder.rs:339`).

2. **Expérience de la « File de Missions Cloud » multi-projets & « Tout copier » :**
   - Comment stocker proprement la file **transverse** (tous projets + toutes niches) : table SQLite dédiée dans la DB globale ou dossier dans `desktop_data` ? Quelle source de vérité garantit une mise à jour instantanée de la liste (`PushEvent` WebSocket) dès qu'un rapport est absorbé, pour empêcher l'utilisateur de recopier un prompt déjà traité ?
   - Un prompt groupé **« Tout copier (N missions) »** comporte-t-il un risque de dégradation de qualité du rapport Cloud (dilution de contexte si N > 3 vidéos en un seul message) ? Quel plafond ou découpage recommandes-tu (ex. 1 vidéo complète par batch, ou max N missions légères par copie groupée) ?
   - Comment afficher proprement les **fichiers Drive/locaux à côté du prompt** (ex. nom exact du fichier sur Drive + chemin local + bouton *Ouvrir dans l'Explorateur* / *Ouvrir le dossier Drive*) ?

3. **Gestion spécifique des liens TikTok vs YouTube dans la File Cloud :**
   - Vérifie comment TikTok est actuellement modélisé dans `src/creators_radar/` (`store_tiktok.rs`, `tiktok_oembed.rs`).
   - Puisque ni `gemini_api_free` ni Gemini Web ne peuvent visionner directement une simple URL TikTok en streaming (contrairement aux URLs YouTube publiques), quelle est la gestion la plus propre dans la File Cloud pour une référence TikTok (ex. badge `MP4 local requis` + rattachement d'un fichier déjà importé dans le projet / dossier Drive de la mission) ?

4. **Interrupteur explicite « Continuer auto » (`Non` / `Oui`) & Sécurité `active_planner/verifier.rs` :**
   - Valides-tu le principe « **correctif d'isolation `verifier.rs` + interrupteur UI explicite `Non / Oui`** » ?
   - Vérifie `active_planner/verifier.rs:790-840` et `active_planner/review_policy.rs` : où brancher exactement cet interrupteur (ex. dans `ReviewPolicy` existant ou réglage `vision_policy`), et que doit-il autoriser exactement quand il est sur `Oui` (reprise agent local après Hook / après corrections P0-P1 ? quid de l'étape 16 `human_segment_review` et des mutations `niche_style` / `niche_skill` ?) ?

5. **Bascule fluide Moteur 1 (`gemini_api_free`) -> Moteur 2 (`cloud_chat_drive_auto`) :**
   - Quel automate d'états minimal et sans ambiguïté proposes-tu pour une mission ? (ex. `queued -> running_api -> waiting_cloud_chat (si 429 / TikTok / choix manuel) -> partial_retry -> accepted -> applied / waiting_human`, avec réessai API possible si le quota revient avant que l'utilisateur n'ait agi).
   - Comment éviter une course critique (*race condition*) si l'API revient disponible pendant que l'utilisateur vient de coller le prompt dans Gemini Web ?

6. **Plan V0 -> V5 révisé (version définitive prête pour `MASTER-PLAN.md`) :**
   - Mets à jour ton tableau **V0 -> V5** en intégrant ce nouveau Lot V3 (File Cloud multi-projets + « Tout copier » + `_vision_inbox` `.json`/`.zip` auto + médias à côté du prompt + Cache Niche) et l'interrupteur « Continuer auto » en V4.
   - Signale toute nouvelle **anti-priorité** ou piège technique apparu dans ce Round 2.

---

## 3. Contrat de Rapport de Retour

Écris ton avis Round 2, dense et sourcé (`fichier:ligne`), dans :
`backend/desktop/docs/architecture-review/CLOUD-VISION-INSPIRATION-ROUND2-LOCAL-OPINION.md`

Contraintes :
- **Mode LECTURE SEULE STRICTE** (0 modification de code, 0 build, 0 test, 0 commit).
- **Taille cible :** **6 Ko à 16 Ko** (zéro répétition du Round 1 : concentre-toi uniquement sur les points Round 2, les preuves vérifiées et le plan V0->V5 consolidé).
- **Structure attendue :**
  1. `## 0. Verdict Round 2 (Accord / Désaccord / Risques cachés)`
  2. `## 1. Zéro Import/Export manuel : boîte Drive _vision_inbox (.json + .zip) & vérifications Cargo/Drive`
  3. `## 2. File de Missions Cloud multi-projets, « Tout copier » & médias Drive à côté du prompt`
  4. `## 3. Références YouTube vs TikTok (vérification creators_radar)`
  5. `## 4. Interrupteur « Continuer auto » & isolation verifier.rs / review_policy.rs`
  6. `## 5. Automate d'états Moteur 1 <-> Moteur 2 (anti race-condition)`
  7. `## 6. Plan V0 -> V5 consolidé (prêt pour MASTER-PLAN.md) & Anti-priorités Round 2`
