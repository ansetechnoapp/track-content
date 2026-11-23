# Contrat d’utilisation agent-first

> **État au 22 novembre 2026 :** Outils web n’est pas une surface Desktop. Utiliser `/tools` en navigateur après un lancement manuel de `pnpm dev`; les commandes et le catalogue natifs restent indépendants. Les mentions ci-dessous d’un écran ou d’un démarrage Outils sont historiques.

Le [guide de pilotage live](agent-first/live-control.md) décrit le canal `desktop`, le helper CLI partagé par les agents, les événements techniques, les entrées natives et les captures. La conversation intégrée a été retirée; le Studio prépare maintenant des références de contexte locales que l’utilisateur colle lui-même dans son agent. Les commandes métier ci-dessous restent complémentaires.

## Création commune et profil partagé — 5 octobre 2026

Sur ce poste de développement, le raccourci Windows « Track Content Desktop » est activé vers un bundle versionné sous `native/track-content-desktop/target/agent-updates/<bundle-id>/`. Le helper utilise le même bundle via `latest.json`. Après un nouveau build, fermer normalement l’ancienne fenêtre et lancer le raccourci pour charger le code publié. Le bundle contient aussi le runtime CEF correspondant; `--activate` met à jour le raccourci après validation.

`projects preview-create "Titre exact"` vérifie les sources et montre le prochain dossier. `projects create "Titre exact" --confirm` réalise une création autorisée via le gestionnaire canonique, journalise la reprise et vérifie Desktop. Les faits éditoriaux connus peuvent être fournis avec `pnpm run project:dossiers -- create --title "Titre exact"` et ses options de brief. Après interruption, reprendre le même titre; le gestionnaire réutilise l’identité enregistrée et ne crée pas un autre brouillon.

Le profil commun est `%USERPROFILE%\.track-content\TrackContent\Desktop`; la CLI retourne son chemin dans `synchronization.data_dir`. L’ancien AppData peut être redirigé par Codex AppX. Les listes lisent directement `project/`, y compris quand `synchronization.verified=false`; aucun lien CapCut ne doit alors être traité comme vérifié. Les services locaux sont démarrés/attachés automatiquement. Les changements d’archive ou de liaison gardent leurs parcours dédiés, et l’import métier natif reste explicite.

La CLI native locale expose les commandes du catalogue et les opérations Desktop. Navigateur, Outils web et HyperFrames Studio sont des surfaces CEF intégrées avec profils séparés; le lecteur du Studio de montage reste en WebView2. `browser cdp` découvre les endpoints par surface : Outils et HyperFrames quand leur vue est ouverte, le navigateur CEF en mode médias, et le lecteur WebView2 quand le Studio de montage est ouvert. Le mode manuel de connexion de Sites ne publie pas CDP. Le contrôle reste lié à l’endpoint loopback de la surface indiquée; la CLI native elle-même ne reçoit pas de commande shell libre.

## Démarrage avec peu de contexte

### Prise en charge d’un projet existant ou nouveau

Avant le travail éditorial, suivre le bootstrap et les garde-fous de [`project/AGENTS.md`](../../../project/AGENTS.md) : lire le registre et `users.md`, contrôler les identités et l’état des services, puis adapter le plan aux faits du brief. Les modèles sont des squelettes : le format, la durée, les scènes, les outils et les livrables restent propres au projet et les inconnues restent explicites. Ne jamais déduire un titre Studio depuis le sujet seul.

Pour HyperFrames Studio, le `projectId` canonique détermine le dossier et le port de l’espace; le démarrage contrôle aussi l’identité exposée par `/__hyperframes_config`. L’espace n’est créé que par l’action explicite **Démarrer**. Ne le signale pas comme initialisé si la vérification du projet actif échoue; voir [`07 — logiciel de bureau`](../../../memory/agents/07-logiciel-de-bureau.md).

