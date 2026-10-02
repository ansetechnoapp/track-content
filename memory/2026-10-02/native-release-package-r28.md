# Paquet Windows Track Content Desktop r28

## Contexte

Assemblage et vérification du produit natif Windows, 2 octobre 2026. Les changements r28 incluent la recherche du catalogue médias, les descriptions corrigées pour Texte dynamique et Quiz vidéo, et le lecteur partagé dans les résultats Motion Remotion.

## Symptôme observé

Le paquet r27 ne contenait pas les dernières corrections de description ni le lecteur Motion intégré; une archive installable plus récente était nécessaire pour remettre ces changements à disposition.

## Cause confirmée

Les corrections avaient été faites dans les sources après l’assemblage r27. Le ZIP r27 était un snapshot antérieur, même s’il restait vérifié et installable.

## Résolution

- Assemblage Release r28 dans `native/track-content-desktop/dist-native-20261002-r28/` avec `Build-DesktopPackage.ps1` et runtime Windows déjà disponible.
- SHA-256 des scripts agents vérifié par l’assembleur : 83 commandes référencent 32 points d’entrée présents et hachés; manifeste de 59 entrées critiques.
- Ajout du lecteur partagé des résultats Motion et mise à jour des descriptions et consignes associées.
- Mise à jour des liens d’exemple et des rapports du paquet vers r28; `/tools` reste actif pendant que la migration progresse.

## Prévention

- Produire l’archive depuis le packager officiel et le runtime autonome; ne pas reconstruire un ZIP manuel.
- Tester le ZIP extrait puis installé en dehors du dépôt, pas seulement le dossier de staging.
- Conserver l’archive précédente comme snapshot historique et préciser les fonctions qui n’ont pas été exercées.
- Ne pas déclarer la migration prête au complet tant que les matrices 18 modules + 2 pages et l’installation visuelle ne sont pas validées.

## Validation

- Précontrôle avant build : 16 594 Mio mémoire libre, 92,7 Gio disque libre, 8 processeurs logiques; build sous 4 threads (moitié du budget CPU).
- `pnpm install --offline --frozen-lockfile --ignore-scripts --ignore-workspace` réussi avec pnpm 10.25.0; zéro paquet téléchargé.
- Build Release réussi; 59 empreintes critiques et 32/32 points d’entrée agents vérifiés.
- ZIP : 681 297 542 octets, SHA-256 `5A522E6931F55D5700A9E73BB595ED216CD212B31E4444245412BF9B45E3045A`; 7-Zip : `Everything is Ok`, 47 604 fichiers, 4 296 dossiers, 1 904 897 957 octets décompressés.
- `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` : 116 réussis, 0 échec, 1 test local D1 ignoré.
- `test-runtime-package.ps1 -PackageRoot <archive.zip>` : code 0 depuis l’extraction et l’installation temporaire; CLI 18 modules/2 pages/83 scripts, 32/32 fichiers, recherche médias, préflight Texte dynamique, services et fixtures CapCut, HyperFrames hors réseau, désinstallation conservant les données.
- `test-installers.ps1` : réussite du raccourci, installation, mise à jour, rejet de paquet altéré et désinstallation avec données conservées.
- `test-project-dossier-create.ps1` : 1/1 scénario de création/reprise sur fixture synthétique.

## Limites / risques

Le smoke ne lance pas de rendu Remotion et n’inspecte pas visuellement les écrans métier depuis l’installation. Les 18 modules ne sont pas tous portés; aucun des 18 n’est déclaré complet. La recherche GUI n’a pas de contrôle visuel automatisé, et les opérations CapCut n’ont utilisé aucun brouillon utilisateur.
