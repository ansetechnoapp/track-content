# Validation du paquet Windows Desktop 0.1.0

Validation réalisée le 1 octobre 2026 sur le paquet Release `dist-native-20261001-audio-workspace/`.

## Paquet vérifié

- Archive : `TrackContentDesktop-0.1.0.zip`, 680 482 094 octets; SHA-256 `1F99ACE930E2B6742D27A69AF6A628DBE6D7B3741F9700BAD22F45F98C1052A7`.
- `7z.exe t -tzip -mmt=2` : `Everything is Ok`, 47 581 fichiers, 4 295 dossiers, 1 901 493 312 octets décompressés.
- Lanceur empaqueté : 23 468 032 octets, SHA-256 `853594BF35C8DEB95CFB57694B5BAE07548355A2F056D8BBDCB95149342CE9BB`; identique au binaire `target/release` utilisé par l’assembleur.
- Le manifeste version 1 et les empreintes des fichiers critiques sont calculés pendant l’assemblage. Le runtime embarque Node, Bun, FFmpeg/FFprobe, Python/VTracer/Pillow et HyperFrames/Chromium headless pour les scripts concernés.

## Tests exécutés

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 90 réussis, 0 échec, 1 ignoré.
- Test Release ciblé `imports_real_project_production_to_a_temporary_desktop_copy_when_configured`, avec `TRACK_CONTENT_TEST_PROJECT_SOURCE=project` : 1 réussi en 283,17 s, 90 filtrés. Il importe les 7 dossiers-projets, plus de 2 Gio de livrables et les exécutions historiques dans une copie temporaire; il vérifie le rejeu idempotent.
- `pnpm run scripts:doctor` : 76 scripts agents, 5 raccourcis et 60 commandes pnpm valides.
- `test-runtime-package.ps1` a terminé avec code 0 dans un `LOCALAPPDATA` temporaire : installation par utilisateur, démarrage de la GUI et création de `track-content.db`, CLI depuis l’extérieur du dépôt (18 modules, 2 pages stickman, 76 scripts), aperçu agent Dossiers en lecture seule, plan CapCut sur fixture synthétique, services CapCut embarqués, export MP4 stickman décodé par FFmpeg, précontrôle HyperFrames prêt et `hyperframes check` sans réseau, désinstallation avec conservation des données.
- `git diff --check` sur les fichiers de cette tranche et les documents de paquet : code 0; seuls les avertissements de normalisation LF/CRLF de Git apparaissent.

## Assemblage

`Build-DesktopPackage.ps1` a terminé intégralement sur les sources actuelles. Il résout Cargo avec `rustup which cargo`, écrit stdout/stderr dans le staging et construit l’archive avec `tar.exe`. Deux autres tâches de packaging ont utilisé le même cache Cargo et volume pendant l’assemblage; le verrou Cargo a sérialisé les compilations. Aucune d’elles n’a été interrompue.

Un paquet précédent avait été repris manuellement depuis un staging après la compilation. Le paquet référencé dans ce document est un nouvel assemblage complet, avec le correctif Cargo du script exécuté de bout en bout; le paquet snapshot antérieur et ses empreintes restent décrits dans `memory/2026-10-01/native-audio-preview-package-snapshot.md`.

## Limites restantes

Le smoke test utilise le compte Windows courant avec un `LOCALAPPDATA` temporaire et `-SkipShortcut`; il démarre le processus GUI et vérifie sa base, mais n’inspecte pas visuellement la fenêtre egui. Il ne valide pas un autre compte Windows, un profil navigateur réel, un rendu HyperFrames complet, un projet Audacity réel, les contrôles audio MCI à l’écoute, un flux CapCut sur brouillon réel ni toutes les actions métier des 18 modules. La parité totale n’est pas validée; `/tools` reste actif et ne doit pas devenir consultable seulement.
