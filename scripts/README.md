# Gestion centrale des scripts

Ce dossier est le point d’entrée pour trouver et lancer rapidement les commandes du dépôt. Il regroupe le guide opératoire et les raccourcis réellement utilisés par le gestionnaire. Les scripts métier restent dans `tools/`; le registre exécutable demeure `tools/agent-script-registry.mjs`, conformément aux règles du projet.

## Choix des outils et périmètre

Ce guide concerne l’application web Track Content et les tâches agent qui l’accompagnent. Son `package.json` fixe `pnpm@10.25.0` et le dépôt conserve `pnpm-lock.yaml` : **pnpm est le lanceur commun et le gestionnaire des dépendances Node de cette application**. Il n’est pas le moteur de workflow lui-même.

Le pilotage des tâches agent appartient à `tools/agent-script-manager.mjs` et au registre `tools/agent-script-registry.mjs` : ils définissent les entrées, les plans prévisualisables, les commandes autorisées et les journaux. Les programmes déclarés peuvent ensuite appeler le runtime dont ils ont besoin, notamment Node, Python ou PowerShell. Pour les appels fréquents en terminal ou par agent, préférer l’appel direct `node tools/agent-script-manager.mjs ...` (ou `node scripts/doctor.mjs`) plutôt que `pnpm run ...` afin d’éviter la latence du lanceur `pnpm` et le passage littéral de `--` sous pnpm 10 ; `pnpm` reste le gestionnaire de paquets et le point d’entrée `package.json` canoniques (`build`, `lint`, `typecheck`, `test`). On ne remplace pas ce catalogue par Cargo, Go, .NET, Maven ou un autre gestionnaire simplement parce qu’un script est écrit dans un langage donné.

Les scripts Python existants utilisent des environnements spécialisés. `uv` n’est pas adopté pour l’application actuelle; l’ajouter demanderait de réviser les règles du dépôt et de migrer ensemble les dépendances, les verrous et les scripts d’installation. Le futur logiciel de bureau a un périmètre distinct : son ordonnanceur Rust avec eframe/egui et son catalogue de recettes suivent [`memory/agents/07-logiciel-de-bureau.md`](../memory/agents/07-logiciel-de-bureau.md) et la [proposition du logiciel natif](../project/espace-editorial/00_PILOTAGE/Inbox/proposition-logiciel-production-natif.md). Ses commandes ne doivent pas être ajoutées artificiellement à `package.json`.

## Commandes rapides

| Besoin | Commande | Effet |
|---|---|---|
| Vérifier que catalogue, workflows, fichiers et raccourcis concordent | `pnpm run scripts:doctor` | Contrôle les contrats, l’existence des points d’entrée, les budgets déclarés des tâches de rendu, le service HyperFrames et son bail partagé, ainsi que l’absence de l’ancien installateur d’éditeur interdit, sans exécuter de script métier. Contrôle aussi les consignes des agents : liens, chemins cités, taille des fichiers et commandes interdites (`scripts/agent-docs-audit.mjs`). |
| Rendre les skills du dépôt visibles dans Claude Code | `node scripts/sync-claude-skills.mjs` | Écrit dans `.claude/skills/` un renvoi vers chaque skill de `.agents/skills/`. À relancer après l’ajout, le retrait ou le changement de description d’un skill; `--check` signale les écarts sans écrire. |
| Voir le budget RAM/CPU des scripts | `pnpm run scripts:resources` | Affiche la mémoire disponible, le plafond CPU et les réservations actives; lecture seule. |
| Lister les scripts agent | `pnpm run scripts:list` | Liste les tâches, utilitaires et workflows autorisés. |
| Lister toutes les commandes du dépôt | `pnpm run scripts:commands` | Affiche chaque commande `pnpm` déclarée dans `package.json`. |
| Rechercher un outil | `pnpm run scripts:find -- capcut` | Recherche dans le registre agent et les commandes `pnpm`. |
| Vérifier le projet et les outils vidéo | `pnpm run scripts:preflight` | Lance l’audit Studio / CapCut puis le préflight vidéo, en lecture seule. |
| Vérifier seulement la chaîne vidéo | `pnpm run scripts:video-preflight` | Contrôle les runtimes, FFmpeg et les adaptateurs CapCut. |
| Auditer les dossiers Studio / CapCut | `pnpm run scripts:project-audit` | Vérifie les titres, identifiants et liaisons sans écrire. |
| Régénérer l’index de production | `pnpm run scripts:refresh-index` | Met à jour `project/Index.md`; cette commande écrit le registre. |

