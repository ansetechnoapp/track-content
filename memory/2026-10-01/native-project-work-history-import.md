# Import des dossiers, productions et historiques work/ dans Desktop

## Contexte

Le 1er octobre 2026, la migration de `/tools` devait conserver les dossiers numérotés, leurs productions et les résultats/exécutions antérieurs. Le stockage source ciblé est `project/` avec les deux racines historiques `work/tools-artifacts/` et `work/agent-script-runs/`.

## Symptôme observé

L’import natif traitait les documents et fichiers `project/**/production/`, mais ne recensait pas les 62 manifestes d’artefacts et 39 JSON d’exécution présents sous `work/`. Une première assertion du test réel comparait les exécutions d’un seul projet au total de tous les projets; elle échouait après l’import et non pendant la copie.

## Cause confirmée

Le contrat d’aperçu et son empreinte ne couvraient que `project/`. Les historiques utilisent tantôt un `projectId` Studio, tantôt l’identifiant numérique du dossier source; les enregistrements dont le projet n’existe plus dans la bibliothèque ne peuvent pas être associés sans approximation.

## Résolution

- `native/track-content-desktop/src/dossiers.rs` ajoute les deux racines historiques à l’empreinte, à l’aperçu et au reçu d’import.
- Les JSON originaux sont copiés sous `_legacy/work/` avec SHA-256 et vérification de taille; les octets restent inchangés. Les payloads importants ne sont pas gardés dans l’état du snapshot.
- Un résultat n’est enregistré au catalogue que si son `projectId` correspond exactement à un projet Desktop ou à l’identité Studio lue dans `Info.md`. Les exécutions par ID de dossier sont résolues via ce même document. Les dates, statuts, identifiants, entrées, journaux et erreurs historiques sont conservés; aucune durée n’est inventée.
- Les histoires non reliées restent dans l’archive et sont comptées dans l’aperçu/rapport, sans association à un projet fictif.
- `native/track-content-desktop/src/app.rs` affiche les nombres de résultats, exécutions et entrées non liées.

## Prévention

Inclure toute nouvelle source historique dans l’empreinte du précontrôle. Copier en flux avec vérification SHA-256; ne pas déduire de lien depuis le nom du dossier seul, un titre proche ou un chemin. Garder le JSON brut si le projet est absent et exposer clairement ce compte à l’utilisateur.

## Validation

- Test synthétique : 1 artefact et 1 exécution reliés, 2 entrées archivées mais non reliées, dates/statut/identifiants conservés, source inchangée et rejeu idempotent.
- Import réel Release : les 7 dossiers, plus de 100 fichiers de production et plus de 2 Go sont copiés vers un stockage temporaire; les comptes de l’aperçu et des catalogues sont concordants, l’empreinte est stable et la source reste inchangée.
- Suites Rust debug et Release : 90 réussis, 0 échec, 1 test D1 ignoré par défaut. Le test réel opt-in du dossier de production a réussi.
- Paquet natif reconstruit sous `native/track-content-desktop/dist-native-20261001-legacy-history/`; ZIP 680 482 125 octets, SHA-256 `C9632151473239849AF37AEBCCE3EAB7DDC3B35360625807F3574776920D679D`. 7-Zip rapporte `Everything is Ok`, 47 581 fichiers et 1 901 494 330 octets décompressés.
- `test-runtime-package.ps1` passe hors dépôt dans un `LOCALAPPDATA` temporaire; CLI 18 modules/2 pages/76 scripts, plan CapCut sur fixture, export stickman décodé par FFmpeg, contrôle HyperFrames, désinstallation et conservation des données. `test-installers.ps1` valide aussi raccourci, empreinte, mise à jour et préservation des données.

## Limites / risques

Les données base64 restent dans leur manifeste JSON archivé; elles ne sont pas toutes décodées en fichiers image/audio/vidéo autonomes. Les URL externes historiques restent des références et ne sont pas présentées comme des médias locaux. Le test valide les contrats d’installation et le démarrage automatisé, pas une inspection visuelle manuelle de chaque écran. La parité métier des 18 modules reste partielle; un vrai profil navigateur, des opérations sur des copies CapCut et le flux complet de production restent à valider.
