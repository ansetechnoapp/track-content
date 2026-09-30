# Baux du scheduler pour le prototype natif — 30 septembre 2026

## Constat

- Le prototype Rust pouvait lancer ses vérifications locales depuis la GUI ou la CLI, tandis que le scheduler partagé existait seulement comme module Node utilisé par les scripts du dépôt.
- Les recettes distinguaient les verrous, mais n’indiquaient pas le budget RAM/CPU par opération locale. Des contrôles natifs lancés depuis plusieurs plans n’étaient pas admis par le même budget que les rendus agent.
- Le worker natif ne fait actuellement que des opérations en lecture seule : FFprobe borné, inventaire borné, lecture JSON/CSV plafonnée. Aucun rendu ni modèle n’est intégré.

## Résolution

- Passage initial au schéma v2 pour les budgets; les recettes sont ensuite au schéma v3 pour leurs contrats d’agent. Chaque opération locale déclare une estimation mémoire et un nombre de threads; les verrous existants sont transmis au scheduler.
- Ajout de `native/track-content-desktop/resource-supervisor.mjs`, un pont interne qui acquiert un bail via `tools/resource-scheduler.mjs`, lance uniquement le binaire Rust courant avec la commande interne de contrôle, hérite les variables de budget et enregistre le PID enfant au bail.
- L’entrée Rust interne refuse un bail absent, mal formé ou insuffisant, et confirme que son PID figure dans le fichier actif du scheduler avant de réserver le plan. Le superviseur n’accepte que le binaire Track Content sous son répertoire Cargo cible; le CLI et la GUI passent par ce pont. Les contrôles restent séquentiels dans un plan; plusieurs plans sont admis selon RAM, CPU et verrous communs.
- L’interface montre les budgets déclarés et précise qu’ils ne sont pas des mesures de pics. Les opérations locales restent en lecture seule.

## Prévention

- Toute nouvelle opération locale doit être déclarée au catalogue avec budget RAM/CPU et verrous cohérents; les chemins d’exécution externes doivent passer par le scheduler partagé et transmettre le bail à leurs enfants.
- Ne pas ajouter de rendu, génération de média ou écriture CapCut via `execute_local_checks_inner`; créer un adaptateur fermé approprié, appliquer les verrous et profiler des cas représentatifs d’abord.
- Les estimations actuelles de 256/512 Mio sont des paramètres provisoires de réservation, pas des mesures de consommation. Les recalibrer après instrumentation des tâches réelles.
- Une distribution hors du dépôt doit empaqueter le superviseur, Node et le scheduler, ou remplacer le pont en conservant le même protocole de bail.

## Validation réalisée

- `cargo check` et `cargo build` du binaire natif réussissent; `node --check native/track-content-desktop/resource-supervisor.mjs` et `git diff --check -- native/track-content-desktop` réussissent.
- Les neuf manifestes JSON se chargent; toutes les tâches agent déclarent un contrat et toutes les opérations locales restent `read_only_tool` avec un budget positif.
- Smoke de bout en bout du worker via le bail partagé : FFprobe a traité une capture synthétique d’une seconde, le processus a libéré son bail, et le scheduler a ensuite signalé qu’aucune ressource n’était réservée.
- Aucun rendu, appel de modèle, média utilisateur ou accès/écriture CapCut n’a été lancé. Le pic RAM et les performances sur une vraie production restent non mesurés.
