# Consultation et export des résultats natifs

## Contexte

Poursuite de la migration intégrale `/tools` vers Desktop le 1 octobre 2026, sur le travail existant non commité. Cette tranche concerne les résultats Texte dynamique, Quiz, Voix et le centre Opérations.

## Symptôme observé

Les écrans Texte dynamique et Quiz ouvraient encore les MP4 dans une application externe. Quiz lisait les rapports à chaque affichage sans limite de taille. Le centre des résultats ne proposait pas d’enregistrement d’une copie. La copie Voix lisait tout le média en RAM et son nettoyage d’erreur pouvait supprimer une destination créée entre le contrôle d’existence et `create_new`.

## Cause confirmée

Les accès fichiers étaient implémentés séparément dans `app.rs`, sans réutiliser le lecteur FFmpeg/egui ni une fonction commune de copie et de vérification d’empreinte.

## Résolution

- Texte dynamique et Quiz : aperçu vidéo intégré, consultation/copie UTF-8 limitée à 4 Mio et enregistrement par dialogue Windows.
- Accès partagé Rust dans `artifact_access.rs` : chemin canonique sous Desktop, empreinte SHA-256 obligatoire, copie par blocs de 64 Kio avec `create_new`, contrôle du contenu copié et nettoyage uniquement d’une copie créée par l’action.
- Centre Opérations : copie exportable, texte et aperçu vidéo vérifiés; Voix réutilise la copie commune.
- L’aperçu vidéo s’arrête au changement de projet; durée issue des métadonnées bornée à 300 secondes.
- CLI fermée `artifacts text` et `artifacts export` : sélection par projet et identifiant, réponses JSON v1, commandes publiées dans le catalogue `tools.artifact_commands`.

## Prévention

Ne jamais supprimer une destination après un échec de `create_new`. Vérifier les octets effectivement copiés ou consultés avec l’empreinte enregistrée. Garder les contrôles de chemin, d’identifiant et de projet communs à GUI/CLI.

## Validation

- Suite Rust : 105 réussis, aucun échec, un test D1 opt-in ignoré; inclut collision, auto-copie refusée, empreinte invalide, nettoyage de copie et limite texte.
- Build debug réussi (avertissements de code inutilisé existants).
- `node --test native/track-content-desktop/tests/artifact-cli.test.mjs` : 1/1, binaire compilé exécuté hors dépôt dans un LOCALAPPDATA temporaire. Texte Unicode, JSON v1, mauvais projet refusé, copie exacte, collision et source préservées, fichier altéré refusé, copie invalide nettoyée et commandes publiées vérifiés.
- Aucune base utilisateur ni aucun brouillon CapCut modifié par ces tests.

## Limites

Cette tranche ne valide pas la parité complète. Pas d’inspection visuelle GUI, d’écoute ni de nouveau paquet installé; le paquet r9 précède ces modifications. La copie et le hachage sont encore synchrones dans les actions GUI; les médias volumineux peuvent immobiliser l’interface pendant l’accès disque. Le lecteur vidéo conserve ses limites antérieures (15 images/s, cinq minutes, aperçu sans audio synchronisé). Les autres écarts de la matrice restent ouverts; `/tools` reste actif.
