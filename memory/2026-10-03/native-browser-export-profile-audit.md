# Recherche de l’export navigateur Track Content

## Faits observés

- Aucun export JSON v1 `track-content-browser-storage-export` n’existait dans les emplacements utilisateur recherchés.
- Edge Stable, Chrome Stable et Chromium exposent sept profils locaux. Le relevé ciblé des bases IndexedDB non-extension a trouvé deux dossiers web; cinq dossiers d’extension ont été ignorés. Aucun fichier de clé IndexedDB ne contient le nom exact `track-production-drafts-v2`. Aucun profil ne contient une clé localStorage correspondant aux préfixes Track Content déclarés dans `local-cache-reset.ts`.
- Le dossier Edge `Default/IndexedDB/http_localhost_3000.indexeddb.leveldb` est bien associé au site local, mais sa base active est `mywifizone` version 2, avec les stores `persist` et `local-forage-detect-blob-support`. Ce n’est pas `track-production-drafts-v2`; aucun store `records`/`files` Track Content ni dossier `.blob` n’a été trouvé.
- La copie temporaire en lecture seule du LevelDB IndexedDB et du LevelDB Local Storage Edge contient 17 fichiers, 588 072 octets, Edge `154.0.4258.53`. `CURRENT` et le manifest actif ont été appliqués avant le résumé; le contrôle final SHA-256 confirme que les fichiers source Edge n’ont pas changé. Aucun processus Edge/Chrome n’était actif pendant la copie.
- Le lecteur CCL brut pris seul n’est pas un exporteur fiable : il choisit le manifest numériquement le plus élevé, ignore les suppressions de manifest et lit les anciens `.ldb`/`.log`. L’inventaire a donc été limité aux candidats et, pour Edge, rejoué sur une copie avec sélection explicite de `CURRENT`, ajout/suppression de tables, journaux actifs et tombstones.
- L’identifiant d’origine interne IndexedDB d’Edge était `http_localhost_3000@1`; la correspondance vers `http://localhost:3000` a été acceptée uniquement parce que le dossier d’origine exact correspond au token local calculé depuis cette URL. Le store récupéré reste sans rapport avec Track Content.

## Cause confirmée

L’hypothèse que le profil Edge `Default` hébergeait les données locales de `/tools` était fausse. Son origine `localhost:3000` contient les données actives d’une autre application et aucun cache local Track Content connu. Les profils locaux inspectés ne contiennent donc pas l’archive réelle requise par l’import Desktop.

## Résolution appliquée

- Recherche locale, ciblée par le nom exact de la base IndexedDB et les préfixes localStorage Track Content, sur Edge, Chrome et Chromium.
- Vérification du profil Edge sur copie temporaire; aucun fichier source navigateur n’a été écrit ou supprimé.
- Aucune archive v1 vide n’a été fabriquée et aucune écriture directe SQLite n’a contourné l’aperçu et la confirmation Desktop. L’import navigateur réel reste en attente d’un profil ou d’un export contenant les données Track Content.

## Prévention et validation

- Avant tout import, exiger `track-production-drafts-v2` version 2, ses stores `records`/`files`, les métadonnées `keyPath`/`autoIncrement`, les octets Blob/File vérifiés, ainsi que toutes les clés Track Content connues. Une base d’un autre nom ne prouve pas la parité même si son dossier est `localhost:3000`.
- Suivre `CURRENT` et le manifest actif; résoudre les versions et suppressions avant de compter les entrées. Rejeter toute valeur ou référence externe non décodée au lieu de produire une archive partielle.
- Validation réalisée : source Edge inchangée selon les empreintes; aucun navigateur lancé; recherche des sept profils terminée; aucun fichier v1 d’import produit faute de données source.
- Nettoyage : l’exécuteur a refusé les deux commandes de suppression du dossier temporaire (récursive puis fichier par fichier); aucune suppression n’a été exécutée. La copie temporaire reste dans `%TEMP%\track-content-profile-read-20261003\profile-copy` et devra être retirée après approbation du nettoyage.
