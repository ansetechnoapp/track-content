# Paquet Windows Track Content Desktop r19

## Faits observés

Le 2 octobre 2026, le snapshot Windows r19 a été assemblé dans `native/track-content-desktop/dist-native-20261002-r19/`. Le binaire Release compile et le manifeste du paquet référence 31 fichiers critiques.

## Résolution et résultat

- Archive : `TrackContentDesktop-0.1.0.zip`, 681 279 000 octets, SHA-256 `CDC86EC3190766E530E0A488DDFF13239AED1BD0F98D5884DD60F6AD1E00AF03`.
- `7z t` : `Everything is Ok`; 47 602 fichiers, 4 296 dossiers, 1 904 841 085 octets décompressés.
- `test-runtime-package.ps1` : passage après correction d’une assertion, démarrage GUI/base SQLite hors dépôt, CLI 18 modules/2 références stickman/83 scripts, audit CLI et parcours CapCut synthétiques, FFmpeg/HyperFrames, désinstallation conservant les données. Le smoke lance également les services et le runner Comparaison installés sur une fixture CapCut, avec préflight sans écriture et append transactionnel.
- `test-installers.ps1` : raccourci, installation, mise à jour, rejet d’un paquet altéré et désinstallation préservant les données.

## Cause de l’échec initial du smoke

La propriété `available_script_ids` du JSON `tool comparison` est sous `module`, conformément à `print_tool` dans `agent_cli.rs`. L’assertion récente la cherchait à la racine sous StrictMode PowerShell; elle échouait avant les scénarios suivants. Le test a été corrigé vers `$comparisonTool.module.available_script_ids`, puis relancé avec succès. Aucune recompilation du binaire n’était requise pour cette seule correction du harness.

## Prévention et limites

Pour les réponses `track-content-desktop tool <id>`, inspecter le schéma sous `module`; seule la commande `tools` expose chaque module sous `modules[]`. Continuer à tester le runtime installé avec des fixtures temporaires. Le paquet r19 ne certifie pas la parité complète `/tools` ni les contrôles GUI visuels. Aucun draft utilisateur n’a été ouvert ou modifié.
