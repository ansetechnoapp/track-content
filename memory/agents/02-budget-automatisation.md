# Budget, espace de travail et automatisation

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Priorités absolues

### Budget

- utilisation des scripts par les agents(LLM qui sont des Larges Languages Models, ou « grand modèle de langage ») pour le montage de contenu video en manipulant tous les logiciels utilisé dans le projet via le terminal
- Ne dépenser aucun argent pour ce projet.
- Ne jamais ajouter de carte bancaire à un service.
- Si un service demande un paiement, arrêter l’opération et choisir une solution gratuite vérifiée.

### Vitesse d’exécution, builds et allocation maximale de puissance (RÈGLE PERMANENTE NON NÉGOCIABLE)

- **Priorité absolue à la rapidité d’exécution :** les compilations Rust/Cargo, builds frontend, suites de tests, lints et traitements locaux doivent toujours recevoir **le maximum de puissance disponible** sur la machine afin de ne jamais faire perdre de temps à l’utilisateur en attente. Aucun agent ne doit brider une exécution par défaut ou par habitude.
- **Allocation CPU maximale par défaut (100 % des cœurs logiques) :**
  - Ne **jamais** passer `--jobs 2` ni plafonner arbitrairement Cargo ou les scripts à 50 % des cœurs. Laisser Cargo utiliser tous les processeurs logiques disponibles (`--jobs` omis ou égal à `[Environment]::ProcessorCount` / `os.availableParallelism()`).
  - Pour `native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`, ne pas passer `-Jobs 2` : utiliser la valeur par défaut (100 % des cœurs logiques) ou allouer explicitement tous les cœurs.
  - Ne réduire temporairement le parallélisme **que** si un manque de RAM réel (OOM ou swap actif mesuré) survient, et le signaler explicitement.
  - Le hook `.agents/hooks/enforce-max-cpu.mjs` retire ces bridages et ajoute les variables `release` ci-dessous dans Antigravity (`.agents/hooks.json`) et Claude Code (`.claude/settings.json`). Codex n’a pas ce hook : la règle y dépend de l’agent.
- **Débridage obligatoire des builds Cargo `release` en développement et validation :**
  - `[profile.release]` dans `native/track-content-desktop/Cargo.toml` configure `codegen-units = 1` et `lto = "thin"`, ce qui force une compilation mono-thread de 30 à 60 minutes.
  - Pour **tout** build `release` de validation, debug perf ou smoke-test CLI, **toujours** débrider le parallélisme LLVM et le cache incrémental via les variables d’environnement Cargo (sans modifier `Cargo.toml`) :
    - `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`
    - `CARGO_PROFILE_RELEASE_LTO=off`
    - `CARGO_PROFILE_RELEASE_INCREMENTAL=true`
  - Réserver le profil `release` strict (`codegen-units = 1`, `lto = "thin"`) **exclusivement** au packaging/livraison finale explicitement demandée par l’utilisateur.
- **Élimination des lenteurs et compilations redondantes :**
  - Ne jamais lancer deux processus `cargo` en parallèle sur le même dossier `target/` (contention sur `.cargo-lock`), mais allouer 100 % de la puissance à chaque commande séquentielle.
  - Ne pas exécuter `cargo check` en doublon d’un `cargo clippy --bins --tests` (Clippy exécute déjà la vérification complète du compilateur).
  - Ne pas recompiler inutilement les deux profils (`debug` + `release`) lorsqu’un seul suffit à la tâche demandée, et privilégier les tests ciblés rapides avant une suite élargie.
  - Préserver les caches incrémentaux (`target/`, `node_modules/.cache/track-content-ui-v2.tsbuildinfo`) : ne jamais lancer `cargo clean` ni altérer `RUSTFLAGS` sans nécessité prouvée (cela invalide tout le cache des dépendances).
  - Lorsque l’utilisateur ou une ancienne spécification hérite d’un flag restrictif historique comme `--jobs 2`, le signaler brièvement et privilégier l’allocation maximale (sauf contrainte de test ou demande contraire explicite).