Le préflight complet a besoin des services locaux Track Content et CapCut. S’ils ne tournent pas, démarre-les avec `pnpm run dev`, puis relance `pnpm run scripts:preflight`. Le contrôle vidéo vérifie Node, Python, FFmpeg, FFprobe, OTIO et les adaptateurs CapCut; il ne recherche aucun autre éditeur.

Les alias sont dans [`quick-actions.json`](./quick-actions.json). Chaque alias référence un identifiant du registre; il ne recopie ni la commande ni ses arguments. Pour voir les alias et leur niveau de risque :

```powershell
pnpm run agent:scripts -- quick
```

On peut aussi ajouter `--dry-run` à un alias. Exemple : `pnpm run agent:scripts -- quick refresh-index --dry-run` prépare un journal sans exécuter l’écriture.

Les raccourcis qui écrivent dans un brouillon CapCut (`capcut:production-export`, `capcut:overlay-insert`, `capcut:split-apply`, `capcut:remove-apply`) appellent le gestionnaire et prennent le verrou CapCut partagé. Les précontrôles `capcut:split` et `capcut:remove` passent aussi par le catalogue. Donne le dossier dans `--project-id` et les valeurs avec `--input nom=valeur`; les opérations d’écriture ont un raccourci `*-apply` explicite.

## Trouver, préparer et exécuter une tâche

```powershell
node tools/agent-script-manager.mjs search narration [--json]
node tools/agent-script-manager.mjs show audio.kokoro-fr
node tools/agent-script-manager.mjs plan video.capcut-manifest `
  --input localProjectId=00000007 `
  --input mediaDirectory=production/capcut-media `
  --input trackName="Track Content · Sujet · Montage"
```

*(Les mêmes commandes fonctionnent aussi via `pnpm run agent:scripts -- ...`, plus lent au démarrage.)*

`plan` valide les champs et affiche les arguments réellement résolus sans lancer le programme métier. Si le plan est correct, on peut lancer la même tâche :

```powershell
node tools/agent-script-manager.mjs run video.capcut-manifest `
  --project-id 00000007 `
  --input localProjectId=00000007 `
  --input mediaDirectory=production/capcut-media `
  --input trackName="Track Content · Sujet · Montage"
```

Pour éviter de retaper de nombreux paramètres sur des tâches répétitives, `plan`, `run` et `approve-run` acceptent un fichier JSON de valeurs réutilisables avec `--inputs-file <fichier.json>`, éventuellement complété ou surchargé par des `--input clé=valeur` :

```powershell
node tools/agent-script-manager.mjs plan studio.broll-assemble `
  --inputs-file project/00000007/production/broll-preset.json `
  --input durationSeconds=24
