# Démarrage Outils web et services facultatifs

Demande : améliorer le démarrage après analyse des options Vite, framework, HTML/CSS et poids de l’application. L’utilisateur a confié la décision à l’orchestrateur multi-agents.

## Cause confirmée

`tools/dev-local.mjs --desktop-managed` évitait l’attente finale de disponibilité des services, mais attendait encore quatre sondes facultatives en série avant `launchApp()` : contrat Speech, contrat Dossiers, santé du renderer, santé Speech. Deux sondes ont une limite de 8 s et deux autres de 15 s. La précédente analyse qui présentait ces services comme entièrement indépendants du lancement web était donc incomplète.

Les mêmes quatre GET, exécutés successivement contre les services actifs entre `2026-10-24T14:21:44.199Z` et `2026-10-24T14:21:48.768Z`, ont pris **4 558 ms** selon l’horloge monotone : 990 ms, 37 ms, 216 ms, 3 313 ms. Les limites des horloges et les frais de journalisation expliquent que l’écart entre timestamps ne soit pas exactement égal au relevé monotone. Cela mesure une attente avant lancement, pas le démarrage complet de Vite/CEF.

## Résolution

- Le mode géré lance le web après les contrôles d’identité et de port de l’application, puis inspecte et démarre les services facultatifs en arrière-plan.
- `tools/dev-local-startup.mjs` porte l’ordre de démarrage et le garde d’arrêt, testables sans lancer de vrais moteurs.
- Les gestionnaires de signaux et le canal Desktop sont prêts avant le démarrage. Chaque enfant est suivi dès sa création. L’arrêt annule les GET de sondage; un garde après la découverte interdit les créations tardives.
- Les contrôles de ports et les références aux seuls processus possédés sont conservés. Le mode terminal reste strict.

Le framework, les stores, les données et les contrôles D1 ne sont pas migrés. Le changement du lanceur est chargé au prochain démarrage du superviseur depuis ce dépôt; les services déjà attachés n’ont pas été redémarrés pour l’essai.

## Validation

- 8 tests comportementaux du coordinateur : démarrage web avant une sonde non résolue; attente du mode terminal; arrêt pendant découverte ou disponibilité; erreurs facultatives et fatales; absence de lancement après arrêt.
- 2 contrats de bootstrap existants et 3 tests du protocole Desktop réussis, soit **13 tests ciblés**.
- Syntaxe Node, ESLint ciblé et `git diff --check` réussis.
- Revue indépendante : aucun défaut bloquant identifié; la contention possible entre initialisation Vite et sondes reste une limite à mesurer.
- Essai du vrai superviseur attaché au serveur existant : arrêt demandé pendant les sondes, sortie 0, **798 ms** après la demande, même PID serveur et même instance de session, D1 toujours prêt, aucun service enfant lancé. Preuve : `work/web-startup-20261024/managed-attach-cancel.json`.
- Essai avec un port vidéo de fixture inconnu et un service Speech de fixture compatible : port inconnu signalé et conservé, Speech réutilisé, aucun enfant ajouté, sortie 0, serveur et D1 inchangés. Les fixtures ont ensuite été fermées par leur propriétaire. Preuve : `work/web-startup-20261024/managed-foreign-port.json`.

## Limites et décision

Les **4,56 s** ne bloquent plus l’appel de lancement du web dans ce scénario. Aucun gain de 4,56 s jusqu’au premier écran utilisable n’est annoncé : les sondes peuvent maintenant se chevaucher avec la compilation initiale. Un lancement à froid complet dans CEF reste à chronométrer. La décision est de conserver React/Vite et de corriger d’abord cette dépendance facultative avérée; aucune réécriture n’est justifiée par les mesures disponibles.
