# Paquet Windows Track Content Desktop r16

## Faits observés

- Le snapshot r15 ne contenait ni l’accès asynchrone aux images du module Animation des captures ni l’aperçu vidéo A/B ajouté au module Comparaison.
- Le runtime hors ligne existe sous `native/track-content-desktop/runtime/` et le script d’assemblage contrôle la mémoire, le disque, les versions, les entrées du manifeste et les points de réanalyse.

## Cause confirmée

Le paquet précédemment distribué avait été construit avant ces corrections GUI; il ne représentait donc pas les sources courantes.

## Résolution

- Assemblage complet Release dans `native/track-content-desktop/dist-native-20261002-r16/` depuis les sources actuelles, avec installation pnpm hors ligne et compilation Cargo surveillée.
- Création d’un ZIP de 681 253 734 octets, SHA-256 `1E17103F4BC60047E71409355AB3E42E065CF03D5092AA1735ED9A4F6E51EB9C`.
- Mise à jour de l’inventaire de validation et du README pour distinguer r16 du snapshot r15.

## Validation

- 7-Zip : Everything is Ok; 47 601 fichiers, 4 296 dossiers, 1 904 733 544 octets décompressés.
- `test-installers.ps1` : installation, raccourci, mise à jour, rejet d’un paquet altéré et désinstallation avec données conservées.
- `test-runtime-package.ps1` : code 0 hors dépôt; initialisation GUI/SQLite, CLI 18 modules/2 pages/81 scripts, scénarios CapCut synthétiques, export stickman décodé par FFmpeg et désinstallation avec données de test conservées.
- Tests Rust actuels : 111 réussis, 0 échec, 1 ignoré.

## Limites et prévention

La GUI n’a pas été inspectée visuellement et le smoke n’actionne pas le nouveau bouton de prévisualisation Comparaison. Le registre média et l’écriture CapCut de ce module restent à raccorder; la parité métier des 18 modules n’est pas complète. `/tools` reste la surface web active jusqu’à validation intégrale.
