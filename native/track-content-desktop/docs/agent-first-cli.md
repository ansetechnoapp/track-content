# Contrat d’utilisation agent-first

Track Content Desktop expose une CLI locale fermée comme interface commune aux agents de code. Le binaire appelle les mêmes domaines, garde-fous et ordonnanceur que l’application graphique. Les agents n’envoient ni commande shell libre ni JavaScript à l’application.

## Démarrage avec peu de contexte

Tous les agents locaux peuvent utiliser le même protocole en lançant le binaire avec un outil de terminal. Après installation, son chemin est stable; les commandes sont des arguments CLI fermés et renvoient du JSON. Le chemin relatif sert uniquement au développement depuis le dépôt.

```powershell
$TrackContentCli = Join-Path $env:LOCALAPPDATA 'Programs\Track Content Desktop\native\track-content-desktop\track-content-desktop.exe'
$ProjectId = 'project-id-returned-by-context'
& $TrackContentCli --compact agent context
& $TrackContentCli --compact projects list 0 25
& $TrackContentCli --compact agent context $ProjectId
& $TrackContentCli --compact tool motion
```

Depuis une compilation de développement, remplacer la première ligne par `$TrackContentCli = '.\native\track-content-desktop\target\debug\track-content-desktop.exe'` après compilation locale. Les appels réels passent par le même binaire installé; aucun agent n’a besoin d’une intégration propriétaire pour Codex, Claude Code, Aider, Cline, Roo Code, OpenHands, SWE-agent, Goose, Cursor Agent ou Gemini CLI.

`agent context` donne la version de protocole, les identifiants et titres des projets (25 au plus par réponse), la liaison CapCut exacte, les statuts synthétiques des modules et les limites d’approbation. Sa forme est définie dans [`../schemas/agent-context.v1.schema.json`](../schemas/agent-context.v1.schema.json). Si `projects_next_offset` n’est pas nul, appeler `projects list <offset> <limit>`; la limite maximale est 100. `agent context <project-id>` sélectionne explicitement un projet et donne ses cinq derniers plans ainsi que le nombre d’opérations et d’artefacts. La CLI ne lit jamais implicitement le projet sélectionné dans la GUI.

Charger ensuite seulement la fiche du module concerné avec `tool <module-id>`. Elle expose ses commandes natives et leur statut. Le catalogue décrit aussi des actions qui restent à porter : la présence d’un module ne garantit pas sa disponibilité complète.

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
- Préfixer une commande par `--compact` retire les espaces de présentation. Cela réduit la taille du transport; les filtres ou résumés réduisent aussi les données renvoyées.
- Appeler une fiche `tool <module-id>` uniquement après le bootstrap; `agent context` ne renvoie pas les longues descriptions métier.
- Utiliser `projects list` par pages et `show --summary` quand les résultats détaillés ne sont pas requis.
- Parcourir les opérations et artefacts avec `operations page <project-id> <offset> <limit>` et `artifacts page <project-id> <offset> <limit>`; les pages sont des résumés SQL bornés à 100 éléments. Lire le détail d’une opération avec `operations show <project-id> <operation-id>`.
- `artifacts text <project-id> <artifact-id>` renvoie au plus 8192 octets à la fois pour les textes jusqu’à 4 Mio; reprendre avec `next_offset_bytes` et la même limite pour lire le reste. Les limites doivent rester entre 4 et 8192 octets et les offsets pointer au début d’un caractère UTF-8. Le schéma est [`../schemas/agent-artifact-text.v1.schema.json`](../schemas/agent-artifact-text.v1.schema.json). Pour les fichiers plus volumineux ou une copie intégrale, `artifacts export <project-id> <artifact-id> <absolute-destination>` copie sans écraser une destination existante.

Les erreurs ordinaires gardent le code stable `command_failed` et le message détaillé. Les conflits de réservation sont codés `task_claimed` avec `retryable: true`; une réservation invalide est codée `invalid_task_claim`. L’application ne prétend pas classer comme réessayables les autres erreurs tant qu’elle ne peut pas le décider avec certitude.

## Approbations et limites

Les commandes de consultation, précontrôle et préparation restent accessibles selon le catalogue. Les écritures protégées, rendus et imports qui demandent une validation attendent leur reçu Desktop; aucun agent ne peut fabriquer cette approbation en modifiant une demande CLI. Une demande doit reprendre les IDs et révisions exacts retournés par l’application.

Le catalogue natif continue de suivre la parité avec les 18 modules web. Les agents doivent lire `native_status` et `available_native_commands` de `tool <module-id>` plutôt que supposer qu’une action du GUI a un équivalent CLI. La parité complète et le flux de production bout en bout restent des portes de livraison ouvertes.
