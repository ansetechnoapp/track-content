# Track Content — prototype natif

Prototype Windows en Rust avec `eframe/egui`, séparé de l’application web et de ses données. Il utilise un catalogue de recettes versionnées, le scheduler RAM/CPU partagé du dépôt pour les contrôles locaux, et SQLite pour conserver les plans et l’avancement des tâches.

## Lancer

Depuis la racine du dépôt :

```powershell
cargo run --manifest-path native/track-content-desktop/Cargo.toml
```

Le manifeste épingle `eframe` à `0.33.3`, compatible avec le Rust 1.90 du poste (MSRV 1.88). `egui 0.36.2` demande Rust 1.95, donc Cargo ne doit pas le sélectionner ici.

## Capacités actuelles

- charge neuf profils JSON couvrant les huit familles éditoriales de la typologie du projet et le profil hybride;
- affiche séparément la famille éditoriale, l’approche et la règle de ressources (source utilisateur, création agent, ou hybride); recueille le brief et les sources nécessaires;
- vérifie les entrées et l’ordre du graphe de tâches;
- conserve le plan, les tâches et leur progression dans `%LOCALAPPDATA%/TrackContent/NativePrototype/track-content.db`;
- exécute un petit catalogue d’opérations locales en lecture seule : métadonnées via `ffprobe`, inventaire de médias, structure de fichiers JSON/CSV;
- mesure pour chaque contrôle local ses heures de début/fin et sa durée, puis affiche les durées dans le plan pour établir une base de comparaison par étape;
- déclare un budget RAM/CPU et des verrous par opération locale; ces valeurs sont des estimations d’admission provisoires et non des pics mesurés;
- enregistre le résultat de chaque étape, reprend les vérifications interrompues et conserve les résultats déjà terminés;
- permet de rouvrir l’historique et de copier le plan JSON.
- affiche les résultats agent, permet de les copier, puis enregistre une approbation ou un refus humain; une approbation valide le plan éditorial seulement et ne prétend pas avoir exécuté CapCut.

## Interface locale pour agents

Le même binaire expose une CLI à commandes fermées. Elle permet à un agent de consulter les recettes, soumettre une demande validée, exécuter uniquement les contrôles locaux déclarés, récupérer la prochaine tâche débloquée, puis soumettre un résultat structuré. Les champs inconnus sont refusés; ni la demande, ni le résultat ne contiennent de commande ou d’argument shell.

```powershell
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- recipes
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- validate .\work\native-request.json
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- create .\work\native-request.json
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- show <run-id>
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- run-checks <run-id>
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- next-task <run-id>
cargo run --manifest-path native/track-content-desktop/Cargo.toml -- submit-task <run-id> <task-id> .\work\agent-result.json
```

Le contrat de demande est défini dans [`schemas/agent-request.v1.schema.json`](schemas/agent-request.v1.schema.json); l’enveloppe de soumission est dans [`schemas/agent-task-submission.v1.schema.json`](schemas/agent-task-submission.v1.schema.json). Les recettes natives sont au schéma v3 et ont été versionnées en v2 pour l’ajout des contrats de sortie et les dépendances éditoriales. Les contrats `classification_v1` et `production_plan_v1` sont typés dans le worker; `next-task` renvoie leur JSON Schema contextualisé avec les seules entrées connues. La validation runtime vérifie aussi les dépendances, les durées cumulées et les références aux sources. SQLite accepte chaque résultat dans une transaction atomique; un résultat déjà accepté ne peut pas être remplacé. Le PID permet à une autre fenêtre de reconnaître une instance encore active et de reprendre un plan après la fermeture du processus.

Format d’une demande :

```json
{
  "schema_version": 1,
  "recipe_id": "software-tutorial",
  "project_title": "Nom exact du projet",
  "brief": "Résultat attendu et étapes à montrer.",
  "inputs": {
    "application_capture": "C:/chemin/vers/capture.mp4"
  }
}
```

`validate` ne sauvegarde rien. `create` conserve un plan validé dans SQLite et renvoie son JSON, y compris son `run_id`. `run-checks` ne lance que les opérations énumérées dans le code; pour l’instant, il s’agit des contrôles en lecture seule documentés ci-dessus. Le worker demande son bail au même `tools/resource-scheduler.mjs` que les scripts vidéo, puis transmet les variables de bail au processus natif et à ses outils enfants. Le binaire Rust vérifie aussi que son propre PID figure dans le fichier de bail actif et que le budget enregistré couvre sa recette. Les contrôles s’exécutent en séquence dans un plan; des plans distincts peuvent être admis simultanément seulement si les budgets et verrous du scheduler le permettent. Le binaire prototype attend le fichier `resource-supervisor.mjs`, le module partagé et Node.js dans l’environnement du dépôt; une distribution autonome devra empaqueter ce pont ou remplacer le transport sans changer le contrat de bail. Les erreurs sont écrites sur stderr et les réponses réussies sont du JSON sur stdout. Aucun fournisseur de modèle ni coût d’API n’est requis par cette interface.