```

- `--inputs-file` attend un objet JSON plat (`string`, `number`, `boolean`, ou tableau de scalaires converti en lignes pour les champs multi-lignes). Les valeurs `--input` priment sur celles du fichier.
- `--json` est pris en charge par `list`, `commands`, `search` et `quick` (sans alias cible) pour obtenir une sortie JSON structurée.
- `--project-id` classe le journal d’exécution; les champs `--input` sont les valeurs propres au script. On peut répéter `--input` autant de fois que nécessaire. Les valeurs passent comme arguments séparés, jamais comme commande shell construite depuis du texte libre.

## Contrats des scripts

- Les champs obligatoires sont vérifiés avant l’exécution; un nom de champ inconnu produit une erreur explicite.
- Les champs numériques appliquent leurs limites et, si besoin, leur contrainte d’entier.
- Un champ facultatif vide est omis avec son option CLI. Il n’est plus transmis comme argument vide.
- Un workflow s’exécute dans l’ordre défini. Il peut transférer une entrée parent vers un champ enfant avec `inputs: { champEnfant: { input: "champParent" } }`, ou fournir une valeur fixe avec `inputs: { champEnfant: "valeur" }`.
- Les exécutions indépendantes peuvent se chevaucher. Chaque commande passe par l’ordonnanceur local partagé, qui réserve une estimation RAM/CPU et applique des verrous nommés; les étapes d’un même workflow restent ordonnées.
- Les commandes de rendu déclarent leur besoin dans `resources` du registre. Les scripts directs qui lancent un rendu ou un modèle lourd doivent aussi utiliser `tools/resource-scheduler.mjs`; les rendus FFmpeg concernés limitent leurs threads à deux.
- Par défaut, l’ordonnanceur garde 8192 Mio de mémoire disponible pour le système et réserve au plus la moitié des processeurs logiques. `TRACK_RESOURCE_MIN_FREE_MIB` et `TRACK_RESOURCE_CPU_THREADS` permettent un réglage local ponctuel; les plafonds sont des admissions estimées, pas des limites forcées par Windows.
- Les commandes enfants reçoivent `TRACK_CONTENT_RESERVED_CPU_THREADS` et des limites de threads usuelles pour OpenMP, BLAS et TensorFlow; chaque outil doit également utiliser son propre paramètre de threads quand il en expose un. Ces réservations ne contrôlent pas CapCut ni les autres applications externes.
- Les besoins RAM sont des estimations prudentes, pas des pics mesurés. Les rendus sont mis en attente si la mémoire disponible ne permet pas de garder la réserve système.
- `scripts:doctor` détecte les identifiants en double, les entrées ou options mal déclarées, les étapes manquantes, les cycles et les alias cassés. Il vérifie aussi que les chemins statiques des commandes `pnpm` et du registre existent, que chaque rendu du registre déclare son budget, et que les compositions HyperFrames utilisent le service de rendu et son bail partagé.
- Un template est consultatif : `plan` affiche sa structure, mais `run` ne lance jamais automatiquement ses étapes. Les tâches d’écriture et de rendu doivent être choisies explicitement.
- Les tâches et commandes restent des programmes normaux; leur présence dans le registre n’en fait pas un agent autonome qui devine les valeurs ou choisit seul un workflow.

## Où se trouve chaque chose

| Élément | Emplacement |
|---|---|
| Guide de gestion et raccourcis | `scripts/` |
| Aliases rapides | `scripts/quick-actions.json` |
| Catalogue autorisé et contrats d’entrée | `tools/agent-script-registry.mjs` |
| CLI, historique et ordonnanceur de tâches | `tools/agent-script-manager.mjs`, `tools/agent-script-runner.mjs`, `tools/resource-scheduler.mjs` |
| Implémentations exécutables et adaptateurs | `tools/` |
| Commandes courtes du dépôt | `package.json` |
| Guide des opérations CapCut | `tools/video-production/README.md` |
| Scripts éditoriaux de narration | `project/espace-editorial/02_SCRIPTS/` et les dossiers de production concernés |

Les journaux restent sous `work/agent-script-runs/`, rangés par propriétaire et projet. L’interface en expose au plus 60 par projet; le code actuel ne purge pas les fichiers historiques.

`tools/` contient aussi des services internes, des adaptateurs et quelques prototypes de rendu qui ne sont pas des recettes génériques du registre. Les scripts `render-stickman-demo.mjs`, `render-mocap-stickman.mjs` et `render-vectorization-test.mjs` conservent des sorties fixes de démonstration; ils restent distincts du parcours vidéo réutilisable par manifeste. Les rendus HyperFrames passent par le service commun et prennent un bail RAM/CPU; les conversions FFmpeg prennent également un bail lorsqu’elles consomment des ressources. Les fichiers sous `work/` et `public/demos/` sont des sorties, pas les scripts eux-mêmes.

## Ajouter un script réutilisable

1. Ajouter son implémentation dans `tools/`, pilotée par les paramètres du projet ou un manifeste; ne pas figer un identifiant ou un titre de production dans un outil générique.
2. Déclarer ses entrées typées, sa commande autorisée, son risque, ses sorties et, s’il y a lieu, ses étapes dans `tools/agent-script-registry.mjs`.
3. Ajouter une commande `package.json` quand un appel direct mérite un nom court.
4. Ajouter un alias à `quick-actions.json` uniquement si cette tâche est répétée souvent.
5. Pour une tâche vidéo réutilisable, documenter le parcours dans `tools/video-production/README.md`.
6. Garder le contenu propre à une production dans `project/<id>/`; garder les scripts de narration dans l’espace éditorial.

Utiliser `pnpm` ou `bun` pour les commandes du projet; ne pas utiliser `npm`.
