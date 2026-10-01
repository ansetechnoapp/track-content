# Rendu Quiz vidéo dans Track Content Desktop — 30 septembre 2026

## Contexte

Portage du module natif Quiz vidéo vers le moteur Remotion déjà utilisé par `/tools`, dans le cadre de la migration des outils vers l’application Windows Rust/egui.

## Symptôme observé

- Le module natif pouvait éditer un quiz, prévisualiser sa structure et enregistrer le manifeste/prompt, mais n’avait pas de rendu MP4 raccordé.
- Le moteur partagé expose déjà `/api/quiz-video/render`; ses chemins temporaires sont déterminés au chargement de `tools/remotion-render-service.mjs` et suivent `TRACK_CONTENT_DESKTOP_DATA_DIR` si la variable est définie avant l’import.
- Le précontrôle initial mélangeait la disponibilité des dépendances et le lancement du rendu; l’interface n’avait pas d’action de précontrôle machine indépendante.

## Cause confirmée

Le catalogue natif et le domaine Rust n’étaient pas reliés à un runner Quiz vidéo. La première ébauche calculait le dossier de recherche temporaire depuis la variable d’environnement, alors que le précontrôle pouvait autoriser une racine issue de `LOCALAPPDATA`; l’import statique précoce du service capturait aussi ses chemins avant que le runner ne fixe cette racine.

## Résolution

- Ajout du runner `tools/quiz-video-desktop-render-runner.mjs`, du script allowlisté `quiz-video.render` et de la commande `video:quiz-render`.
- Ajout de `quiz-video.preflight` en lecture seule. Il vérifie le payload v1 fermé, les paquets Remotion aux versions déclarées, FFmpeg, Chromium headless déjà installé, le dossier Desktop, l’espace libre et les budgets/verrous du scheduler. Il ne lance pas Chromium, ne télécharge pas de dépendance et ne crée pas le dossier de sortie.
- Le rendu répète les contrôles sous le bail `heavy-render`, fixe le chemin Desktop validé dans `TRACK_CONTENT_DESKTOP_DATA_DIR`, sécurise la création des dossiers sous la racine Desktop, copie un MP4 non vide, calcule SHA-256 et retourne un reçu structuré.
- Le runner refuse une surcharge `TRACK_CONTENT_DESKTOP_DATA_DIR` qui ne correspond pas à `%LOCALAPPDATA%\TrackContent\Desktop`, racine de la base SQLite et de la bibliothèque vérifiée par le récepteur Rust.
- Le service Remotion est chargé dynamiquement après définition de cette même racine afin que ses chemins temporaires correspondent au dossier d’artefacts vérifié par Rust.
- Desktop relie ce reçu à l’opération et à l’artefact du projet. La commande CLI reste soumise à l’approbation GUI; aucun brouillon CapCut n’est lu ou modifié.
- Ajout de la copie du JSON v1 de rendu depuis le module, pour rendre le précontrôle CLI réutilisable sans retrouver le draft dans un fichier interne.
- L’enregistrement du résultat utilise le `projectId` conservé par le run même si l’utilisateur change de projet pendant le rendu; l’interface n’affiche l’artefact que lorsque ce projet est actif.
- Mise à jour du catalogue natif, du registre de scripts, de `package.json`, des guides et des contrats ciblés.

## Prévention

- Garder le précontrôle distinct du rendu; revérifier les dépendances, la destination et l’admission juste après acquisition du bail avant tout rendu coûteux.
- Ne jamais télécharger Chromium automatiquement. Refuser le rendu si le chemin de données Desktop ou le bail parent ne correspond pas au contrat.
- Conserver la demande fermée et versionnée, ainsi que les contrôles d’intégrité du MP4 lors de son inscription.
- Rattacher les succès et échecs au `projectId` source de l’exécution; ne jamais rediriger ou afficher le résultat dans le projet sélectionné ensuite.
- Ne déclarer la migration terminée qu’après parité complète des 18 modules, des deux pages stickman, import/export, tests CapCut sur copies et installation hors dépôt.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 37/37 tests Rust réussis après les changements GUI Quiz.
- 20/20 tests Node ciblés réussis (registre/approbation, bridge Desktop, runner Quiz et artefacts); `pnpm typecheck` et `git diff --check` réussissent.
- Smoke CLI `tool quiz-video` : les actions `quiz-video.preflight` et `quiz-video.render` et les deux commandes natives apparaissent.
- Précontrôle réel en qualité preview : prêt via `pnpm run video:quiz-preflight -- --project-id <id> --quality preview --draft-json-file <fichier>`; Remotion 4.0.524, FFmpeg et Chromium disponibles; dossier Desktop accessible; 188 571 Mio libres sur le disque et 14 470 Mio RAM libre lors de cette invocation; budgets d’admission actuels acceptés. Aucun fichier de résultat n’a été créé.
- Les tests Node vérifient la lecture d’un JSON avec BOM depuis `agent-inputs` et refusent un chemin extérieur; cette voie évite les guillemets supprimés par le passage d’un grand payload JSON inline dans PowerShell/pnpm.
- Une exécution précédente a été bloquée à 14 235 Mio RAM libre (seuil requis : 8 192 + 6 144 Mio); après la fin des compilations/tests locaux, le précontrôle a réussi à 14 470 Mio. Le refus temporaire est donc conforme au garde d’admission, pas une mesure de pic ou une panne de service.

## Limites / risques

- Aucun rendu MP4 n’a été lancé : il exige l’approbation Desktop définie dans le registre. Son encodage et l’ouverture effective du résultat n’ont donc pas été vérifiés en bout en bout.
- Pas d’installateur; Node, paquets Remotion et Chromium restent dépendants de l’environnement du dépôt.
- Le lecteur est l’application Windows par défaut; aucun lecteur vidéo egui n’est intégré.
- La migration `/tools` reste partielle : les 18 modules, imports complets, copie CapCut et test sur un second compte Windows restent à valider.
