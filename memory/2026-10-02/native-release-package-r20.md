# Paquet Windows Track Content Desktop r20

## Faits observés

Le snapshot r20 ajoute une vérification du module Compilation depuis l’installation réelle. Il conserve l’append Comparaison de r19 et le smoke runtime étendu.

## Validation

- ZIP : `native/track-content-desktop/dist-native-20261002-r20/TrackContentDesktop-0.1.0.zip`, 681 280 128 octets, SHA-256 `AA87E780203578BA8FFA7DFAB3AB8BD14484A2886159716BF50B0114BA57CAF0`.
- 7-Zip : `Everything is Ok`, 47 602 fichiers, 4 296 dossiers, 1 904 846 395 octets extraits.
- Manifeste : 33 empreintes SHA-256, incluant le runner et le service Compilation.
- `test-runtime-package.ps1` : CLI 18/2/83, trois actions Compilation présentes, cinq tests exécutés en important les scripts depuis le chemin d’installation, append Comparaison empaqueté, démarrage GUI/SQLite, FFmpeg/HyperFrames et conservation des données à la désinstallation.
- `test-installers.ps1` : installation/mise à jour, raccourci, rejet d’un paquet altéré et désinstallation avec données préservées.

## Limites

Le catalogue binaire affiche alors encore des phrases antérieures indiquant que les validations du paquet restent à faire. Elles ont été mises à jour dans les sources puis incluses dans r21. Ni r20 ni r21 ne valident chaque flux egui ou un brouillon CapCut utilisateur.