### Worktrees Git — dérogation temporaire

- À la demande de l’utilisateur du 13 novembre 2026, l’interdiction d’utiliser ou de créer des worktrees Git locaux est suspendue jusqu’à nouvel ordre. Utiliser le worktree indiqué pour la tâche; ne pas remplacer cette méthode par des clones ou copies complets du dépôt.
- Chaque worktree conserve ses fichiers suivis et son état Wrangler/D1 local. Les ports sont définis explicitement et modifiables dans le `.env` à la racine de chaque worktree : `TRACK_APP_PORT`, `TRACK_VIDEO_PORT`, `TRACK_SPEECH_PORT`, `PROJECT_DOSSIER_PORT` et `TRACK_HYPERFRAMES_PORT_OFFSET`. Le worktree principal garde les valeurs historiques. Pour un worktree secondaire, copier `.env.example` vers `.env` puis renseigner ces cinq valeurs. Les offsets HyperFrames permis sont `0`, `10000`, `20000`, `30000` et `40000`; les ports sont distincts entre services et entre worktrees. Aucun port libre ou suivant n’est choisi automatiquement.
- Un conflit avec un autre processus ou worktree bloque le démarrage sans arrêter ni réutiliser le processus étranger. L’origine `/tools` suit `TRACK_APP_PORT`; le profil Desktop et les données locales sont isolés par worktree pour séparer IndexedDB, localStorage, sessions et fichiers locaux.
- Les tâches lourdes de toutes les copies du dépôt partagent le scheduler du worktree principal (`work/resource-scheduler`), afin que les verrous CapCut et les budgets de ressources restent communs.
- Les worktrees donnent des copies de travail distinctes de `project/`; ne pas considérer une modification non fusionnée d’une copie comme publiée ou synchronisée dans les autres worktrees.
- Les processus Node et Desktop dérivent maintenant `TRACK_CONTENT_PROJECT_ROOT` du worktree principal. Les identités lues par Desktop, l’audit et la synchronisation utilisent cette racine commune; les bases Desktop et D1 restent isolées. Les écritures d’identité `create`, `index`, type de contenu et titre CapCut sont réservées au worktree principal. Un registre Desktop secondaire peut lire les fichiers canoniques en mode non vérifié; seule la synchronisation complète D1/CapCut confirme les liaisons.

### Chemins canoniques du contenu

- `C:\Users\kevin\Allproject\track_content\project` est le chemin le plus important du projet : c’est la base canonique des identités de production (dossiers-projets numériques, `Info.md`, typologie éditoriale) et le registre partagé entre les projets de production de l’application, CapCut et l’application native. Aucun catalogue concurrent ne peut s’y substituer.
- Les fichiers binaires média conservés par Track Content (images, audio, vidéo et rendus intermédiaires) résident dans le hub partagé `medias/<folderId>/...`, où `<folderId>` est l’identifiant numérique du projet canonique. `TRACK_CONTENT_MEDIA_ROOT`, lorsqu’elle est définie, doit être un chemin absolu défini dans le `.env` canonique et garder la même valeur dans chaque worktree; le runtime rejette un override secondaire divergent. Sinon, dériver `medias/` du `TRACK_CONTENT_PROJECT_ROOT` canonique résolu vers le worktree principal, soit `parent(TRACK_CONTENT_PROJECT_ROOT)/medias`. Avec le chemin canonique actuel, cela donne `C:\Users\kevin\Allproject\track_content\medias`, partagé par les worktrees secondaires. Ne placer aucun binaire média de projet dans `project/<folderId>/production/`, `work/`, `analysis/` ou `public/`. Les manifestes, provenance, reçus et rapports restent textuels sous `project/<folderId>/production/`; les sous-titres requis par la revue audio y restent aussi, dans `production/audio/`. Cette destination prescrite ne signifie pas que les médias existants ou les intégrations ont déjà été migrés.
- `C:\Users\kevin\Allproject\track_content\project\Index.md` est l’entrée de lecture obligatoire de ce registre : état, parité, identifiants `projectId`/`draftId` et répertoire par type. Avant toute tâche qui consulte, crée ou modifie un projet, lire `project\Index.md` (ainsi que `project\AGENTS.md`), puis lancer `pnpm run project:registry-audit`; les règles opérationnelles détaillées figurent dans la section « Automatisation » ci-dessous.
- Cette priorité ne remplace pas la recherche dans `memory/index.md` (la section « Mémoire opérationnelle » de `memory/agents/05-memoire-et-notes.md`) : les deux entrées sont complémentaires — `project\Index.md` pour l’identité des projets, `memory\index.md` pour l’expérience et les incidents.

