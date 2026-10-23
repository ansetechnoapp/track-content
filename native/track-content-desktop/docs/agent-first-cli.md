# Contrat d’utilisation agent-first

Le [guide de pilotage live](agent-first/live-control.md) décrit le canal `desktop`, le helper commun aux agents, la conversation dans la fenêtre, les entrées natives et les captures. Les commandes métier ci-dessous restent complémentaires.

## Création commune et profil partagé — 5 octobre 2026

Sur ce poste de développement, le raccourci Windows « Track Content Desktop » est activé vers un bundle versionné sous `native/track-content-desktop/target/agent-updates/<bundle-id>/`. Le helper utilise le même bundle via `latest.json`. Après un nouveau build, fermer normalement l’ancienne fenêtre et lancer le raccourci pour charger le code publié. Le bundle contient aussi le runtime CEF correspondant; `--activate` met à jour le raccourci après validation.

`projects preview-create "Titre exact"` vérifie les sources et montre le prochain dossier. `projects create "Titre exact" --confirm` réalise une création autorisée via le gestionnaire canonique, journalise la reprise et vérifie Desktop. Les faits éditoriaux connus peuvent être fournis avec `pnpm run project:dossiers -- create --title "Titre exact"` et ses options de brief. Après interruption, reprendre le même titre; le gestionnaire réutilise l’identité enregistrée et ne crée pas un autre brouillon.

Le profil commun est `%USERPROFILE%\.track-content\TrackContent\Desktop`; la CLI retourne son chemin dans `synchronization.data_dir`. L’ancien AppData peut être redirigé par Codex AppX. Les listes lisent directement `project/`, y compris quand `synchronization.verified=false`; aucun lien CapCut ne doit alors être traité comme vérifié. Les services locaux sont démarrés/attachés automatiquement. Les changements d’archive ou de liaison gardent leurs parcours dédiés, et l’import métier natif reste explicite.

La CLI native locale expose les commandes du catalogue et les opérations Desktop. Les Outils web locaux utilisent WebView2 avec CDP; Sites utilise un composant intégré CEF Chrome style. `browser cdp` ne renvoie l’endpoint Sites qu’en mode médias, après connexion manuelle. Le protocole donne alors aux agents le contrôle de la page active sans allowlist ni approbation distincte. La CLI native elle-même ne reçoit pas de commande shell libre.

## Démarrage avec peu de contexte

### Prise en charge d’un projet existant ou nouveau

Avant le travail éditorial, suivre le bootstrap et les garde-fous de [`project/AGENTS.md`](../../../project/AGENTS.md) : lire le registre et `users.md`, contrôler les identités et l’état des services, puis adapter le plan aux faits du brief. Les modèles sont des squelettes : le format, la durée, les scènes, les outils et les livrables restent propres au projet et les inconnues restent explicites. Ne jamais déduire un titre Studio depuis le sujet seul.

Pour HyperFrames Studio, le `projectId` canonique doit sélectionner l’espace de travail par défaut propre à ce projet. Le logiciel actuel ne transmet pas encore ce contexte à l’écran intégré; cette exigence n’est donc pas vérifiable avec le parcours CLI existant. Suivre l’état de l’intégration décrit dans [`07 — logiciel de bureau`](../../../memory/agents/07-logiciel-de-bureau.md) et ne pas signaler l’espace comme initialisé tant que le sélecteur n’a pas chargé le bon projet.

La direction du produit, la première tranche intégrée au shell et les portes encore ouvertes sont décrites dans le [plan Desktop à deux interfaces](desktop-hybrid-plan.md) et son [rapport de validation](desktop-hybrid-validation.md). Le démarrage du serveur `/tools` depuis l’écran natif est disponible dans les sources, mais son parcours quotidien en fenêtre reste à qualifier. Les commandes ci-dessous décrivent le contrat CLI existant; l’intégration WebView n’ajoute ni commande d’agent ni approbation implicite. Ne pas créer de worktree ou de copie des sources pour exécuter ce parcours.

Tous les agents locaux peuvent utiliser le même protocole en lançant le binaire avec un outil de terminal. Après installation, son chemin est stable; les commandes sont des arguments CLI fermés et renvoient du JSON. Le chemin relatif sert uniquement au développement depuis le dépôt.

```powershell
$TrackContentCli = Join-Path $env:LOCALAPPDATA 'Programs\Track Content Desktop\native\track-content-desktop\track-content-desktop.exe'
$ProjectId = 'project-id-returned-by-context'
& $TrackContentCli --compact agent context
& $TrackContentCli --compact agent capabilities
& $TrackContentCli --compact agent capabilities motion
& $TrackContentCli --compact projects list 0 25
& $TrackContentCli --compact agent context $ProjectId
& $TrackContentCli --compact tool motion
```

