# Interface agent et mesure du prototype natif — 30 septembre 2026

## Contexte

Le prototype Windows Rust devait faire le lien entre un agent local, les recettes natives et les contrôles du worker, tout en permettant de mesurer les étapes réellement exécutées.

## Symptôme observé

- Le prototype avait neuf recettes versionnées et un worker limité à trois contrôles locaux en lecture seule.
- L’interface graphique permettait de créer et lancer un plan, mais un agent en terminal n’avait pas de contrat CLI pour consulter les recettes, soumettre un brief validé ou récupérer le résultat JSON.
- Le worker ne conservait pas la durée de ses contrôles locaux.
- Le statut d’exécution partagé n’identifiait pas le processus qui détenait le plan; une seconde fenêtre ne pouvait donc pas distinguer sûrement une exécution active d’une exécution arrêtée.

## Cause confirmée

Le prototype avait été structuré autour de l’interface eframe/egui et d’un petit catalogue de contrôles. Il n’avait pas encore de frontière CLI pour les agents, de mesure par tâche ni de réservation persistante d’un plan en cours.

## Résolution

- Ajout d’une CLI native fermée : `recipes`, `validate`, `create`, `show` et `run-checks`.
- Les demandes ont un schéma JSON versionné, rejettent les champs inconnus et sont transformées en tâches uniquement depuis le catalogue natif. Aucune demande ne transporte de commande shell.
- SQLite réserve atomiquement un plan et conserve le PID du processus; la reprise marque comme interrompu un plan dont le processus propriétaire n’existe plus.
- Le worker enregistre les instants de début/fin et la durée monotone de chaque contrôle local; le plan affiche les durées observées.
- Le schéma d’entrée et les commandes sont documentés dans `native/track-content-desktop/README.md`.

## Évolution du contrat agent — même prototype

- Ajout de `next-task <run-id>` : il ne renvoie qu’une tâche agent dont les dépendances sont terminées, le brief, les entrées, les résultats directs déjà acquis et le schéma JSON de sortie associé.
- Ajout de `submit-task <run-id> <task-id> <result.json>` : l’enveloppe refuse les propriétés inconnues et les identifiants incohérents. Le worker valide le résultat contre `classification_v1` ou `production_plan_v1`, contrôle les références aux entrées du plan et enregistre la tâche dans une transaction SQLite immédiate.
- Les recettes sont passées au schéma v3 et à la version 2. Les étapes de production attendent la classification; dans le profil « Tutoriel logiciel », le storyboard n’est plus disponible avant la fin de `classify-brief`.
- Aucun fournisseur de modèle, exécuteur de commandes libre, rendu de production ou écriture CapCut n’a été ajouté. Les tâches humaines restent une barrière de revue.

## Prévention

- Toute nouvelle commande agent native doit rester dans l’interface fermée, avoir une entrée déclarée et être documentée dans le catalogue natif et son README.
- Les durées actuelles ne mesurent que les contrôles locaux. Ne pas les présenter comme la durée d’une production complète.
- Avant d’ajouter des écritures média ou CapCut, remplacer l’actuel périmètre de contrôle en lecture seule par des verrous de ressource et une gestion fiable des processus enfants adaptée à ces opérations.

## Validation réalisée

- `cargo check --manifest-path native/track-content-desktop/Cargo.toml` et `cargo build --manifest-path native/track-content-desktop/Cargo.toml` réussissent.
- Smoke de bout en bout sur un MP4 synthétique d’une seconde avec base SQLite isolée : création du plan, bail du scheduler, FFprobe, récupération/soumission de la classification, déblocage/soumission du storyboard, arrêt à `awaiting_review`. Le contrôle FFprobe a mesuré 1 565 ms sur cette seule exécution; ce chiffre n’est pas un benchmark.
- Le scheduler signalait 14 594 Mio libres après le smoke, une réserve de 8 192 Mio et aucune ressource encore réservée. Aucun pic RAM n’a été mesuré.
- Aucune suite de tests automatisés n’a été exécutée; aucun média utilisateur ni projet CapCut n’a été touché.

## Limites

- Aucun fournisseur de modèle n’est connecté; la CLI permet à un agent externe de communiquer avec le worker sans API payante par défaut.
- Le worker ne produit encore aucun média et ne modifie aucun projet CapCut. Le pont générique d’export CapCut reste à résoudre séparément.

## Revue humaine et faisabilité LLM locale — même prototype

### Contexte

Suite au prototype natif, le plan devait pouvoir être contrôlé depuis l’application et un runtime de modèle local devait être mesuré avant toute intégration.

### Symptôme observé

