# Snapshot d’installation Track Content Desktop 0.1.0 — r8

## Contexte

Le 1 octobre 2026, création et validation d’un nouveau paquet par utilisateur après l’ajout du service natif de synchronisation vocale CapCut et du parcours empaqueté de création/reprise projet-Dossier.

## Symptôme observé

Deux assemblages concurrents ont écrit dans le même chemin d’archive. La première archive ZIP produite a échoué au contrôle CRC et ne pouvait pas être livrée.

## Cause confirmée

Les deux processus de packaging ont utilisé le même nom de sortie. Le dossier extrait du paquet est resté intact; les erreurs CRC concernaient l’archive ZIP écrite en concurrence.

## Résolution

- Le smoke runtime a été exécuté sur le dossier de paquet r8 installé dans un profil temporaire.
- Après son succès, l’archive finale a été reconstruite à partir du dossier de paquet intact vers un chemin distinct, puis installée sous le nom standard `TrackContentDesktop-0.1.0.zip`.
- Le manifeste embarque 20 fichiers critiques; les nouvelles entrées contrôlent le service et le schéma de synchronisation vocale CapCut. Le registre distribué contient 79 scripts.
- `/tools` reste actif : le paquet valide le démarrage et des parcours ciblés, pas la parité complète des 18 outils.

## Prévention

Donner un répertoire de sortie unique à chaque assemblage. Ne promouvoir une archive qu’après un contrôle 7-Zip complet; vérifier ensuite sa taille et son SHA-256.

## Validation

- Installation smoke dans un `LOCALAPPDATA` temporaire : code 0; GUI démarrée hors dépôt, base SQLite créée, CLI avec 18 modules/2 pages stickman/79 scripts.
- Synchronisation vocale CapCut allowlistée présente dans la CLI et les fichiers embarqués; le smoke valide les contrats et la présence, sans l’exécuter sur un brouillon réel.
- Création et reprise projet-Dossier sur fixture CapCut isolée : code 0; runner/CLI/SQLite confirment la reprise idempotente.
- `test-installers.ps1` : code 0; raccourci, refus d’un paquet altéré, mise à jour et désinstallation préservent les données du profil synthétique isolé.
- Dossiers en lecture seule, audit/plan CapCut, export Stickman et décodage FFmpeg, précontrôle HyperFrames hors réseau, désinstallation et conservation des données : réussis dans le smoke.
- ZIP final : 680 667 356 octets; SHA-256 `4FCCD0E773168EA567928C94312BDABE847C1CD3158D45F72E83B43DEC636DBA`; 7-Zip : `Everything is Ok`, 47 587 fichiers, 4 295 dossiers et 1 902 139 012 octets décompressés.
- Suite Rust : 97 réussis, 0 échec, 1 ignoré. Tests Node ciblés : 22 réussis; runner Dossiers : 3 réussis; `scripts:doctor` : 79 scripts agents, 5 raccourcis, 61 commandes pnpm.

## Limites / risques

Pas d’inspection visuelle de la fenêtre egui. La matrice des 18 outils, l’import d’un vrai profil navigateur, un rendu HyperFrames complet, l’écoute audio réelle et l’ensemble des opérations sur copies CapCut/Audacity restent à valider. Le produit `/tools` demeure requis pendant cette transition.
