# Réparation du démarrage Outils web dans Desktop

Date : 4 octobre 2026.

## Contexte

L’utilisateur a signalé que « Démarrer ou vérifier /tools » laissait l’espace web vide. La capture affichait l’arrêt du superviseur local avec le code 1.

## Symptôme observé

- Le verrou `.vinext/dev/lock.json` désignait le dépôt courant, le port 3100 et le PID 40252, mais déclarait `hostname: localhost`.
- Le processus Vinext n’écoutait que sur `::1:3100`. `127.0.0.1:3100` refusait la connexion; `/api/desktop/session` sur `::1` renvoyait 404.
- Le PID et sa chaîne de parents correspondaient aux arguments lancés par `tools/dev-local.mjs`. Le superviseur parent était terminé; aucune session Desktop Tools/D1 n’était joignable.

## Cause confirmée

`tools/dev-local.mjs` lançait `vinext dev --host 127.0.0.1`. La version Vinext présente dans le dépôt reconnaît `--hostname`, pas `--host`; son parseur ignore l’option inconnue et `cli-dev-config.js` choisit ensuite `localhost`. Ce bind ne respecte pas l’origine fixe que `tools_web_workspace.rs` utilise pour le contrôle de session et la WebView.

Le journal `tools-session.log` contient un `fetch failed / ECONNRESET` Miniflare, mais son horodatage (03:03) est antérieur à celui du verrou (07:20). Il ne prouve pas la cause du code de sortie montré dans la capture. L’échec d’API sur `127.0.0.1` et le bind IPv6, eux, ont été observés directement.

## Résolution

- Les deux branches Windows et non-Windows de `tools/dev-local.mjs` transmettent maintenant `--hostname 127.0.0.1`.
- L’arbre orphelin identifié par le verrou, la ligne de commande Vinext et sa chaîne parent pnpm/cmd a été arrêté après vérification qu’il n’offrait pas de session compatible. Le fichier de verrou résiduel référence un PID terminé; Vinext reprend un verrou périmé par défaut.
- Aucun projet Studio, brouillon CapCut ou donnée utilisateur n’a été touché.

## Prévention

- Aligner les options de lancement sur le parseur de la version locale de Vinext; ne pas supposer que le drapeau Vite `--host` est un alias pris en charge.
- Vérifier le bind réel et le endpoint `/api/desktop/session` avant de déclarer le service attaché.
- Pour attribuer un processus orphelin, croiser le chemin du verrou, le PID, les arguments de l’enfant et la chaîne de parents. Ne pas supposer que la ligne de commande pnpm contient son répertoire courant.

## Validation

- Source locale : `cli-args.js` contient les branches `--hostname` et `-H`; `--host` est ignoré. `cli-dev-config.js` retombe sinon sur `localhost`.
- Le verrou et le socket concordaient avec le bind `::1`; l’endpoint de session était absent sur IPv6 et inaccessible sur IPv4.
- `taskkill` a confirmé l’arrêt de l’arbre pnpm/cmd/Vinext; une relecture a confirmé l’absence des processus et du listener 3100. La vérification WMI immédiate a brièvement conservé l’ancien PID; une lecture suivante l’a montré terminé.
- Un premier garde de nettoyage s’est arrêté sans mutation car il exigeait à tort que pnpm expose le chemin courant dans sa ligne de commande. Une commande PowerShell suivante a aussi échoué à l’analyse à cause d’une apostrophe non échappée; elle n’a rien exécuté. Le garde corrigé s’est fondé sur le verrou et la chaîne exacte des parents.
- Le contrôle syntaxique léger du helper est consigné après sa lecture finale. Aucun test applicatif ni nouvel essai de la fenêtre n’a été lancé.

## Limites

Le changement de paramètre n’a pas encore été exercé depuis le bouton Desktop. Après la correction, ouvrir la fenêtre depuis le dépôt, choisir **Outils web**, puis cliquer **Démarrer ou vérifier /tools**. Si le superviseur sort encore avec le code 1, consulter `%LOCALAPPDATA%\TrackContent\Desktop\logs\tools-session.log`; son contenu récent doit être daté de la nouvelle tentative avant d’en tirer une cause.

## Seconde capture — progression et reprise autonome

La capture suivante affiche « Vérification ou démarrage des services locaux… » avec le chemin `tools-session.log`, tandis que le panneau WebView est vide. Cette image établit que l’interface était encore en état d’attente à la capture; elle ne prouve pas que cette nouvelle tentative a échoué. Le défaut visible est certain : aucun temps écoulé, aucune étape courante et aucun accès au contenu du journal n’étaient disponibles depuis la fenêtre. Le journal commun pouvait aussi contenir des lignes antérieures et ne permettait pas de distinguer clairement la tâche en cours.

### Résolution appliquée