- L’application affichait `awaiting_review`, mais aucun contrôle ne permettait à l’utilisateur de lire/copier les résultats agent puis d’approuver ou de refuser ce plan.
- Il n’y avait pas de runtime Ollama dans `PATH`. La machine observée est un i5-8365U à 4 cœurs / 8 threads, 32 486 Mio de RAM, sans GPU dédié.
- Le premier retour Qwen n’avait pas de contenu JSON final : sa raison de terminaison était `length` après 1 200 tokens générés.

### Cause confirmée

- L’interface n’avait aucune commande de décision persistante pour `human_review`.
- Qwen3.5 utilisait son canal de réflexion par défaut. L’API Ollama expose un paramètre `think` pour désactiver cette sortie lorsque le modèle le permet; le benchmark a été ajusté avec `think: false`.
- La première version du schéma d’essai n’énumérait pas l’identifiant de source autorisé. Le second passage a reproduit l’énumération `application_capture` du contrat natif.

### Résolution

- `storage.rs` enregistre l’approbation/refus et sa note dans la même transaction que le plan. L’approbation aboutit à `plan_approved`; le refus aboutit à `review_rejected` et bloque les dépendances. La note de refus est obligatoire.
- `app.rs` affiche les résultats enregistrés dans des panneaux repliables, permet de les copier, de recharger un run mis à jour par CLI, puis d’approuver ou de refuser la revue. L’interface précise qu’approuver le plan ne lance pas CapCut.
- Essai sans frais du runtime officiel Ollama portable 0.35.0, hash ZIP vérifié avant extraction; seul le binaire et les bibliothèques CPU utiles ont été extraits dans `%LOCALAPPDATA%/TrackContent/NativePrototype/runtime`. `qwen3.5:2b-q4_K_M` est stocké sous `%LOCALAPPDATA%/TrackContent/NativePrototype/models`.
- Ajout de `local-model-spike.mjs`, qui réserve 4 096 Mio / 4 threads et le verrou `local-llm` au scheduler partagé, démarre son propre serveur sur `127.0.0.1:11435`, puis arrête le processus et ses enfants. Le script impose les schémas de classification/storyboard et garde les résultats du benchmark pour examen.
- Mesures API : classification 52,21 s (8,43 tokens/s); storyboard 100,74 s (8,55 tokens/s); chargement initial 8,05 s, chargement de la seconde tâche 0,01 s. Un échantillonnage partiel de 75,7 s pendant l’inférence a observé un pic cumulé de mémoire de travail de 2 294,6 Mio, 14 152 Mio de mémoire système libre au plus bas et 275,7 secondes CPU cumulées.
- La durée, les IDs source et la structure JSON ont passé les contrôles principaux. Le storyboard invente encore des libellés CapCut non observés (`Textes`, `Sous-titres`, `Exporter`, `Publier`) malgré l’interdiction explicite. Le modèle 2B n’est donc pas intégré comme agent autonome par défaut. Voir [`benchmark-results/qwen35-2b-2026-09-30.json`](../../native/track-content-desktop/benchmark-results/qwen35-2b-2026-09-30.json).

### Prévention

- Garder une décision humaine avant toute suite de production/écriture CapCut. Un schéma JSON valide ne prouve pas la justesse éditoriale ni l’exactitude d’une interface absente.
- N’intégrer un fournisseur local qu’après un essai sur de vraies captures et des critères de temps/qualité mesurables. Ne pas présenter les 8,4 tokens/s comme un gain de vitesse.
- Démarrer le modèle sous un bail du scheduler et l’arrêter à la fin; ne pas laisser le serveur occuper la RAM en arrière-plan.

### Validation réalisée

- `cargo check --manifest-path native/track-content-desktop/Cargo.toml` réussi après les changements UI/SQLite.
- `node --check native/track-content-desktop/local-model-spike.mjs` réussi.
- Le benchmark local a exécuté la classification et le storyboard avec `think: false`, a sauvegardé les réponses et mesures en JSON et a libéré le bail : aucune réservation active et aucun processus Ollama après la commande.
- Aucun test d’interface graphique de la décision de revue n’a été joué. Aucun média réel ou projet CapCut n’a été ouvert ou modifié.

### Limites / risques

- Le benchmark est textuel sans capture CapCut réelle; il ne valide pas la compréhension visuelle ni la qualité d’une vidéo complète.
- Le storyboard reste factuellement risqué en l’absence d’une capture, donc aucune automatisation CapCut ne doit consommer cette sortie sans revue.
- Le modèle a mis environ 2 min 33 s pour les deux tâches et n’a pas respecté l’interdiction d’inventer les libellés de l’interface. Cette cible locale n’est pas retenue comme agent autonome dans l’état.
