# Requêtes automatiques HyperFrames dans le paquet Desktop

## Faits observés

Le 2 octobre 2026, le smoke de l’archive r25 a échoué pendant `hyperframes check`. Le garde `fetch` a journalisé deux destinations lancées automatiquement par HyperFrames 0.8.41 : `https://registry.npmjs.org/hyperframes/latest` et `https://raw.githubusercontent.com/heygen-com/hyperframes/main/skills-manifest.json`. La sortie HTTP du CLI pouvait quand même indiquer un contrôle réussi parce que les échecs réseau étaient absorbés; l’ancien smoke échouait correctement en inspectant son journal réseau. `HYPERFRAMES_NO_TELEMETRY=1` ne désactive pas les vérifications de version et de skills.

## Cause confirmée

Le bootstrap CLI planifie `checkForUpdate()` puis peut lancer une installation de fond, et planifie `checkSkillsForUpdate()` pour comparer le manifeste des skills. La même copie bundle téléchargeait aussi les polices Google. Ces comportements sont indépendants du précontrôle local du projet et des vérifications métier de `hyperframes check`.

## Résolution appliquée

Le script contrôlé `native/track-content-desktop/packaging/hyperframes-runtime/patch-offline-fonts.mjs` patch désormais uniquement le bundle HyperFrames 0.8.41 copié dans le staging. Il désactive les téléchargements de polices distantes, les contrôles automatiques de version/manifeste et les installations automatiques de fond; les mises à jour de cette copie viennent avec Track Content Desktop. Le runtime source n’est pas modifié. Le build échoue si les points d’insertion ou les appels attendus ne correspondent plus. Le smoke vérifie les marqueurs dans le bundle installé et lance `hyperframes check` avec un garde `fetch` qui échoue au moindre appel.

## Prévention à conserver

- Tester le ZIP extrait et installé, et journaliser les requêtes avant de conclure qu’un moteur intégré fonctionne sans réseau.
- Garder le patch idempotent et fail-closed quand la version ou la structure du bundle change.
- Conserver le SHA-256 de `runtime/hyperframes/node_modules/hyperframes/dist/cli.js` dans le manifeste critique.
- Ne pas annoncer ici l’absence de tout accès réseau pour chaque commande ou rendu HyperFrames : le smoke couvre les auto-vérifications du démarrage de `check`, pas une mise à jour demandée explicitement ni un rendu complet.

## Validation

- `test-offline-patch.test.mjs` : 2 réussis, 0 échec; réexécution idempotente et refus d’une source modifiée sans écriture partielle.
- `Build-DesktopPackage.ps1` r26 : pnpm v10.25.0 en mode hors ligne, 0 paquet téléchargé, Release réussie, 59 empreintes et audit 83 scripts / 32 points d’entrée réussis.
- 7-Zip : archive valide, 47 604 fichiers, 4 296 dossiers et 1 904 873 383 octets extraits.
- Smoke ZIP r26 : code 0; installation temporaire, GUI/SQLite, CLI, fixtures synthétiques, précontrôle HyperFrames et `check` avec zéro appel `fetch`, désinstallation gardant les données.
- `test-installers.ps1` : code 0; raccourci, installation, paquet altéré refusé, mise à jour et désinstallation préservant les données.
- Aucun brouillon CapCut utilisateur n’a été lu ou modifié. Les 18 modules natifs restent partiels et le rendu HyperFrames réel n’a pas été validé.
