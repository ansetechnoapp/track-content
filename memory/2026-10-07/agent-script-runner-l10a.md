# L10 — Cycle de vie du runner et autorisations des scripts

## Constats et causes

L’audit a relevé deux défauts de fiabilité dans le runner local. `executeRun` pouvait rejeter après le passage à `running`, parce que la première sauvegarde se trouvait avant sa zone `try/finally`; l’appelant détaché ne consommait pas ce rejet. Le CLI attendait ensuite sans limite et chaque consultation du run pouvait elle-même rester bloquée.

La revue des surfaces a aussi montré que Web, CLI et Desktop appliquaient des contrôles distincts. Le Web lançait depuis une route protégée par session/origine et par un bouton explicite; le CLI bloquait les actions nécessitant approbation humaine; Desktop liait sa confirmation au plan, au projet et aux entrées. Enfin, quatre anciennes commandes CapCut acceptaient des chemins ou manifestes arbitraires sans vérifier l’identité canonique du projet et du brouillon.

Ces constats proviennent du code et des tests locaux. Ils ne prouvent pas qu’une perte de journal ou un contournement s’est produit en production.

## Pratiques générales retenues

| Pratique | Pourquoi elle s’applique | Sources |
|---|---|---|
| Gérer chaque promesse de tâche détachée au point de lancement; ne pas compter sur un gestionnaire global de rejet pour réparer son état métier. | Le runner répond immédiatement avec un `runId`, puis exécute le travail hors de la requête; un rejet doit se traduire en état observé et en diagnostic. | [Node.js — `unhandledRejection`](https://nodejs.org/api/process.html#event-unhandledrejection), [Node.js — erreurs et causes](https://nodejs.org/download/release/v22.18.0/docs/api/errors.html) |
| Sérialiser les modifications de fichiers concurrents et écrire un remplacement atomique. | Un même journal reçoit plusieurs snapshots pendant les transitions; les opérations doivent conserver leur ordre et éviter un JSON partiel si le processus s’arrête pendant une écriture. | [Node.js — API `fs/promises`](https://nodejs.org/api/fs.html#fs-promises-api) |
| Borner séparément le délai global de l’opération et la durée de chaque appel d’observation. | Le terminal attend un service local : le délai de run et celui de la lecture HTTP/fichier ont des causes différentes et demandent des messages différents. | [AWS Well-Architected — délais d’expiration client](https://docs.aws.amazon.com/wellarchitected/latest/framework/rel_mitigate_interaction_failure_client_timeouts.html), [Node.js — `AbortSignal.timeout`](https://nodejs.org/api/globals.html#static-method-abortsignaltimeoutdelay) |
| Limiter les tentatives et augmenter progressivement l’intervalle de polling avec un jitter borné. | Des consultations fréquentes n’accélèrent pas un processus long; une progression bornée réduit la charge. Le jitter disperse plusieurs CLI locaux qui attendent en parallèle. | [AWS Well-Architected — limiter les retries](https://docs.aws.amazon.com/wellarchitected/latest/framework/rel_mitigate_interaction_failure_limit_retries.html), [Marc Brooker — exponential backoff and jitter](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/), [Node.js — timers](https://nodejs.org/api/timers.html#timers-promises-api) |
| Séparer l’attente du client de l’exécution durable et exposer un identifiant de statut reprenable. | Si le terminal s’arrête d’attendre, le job doit rester consultable au lieu d’être implicitement annulé; un `runId` et une commande de statut rendent cette reprise utilisable. | [Microsoft Learn — long-running operations](https://learn.microsoft.com/en-us/rest/api/fabric/articles/long-running-operation) |
| Pour qu’un délai CLI libère réellement le terminal, transférer l’exécution à un processus propriétaire indépendant; `unref()` seul ne remplace pas le cycle de vie, la persistance ou les baux. | Le runner natif conservait un processus enfant et ses flux référencés après la fin du polling; le worker détaché persiste l’état et maintient les leases pendant l’exécution. | [Microsoft Learn — long-running operations](https://learn.microsoft.com/en-us/rest/api/fabric/articles/long-running-operation), [Node.js — `ChildProcess.unref`](https://nodejs.org/api/child_process.html#subprocessunref) |

## Décisions propres à Track Content

| Surface | Règle retenue |
|---|---|
| Web `/tools` | Une session authentifiée, une origine valide, un projet détenu et le clic explicite de démarrage autorisent les scripts compatibles Web. Les scripts `desktopApprovalOnly` restent refusés par le runner. |
| CLI | Les scripts d’écriture et de rendu soumis à approbation restent bloqués, y compris si l’appelant change son propriétaire local. `--dry-run` reste une prévisualisation, sans autoriser une action réelle. |
| Desktop | Le plan et les entrées doivent correspondre au moment de la confirmation; le reçu est lié au script, au projet et à l’empreinte des entrées, expire après dix minutes et est consommé une fois. |
| Exceptions d’approbation générale | `project.registry-sync` uniquement en maintenance automatique sous verrou; `audio.voice-narration` uniquement après l’événement de revue vocale approuvé que le script vérifie lui-même. |
| CapCut historique | `capcut.split-apply`, `capcut.remove-apply`, `capcut.production-export` et `capcut.overlay-insert` restent désactivés sur Web, CLI et Desktop jusqu’à validation de la liaison canonique `projectId`/`draftId`. Le plan consultatif CLI reste lisible; aucun chemin arbitraire ne doit être exécuté. |
| Persistance | Les snapshots sont capturés à l’appel, mis en file par chemin de run, écrits dans un fichier temporaire puis renommés. Un échec de la sauvegarde terminale transforme le run en `failed`, conserve la cause et tente une seconde sauvegarde; si elle échoue également, le diagnostic contient le `runId` et part sur stderr. |
| Attente CLI | Délai global de 45 minutes par défaut, réglable jusqu’à 24 heures; une lecture de statut a une limite de 5 secondes. L’intervalle de base croît de 250 ms jusqu’à 2 s avec jitter borné entre 50 et 100 % de cette base. Un timeout n’annule pas le run; le message fournit `pnpm run agent:scripts -- status <runId> --project-id <id>`. |
| Propriété du run CLI | Le CLI délègue aussi bien en mode autonome qu’en mode `/tools` partagé à un processus Node détaché; celui-ci crée le run, garde la propriété du PID et des baux, et écrit les snapshots. Le parent ferme ses pipes après l’accusé `{run}` puis ne fait que consulter l’état. En mode partagé, CLI et service Web utilisent `desktopDataRoot()/agent-script-runs`; le runner recharge le snapshot disque quand il n’a pas lui-même le contrôleur actif. |

Le remplacement de fichier est atomique pour la visibilité normale du système de fichiers; la validation ne démontre pas la durabilité après une panne électrique (aucun `fsync` du fichier et du répertoire n’est ajouté). Le journal durable et la reprise restent dépendants de la disponibilité du stockage local. Une annulation déposée après la terminalisation peut laisser un petit marqueur `.cancel` orphelin; il ne réécrit ni ne change l’état du run.

## Réalisation

- Le cycle `executeRun` comprend maintenant l’initialisation et la première persistance dans son `try/finally`; le timer, le contrôleur et l’identifiant actif sont nettoyés à la sortie.
- Les échecs de la promesse détachée sont consommés par le lancement; la sauvegarde initiale du run en file échoue sans conserver une entrée cache active.
- `getAgentScriptRun` accepte un `AbortSignal`; l’attente CLI borne l’appel de statut et l’attente totale, puis fournit une commande `status` reprenable.
- Le CLI lance `tools/agent-script-run-worker.mjs` détaché. Le worker appelle le cycle de vie normal et persiste le PID propriétaire; la fermeture des pipes côté parent permet à celui-ci de sortir après son timeout sans arrêter le run. `tools/dev-local.mjs` configure le même dossier partagé que le CLI en mode `/tools`.
- La lecture d’état recharge le snapshot pour les runs non contrôlés par le processus courant; un test subprocess confirme qu’un état terminal écrit ailleurs remplace le cache `running`.
- L’annulation d’un run possédé par un autre processus n’écrit plus sa copie mémoire du snapshot : elle dépose le marqueur, puis relit l’état. Cela empêche le dernier écrivain d’écraser `completed` par un ancien `running`; le propriétaire du run journalise et applique le signal.
- `executionDisabledReason` filtre les scripts non exécutables du catalogue Web/Desktop et les bloque dans le runner, y compris en mode `dry-run`.
- L’entrée Web documente la règle de démarrage et la matrice est couverte par des contrats CLI/Web/Desktop.

## Validation et limites

- 38 tests ciblés réussissent : cycle de persistance, timeout et lecture de statut, auth par surface, pont Desktop, blocage des quatre scripts historiques, exécution du worker, rafraîchissement interprocessus, annulation distante sans réécriture de snapshot et sortie du parent pendant que le worker survit.
- ESLint ciblé et `git diff --check` passent. La preuve de sortie du parent utilise un worker fixture qui écrit un marqueur après la fermeture du processus CLI; le worker réel n’exécute qu’un aperçu `runtime.node-version` dans un dossier temporaire.
- La revue indépendante finale ne trouve plus de blocker; elle a fait remonter la course annulation/terminalisation décrite ci-dessus, corrigée puis couverte par le test subprocess.
- Aucun rendu, opération D1, mutation de projet de production, modification de brouillon CapCut ou essai UI WebView2 n’a été effectué.
- Un test de contrat et le lint ne remplacent pas un parcours Web/Desktop réel; aucune panne du disque ou crash de processus n’a été injecté hors de la couture de persistance.

