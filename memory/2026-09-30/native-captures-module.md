# Adaptateur natif des planches de captures — 30 septembre 2026

## Contexte

Première interface métier ajoutée à Track Content Desktop pour le module `/tools?tool=captures`, en réutilisant `app/components/video-capture.tsx` et `tools/contact-sheet-service.mjs` comme sources. L’interface native fonctionne sans serveur web et conserve les fichiers dans la bibliothèque locale Desktop.

## Symptôme observé

Le catalogue natif recensait les réglages du module, mais l’écran affichait seulement leur description. Le moteur web retournait les planches JPEG encodées en base64 dans une réponse HTTP; ce format ne fournissait ni fichiers persistants ni chemins consultables par la CLI native.

## Cause confirmée

Le service `createContactSheets` renvoie les planches et la timeline en mémoire, tandis que la page web s’occupe de l’upload, de la mise en cache et de l’enregistrement d’artefacts côté application. Le binaire natif ne devait pas dépendre de cette route web.

## Résolution

- Ajout de `tools/contact-sheet-native-runner.mjs`, un adaptateur à options fermées qui vérifie une source locale ordinaire jusqu’à 250 Mio, contrôle la destination et son espace disponible, utilise un bail `render`/`heavy-render`, convertit les planches en JPEG sur disque, écrit le rapport JSON et réutilise les sorties par empreinte SHA-256 sans les écraser.
- Déclaration `video.contact-sheets` dans le registre existant, avec intervalles 0,1–300 s, modes `interval`/`scene`, densités 4/6/9 et estimations partagées RAM/CPU; ajout du raccourci `video:contact-sheets` au `package.json` et du mode d’emploi au guide vidéo.
- Écran egui spécialisé : chemin source, mode, intervalle, densité, précontrôle de commande, confirmation humaine, lancement/annulation, historique, erreurs, prévisualisation JPEG, copie de la timeline/du brief et accès aux fichiers depuis l’Explorateur. Après une exécution réussie, l’application calcule l’empreinte du rapport et enregistre ensemble et idempotemment une ligne `operations` et un artefact `artifacts` pour le `projectId` du run; les erreurs d’enregistrement sont affichées.
- Ajout du décodage JPEG au binaire et transmission explicite du dossier de données Desktop au pont natif. Mise à jour du catalogue Rust et de la matrice de parité.

## Prévention

Un nouvel adaptateur vidéo doit garder un parseur d’arguments fermé, être enregistré dans le registre et le guide vidéo, annoncer un bail de ressources adapté, vérifier la destination avant le calcul, préserver les sources et fournir des sorties locales immuables avec empreinte et erreurs visibles.

## Validation

- `node --check` du nouvel adaptateur et du registre : réussi.
- `tests/contact-sheet-native-runner.test.mjs` : paramètres acceptés/refusés, contrôle de source, incrément de l’intervalle, génération de planches JPEG sur une vidéo synthétique, rapport lisible, puis cache réutilisé; 5 tests réussis.
- Suite ciblée du pont, du gestionnaire et des captures : 17 tests réussis.
- `cargo check` : réussi; `cargo test` : 18 tests Rust réussis, dont l’horodatage ISO du runner et la transaction opération/artefact avec rollback si l’artefact entre en conflit.
- `git diff --check` : réussi, avec seulement des avertissements Git de conversion LF/CRLF sur des fichiers préexistants ou modifiés.
- `cargo fmt --check` n’a pas pu s’exécuter : `rustfmt` n’est pas installé pour le toolchain Rust présent; aucun composant n’a été ajouté au toolchain.
- Aucun média utilisateur ni brouillon CapCut réel n’a été utilisé ou modifié.

## Limites / risques

La source CapCut sélectionnée par l’ancienne interface n’est pas encore sélectionnable dans le natif; les journaux détaillés du run restent persistés par le runner, même si son opération est désormais en SQLite; l’incrément natif est de 0,5 s mais la valeur tapée reste acceptée à toute précision permise par le service source; le paquet installable ne fournit pas encore le runtime Node et les dépendances FFmpeg. Le flux complet dans l’interface n’a pas été vérifié par manipulation native, et aucun brouillon CapCut réel n’a été testé. Le module captures est donc partiel et les 17 autres modules ainsi que les deux pages stickman exigent encore la matrice complète avant toute annonce de parité ou livraison.
