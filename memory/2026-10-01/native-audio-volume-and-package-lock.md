# Volume de préécoute et verrou de paquet natif

## Contexte

Dans la matrice de parité, le volume de l’écoute intégrée était le dernier réglage manquant de la surface Opérations et résultats. Pendant la création du paquet r8, le contrôle 7-Zip a signalé des erreurs CRC/en-têtes sur la première archive observée. Le backend MCI essayé d’abord a refusé `setaudio` avec le pilote waveform audio Windows; le paquet r8 ne contient donc pas la correction waveOut livrée ensuite dans r9.

## Symptômes observés

- Le lecteur Windows et les lecteurs des comparatifs de voix/Audacity n’exposaient pas de réglage de volume.
- Deux processus `tar.exe` et deux dossiers `.staging-*` ont été observés sous le même `OutputRoot`; un premier ZIP (SHA-256 `A4FA1EB967357E7419EA0F532C5B2C91C9968C90FE6561D4598CCFC63F4EE5E4`) a échoué à 7-Zip avec 1 138 éléments en erreur.
- L’archive r8 présente après reconstruction depuis le dossier paquet est 680 667 356 octets, SHA-256 `4FCCD0E773168EA567928C94312BDABE847C1CD3158D45F72E83B43DEC636DBA`; un nouveau `7z t` s’est terminé avec le code 0.

## Cause confirmée

Le constructeur vérifiait si la destination existait mais ne sérialisait pas deux assemblages qui démarraient ensemble sur le même `OutputRoot`. Les preuves disponibles sont les deux dossiers staging, deux `tar.exe` simultanés et le premier ZIP rejeté par le contrôle CRC. MCI `setaudio` n’est pas accepté par ce pilote waveform audio; la bonne API disponible est waveOut, avec réglage associé au handle du lecteur ouvert.

## Résolution

- `AudioPlayer` expose un volume 0–100 par lecteur via `waveOutSetVolume` sur son handle Windows `HWAVEOUT`; les autres lecteurs et le volume global du système ne sont pas modifiés. La GUI affiche le réglage pour l’écoute d’artefacts, les comparatifs vocaux et les comparatifs Audacity.
- `Build-DesktopPackage.ps1` acquiert `.desktop-package-build.lock` en mode exclusif dans `OutputRoot`; une seconde instance du même dossier échoue avant la compilation.
- `test-package-build-lock.ps1` vérifie ce refus sans lancer de compilation.
- `docs/tool-parity.md`, `packaging/README.md` et `docs/packaging-validation.md` consignent ces contrats.

## Validation

- `cargo test --locked` : 98 réussis, 0 échec, 1 ignoré. Le test Windows synthétique muet ouvre le vrai périphérique waveOut, lance puis met en pause la lecture, règle les volumes 25 % et 100 %, déplace la position, reprend puis arrête; aucun signal audible n’est envoyé.
- `test-package-build-lock.ps1` : code 0, sortie concurrente refusée avant compilation.
- Smoke du paquet r9 : code 0; installation par utilisateur, démarrage GUI/base hors dépôt, CLI (18 modules, 2 pages, 79 scripts), synchro voix, projet-Dossier sur fixture, outils CapCut/FFmpeg/HyperFrames et désinstallation préservant les données.
- `test-installers.ps1` : code 0; raccourci, installation, détection d’altération, mise à jour et désinstallation sans perte des données.
- `7z t` sur l’archive r9 : code 0; 47 588 fichiers, 4 295 dossiers, 1 902 178 879 octets décompressés, 680 682 307 octets compressés; SHA-256 `6CDE03FD8CC0FF44D3AFDD7043EABDCADE06347CD83575EBCAD5D9D949AF18F4`.
- Le lanceur r9 correspond octet pour octet à `target/release/track-content-desktop.exe`; 23 901 184 octets, SHA-256 `44A0AD237D99CDF297699F2F881F58683C2DF68A898202472841F16723F5EB79`.
- `cargo fmt --check` n’a pas pu s’exécuter : le composant `rustfmt` n’est pas installé dans ce toolchain. Aucun composant n’a été ajouté.

## Limites

Cette correction ne ferme pas la migration complète : les 18 modules sont encore déclarés partiels, l’inspection visuelle egui et une écoute avec son audible n’ont pas été faites, et le parcours reste à tester sur des copies CapCut/Audacity réelles.
