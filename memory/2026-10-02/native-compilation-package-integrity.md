# Intégrité du module Compilation empaqueté

## Faits observés

Le registre expose `capcut.compilation-inspect`, `capcut.compilation-preflight` et `capcut.compilation-run`. Le packager r19 copiait le dossier `tools` au complet, donc les deux fichiers Compilation se trouvaient dans l’installation, mais ils n’étaient pas hachés par `desktop-package.json`. Le smoke runtime ne contrôlait ni leur présence ni leur contrat.

## Cause confirmée

La liste `criticalFiles` de `Build-DesktopPackage.ps1` et les vérifications ciblées de `test-runtime-package.ps1` couvraient plusieurs autres runners CapCut, mais omettaient `capcut-compilation-native-runner.mjs` et `capcut-compilation-service.mjs`. Les tests workspace importaient directement les fichiers source; ils ne démontraient donc pas que le paquet contenait les mêmes scripts.

## Résolution appliquée

- Ajouter le runner et le service Compilation à la liste des fichiers critiques, maintenant 33 empreintes SHA-256.
- Vérifier dans le smoke la présence des fichiers, les trois IDs du catalogue `tool compilation`, puis exécuter les cinq tests sur ces modules importés depuis le chemin du paquet installé.
- Corriger aussi les statuts embarqués pour Comparaison, Compilation, Animation des captures et Variations visuelles afin qu’ils décrivent les validations r20 sans affirmer que le GUI complet ou les opérations sur une copie réelle sont couverts.

## Prévention

Les scripts signalés par un catalogue natif doivent faire partie des fichiers critiques du paquet et, quand ils portent un contrat métier distinct, être testés en important leur chemin depuis l’installation temporaire, pas seulement depuis le workspace. Garder le statut UI aligné sur les contrôles réellement exécutés.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 115 réussis, 0 échec, 1 ignoré après correction des statuts natifs.
- Le paquet r20 contient 33 empreintes; les deux chemins Compilation sont dans `desktop-package.json`. 7-Zip, smoke runtime et `test-installers.ps1` passent.
- Le paquet r21 inclut les descriptions statiques corrigées. 7-Zip, smoke runtime, tests Compilation depuis installation et `test-installers.ps1` passent.
- Aucune modification de brouillon CapCut utilisateur. Le test Compilation est une suite de contrôles/transaction de sauvegarde sur fixtures; le flux de rendu GUI complet et l’essai sur copie réelle restent à faire.