Après `run-checks`, `next-task <run-id>` fournit au modèle un seul travail prêt, le brief, les sources et résultats antérieurs, ainsi que le schéma JSON contextualisé et les contrôles runtime complémentaires. L’agent écrit son résultat dans un fichier JSON et le passe à `submit-task`; l’application valide la structure, les dépendances et les références puis enregistre la sortie et débloque les tâches suivantes. Le storyboard tutoriel attend désormais la classification. Les autres étapes agent de chaque recette attendent également la tâche de classification déclarée. Cette interface orchestre des agents externes; elle ne connecte pas encore de fournisseur de modèle et n’exécute aucun montage CapCut.

## Garde-fous et limites

Le worker n’exécute pas de shell libre : il choisit une opération énumérée dans le code, passe le chemin comme argument séparé et ne modifie aucune source. FFprobe est limité à 30 secondes et 1 Mio de sortie. L’inventaire s’arrête à 10 000 entrées ou 1 000 médias reconnus. L’inspection des fichiers JSON/CSV est limitée à 10 Mio et ne conserve que le nombre d’enregistrements et les noms de champs. Les budgets de 256/512 Mio ne sont pas des mesures de consommation réelle et devront être calibrés par profilage avant d’accueillir des traitements lourds. Les durées visibles ne couvrent que ces contrôles locaux; elles ne mesurent pas encore une production complète, l’agent ou CapCut.

Les tâches `agent_plan` ont maintenant un protocole de récupération et de soumission structuré, mais aucun fournisseur de modèle ou agent n’est encore connecté automatiquement. L’application permet maintenant de traiter les tâches `human_review`; les tâches sans décision restent en attente. Le contrôle FFprobe ne comprend pas les images de la capture, et l’inspection tabulaire ne lit pas les valeurs métier. Aucun rendu n’est produit et aucun projet CapCut n’est ouvert ou modifié. La vitesse et la qualité de production n’ont pas encore été mesurées sur un flux complet.

## Essai isolé d’un modèle local

Le script `local-model-spike.mjs` teste Ollama sans installer un service permanent ni connecter le modèle à l’application. Il démarre son propre serveur local sur `127.0.0.1:11435`, acquiert un bail du scheduler partagé (estimation 4 096 Mio, quatre threads, verrou `local-llm`), limite le modèle à une requête à la fois, puis arrête tout l’arbre de processus. Il refuse d’utiliser un service déjà présent sur ce port. Les résultats et mesures sortent en JSON dans le terminal; le test n’écrit pas dans la base des productions.

Sur le poste de référence, le binaire portable CPU d’Ollama 0.35.0 a été extrait dans `%LOCALAPPDATA%/TrackContent/NativePrototype/runtime/ollama-v0.35.0/cpu`. Le ZIP officiel a été vérifié avant extraction par SHA-256 (`d6f7d3dd4f5d013553a78c1e78b2521fcf41d43dd2863e4596cdc046fe6036db`); seuls `ollama.exe` et les bibliothèques CPU sont extraits, sans les paquets GPU. Le modèle `qwen3.5:2b-q4_K_M` et ses fichiers sont enregistrés sous `%LOCALAPPDATA%/TrackContent/NativePrototype/models`.

```powershell
node native/track-content-desktop/local-model-spike.mjs pull
node native/track-content-desktop/local-model-spike.mjs benchmark
```

Le benchmark enchaîne la classification `classification_v1` et un storyboard `production_plan_v1` avec schémas JSON imposés. Il rapporte les temps de chargement, de prompt et de génération, les tokens/seconde, la cohérence de durée, la référence à la capture source et les médias générés. Il n’a pas d’image de capture CapCut réelle : il évalue le contrat, la planification textuelle et les temps CPU, pas la compréhension visuelle ni la qualité complète d’une vidéo. Ce script constitue un essai de faisabilité; la connexion durable au fournisseur ne sera retenue qu’après lecture des résultats sur le poste.

Résultat mesuré le 30 septembre 2026 : classification en 52,21 s et storyboard en 100,74 s, à 8,43 puis 8,55 tokens/s. Sur un échantillonnage partiel pendant l’inférence, la mémoire de travail cumulée des processus Ollama a culminé à 2 295 Mio; le minimum de mémoire libre observé est 14 152 Mio. Le JSON et la durée de 45 s sont valides, mais le modèle a tout de même inventé des libellés de commandes CapCut alors que la capture était absente et que la consigne l’interdisait. Le candidat `qwen3.5:2b-q4_K_M` n’est donc pas retenu comme agent autonome par défaut. Le rapport détaillé, y compris cette évaluation, est dans [`benchmark-results/qwen35-2b-2026-09-30.json`](benchmark-results/qwen35-2b-2026-09-30.json). La revue humaine reste requise.

Les commandes natives et leurs opérations permises doivent rester décrites dans ce catalogue et cette documentation. Toute opération de rendu, génération ou écriture média devra passer par le scheduler partagé avec son propre budget et ses verrous avant d’être ajoutée. Les nouveaux scripts JS/Python du système web continuent de suivre son propre registre et son guide vidéo.
