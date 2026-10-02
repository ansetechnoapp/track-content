# Paquet Windows Track Content Desktop r24

## Résultat

- Archive `native/track-content-desktop/dist-native-20261002-r24/TrackContentDesktop-0.1.0.zip`, 681 286 476 octets, SHA-256 `09F5414E3B1B0ECD35DC76A6A607D29DE6AABCCA75DE385400FD4E121FC17997`.
- 7-Zip : `Everything is Ok`, 47 603 fichiers, 4 296 dossiers, 1 904 869 073 octets décompressés.
- Manifeste : 59 fichiers critiques; 83 scripts agents et leurs 32 points d’entrée locaux présents, hachés et vérifiés.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 115 réussis, 0 échec, 1 ignoré.
- `test-runtime-package.ps1 -PackageRoot <archive.zip>` extrait l’archive sous `%TEMP%`, vérifie ses empreintes et passe l’installation GUI/SQLite/CLI, les fixtures CapCut, FFmpeg, HyperFrames sans réseau et la désinstallation en conservant les données.
- `test-installers.ps1` passe : raccourci, installation, mise à jour, rejet d’un paquet altéré et désinstallation sans perte des données.

## Limites

Les 18 modules sont partiels. Le smoke HyperFrames valide le précontrôle et `check` hors réseau, pas un rendu réel depuis egui; le lecteur dédié du module n’a pas été vérifié visuellement. Aucun brouillon CapCut utilisateur n’a été ouvert ou modifié.