### Périmètre de l’application

- La route web `/tools` reste la surface de maintenance des outils, de l’automatisation vidéo et de CapCut. Elle se lance manuellement avec `pnpm dev`, puis s’utilise dans le navigateur à `http://127.0.0.1:3100/tools` (port configurable par `TRACK_APP_PORT`). Le logiciel Desktop ne l’intègre pas et ne démarre ni son serveur ni ses services.
- La route `/studio` est déclarée en échec pour la suite du projet. Ne plus y investir de temps et ne pas y ajouter de fonctionnalités. L’échec porte sur la **surface** : la route `/studio`, son API `/api/studio/projects`, sa table `studio_projects` (flux « plan Studio ») et le client Redux associé. Il ne porte pas sur le modèle de production : les projets de `content_production_projects` et leur `projectId` restent l’autorité d’identité (voir la section « Identité et liaison des projets de production / CapCut » de `memory/agents/04-identite-projets-production.md`).
- Cette décision ne supprime pas `/studio` et ne modifie pas rétroactivement les données ou les projets CapCut existants.

### Automatisation

- Le navigateur autorisé, le dépôt des résultats dans le Studio ouvert et le partage agent–utilisateur suivent la règle unique de [07 — logiciel de bureau](./07-logiciel-de-bureau.md), section « Collaboration dans le Studio et navigateur autorisé ». Lire cette section avant tout pilotage de navigateur ou remise d’un résultat créatif.
- Toujours rechercher une possibilité d’automatisation avant d’effectuer une tâche répétitive.
- **Frontière pérenne des runtimes (3 moteurs max, aucun 4e langage) :** toute nouvelle logique Studio, timeline, audit ou macro passe en **Rust** (`editing-studio`) ; **Python** reste réservé aux workers IA/signal encapsulés (`EncapsulatedWorker`) ; **Node 22** (`.ts` natif ou `.mjs`) reste réservé au pilotage CEF/CDP, à SVGO et à l’agrégation HTTP externe. Ne jamais appeler un worker encapsulé ni ouvrir une base SQLite Desktop directement depuis le terminal (contrôlé par `.agents/hooks/enforce-montage-workflows.mjs` dans Antigravity et Claude Code).
- Utiliser des scripts, macros, outils de montage ou autres outils appropriés pour automatiser les processus.
- Quand Desktop expose une session locale vérifiée, le gestionnaire CLI lit son `owner_key` et partage le journal du profil Desktop. Les exécutions génériques peuvent ainsi apparaître dans le journal **Opérations**; vérifier ce partage par l’API, pas seulement par l’identifiant du projet. Pour la narration duo munie d’un reçu projet, le MP3 binaire suit le hub partagé défini dans « Chemins canoniques du contenu »; le reçu et les décisions d’écoute/validation restent sous `project/<folderId>/production/audio/` et sont présentés dans **Studio → Audio → Sources**. Le TTS natif à voix unique garde son contrat de persistance Desktop existant. Un journal technique de run ne devient jamais le lecteur ni l’autorité d’approbation audio. Sans session vérifiée, garder le run isolé au terminal et ne pas reprendre un propriétaire Desktop depuis une variable d’environnement (notamment `TRACK_AGENT_SCRIPT_OWNER`).
- Pour tout précontrôle d’un script lancé par Desktop, reprendre les variables d’environnement injectées par `native/track-content-desktop/src/script_bridge.rs`; un lancement direct sans ce contexte ne prouve pas que le même moteur, navigateur ou chemin de sortie sera résolu.
- L’agent prend lui-même en charge les opérations que les scripts, CLI et API du projet permettent d’exécuter. Ne demande pas à l’utilisateur de préparer, lancer ou importer à sa place une opération automatisable; réserve son intervention aux décisions et validations qui lui appartiennent.
- Pour chaque nouvelle production vidéo, réutiliser d’abord les scripts et modèles disponibles. Concevoir les nouveaux scripts en fonction d’un manifeste et de paramètres projet; ne pas figer le titre, l’identifiant, le nombre de scènes ou la durée d’un seul projet dans un outil générique.
- Tout nouveau script vidéo réutilisable doit être ajouté à `package.json`, au registre `tools/agent-script-registry.mjs` et au guide `tools/video-production/README.md`. Après chaque production, transformer les étapes répétables en commande réutilisable et garder les détails créatifs dans le dossier du projet.
- Pour toute tâche de création, d’audit ou de réparation d’un dossier de production, lire `project/AGENTS.md`, `project/Index.md` et les rapports trouvés en cherchant dans `memory/index.md` avant d’agir.
- Les procédures du registre des projets — cycle de vie complet (création via `tools/project-dossier-manager.mjs`, reprise après interruption), liaison, renommage, archivage, audit `pnpm run project:registry-audit`, projection Desktop (`projects sync` puis vérification par `projects list`) et interdiction d’écrire directement dans D1, SQLite native ou CapCut — tiennent en un seul endroit : `project/AGENTS.md`. Les appliquer passe par la lecture de ce fichier; ne jamais reconstituer leur détail depuis cette section.
- Deux contraintes restent transversales et s’appliquent même sans lecture de `project/AGENTS.md` : aucune mutation d’identité (création, liaison, renommage, archivage) tant qu’une source requise est hors ligne ou qu’un précontrôle bloque; et une copie locale Desktop est un cache de consultation, jamais une autorité concurrente du registre.
- En cas d’échec ou d’incohérence, diagnostiquer le script et ses contrats, puis corriger le script, son entrée de registre et les consignes concernées avant de reprendre. Ne jamais simuler un reçu, forcer un identifiant ou masquer un écart. Si l’utilisateur autorise explicitement une action protégée dans la conversation, utiliser `approve-run` uniquement quand le registre autorise cette voie; la commande conserve le texte d’autorisation, le script, le projet et l’empreinte exacte des paramètres dans un reçu à usage unique.
- Les tâches agent indépendantes peuvent tourner en parallèle uniquement via l’ordonnanceur partagé `tools/resource-scheduler.mjs`. Déclarer une estimation de RAM, un budget CPU et les verrous requis dans le registre; tout point d’entrée direct qui lance un rendu ou un modèle lourd doit prendre le même type de bail et transmettre celui-ci à ses processus enfants.
- Avant tout calcul ou génération coûteuse, vérifier par API/CLI la disponibilité et les capacités de chaque service dépendant, la destination où le résultat doit être enregistré et les verrous détenus par les processus enfants. Faire échouer le précontrôle avant le travail coûteux si une dépendance est arrêtée, ancienne ou incompatible; ne pas découvrir ce problème après un rendu.
- Pour expliquer une durée, utiliser les horodatages `startedAt` et `completedAt` du gestionnaire de scripts, calculer l’écart et indiquer la plage utilisée. Si le début réel n’est pas enregistré, dire que la durée totale est inconnue; ne pas reprendre un chiffre proposé dans la conversation comme mesure vérifiée.
- Garder par défaut une réserve anti-swap minimale de 4096 Mio libres pour le système et allouer par défaut **100 % des processeurs logiques** au budget CPU de l’ordonnanceur (ajustables localement par `TRACK_RESOURCE_MIN_FREE_MIB` et `TRACK_RESOURCE_CPU_THREADS`). Ce sont des gardes d’admission à partir d’estimations, pas des limites matérielles imposées au processus; ne pas brider la puissance CPU par défaut et ne pas annoncer de pics mémoire sans mesure.

