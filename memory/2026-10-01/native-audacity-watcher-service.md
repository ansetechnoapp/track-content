# Service de surveillance Audacity pour Track Content Desktop — 1 octobre 2026

## Faits observés

- Le module Audio dispose maintenant des actions natives `audacity.watch-status`, `audacity.watch-start` et `audacity.watch-stop` en plus de l’inspection et de la liaison existantes.
- `watch-start` lance au besoin un service loopback persistant; son manifeste utilisateur contient le port, le PID, un jeton aléatoire et le chemin Desktop. Les endpoints de contrôle et du pipeline exigent ce jeton dans le mode service natif.
- Les changements d’état du watcher sont liés à la liaison Audacity existante, au brouillon CapCut et aux titres exacts Desktop/Studio/CapCut, puis enregistrés en transaction SQLite avec l’opération.
- `watch-stop` désactive la surveillance et le service s’arrête si aucune autre surveillance ni exécution audio n’est active. Un échec après activation déclenche une compensation sans arrêter un watcher déjà actif.

## Cause confirmée

- La première version lisait `request.headers.authorization`, mais ces handlers reçoivent un `Request` Web dont l’en-tête doit être lu avec `headers.get("authorization")`. Le test du vrai serveur a d’abord refusé le jeton valide et a confirmé ce défaut.
- L’activation distribuait ses effets entre le service JSON persistant et SQLite. Une erreur d’écriture après activation pouvait laisser un watcher actif malgré l’échec rapporté à Desktop.

## Résolution

- La lecture du jeton gère l’API `Headers` Web et les objets Node compatibles; la comparaison reste en temps constant.
- Le service persistant a des endpoints d’état et d’arrêt authentifiés. Le runner conserve son manifeste par utilisateur, vérifie la disponibilité, met à jour SQLite, restaure l’état après échec et ne coupe pas un watcher préalable.
- Le README distingue le service de surveillance des fonctionnalités encore non reliées à l’interface.

## Prévention

- Tester l’authentification par HTTP contre le serveur lancé en mode natif, pour les lectures comme pour les mutations, plutôt que de couvrir seulement la fonction de comparaison.
- Toute activation persistante répartie entre processus et SQLite doit définir sa compensation et préserver l’état actif antérieur.
- Ne déclarer le pipeline Audacity complet qu’après le raccordement Desktop de la validation audio, l’écoute, l’approbation, la transcription et l’application additive à CapCut.

## Validation

- `pnpm exec node --test tests/audacity-native-runner.test.mjs tests/audacity-pipeline.test.mjs tests/audacity-pipeline-contract.test.mjs tests/agent-script-manager-contract.test.mjs` : 42/42 réussis, dont démarrage du service, refus sans/mauvais jeton et arrêt avec jeton.
- `cargo test --locked` dans `native/track-content-desktop` avec 4 jobs : 69/69 réussis.
- `pnpm run scripts:doctor` : catalogue valide (68 scripts agent, 5 raccourcis, 60 commandes pnpm).
- Vérification syntaxique des trois modules Node et du test, puis `git diff --check` : réussis.
- Admission Rust après `pnpm run scripts:resources` : 13 569 Mio libres, réserve configurée 8 192 Mio, plafond CPU quatre threads; aucun bail concurrent.

## Limites

- Le cycle de vie a été testé sur un dossier et une base SQLite temporaires; aucune session Audacity réelle n’a servi à vérifier une prise surveillée.
- La vue native ne présente pas encore l’écoute/approbation des variantes, la transcription ni l’écriture CapCut du pipeline. L’installateur autonome et les runtimes spécialisés restent à assembler et valider.