La direction du produit et les portes de qualification restantes sont décrites dans le [plan Desktop à deux interfaces](desktop-hybrid-plan.md) et son [rapport de validation](desktop-hybrid-validation.md). Les vues `/tools` et HyperFrames sont maintenant rendues par CEF dans Navigateur; leur fonctionnement réel dans une fenêtre reconstruite reste à qualifier. L’intégration ne crée ni commande d’agent ni approbation implicite. Ne pas créer de worktree ou de copie des sources pour exécuter ce parcours.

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

### Construire une composition dans Timeline

Pour continuer des découpes à partir des premiers exemples de l’utilisateur, appliquer le [parcours agent-first de découpe](timeline-cutting-workflow.md) : il définit l’analyse des exemples, la vérification des images et du son, la conversion en temps timeline, le lot atomique et la relecture des frontières. Quand le bundle partagé contient `workflow.kind: continue_timeline_cuts`, l’utilisateur a déjà choisi ce parcours; lis les chemins fournis, traite les IDs exemples/cibles du manifeste, applique les coupes pertinentes et ne t’arrête pas à des suggestions.

Pour obtenir des repères de changements visuels sur un clip vidéo natif, appeler `editing-studio timeline cut-candidates <request.json>` avec `project_id`, `composition_id`, `expected_revision` et `clip_id`. Cette commande est en lecture seule; elle analyse le média local de la composition et renvoie au plus 200 candidats. Elle ne déduit pas l’intention éditoriale et ne remplace pas l’examen des images/sons autour des exemples.

La commande `editing-studio timeline` pilote la composition persistée, sans coordonnées d’écran. Lire la révision avant une mutation, puis transmettre un lot `timeline edit` avec `project_id`, `composition_id` et `expected_revision`. Pour chaque `split` vidéo, inclure `expected_asset_hashes` (ID média → SHA-256 du manifeste ou de `timeline show`); le CLI compare ces valeurs aux assets et aux fichiers locaux avant l’édition. Les opérations sont vérifiées ensemble et enregistrées dans une seule transaction. En cas de conflit, relire `timeline show` puis reconstruire le lot avec la nouvelle révision.

Les commandes ont des rôles distincts : `media list/search <project-id>` sert à trouver les vidéos, images et sons du projet; `editing-studio renders/versions` sert à revoir et comparer les montages déjà rendus; `editing-studio text-audio capabilities` décrit les six recettes à appliquer à une composition; les catalogues `motion` restent des modèles séparés. Ne décris jamais un rendu, une recette ou un modèle Motion comme un média déjà insérable dans Timeline.

Pour une voix générée par un agent, découvrir les scripts avec `scripts list`, puis utiliser `scripts plan <request.json>` avec `audio.tts-preflight` et `audio.tts-generate` pour Edge, ou `audio.gemini-tts` pour l’API Gemini. Le registre décrit leurs paramètres et leurs autorisations; le précontrôle Gemini `dryRun=true` ne prouve pas l’accès au service. Le résultat Gemini est un WAV sans repères mot à mot. Respecter les étapes d’écoute et de validation de la politique vocale avant la narration complète et son insertion.