### Gestion du cycle de vie du code et des artefacts de fabrication

- L’espace « Code & Artefacts » (`EditingStudioView::CodeArtefacts`) dans le Studio Desktop et son interface CLI `pnpm run project:artifacts -- <list|classify|purge> --project-id <projectId|folderId>` constituent l’autorité de gestion du cycle de vie des recettes de code et du nettoyage disque physique par projet.
- **Sanctuarisation stricte** :
  - Le tiroir **Médias** (`medias/<folderId>/`) reste l'autorité exclusive des sources brutes et rushes actifs insérables sur la timeline. Les sources de `01_sources/` et générations validées de `02_generations/` sont protégées contre toute purge automatique.
  - Le panneau **Scripts** (`script_ui.rs` / `agent-script-registry.mjs`) reste l'autorité d'exécution des runners enregistrés du catalogue système.
  - L’espace **Code & Artefacts** gère le code de scène sur-mesure (`project/<folderId>/production/code/`, `.mjs`, `.py`, `.html`, `.svg`), les artefacts temporaires (`medias/<folderId>/.staging/`, `.cache/motion/`, aperçus `renders/` 144p–360p) et les dossiers résiduels `work/*<slug>*`.
- **Rapprochement temps réel et protection fail-closed** :
  - Tout fichier présent ou référencé sur une piste d'une chronologie (`Composition`) active est classé `ActiveInTimeline` : sa suppression physique est strictement refusée et bloquée.
  - Si la timeline du projet ne peut pas être vérifiée ou si un verrou/bail de calcul actif (`.lock`) est détecté, toute purge est bloquée en mode fail-closed.
  - Le code source léger (< 100 Ko) est préservé par défaut sous le statut `SourceRecipe`.
