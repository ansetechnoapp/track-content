# Paquet Windows Track Content Desktop r17

## Contexte

Le 2 octobre 2026, l’ajout du sélecteur de vidéos du registre média par projet a été assemblé dans le paquet Windows r17.

## Symptôme observé

La suite Rust avait révélé qu’une référence de registre logique (`workflow:clip-a`) s’affichait par erreur comme un nom de fichier.

## Cause confirmée

Le découpage de chemin de `PathBuf::file_name()` s’appliquait à une référence non locale malgré l’absence d’un chemin absolu.

## Résolution

- Le nom affiché retombe sur le libellé de la ressource pour les références non absolues; aucune fausse copie locale n’est fabriquée.
- L’application Desktop est reconstruite dans `dist-native-20261002-r17`.

## Prévention

Garder les références logiques sous forme d’identifiants; le chemin local n’est renseigné qu’à partir d’un chemin de fichier absolu choisi ou importé.

## Validation

- Archive : 681 259 687 octets, SHA-256 `8B86821CCF7BC052100B415D6D82D0149103308FBCBF92230E3EA1A96FCBD624`.
- 7-Zip : 47 601 fichiers, 4 296 dossiers; archive testée intégralement.
- `test-runtime-package.ps1` : installation isolée, démarrage GUI/SQLite, CLI 18 modules/2 pages, 81 scripts, scénarios CapCut synthétiques, précontrôle HyperFrames hors réseau, désinstallation avec données conservées; code 0.
- `test-installers.ps1` : installation, mise à jour et désinstallation avec raccourci, refus d’altération et conservation des données; code 0.
- `track-content-desktop tool comparison` exécuté depuis le binaire du paquet expose la recherche/sélection du registre du `projectId` courant.

## Limites

La GUI démarre dans le smoke, mais ses boutons n’ont pas été inspectés visuellement. Aucune production réelle ni aucun projet CapCut utilisateur n’a été modifié; le portage intégral des 18 modules reste inachevé.
