# Paquet Windows Track Content Desktop r22

## Résultat

- Archive `native/track-content-desktop/dist-native-20261002-r22/TrackContentDesktop-0.1.0.zip`, 681 281 447 octets, SHA-256 `C1E606A78B3E58BFD7467E7B14330992147EF6D615D500B2D8A67E979ABAE371`.
- 7-Zip : `Everything is Ok`, 47 602 fichiers, 4 296 dossiers, 1 904 852 155 octets décompressés.
- Manifeste : 35 fichiers critiques, incluant `tools/capcut-caption-conversion-service.mjs` et `tools/capcut-caption-native-runner.mjs`.

## Validation

- Cargo : 115 tests réussis, 0 échec, 1 ignoré.
- `test-runtime-package.ps1` : installation par utilisateur temporaire, GUI/SQLite hors dépôt, CLI 18 modules/2 pages stickman/83 scripts, deux actions `reuse` présentes, quatre tests de légendes Pro chargés depuis l’installation, cinq tests Compilation installés, append Comparaison installé sur fixture, tests CapCut synthétiques, stickman/FFmpeg, HyperFrames hors réseau et désinstallation avec données préservées.
- `test-installers.ps1` : raccourci, installation/mise à jour, rejet d’un paquet altéré et désinstallation préservant les données.

## Limites

Les modules sont toujours en migration; la matrice n’est pas entièrement verte. Aucun brouillon CapCut utilisateur n’a été ouvert. La conversion sur copie réelle et l’interface egui n’ont pas été vérifiées visuellement.
