# Module Captures natif — sources CapCut liées

## Contexte

Correction du module `captures` de Track Content Desktop, le 1 octobre 2026, pendant la migration de `/tools`.

## Symptôme observé

L’écran natif demandait encore un chemin vidéo local, et `video.contact-sheets` acceptait `--input`. Cette interface pouvait donc analyser un média extérieur au brouillon CapCut sélectionné, contrairement au parcours de captures existant.

## Cause confirmée

L’adaptateur initial de captures avait été construit comme un runner de fichiers locaux avant le raccordement des sélecteurs CapCut natifs. Le rapport du 30 septembre signalait explicitement que cette liaison manquait. Les stocks CapCut sous `onlineMaterial` peuvent aussi être chiffrés par XOR `0xD1`; le flux web possédait déjà un décodage vérifié par signature.

## Résolution

- L’écran egui liste les vidéos présentes dans le brouillon CapCut lié et exige une sélection explicite. Il contrôle le `projectId`, le `draftId` persistant et l’égalité exacte du titre Studio/CapCut.
- La CLI fermée expose `captures sources`, `captures resolve-source` et `captures preflight`. Le précontrôle versionné refuse les champs inconnus et les chemins source; il est en lecture seule et indique explicitement que le rendu exige l’approbation GUI Desktop. L’entrée du runner dans le registre est marquée `desktopApprovalOnly`, et le processus enfant vérifie les identifiants du lancement approuvé ainsi que leur correspondance au script et au projet.
- Le runner revalide la liaison native et le `mediaId` au moment du traitement. Le cache inclut l’identité projet/brouillon/média pour ne pas réutiliser un reçu d’une autre source.
- Le décodage CapCut a été extrait dans `tools/capcut-media-source.mjs` et réutilisé par le serveur existant. Un stock XOR est décodé dans le dossier temporaire du rendu, puis supprimé avant l’enregistrement du résultat.
- Le catalogue, la matrice de parité, l’aide CLI et `tools/video-production/README.md` décrivent les commandes et le parcours actualisés.

## Prévention

Les captures natives doivent toujours résoudre une source depuis le média sélectionné du brouillon CapCut lié. Ne jamais réintroduire `--input` ou un champ de chemin libre. Une nouvelle lecture CapCut doit utiliser `capcutSourceEncodingChecked` et `capcutMediaStream`; la signature d’en-tête, le titre exact et la liaison univoque restent préalables. Le CLI sert à inspecter et précontrôler; la décision humaine et le rendu passent par la GUI Desktop et son gestionnaire de scripts.

## Validation

- Tests Node ciblés : 7/7, dont la sélection du brouillon synthétique au titre exact, le refus d’un titre différent, la détection/décryption XOR, la fermeture des arguments et le rendu/cache de planches sur une vidéo synthétique.
- Tests Rust après le changement de contrat : 67/67, dont le schéma fermé et le refus de `source_path` et `confirm`.
- Tests Node ciblés : 8/8; le runner de production lancé directement sans reçu Desktop échoue avant la résolution de source ou le rendu.
- `cargo run -- tool captures` expose bien `captures sources`, `captures resolve-source` et `captures preflight`; `captures sources desktop-global` est refusé avant la lecture d’un projet (code 2).
- `git diff --check` réussit; Git signale uniquement des conversions LF/CRLF dans les fichiers modifiés du dépôt.
- Aucun brouillon CapCut réel, projet utilisateur ni piste n’a été ouvert ou modifié.

## Limites / risques

La liste CapCut et le rendu n’ont pas encore été validés sur un brouillon réel. Le parcours GUI n’a pas été manipulé sur la machine cible et l’installateur autonome n’est pas livré. Les identifiants d’approbation transmis par l’environnement évitent les appels accidentels depuis les chemins CLI documentés, mais ne constituent pas une frontière de sécurité contre un processus arbitraire du même compte Windows qui pourrait falsifier son environnement. Le module Captures demeure partiel dans la matrice de migration.