Après installation ou mise à jour, vérifier avec `help` que le binaire annonce `agent context`, `agent capabilities` et `--compact`. Si ces entrées manquent, l’installation précède ce contrat agent-first; elle ne fournit pas les mêmes capacités que la source courante.

Depuis une compilation de développement, remplacer la première ligne par `$TrackContentCli = '.\native\track-content-desktop\target\debug\track-content-desktop.exe'` après compilation locale. Le contrat vise les agents qui peuvent lancer un exécutable local et lire/écrire des fichiers JSON. Les noms Codex, Claude Code, Aider, Cline, Roo Code, OpenHands, SWE-agent, Goose, Cursor Agent et Gemini CLI désignent des clients visés, pas une certification de chacun. L’agent doit voir le binaire, les fichiers du projet et la base du même profil Windows; WSL, un conteneur ou un hôte distant ne partagent pas automatiquement cet accès.

`agent context`, `projects list` et `projects show` rafraîchissent automatiquement la projection d’identités depuis `project/`, Studio/D1 et l’inventaire CapCut avant de répondre. Ils appellent le script allowlisté `project.registry-sync` sous le scheduler partagé; `projects sync` permet de demander explicitement ce même rafraîchissement. La fenêtre Desktop lance également une synchronisation au démarrage puis toutes les 60 secondes. La forme de `agent context` est définie dans [`../schemas/agent-context.v1.schema.json`](../schemas/agent-context.v1.schema.json), et celle des commandes de projet dans [`../schemas/agent-projects.v1.schema.json`](../schemas/agent-projects.v1.schema.json). Si `projects_next_offset` n’est pas nul, appeler `projects list <offset> <limit>`; la limite maximale est 100.

Cette projection porte les identités de `project/` : dossier, `projectId`, titre, `draftId`, état archivé et état de liaison CapCut vérifié à partir de l’inventaire local. Elle ne copie pas les révisions, plans, opérations ou artefacts métier dans SQLite, ne modifie pas D1 ou CapCut et n’invente pas de révision native. Quand `native_business_available` vaut `false`, l’identité est visible mais les commandes qui exigent des données métier natives restent indisponibles. Un `link_status` `blocked`, `missing` ou `archived_unavailable` doit être respecté; aucune correspondance approximative ne doit être tentée. `agent context <project-id>` sélectionne explicitement une identité; ses comptes et historique restent nuls/vides si les données métier Desktop n’existent pas. La CLI ne lit jamais implicitement le projet sélectionné dans la GUI.

Pour une vue courte du catalogue, appeler `agent capabilities`; chaque module renvoie son statut, son besoin de `project_id` et le nombre de commandes natives et de scripts qui lui sont associés. Puis appeler `agent capabilities <module-id>` pour les identifiants de scripts et les commandes natives de ce module. Le contrat JSON dédié est [`../schemas/agent-capabilities.v1.schema.json`](../schemas/agent-capabilities.v1.schema.json). La réponse porte aussi les règles d’accès local, de projet explicite et d’approbation. Les six `script_commands` sont les commandes du gestionnaire partagé.

Utiliser `tool <module-id>` lorsque l’action demande le détail métier : réglages, précontrôles, sorties et historique recensés. `available_script_ids` et `available_native_commands` décrivent les chemins catalogués; ils ne prouvent pas un parcours complet ni l’autorisation d’exécuter une écriture. Le statut `execution_status` décrit l’intégration déclarée, pas un précontrôle dynamique de l’état local. Pour les scripts, lire la décision de `scripts plan <request.json>` pour cette demande précise; les écritures et rendus protégés gardent leur reçu d’approbation Desktop.

Pour un script précis, consulter `scripts list` et `scripts plan <request.json>` afin d’obtenir son entrée, ses préconditions et la décision d’approbation. Le fait qu’un `script_id` soit listé ne rend pas un rendu ou une écriture exécutable par `scripts run`.

## Parcours d’un plan agent