- Chaque lancement crée `tools-session-<sessionId>.log`, initialisé avant le démarrage du superviseur. Le statut et l’erreur affichent le chemin propre à la tâche.
- Le panneau « Journal de la tâche » s’ouvre automatiquement pendant le démarrage; il actualise la fin du journal toutes les 500 ms, limite l’affichage à 128 Kio, permet de copier son contenu/chemin et de l’ouvrir dans le Bloc-notes. La fenêtre montre aussi l’étape la plus récente avant que `/tools` n’ouvre la WebView.
- L’écran affiche un indicateur, le temps écoulé, les deux contrôles successifs de 2 min 05 chacun et l’état de la relance unique; les requêtes et pauses respectent le temps restant du contrôle courant.
- `tools/dev-local.mjs` journalise les étapes du superviseur, tente une relance unique quand son propre processus web s’arrête et accepte aussi une demande de relance après un délai de contrôle. Il attend la confirmation d’arrêt de sa chaîne d’enfant avant de lancer la suivante ou de fermer. L’ancien callback d’un enfant ne peut plus fermer la nouvelle tentative.
- La relance vérifie `desktopManaged` et le fait que le superviseur n’était pas attaché à une instance compatible. Une instance attachée, un port inconnu ou un service non reconnu restent intacts. Si l’arrêt de l’enfant possédé n’est pas confirmé, la relance échoue de façon sûre.
- L’événement de timeout est typé dans le protocole interne; sa détection ne dépend pas du texte affiché. Le message de timeout reste factuel; le journal et l’indicateur UI indiquent si une relance a eu lieu.

### Validation et limites

- `node --check tools/dev-local.mjs`, `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` et `git diff --check` passent. `cargo check` avait aussi passé sous scheduler avant les changements concurrents du manifeste natif et du module terminal.
- `Cargo.toml` a reçu des dépendances terminal (`portable-pty`, `vt100`) sans entrées dans `Cargo.lock`. Pour débloquer la résolution, `cargo build` sans `--locked` a téléchargé ces crates publiques gratuites et synchronisé le lockfile (13 paquets ajoutés); aucune dépense ni donnée de paiement n’a été engagée.
- Un premier build verrouillé a rencontré le fichier `terminal.rs` pendant son remplacement en parallèle (module absent, puis API `Parser::set_size` et accès de polices non mutables). Aucun changement n’y a été apporté ici. Une fois le module stabilisé, `cargo build --locked` a réussi sous le scheduler partagé avec 4 096 Mio, 2 threads et le verrou `cargo-target:native-track-content-desktop` (1 min 45 s).
- Le binaire Debug reconstruit a été lancé dans une fenêtre visible (PID 34404). Le démarrage de `/tools` dans cette fenêtre n’a pas encore été cliqué ni observé; le lancement confirme seulement que le processus de l’interface s’ouvre.
- Aucun test métier n’a été lancé. Le clic dans une fenêtre rebâtie, l’ouverture de la WebView, une panne réelle du démarrage, le timeout de 125 s et la relance automatique ne sont pas encore observés. Le deuxième écran a conduit à une amélioration d’observabilité et de récupération, mais ne fournit pas la cause d’un nouvel échec runtime.
- L’automatisation ne ferme pas un serveur d’une session précédente dont l’appartenance ne peut pas être prouvée. Ce garde évite de tuer une instance utilisateur/attachée; si elle est incompatible, le journal doit exposer le refus plutôt que de prétendre l’avoir redémarrée.

## Diagnostic de la tâche `tools-session-33cff485-6078-414b-b26b-f3e4f1227de6`

Le journal nouvellement créé a fourni cette erreur concrète : le helper a trouvé le verrou du dépôt et PID 16716, puis a déclaré l’endpoint `/tools` ou D1 incompatible et a quitté. La lecture du processus a montré un `node.exe` Vinext du runtime Desktop, lancé avec `--hostname 127.0.0.1 --port 3100`; ses parents immédiats étaient `cmd.exe`/pnpm, mais le parent superviseur n’était plus présent. Aucune extinction n’a été faite.

Une vérification HTTP ultérieure a obtenu `200`; le payload complet satisfait `isCompatibleDesktopSession` et indique D1 `ready: true`, mode `local-development`. La cause la plus probable est une course au démarrage ou une disponibilité momentanément incomplète pendant l’unique sonde de 2,5 secondes; les observations ne prouvent pas exactement pourquoi la première réponse était incompatible. Le code retentera maintenant pendant 20 secondes lorsqu’un verrou vivant désigne ce même dépôt, puis affichera l’erreur et préservera le processus si la session reste incompatible.

