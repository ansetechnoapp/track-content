# Pipeline Audacity natif — inspection et liaison — 1 octobre 2026

## Périmètre

- Porter vers Track Content Desktop les contrôles Audacity sûrs déjà exposés par `app/components/audio-pipeline-workspace.tsx` et `tools/speech-removal-server.mjs`, ainsi qu’une liaison Audacity explicite et persistante.
- Garder Audacity et CapCut comme applications/outils existants; ce portage n’écrit ni dans un projet Audacity ni dans un brouillon CapCut.

## Faits observés

- La passerelle locale existante expose `GET /api/audacity/health`, `GET /api/audacity/projects`, `GET /api/audacity/projects/info` et `POST /api/audacity/link/preflight`.
- L’inspection d’un `.aup3` demande un chemin choisi explicitement, une version prise en charge (3.7.x ou 4.x), et peut comparer une empreinte SHA-256.
- Le runner exige un projet Desktop actif non archivé et le titre Desktop exact; il lance temporairement la passerelle sur loopback, appelle seulement les routes de lecture et arrête le processus enfant à la fin.
- Le stockage natif possède les tables `capcut_links` et `audacity_links`; la seconde impose un seul lien par projet Desktop et l’unicité du chemin Audacity.
- L’inspection SQLite Desktop faite lors de la revue speech n’a révélé aucune liaison Audacity/CapCut active à utiliser pour un test réel. Aucun projet Audacity n’a été ouvert ou modifié.

## Résolution appliquée

- `tools/audacity-native-runner.mjs` expose six actions versionnées en JSON : santé, inventaire des `.aup3`, lecture des pistes/clips/labels, préflight, lecture de liaison et sauvegarde de liaison.
- Le registre fermé expose les actions `audacity.health`, `audacity.projects`, `audacity.project-info`, `audacity.link-preflight`, `audacity.link-status` et `audacity.link-save`; `projectId` et titre proviennent du contexte Desktop actif.
- Ajout de l’alias `pnpm run audacity:desktop` pour les opérations de maintenance du dépôt et documentation du contrat dans le guide vidéo.
- Le test a détecté un argument `--fingerprint` dupliqué dans les commandes de lecture/préflight. Le registre n’émet maintenant le drapeau qu’avec sa valeur, et le parser refuse les options inconnues ou des options de fichier `.aup3` sur les actions santé/inventaire.
- `link-save` repasse par le préflight et la lecture de piste, exige une approbation Desktop fraîche, vérifie le projet et le brouillon CapCut liés au même titre exact, puis enregistre le lien et l’opération en transaction SQLite. Une seconde liaison au même chemin est refusée; remplacer le lien courant exige `replaceExisting=true` et l’empreinte exacte qu’affiche son état.
- Le docteur du registre accepte maintenant les types `textarea` et `multiline` déjà pris en charge par les formulaires egui.
- Mise à jour de la matrice native : cette tranche est partielle; la surveillance, les variantes audio, la transcription, les approbations métier et les écritures CapCut ne sont pas portées.

## Validation

- `pnpm exec node --test tests/audacity-native-runner.test.mjs tests/speech-native-runner.test.mjs` : 11 réussis, 0 échec; couvre les actions fermées, le titre et la piste exacts, les liaisons univoques, la sauvegarde idempotente, l’enregistrement de l’opération et le refus d’un lancement link-save sans approbation.
- `cargo test -j 4 --manifest-path native/track-content-desktop/Cargo.toml` : 67 réussis, 0 échec. Ce contrôle a révélé puis corrigé un import `Sha256` manquant dans `app.rs` et des identifiants Vectorize absents du test de cohérence du catalogue; l’écran vérifie aussi désormais l’empreinte du prompt dans le reçu de rendu.
- `pnpm run scripts:doctor` : 65 scripts, 5 raccourcis et 60 commandes `pnpm`, registre cohérent.
- `track-content-desktop.exe tool audio` : statut `native_adapter_partial` et six identifiants Audacity allowlistés sont renvoyés.
- `git diff --check` : réussi; Git ne signale que ses avertissements de normalisation LF/CRLF.
- Les tests ciblés valident les garde-fous de liaison sur des bases temporaires; ils ne pilotent pas une installation Audacity réelle et ne valident pas un fichier `.aup3` réel.

## À conserver

- Ne sélectionner aucun projet Audacity implicitement; laisser l’utilisateur fournir le fichier exact issu de l’inventaire.
- Faire expirer une empreinte périmée au préflight et conserver la liaison un-à-un avec titre exact avant toute future action d’écriture.
- Ne déclarer aucun résultat complet avant que surveillance, variantes/transcription, validation, export CapCut, reprise et distribution sans dépôt soient implémentés et vérifiés.