1. Découvrir un projet avec `agent context` ou `projects list`; copier le `project_id` et le titre exact de la même entrée.
2. Préparer la demande selon [`../schemas/agent-request.v1.schema.json`](../schemas/agent-request.v1.schema.json), puis appeler `validate <request.json>` et `create <request.json>`.
3. Lancer `run-checks <run-id>`, puis demander une tâche prête avec `next-task <run-id> --claim <agent-id>`. Utiliser un identifiant stable par instance d’agent et l’enregistrer avec son état de travail.
4. Si cette tâche est déjà réservée, le CLI essaie la prochaine tâche indépendante disponible. Si elles sont toutes occupées, la réponse porte `ready: false` et `reason: all_ready_tasks_claimed`; attendre puis rappeler `next-task`.
5. Construire la sortie selon le `result_schema` de la tâche. Soumettre le fichier par `submit-task`; inclure `agent_id` lorsqu’un bail a été pris. La base vérifie le propriétaire du bail dans la même transaction que l’acceptation du résultat et libère ce bail après acceptation.
6. La réponse d’acceptation contient l’état, les compteurs de progression et `next_action`, sans recopier le plan entier. `next-task` fournit la suite; `show <run-id> --summary` expose l’état des tâches sans leurs grands résultats, tandis que `show <run-id>` reste disponible pour le document complet.
7. Libérer une tâche abandonnée avec `task-claim release <run-id> <task-id> <agent-id>`. Sinon, le bail expire après 15 minutes; rappeler `next-task` comme propriétaire renouvelle le bail.

Le contrat de sortie `next-task` est défini dans [`../schemas/agent-next-task.v1.schema.json`](../schemas/agent-next-task.v1.schema.json) et celui de l’acceptation dans [`../schemas/agent-task-accepted.v1.schema.json`](../schemas/agent-task-accepted.v1.schema.json). Les requêtes refusent les champs inconnus et le résultat demeure limité à 2 Mio.

## Format machine et coût de contexte

- Les réussites écrivent un objet JSON sur stdout. Les erreurs CLI écrivent un objet conforme à [`../schemas/agent-cli-error.v1.schema.json`](../schemas/agent-cli-error.v1.schema.json) sur stderr et sortent avec le code 2.
- Préfixer une commande par `--compact` retire les espaces de présentation JSON; cela réduit les octets transportés sans résumer les valeurs et ne garantit pas un gain notable en tokens. Les commandes `agent capabilities`, `show --summary`, les pages et les blocs d’artefacts économisent le contexte en renvoyant moins de champs ou d’éléments.
- `agent capabilities` renvoie un inventaire court; utiliser le mode par module avant de charger `tool <module-id>` ou le catalogue complet `tools`.
- Appeler une fiche `tool <module-id>` uniquement après le bootstrap; `agent context` ne renvoie pas les longues descriptions métier.
- Utiliser `projects list` par pages et `show --summary` quand les résultats détaillés ne sont pas requis.
- Parcourir les opérations et artefacts avec `operations page <project-id> <offset> <limit>` et `artifacts page <project-id> <offset> <limit>`; les pages sont des résumés SQL bornés à 100 éléments. Lire le détail d’une opération avec `operations show <project-id> <operation-id>`.
- `artifacts text <project-id> <artifact-id>` renvoie au plus 8192 octets à la fois pour les textes jusqu’à 4 Mio; reprendre avec `next_offset_bytes` et la même limite pour lire le reste. Les limites doivent rester entre 4 et 8192 octets et les offsets pointer au début d’un caractère UTF-8. Le schéma est [`../schemas/agent-artifact-text.v1.schema.json`](../schemas/agent-artifact-text.v1.schema.json). Pour les fichiers plus volumineux ou une copie intégrale, `artifacts export <project-id> <artifact-id> <absolute-destination>` copie sans écraser une destination existante.
- Les réponses sont bornées, mais la CLI ne calcule ni ne fixe un budget de tokens par fournisseur. Ne publier un chiffre de tokens qu’avec un tokenizer et un modèle déterminés.

Les erreurs ordinaires gardent le code stable `command_failed` et le message détaillé. Les conflits de réservation sont codés `task_claimed` avec `retryable: true`; une réservation invalide est codée `invalid_task_claim`. L’application ne prétend pas classer comme réessayables les autres erreurs tant qu’elle ne peut pas le décider avec certitude.

## Studio de montage et demandes de correction

Le Studio est la troisième section de Desktop, après Atelier natif et Outils web. Il utilise les projets canoniques existants et reste distinct de l’ancienne route web `/studio`. Un agent peut présenter un MP4 H.264/AAC, consulter les commentaires image par image, réserver un lot de corrections, présenter une nouvelle version et proposer un résultat pour chaque remarque. Seul l’utilisateur peut valider ou rouvrir une correction.

Découvrir le contrat avec `agent capabilities editing-studio` ou `tool editing-studio`. Les commandes exigent toujours un `project_id` explicite :

```powershell
& $TrackContentCli --compact editing-studio renders $ProjectId 0 25
& $TrackContentCli --compact editing-studio versions $ProjectId $RenderId 0 25
& $TrackContentCli --compact editing-studio comments $ProjectId $VersionId 0 100
& $TrackContentCli --compact editing-studio frames $ProjectId $VersionId 0 100
& $TrackContentCli --compact editing-studio corrections list $ProjectId 0 25
& $TrackContentCli --compact editing-studio corrections next $ProjectId --claim 'agent-instance-id'
```