La commande historique `audio.capcut-sync-apply` vérifie le fichier et demande une confirmation Desktop, mais ne vérifie pas elle-même une décision d’écoute approuvée liée à l’artefact ni le but narration. L’agent doit établir ces deux faits avant de l’utiliser; voir [le guide de production](../../../tools/video-production/README.md#synchronisation-dune-narration-edge-tts-dans-capcut-desktop--ancien-parcours-natif-archivé). Une garde persistée dans ce service reste à créer.

Pour inscrire un WAV local approuvé absent du catalogue, lire `media list <project-id>`, conserver la liste complète et sa `revision`, ajouter un enregistrement audio dont `sourceRef` est le chemin absolu du WAV, puis préparer une requête conforme à [`media-catalog-request.v1.schema.json`](../schemas/media-catalog-request.v1.schema.json). Lancer `media validate <request.json>`, puis `media save <request.json>`. **Le tableau `media` représente tout le catalogue : ne pas envoyer uniquement le nouveau fichier**, ce qui retirerait les autres entrées persistées. Relire le catalogue et la composition après enregistrement, puis utiliser `timeline insert-media` comme ci-dessous avec `audio_kind: "voiceover"` et la piste voulue. La chaîne Gemini complète n’a pas encore été qualifiée par un essai de bout en bout.

Pour placer un média du catalogue dans une composition existante, relève son `media_id` et la révision du catalogue avec `media list` ou `media search`, puis la révision de composition avec `timeline show`. `editing-studio timeline insert-media <request.json>` copie le fichier source dans les médias de la composition et crée un clip sur une piste existante. L’insertion exige les deux révisions : `expected_revision` pour la composition et `expected_media_revision` pour le catalogue. Le `sourceRef` doit pointer vers un fichier local absolu existant; les entrées de workflow qui ne possèdent qu’un identifiant ne sont pas importables. Les vidéos doivent être des MP4 H.264; leurs pistes audio intégrées doivent être AAC. Les images acceptées sont JPG, PNG et WEBP. Une image exige une durée `duration_us`; pour une vidéo ou un audio, omettre `duration_us` conserve le reste de la source, avec une durée de timeline ajustée par `playback_rate` pour la vidéo. Pour un fichier audio séparé, `audio_kind` peut valoir `voiceover`, `music` ou `effect`; `gain` va de 0 à 4. `start_us` omis place le clip à la fin de la composition; `track_id` omis choisit la première piste.

```json
{
  "project_id": "project-id",
  "composition_id": "composition-id",
  "expected_revision": 12,
  "expected_media_revision": 7,
  "media_id": "desktop-asset:media-id",
  "track_id": "track-1",
  "start_us": 5000000,
  "source_in_us": 1000000
}
```

Pour ralentir ou accélérer une vidéo, ajoute une opération `set_playback_rate` dans `timeline edit`. La vitesse est un multiplicateur de `0.25` à `4.0`; `0.5` lit deux fois plus lentement et double la durée sur la timeline, tandis que `2.0` lit deux fois plus vite et divise la durée par deux. L’opération garde le même début et la même fin dans la source. Le son intégré à la vidéo suit sa vitesse avec conservation de hauteur; les clips audio séparés gardent leur propre timing et leur vitesse actuelle. Le passage est aperçu et exporté à cette vitesse.

```json
{
  "project_id": "project-id",
  "composition_id": "composition-id",
  "expected_revision": 13,
  "operations": [
    {"action":"set_playback_rate","clip_id":"video-clip-id","playback_rate":0.5}
  ]
}
```

`add_track` crée un calque avec un identifiant choisi par l’agent; il l’ajoute en bas de la liste et au premier plan du rendu. `rename_track` et `move_track` organisent l’ordre. `move_track.index` est l’index de ligne, à partir de zéro : l’index 0 est en haut de la timeline et les index plus élevés passent devant dans le rendu. `set_clip_track` place un clip sur un calque existant. `set_keyframe` crée ou remplace la clé définie par `clip_id + property + frame`; `remove_keyframe` retire ce couple. `frame` est un index entier démarrant à zéro, relatif au début du clip. Les bornes des clips restent exprimées en microsecondes. Les propriétés animables visuelles sont `position_x`, `position_y`, `scale_x`, `scale_y`, `rotation_degrees` et `opacity`. Le volume et les fondus audio restent réglés par leurs contrôles existants; l’animation audio n’est pas incluse dans cette tranche. L’interpolation visuelle est `hold`, `linear` ou `cubic_bezier`; ses poignées exigent `x1/x2` entre 0 et 1 et `y1/y2` entre -8 et 8.

```json
{
  "project_id": "project-id",
  "composition_id": "composition-id",
  "expected_revision": 12,
  "operations": [
    {"action":"add_track","track_id":"layer-title","name":"Titre principal"},
    {"action":"set_clip_track","clip_id":"title-clip-id","track_id":"layer-title"},
    {"action":"set_keyframe","clip_id":"title-clip-id","property":"opacity","frame":0,"value":0,"interpolation":{"kind":"cubic_bezier","x1":0.25,"y1":0.1,"x2":0.25,"y2":1}},
    {"action":"set_keyframe","clip_id":"title-clip-id","property":"opacity","frame":18,"value":1,"interpolation":{"kind":"linear"}}
  ]
}
```

Le même manifeste de clés et la même évaluation Bézier alimentent l’aperçu natif et l’export du Studio. Les clips vidéo actifs de calques distincts sont composités simultanément dans l’ordre des calques; deux clips vidéo ne peuvent pas se chevaucher sur le même calque. Les clips image et texte peuvent se superposer. Les clés animées portent sur les propriétés visuelles des clips; l’animation du volume audio reste hors de cette tranche.

### Atelier **Texte & audio**

La finalité motion design, la méthode de recherche et les huit cas d’entrée (aucune ressource, texte, audio, vidéo et leurs combinaisons) sont définis dans [11 — Motion design](../../../memory/agents/11-motion-design.md). Dans cette étape, l’agent s’inspire de réalisations observées, conçoit des textes graphiques originaux et les prépare sous forme de clips éditables pour les étapes de montage ultérieures. Cette section CLI expose les opérations qui réalisent ce travail; elle ne transforme pas l’atelier en générateur de sous-titres. Elle ne transcrit pas automatiquement un fichier audio : fournir le texte ou utiliser un outil distinct, puis vérifier la transcription. `text-audio capabilities` décrit séparément les clips texte et les éléments motion selon le moteur. Les cinq types génériques d’éléments motion s’affichent dans l’aperçu Pixi; l’export final Pixi refuse une composition qui en contient. Le runner HyperFrames est raccordé à l’aperçu et à l’export, mais la qualification visuelle de compositions représentatives reste à faire. Les clips texte stylés et animés sont une voie distincte. Vérifier le moteur choisi et les capacités qu’il annonce avant de promettre un export.

Le catalogue créatif général décrit des directions et des démos; celles-ci ne sont pas des scènes exécutables et ne remplacent ni l’observation des références ni le travail de conception. L’onglet **Effects** présente les effets de texte animés disponibles dans le moteur : mot cinétique 2D, carte encadrée et liste séquencée. L’utilisateur choisit la cible, prévisualise dans le lecteur partagé, puis applique explicitement. `text-audio capabilities` expose les contrats `motion_template_catalog` et `motion_template_guide_markdown` utilisés par l’agent. Ces effets ne promettent ni annotation sur sujet filmé, ni texte 3D, ni export HyperFrames qualifié; ils ne dispensent pas de la recherche de références ni de la direction artistique. L’onglet **Skills** reste un catalogue distinct de propositions à demander à l’agent.

`text-audio propose` reste un parcours spécialisé : il part d’un `passage_id` existant. Le nombre de partitions vient de la longueur de `request.proposals` et peut varier de 1 à 16 selon la demande; chaque partition représente une proposition complète, pas une plage du temps. Les aperçus sont rendus en série. Après le choix, `editing-studio text-audio retain-proposal <set-id> <proposal-id>` garde une seule partition et écarte les autres; `apply-proposal` applique le choix et écarte aussi les alternatives; `discard-proposal <set-id>` retire l’ensemble actif. Les aperçus supprimés sont nettoyés après vérification de leur reçu de rendu.

Pour un texte autonome sans passage, `apply_motion_template` accepte un texte et un minutage explicite; l’agent peut aussi créer ou modifier les clips via `add_text_clip` / `update_text_clip`, puis régler le traitement et les animations.

`editing-studio text-audio capabilities` renvoie le contrat versionné, le catalogue des opérations, leurs limites, les six recettes, le catalogue des trois modèles de texte animé, son guide Markdown et des exemples JSON. Lire d’abord ces deux champs pour choisir un modèle et construire `apply_motion_template`. Lire ensuite `editing-studio timeline list <project-id>` puis `timeline show <project-id> <composition-id>` pour choisir la composition et relever sa révision. `text-audio show <project-id> <composition-id> [offset limit [script-offset script-limit]]` retourne le script, ses passages, les groupes et mots, les minutages, les liens vers les clips, les traitements, les animations, le son, les notes de revue et le curseur commun. Les listes utilisent `offset` et `limit`; le script est renvoyé par tranches indépendantes, avec 12 000 caractères par défaut et 50 000 au maximum. `script_page` indique le décalage en points de code Unicode, le total et `has_more`; relancer avec le prochain décalage pour lire le texte complet sans couper un accent ou un emoji.

Le résultat `show` inclut `script_sync.mode` : `timeline_sources`, `legacy_passage_source` ou `manual`. En mode `timeline_sources`, Script assemble chronologiquement les `TextClip.text` et les `AudioClip.narration_text` non vides des clips `Voiceover`, toutes pistes confondues. `set_script` met à jour la source correspondante sans modifier son clip, sa piste ou son timecode; les changements effectués dans la timeline mettent à jour la projection. `set_script_timeline_sync` active ce mode et déconnecte la source legacy sans toucher aux `TextPassage` déjà présents. `set_passage_source_track` reste une opération CLI legacy; l’interface **Texte** ne l’emploie pas.

Le champ `text_audio.passage_source_track_id` appartient à l’ancien flux qui associe une piste aux `TextPassage`. `set_passage_source_track` permet encore de choisir une piste spécifique (ex. `track-1`), toutes les pistes texte (`*all*`) ou `null` pour revenir au Script manuel dans ce flux legacy. L’interface **Texte** déconnecte ce champ à son ouverture et utilise plutôt la projection `timeline_sources`; elle ne crée ni ne modifie des passages. Un clip voix sans `narration_text` n’est pas transcrit depuis son onde sonore. Whisper reste un parcours distinct; une correction de texte dans Script ne remplace pas la voix enregistrée.

Procéder dans cet ordre, en gardant la révision déclarée par `show` :

1. **Comprendre les sources et la direction.** Reprendre le brief, les validations et les références observées selon la méthode de [11 — Motion design](../../../memory/agents/11-motion-design.md); parcourir les clips et les moments concernés, puis lire le script et les passages s’ils existent. Définir le message, le point d’attention, le placement et les mots ou groupes utiles; distinguer texte graphique, titre, narration et sous-titre. Vérifier aussi l’ordre des pistes : un calque vidéo placé au-dessus de **Texte graphique** peut cacher les clips texte pendant le recouvrement. Un script ou un passage seul n’est pas un rendu visuel. Les identifiants de passage et de mot sont stables; conserver ceux qui restent valides. Une modification de script préserve les passages retrouvés sans ambiguïté et signale les sources modifiées ou ambiguës.
2. **Caler.** Donner les temps exacts en microsecondes avec `timing_source: "imported"` lorsqu’ils viennent du média, d’une transcription ou d’une écoute. Un temps estimé doit porter `"estimated"` et sera signalé par `check`; il ne doit pas être présenté comme confirmé. Le tableau de tokens accepte les mots ponctués et les groupes nommés.
3. **Composer.** Envoyer les décisions en un lot `edit` avec `schema_version`, `project_id`, `composition_id`, `expected_revision` et `operations`. Pour des clips rattachés au script, utiliser `upsert_passage`, `set_treatment`, `set_decoration` et `set_animations`; pour une composition typographique autonome, créer ou mettre à jour les clips texte directement. Les décorations pointent vers des IDs de mots; les cadres mesurent le texte réellement rendu, même sur plusieurs lignes. Un changement de police, largeur ou position reste dans le traitement du clip lié. Si un calque vidéo recouvre le texte, déplacer **Texte graphique** au-dessus des calques d’image avec `timeline edit` puis relire la composition.
4. **Animer.** Traduire la direction choisie en gestes et clés éditables; une recette peut aider à régler le mécanisme, mais ne choisit pas l’intention ni le style. Les clés du bloc sont relatives au début du clip; celles d’un groupe commencent au premier mot minuté du groupe; celles d’un mot commencent à son propre `start_us`. Le moteur ajoute ces animations locales aux transformations du bloc. Utiliser `word_reveal` ou `word_emphasis` peut cibler plusieurs mots, et `group_reveal` plusieurs groupes. Garder une entrée lisible, un maintien stable et une sortie quand le plan l’exige.
5. **Utiliser le son comme repère, si utile.** La voix, la musique et les effets peuvent aider à choisir un accent ou un temps de mouvement. Ne pas réaliser automatiquement une transcription, une narration complète ou un mix audio dans cette étape. Modifier le gain, les fondus, l’atténuation ou l’ancrage d’un effet seulement si c’est demandé ou nécessaire à la mise en scène retenue; `offset_us` permet alors un léger décalage relatif et l’effet suit les changements de minutage de sa cible. Écouter le résultat dans la vue **Texte & audio** du Studio Desktop.
6. **Inspecter et corriger.** Appeler `check` après chaque lot; corriger les erreurs et traiter les avertissements de timings estimés, de liens absents, de dérive des clips, de chevauchement et de lecture courte. Un déplacement, trim, coupe ou suppression de clip lié marque le passage « À revoir » jusqu’à une revue explicite, même si les plages se recouvrent encore. Les débordements/collisions visuelles sont des estimations statiques à 0,62 em moyen par caractère, sans mesure de police PixiJS ni de frame animée; confirmer sur une frame rendue. Pour borner le coût de revue, le contrôle s’arrête après 50 000 paires ou 250 collisions estimées et ajoute un diagnostic explicite si le résultat est incomplet. Le diagnostic automatique n’est pas une validation artistique. Relire `show` après sauvegarde : la révision a progressé d’une unité et l’interface la reprend depuis le même document.
7. **Enregistrer la revue.** Envoyer `review <request.json>` avec `expected_revision` courant et `record.revision` égal exactement à la révision examinée. Ajouter des observations et problèmes; l’agent ne transforme jamais un contrôle structurel en avis artistique.
8. **Passer le relais au montage.** Noter l’ID de composition et sa révision, les IDs et pistes des clips texte concernés, leur fonction, leurs références et principes adaptés, les temps et sources d’ancrage, les estimations encore ouvertes et les limites de rendu connues. Garder les éléments graphiques séparés et modifiables pour que l’agent suivant puisse ajuster leur placement, leur durée ou leur contenu sans refaire la conception.

Chaque lot est validé en mémoire puis sauvegardé avec contrôle de révision dans une seule mise à jour. En cas de conflit, relire `show` et rebâtir le lot depuis la nouvelle version. `undo`/`redo` dans l’interface utilise les mêmes mutations de composition.

`editing-studio text-audio preview <request.json>` attend une session Desktop connectée au projet et à la composition exacts. Le rendu PixiJS/WebGL 2/WebCodecs utilise par défaut la cible CEF windowless `CanvasRenderer`, distincte d’Outils et du lecteur Studio WebView2. Aucun contexte de page Outils, `projectId` dans son URL ou rafraîchissement n’est requis. Au démarrage, le runtime doit annoncer `offscreen_renderer: true`; sinon la commande échoue clairement. Le runner acquiert un bail lié au projet/run, vérifie la cible DevTools exacte, n’autorise que l’URL loopback du run, puis libère le bail après retour confirmé au slot caché. Pour diagnostic de compatibilité uniquement, `TRACK_CONTENT_CEF_RENDER_MODE=tools_iframe` sélectionne l’ancien parcours; définir la variable avant le lancement du Desktop et du runner. Le reçu lie le projet, la composition, la révision, le run, le mode et la visibilité. PixiJS/WebGL 2 vérifie la prise en charge du profil H.264 Baseline Annex B par WebCodecs dans la surface exacte, puis encode les images avec leurs horodatages. Une surface sans encodeur compatible échoue au préflight sans repli VP8. FFmpeg embarqué copie le flux H.264 lors du mux MP4, prépare le mix audio AAC et vérifie la cadence, le compte des images, le décodage et le reçu. La plage dure de 1 à 30 secondes et peut cibler jusqu’à 120 instants. Le rapport et les fichiers restent dans `editing-studio/<project>/compositions/<composition>/previews/<run-id>/`; ce résultat temporaire n’est pas ajouté à la bibliothèque **Rendus**. Le progrès, l’annulation et les changements de contexte restent gérés par le Desktop. Une fermeture de session ou un changement de projet/révision empêche l’adoption du résultat. Révéler la vue `text_audio_workbench` avec `desktop command` pour inspecter et écouter le passage dans le Studio; `montage_video` et `timeline` ouvrent des éditeurs distincts sur la composition synchronisée. `check` ne présente les niveaux EBU R128 comme globaux qu’après un export complet terminé correspondant à la révision exacte. Le rapport d’un preview partiel conserve la mesure de sa propre plage.

`render_engine` est un choix persistant de la Composition : `pixi_webcodecs` reste le défaut, et `hyperframes` envoie le même manifeste schéma 8 au runner `tools/studio-hyperframes-composition-render.mjs`. Le sélecteur n’est pas un mécanisme de repli : si le moteur demandé est absent, incompatible ou échoue, le rendu échoue et la composition conserve son moteur. HyperFrames utilise uniquement le runtime Desktop 0.8.41, `hyperframes check`, puis `hyperframes render`; son MP4 est muxé localement en H.264/AAC et contrôlé par FFprobe. Ses aperçus sont plafonnés à 360/450/540 px sur le côté court selon le profil de coût, à 30 secondes et 120 instants; le moteur refuse la vitesse vidéo variable, plus de 48 sources audio, plus de 128 éléments motion ou plus de 4 000 clés. Les assets locaux sont vérifiés par chemin et SHA-256. Le chemin est intégré au dispatcher, mais sa qualification installée et sa revue visuelle restent une étape séparée.

**Qualification historique au 27 octobre 2026 :** un preview CLI réel a terminé pour la composition utilisateur `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, révision 54, par l’ancienne iframe dans la page Outils. Ce résultat qualifie le chemin par défaut conservé, pas la cible OSR. La preuve native après audit utilise une fixture synthétique et un profil temporaire isolé; les captures grand écran et compacte, le hash du binaire de diagnostic, les résultats corrigés (542 tests Rust réussis, 3 ignorés; Node 25/25) et les limites sont consignés dans le [rapport visuel post-build](../../../design/native-desktop-mockups/studio-text-audio-workbench-2026-10-27/post-build/audit-2026-10-27/README.md). Le helper OSR protocole 7 a été compilé en staging, mais le Desktop ne l’a pas encore intégré et aucun rendu OSR live n’a été exercé.

**Qualification OSR au 2 novembre 2026 :** le Desktop et le runtime protocole 8 sont compilés dans le bundle staging `1aba85c63cb9651d9882dee4b96e99c4dd3344720c82a82d0ff5c115c26d9481`. Le mode OSR est le défaut; `tools_iframe` est une compatibilité explicite. Les smokes `work/o22/report.json` et `work/o23/report.json` valident chacun le preview Studio, le rendu générique, l’audio AAC stéréo, 240 images, le décodage intégral, la fenêtre minimisée et le nettoyage (24 contrôles chacun). 54 tests JavaScript et 745 tests Rust Desktop passent (4 ignorés). La suite de tests propre au helper CEF reste non exécutée faute de CMake présent ici; le bundle et les smokes live utilisent le runtime CEF compilé livré.

La composition contrôlée n’a pas de script, passage d’atelier ni effet sonore distinct; elle est restée propre à la révision 54 et n’a subi aucune mutation CLI. Les diagnostics `check` y renvoient zéro erreur et zéro avertissement, avec `audio_measurement: null` parce qu’aucun export complet de cette révision n’existe. Le rapport du preview de 6 s mesure `-70 LUFS`, sans true peak exploitable; cela ne vaut ni niveau global de la composition, ni diagnostic artistique, ni validation de mix. Le scénario regroupant animation mot à mot, cadre ancré et effet synchronisé n’a pas encore été exercé de bout en bout sur une fixture isolée. Les tests ciblés couvrent séparément ces opérations et traitements.

### Importer les recommandations de **Visuels du script**

Un agent peut déposer un lot additif de propositions dans le document canonique d’un projet avec `editing-studio script-visuals import <request.json>`. L’import exige un document existant et sa révision exacte; il ne lit jamais la sélection de projet de la GUI. Le schéma fermé v1 se trouve dans [`schemas/script-visual-agent-import.v1.schema.json`](../schemas/script-visual-agent-import.v1.schema.json), et le catalogue natif du Studio décrit les limites et les règles de la commande.

Le JSON porte `schema_version: 1`, `project_id`, `expected_revision`, un `request_id` UUID, au moins un candidat, puis éventuellement des passages et des placements. Le fichier est limité à 2 Mio, 100 candidats, 100 passages et 200 placements. Les IDs importés doivent être nouveaux. Un passage doit reprendre exactement une plage du script canonique selon ses offsets Unicode; un candidat référence uniquement des IDs de passages présents. Les temps de passage et d’annotation mot sont des microsecondes facultatives; une annotation minutée exige les deux bornes du mot et du passage. Le CLI classe tout minutage de passage importé comme estimé et à revoir. La validation finale du document contrôle aussi toutes les plages, les liens, les types de médias et les durées.

L’origine de chaque candidat est fixée à `agent`; son `recommendation_role` doit être `recommended` ou `alternative`, et le lot comprend au moins une recommandation principale. Pour un candidat média apporté par l’agent, le transfert est bloqué sans `declared_use: "own_or_licensed"`. Cette valeur n’est conservée que si le média local et son SHA-256 sont vérifiés et que `provider`, `creator` et `license` sont présents; elle enregistre une déclaration de métadonnées fournie par l’agent, pas une confirmation utilisateur ni une certification juridique. Les placements arrivent à l’état `proposed` par défaut. `auto_approve: true` est facultatif et n’approuve que les médias transférables ainsi vérifiés, liés à des passages minutés dont l’union exacte couvre le placement sans autre revue en attente. Le statut `timing_needs_review` est indépendant : des bornes exactement couvertes peuvent lever cette revue sans approuver le placement. Aucun transfert n’est effectué par la commande d’import.

Pour un média local, fournir un chemin absolu sous `medias/<folderId>` et le SHA-256 attendu. Le CLI résout le chemin, refuse les liens qui sortent du dossier média canonique, exige un fichier régulier, borne les images à 32 Mio et les vidéos à 512 Mio, puis recalcule et compare l’empreinte. Il sonde aussi le fichier local avec les mêmes contrôles de format, codec et métadonnées que l’import du montage. Les champs de dimensions, durée et cadence envoyés par l’agent sont indicatifs : les valeurs sondées deviennent celles du candidat, y compris le numérateur et le dénominateur exacts de la cadence vidéo. Un identifiant `request_id` répété avec le même contenu structuré normalisé renvoie le reçu précédent; sa réutilisation avec un autre contenu échoue. La sauvegarde du document et le reçu d’idempotence sont atomiques et protégés par la même révision optimiste.

```powershell
track-content-desktop.exe editing-studio script-visuals import '.\script-visual-recommendations.json'
```

Le lot `transfer-all` précontrôle les placements approuvés et les affiche par placement avec leur motif d’inéligibilité éventuel. Par défaut, la commande est en lecture seule. Elle exige `--track-id`; si le projet a plusieurs montages, elle exige aussi `--composition-id`. La sortie JSON inclut `transferred_count`, `failed_count` et `operation_ids` pour le lot confirmé, ainsi qu’un résumé des placements éligibles, déjà transférés et inéligibles.

```powershell
track-content-desktop.exe editing-studio script-visuals transfer-all '<project-id>' --track-id track-1
track-content-desktop.exe editing-studio script-visuals transfer-all '<project-id>' --track-id track-1 --composition-id '<composition-id>' --confirm
```

Seule la seconde forme peut muter le montage. Les placements éligibles sont transférés séquentiellement; le JSON renvoie un reçu par réussite et un résultat par placement en cas d’échec partiel. Le CLI recharge la composition avant chaque transfert et revérifie les empreintes, les droits déclarés, l’approbation, les bornes minutées, la révision du document, la piste visible et déverrouillée, et les collisions de clips.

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