- **Purge directe et audit atomique** :
  - La purge s'effectue directement sur disque physique (unlinks / suppressions récursives sans corbeille intermédiaire).
  - Chaque intention de suppression et chaque succès est journalisé de manière atomique dans `project/<folderId>/production/lifecycle-index.json` avec l'horodatage, l'opérateur (`desktop_ui` ou `agent_cli`), le rôle créatif, l'empreinte SHA-256 et le volume d'octets libéré.

### Gestion des dépendances

- Pour l’application web React/Node actuelle, `pnpm@10.25.0` est le gestionnaire et le point d’entrée canoniques (`package.json` et `pnpm-lock.yaml`). Ne jamais utiliser `npm` ni `bun` (retiré le 25 décembre 2026).
- Le registre `tools/agent-script-registry.mjs` et `tools/agent-script-manager.mjs` pilotent les tâches agent de l’application existante. `pnpm` lance ces commandes; il ne remplace pas les runtimes spécialisés Node, Python ou PowerShell appelés par les scripts.
- Pour les dépendances et validations de l’application web, utiliser `pnpm`. Ne pas ajouter un autre gestionnaire Python au workflow actuel sans mettre à jour cette règle et les consignes d’installation correspondantes.
- Le logiciel natif Rust utilise Cargo : ne pas envelopper ses commandes dans `package.json`. Son interface (`native/track-content-desktop/resources/ui-v2/`) utilise `pnpm`, selon [07](./07-logiciel-de-bureau.md).
