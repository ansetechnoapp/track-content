# Revue speech native — 1 octobre 2026

## Contexte

- Migration de `/tools?tool=speech` vers Track Content Desktop, dans le cadre du portage des 18 modules et des deux pages stickman.
- L’écran web `app/components/capcut-speech-studio.tsx` s’appuie sur le service `tools/speech-removal-server.mjs` pour l’analyse, l’état du brouillon et les écritures CapCut.

## Symptôme observé

- Le catalogue Desktop ne fournissait jusque-là aucun écran métier ni aucune commande native pour Paroles et transcription.
- Le chemin d’analyse actuel dépend du service local, de whisper.cpp, de FFmpeg, d’inaSpeechSegmenter/VAD et de la bibliothèque CapCut; il ne s’appelle pas comme un moteur autonome.

## Cause confirmée

- `analyzeSpeechForm` orchestre les outils d’inférence, les assistants, l’état speech associé au brouillon et le stockage temporaire depuis le service HTTP. Les opérations `preflightCapcutSpeech` et `applyCapcutSpeech` exécutent des contrôles de timeline et des écritures protégées dans le même service.
- Le binaire Rust ne possède pas encore d’adaptateur de ces services ni d’accès natif au moteur d’analyse.

## Résolution

- Ajout de `native/track-content-desktop/src/speech.rs` pour importer un rapport JSON d’analyse, l’attacher au `projectId`, `draftId` et à la révision Desktop courants, éditer ses segments et préparer les décisions retirer/conserver.
- Le précontrôle refuse les chemins source manquants, les contextes incomplets, les bornes hors durée, les chevauchements, les identifiants dupliqués et les scores de confiance invalides. Quand le rapport contient un SHA-256 source, l’empreinte de la vidéo est recalculée avant l’export.
- L’écran egui expose l’import, le choix de la vidéo, la recherche, l’édition des bornes et du texte, les décisions par segment, la copie/téléchargement du JSON, le plan Markdown et l’inscription liée au projet dans Opérations et résultats.
- Ajout des commandes fermées `speech validate <request.json>` et `speech export <request.json>` avec contrat JSON v1. L’export enregistre `review-report.json`, `review-report.md`, leurs empreintes et l’opération SQLite.
- L’export indique explicitement qu’il prépare une revue et n’écrit pas dans CapCut; les options sensitivity/ambiguïté/fusion importées restent déclaratives tant que l’analyse native n’est pas raccordée.

## Prévention

- Ne jamais réutiliser un rapport quand son `projectId`, `draftId` ou sa révision diffère du contexte actif.
- Vérifier l’empreinte source lorsqu’elle est fournie; rendre visible l’absence d’empreinte comme avertissement.
- Ne pas marquer le module complet comme porté tant que le moteur d’analyse, la sélection du média CapCut et les écritures sur copie avec sauvegarde/audit n’existent pas.

## Validation

- `cargo test` dans `native/track-content-desktop` : 65 réussis, 0 échec.
- Les tests speech couvrent l’import d’une enveloppe d’analyse, la préservation des champs éditables, le refus des chevauchements et des confiances invalides, l’absence d’affirmation d’écriture CapCut, le rejet d’une empreinte source différente et le schéma CLI v1 fermé.
- Les deux fichiers de schéma speech passent un parse JSON Node; `track-content-desktop.exe tool speech` renvoie les deux commandes natives et leur statut partiel.
- La compilation Rust utilisée par la suite de tests valide le nouvel écran egui et les commandes CLI. `cargo fmt --check` n’a pas pu s’exécuter : le composant `rustfmt` n’est pas installé dans le toolchain stable de cette machine.

## Limites / risques

- L’analyse, la transcription et la détection humaine ne sont pas lancées depuis Desktop dans cette tranche.
- Il n’y a pas encore de sélection CapCut native, de modes retirer/séparer, de copie de travail, de garde CapCut fermé ni d’écriture/restauration de timeline.
- Aucune validation visuelle de l’écran ni installation isolée n’a été réalisée.

## Évolution du raccord d’analyse — 1 octobre 2026

### Cause et résolution

- Le runner natif `tools/speech-native-runner.mjs` et les entrées allowlistées `speech.sources`, `speech.preflight` et `speech.analyze` sont maintenant raccordés au pont Desktop. L’analyse vérifie la liaison `projectId`/`draftId` et les titres exacts, exige une approbation Desktop fraîche, passe par le scheduler partagé, copie la source vers la bibliothèque Desktop et vérifie son SHA-256 avant d’inscrire le résultat dans SQLite.
- Le préflight ne renvoyait pas le descripteur `source` consommé ensuite par `writeVerifiedSource`. Ajout d’un sérialiseur borné `speechAnalysisSource` et du descripteur média au reçu de préflight; les champs nécessaires sont `mediaId`, `fileName` et `path`.
- La compilation Rust échouait parce que `speech.rs` utilisait `fs` sans importer `std::fs`; import ajouté. Le test du catalogue révélait aussi que ses références speech n’étaient pas dans la liste des scripts connus; les trois identifiants y sont ajoutés.
- Un test du registre a ensuite montré que `speech.analyze` n’avait pas le marqueur `desktopApprovalOnly`; il est ajouté pour interdire son lancement depuis un agent sans validation GUI.

### Validation

- `pnpm exec node --test tests/speech-native-runner.test.mjs tests/tool-artifact-catalog.test.mjs` : 5 réussis, 0 échec. Couverture de la sélection explicite, du filtrage des sources vidéo, de l’identité média conservée, de la liaison Desktop/titres exacts et de l’inscription des artefacts.
- `pnpm exec node --test tests/agent-script-manager-contract.test.mjs` : vérifie l’exigence d’approbation Desktop fraîche et le bail partagé de `speech.analyze`.
- `cargo test -j 4 --manifest-path native/track-content-desktop/Cargo.toml` : 67 réussis, 0 échec.
- `pnpm run scripts:doctor` et `git diff --check` réussissent; le doctor rapporte 56 scripts agents, 5 raccourcis et 58 commandes pnpm.
- Le service Paroles a démarré en worker isolé et `/health` a retourné `ready=true`, `ffmpeg=true`, avec Whisper configuré. `node --check` et `git diff --check` passent.
- Le scheduler indique 12 533 Mio disponibles pour 8 processeurs logiques. L’analyse demande 6 144 Mio en plus de la réserve obligatoire de 8 192 Mio, soit 14 336 Mio disponibles; l’admission échoue à cet instant. Aucune inférence ni écriture CapCut n’a été lancée.
- La base Desktop est lisible, mais elle ne contient actuellement aucun lien CapCut actif; le test de source sur un brouillon utilisateur n’a donc pas été lancé.

### Limites

- L’analyse whisper n’a pas été exécutée sur une source liée réelle; il reste à valider ses sorties, sa reprise et son état de brouillon sur un contexte CapCut contrôlé.
- Les modes retirer/séparer, sauvegarde et restauration de copie, contrôle CapCut fermé et vérification des pistes n’ont pas été portés dans Desktop. L’analyse réelle sur un projet lié n’a pas été lancée dans cette validation. La parité Speech et l’installateur restent incomplets.
