# Validation du paquet Windows Desktop 0.1.0 — r6

## Contexte

Le 1er octobre 2026, assemblage complet du paquet natif Release r6 depuis les sources Desktop actualisées, avec création native projet/Dossier et 77 scripts agents.

## Symptôme observé

Le snapshot r5 ne contenait ni la dernière évolution du module Dossiers ni le registre agent à 77 scripts; il ne pouvait donc pas servir à vérifier ces changements.

## Cause confirmée

Les snapshots ZIP sont immuables et leur manifeste vérifie les fichiers embarqués. Toute modification du code après r5 demandait un nouvel assemblage et un nouveau test d’installation.

## Résolution

Création isolée de `native/track-content-desktop/dist-native-20261001-r6/` avec `Build-DesktopPackage.ps1`. L’archive contient le lanceur, le runtime local Node/Bun/Python/FFmpeg/HyperFrames, les ressources et le registre agent; le manifeste v1 contrôle 18 fichiers critiques.

## Prévention

Après un changement de code embarqué, utiliser un nouveau dossier `dist-native-*`, vérifier l’archive et ses empreintes, installer dans un `LOCALAPPDATA` temporaire depuis un répertoire hors dépôt, puis tester la désinstallation et la conservation des données. Ne pas promouvoir le ZIP comme remplacement de `/tools` sur la seule base de son installation.

## Validation

- ZIP : 680 615 908 octets, SHA-256 `F966F6CED04CF7376A158C6DD4C0BF6C15A1450A8AE994194A1E6484DA889C43`; 7-Zip `Everything is Ok`, 47 583 fichiers, 4 295 dossiers, 1 901 946 807 octets décompressés.
- Lanceur : 23 815 680 octets, SHA-256 `A2623F2CA55910098696EF34651C593ECE1E6E94CB9611A4739D0FB0DFA85ABB`.
- Smoke paquet : code 0; le processus GUI démarre hors dépôt et crée `track-content.db`; CLI 18 modules, 2 pages stickman et 77 scripts; Dossiers en aperçu, fixture CapCut, MP4 stickman décodé par FFmpeg, HyperFrames prêt et `check` sans réseau; désinstallation sans perte des données.
- Smoke installateur : raccourci, installation, rejet d’un lanceur altéré, mise à jour et désinstallation sans perte des données.
- Node ciblé : 9 réussis, 0 échec. `pnpm run scripts:doctor` : 77 scripts agents, 5 raccourcis, 60 commandes pnpm valides.

## Limites / risques

Le test démarre la GUI mais ne l’inspecte pas visuellement. Il n’exécute pas une création de projet à partir d’un vrai profil CapCut, un profil navigateur réel, un rendu HyperFrames complet, une écoute audio réelle, ni tous les réglages des 18 modules. La parité complète reste à valider; `/tools` reste actif.