`frames` renvoie les triplets paginés `frame_index`, `pts` et `timestamp_us` issus de l’index FFprobe de la version. Utiliser ces valeurs ensemble pour indiquer une image de vérification; le dépôt les recalcule et refuse les triplets incohérents. Les commandes de lecture vérifient que la version appartient au projet déclaré et que le média est toujours identique à son empreinte SHA-256.

Pour présenter le premier rendu, écrire une requête conforme à [`../schemas/editing-studio-present.v1.schema.json`](../schemas/editing-studio-present.v1.schema.json). Déclarer `schema_version: 1`, un `request_id` stable pour les reprises, le projet, `origin: "agent"`, `agent_id`, le SHA-256 et exactement un `artifact_id` ou un chemin local. Pour une première présentation, donner `name`; pour une nouvelle version, donner `render_id` et `expected_previous_version_id`. Les versions d’un même rendu sont numérotées sans écraser les précédentes. Une demande de correction ajoute aussi `correction_batch_id`; le bail du lot doit être actif et détenu par cet agent.

Après `corrections next`, lire `corrections show <project-id> <batch-id>` pour recevoir la copie figée de chaque remarque, avec son texte et son image de preuve. Le bail dure 15 minutes; le renouveler avec `corrections renew` pendant le travail, ou le libérer avec `corrections release` lorsqu’il est abandonné.

Avant de corriger, conserver aussi les consignes générales existantes : `projects show <project-id>` fournit le `folder_id`, puis `dossiers show <folder_id>` expose les documents canoniques, dont `users.md`. Lire ces notes et la copie figée du lot; le Studio ne remplace pas `users.md` et son export de commentaires ne le réécrit pas.

Pour une correction, présenter d’abord le nouveau MP4 lié à la demande et fondé sur sa version de départ. Puis remettre un JSON conforme à [`../schemas/editing-studio-correction-submit.v1.schema.json`](../schemas/editing-studio-correction-submit.v1.schema.json) avec `editing-studio corrections submit <result.json>`. Chaque résultat cite le `comment_id` et la `comment_revision` figés par le lot. `outcome: "corrected"` exige une explication et l’index, le PTS et le temps exacts de l’image dans la nouvelle version; `outcome: "blocked"` exige une cause. Une remise partielle libère le bail et peut être reprise par un agent, qui ne pourra traiter que les remarques sans résultat. Une réponse agent ne marque jamais une remarque comme résolue.

## Import métier D1

L’import D1 migre les identités, révisions métier, historique et liaisons présents dans une base SQLite D1 vers la base Desktop du profil courant. Sa portée est globale : il n’accepte pas de filtre par projet. Il lit le fichier source en lecture seule et n’écrit pas dans `project/` ni dans CapCut.

```powershell
& $TrackContentCli import-d1-preview 'C:\chemin\vers\d1-source.sqlite'
& $TrackContentCli import-d1-apply 'C:\chemin\vers\d1-source.sqlite' '<source_fingerprint retourné par l’aperçu>' --confirm
```

Lire l’aperçu JSON avant de décider. `source_fingerprint` est le SHA-256 de l’état inspecté; la commande d’application relit la source et refuse si son empreinte a changé. `--confirm` est obligatoire. L’application passe par l’importateur transactionnel partagé avec Desktop, conserve les conflits selon ses règles, inscrit un reçu idempotent et renvoie un rapport JSON. En cas de changement de source, relancer l’aperçu puis confirmer avec la nouvelle empreinte. La commande ne lance pas l’import à elle seule : seule la seconde ligne avec l’empreinte vérifiée et `--confirm` écrit dans Desktop.

L’import métier D1 est distinct des documents de production : Desktop lit ceux-ci directement depuis le registre canonique `project/`, sans créer une copie. L’application d’un import documentaire depuis cette source est désactivée. L’import des exports navigateur reste séparé et ne possède pas cette commande d’application CLI.

## Approbations et limites

Les commandes de consultation, précontrôle et préparation restent accessibles selon le catalogue. Les écritures protégées et rendus qui demandent une validation attendent leur reçu Desktop; aucun agent ne peut fabriquer cette approbation en modifiant une demande CLI. L’import métier D1 est l’exception explicite : il exige l’empreinte exacte de son aperçu et le drapeau `--confirm`. Une demande doit reprendre les IDs et révisions exacts retournés par l’application.

Le catalogue natif continue de suivre la parité avec les 18 modules web. Les agents doivent lire `native_status` et `available_native_commands` de `tool <module-id>` plutôt que supposer qu’une action du GUI a un équivalent CLI. La parité complète et le flux de production bout en bout restent des portes de livraison ouvertes.