Le binaire reconstruit a été lancé dans une fenêtre `Track Content Desktop` (PID 32640, présent lors du dernier contrôle). Le serveur PID 16716 est resté intact car il répond maintenant au contrat attendu et son propriétaire complet n’est pas démontré. Le bouton **Démarrer ou vérifier /tools**, l’affichage du journal dans la fenêtre et l’attachement réel restent à vérifier par le clic utilisateur.

## Audit complémentaire et corrections — 4 octobre 2026

### Défauts confirmés dans le code

- Le superviseur vérifiait une fois le verrou Vinext, attendait jusqu’à 20 secondes, puis pouvait s’attacher sans vérifier que le verrou et le PID désignaient encore le même serveur. Il relit maintenant le verrou avant et après la sonde compatible et refuse l’attachement si l’identité change; il ne tue aucun processus découvert.
- La sonde Rust échouait immédiatement sur une réponse HTTP 200 où le contrat statique était correct mais où D1 ou l’identité dynamique n’était pas encore prête. Elle retente maintenant seulement cette réponse de démarrage incomplète; un mauvais service, protocole, environnement ou chemin Tools reste une erreur immédiate. La cause courante apparaît dans la barre de progression et est ajoutée au journal propre à la tâche.
- La requête et les pauses de la sonde sont plafonnées au temps restant de chaque période de 125 secondes. L’écran indique donc deux contrôles successifs de 2 min 05 chacun, plutôt qu’une durée agrégée présentée comme un maximum strict.

### Faits de l’audit runtime

Le journal `tools-session-46696e46-4dc4-4bbc-be8b-91554c62b13f.log` montre qu’une tâche précédente s’est attachée au PID 16716 après avoir validé `/api/desktop/session`, a démarré les services manquants, puis a arrêté uniquement les enfants qu’elle avait lancés à sa fermeture. PID 16716 n’a pas été arrêté. Pendant cet audit, une requête API a dépassé une limite de 5 secondes; les requêtes suivantes ont répondu : `/tools` HTTP 200 en environ 4,0 s et `/api/desktop/session` HTTP 200 en environ 0,2 s. Cela confirme une latence ponctuelle observée, mais n’établit pas sa cause. Le payload de session est compatible et D1 prête.

Une recherche PowerShell a d’abord échoué à cause d’une apostrophe dans son motif quoted; la requête était en lecture seule et n’a modifié aucun fichier. La recherche a été reprise avec `Select-String` et a abouti.

`node --check tools/dev-local.mjs`, `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs`, `git diff --check` et `cargo build --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml` réussissent. Le build a détenu le bail scheduler `native-build`, 3 000 Mio estimés, deux threads et le verrou `cargo-target:native-track-content-desktop`. La nouvelle fenêtre a été ouverte (PID 39592). Aucun clic bouton, scénario de panne artificielle ou redémarrage n’a été simulé; la relance automatique n’est donc pas déclarée éprouvée en runtime.

## Erreur de connexion après la relance — 4 octobre 2026

- **Contexte** : capture Windows de Track Content Desktop et journal `tools-session-f621d618-63e3-4bf8-9a5f-8788f4a5b2d8.log` pendant le démarrage `/tools`.
- **Symptôme observé** : le superviseur a lancé les services locaux, puis l’application web; après 125 secondes il a arrêté sa chaîne et démarré une relance. La sonde a ensuite rapporté `connexion locale : error sending request for url (http://127.0.0.1:3100/api/desktop/session)` et Desktop a fini en erreur.
- **Cause confirmée** : la politique de récupération native et le superviseur autorisaient une seule relance. Après cette relance, les erreurs de connexion restaient réessayées jusqu’à l’échec final sans seconde récupération. Le journal ne montre pas la cause technique pour laquelle le serveur relancé n’a pas confirmé sa route; celle-ci reste inconnue.
- **Résolution** : la sonde reconnaît maintenant les erreurs `connect`/`timeout` persistantes après la première relance et, après 45 secondes, demande automatiquement une seconde relance. Le superviseur autorise au maximum deux relances automatiques, journalisées comme `1/2` et `2/2`; seules les chaînes enfant possédées par la tâche sont arrêtées. Un échec après les trois contrôles reste visible avec la dernière cause et le journal.
- **Prévention** : séparer dans le diagnostic la panne observée (connexion loopback indisponible) de sa cause serveur non prouvée. Garder les reprises bornées et asservies à la preuve de propriété; une erreur de transport persistante après relance doit conduire à une nouvelle récupération contrôlée plutôt qu’à un simple timeout terminal.
- **Validation** : `node --check tools/dev-local.mjs`, `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` et `git diff --check` réussissent. Aucun test, build, serveur ni essai de fenêtre n’a été lancé pour cette correction.
- **Limites / risques** : la cause du serveur qui n’écoute pas est toujours à établir si l’erreur se reproduit. La seconde relance automatique et le nouveau message final n’ont pas encore été observés en runtime.
