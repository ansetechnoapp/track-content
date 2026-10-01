# Snapshots Desktop 0.1.0 avec préécoute audio

## Contexte

Le 1 octobre 2026, la préécoute audio a été ajoutée à Opérations et résultats. Le paquet Desktop 0.1.0 a été construit dans `native/track-content-desktop/dist-native-20261001-audio-preview-final/` pour valider l’installation et l’archive.

## Symptôme observé

Après la compilation Release, l’assembleur PowerShell restait actif; son staging conservait `cargo.stderr.txt` avec `Finished release profile`, mais n’avait ni lanceur copié ni manifeste créé.

## Cause confirmée

Le processus Cargo interne lancé par le proxy Rustup avait terminé avec succès, alors que le processus PowerShell parent de l’assembleur n’avait pas repris l’exécution. L’observation ne permet pas d’établir pourquoi `Start-Process -Wait` n’a pas rendu la main.

## Résolution

- Arrêt du seul processus PowerShell de packaging après vérification de sa ligne de commande et conservation du staging.
- Vérification du binaire Release existant; resynchronisation des sources dans le staging depuis le dépôt courant au moment de la reprise.
- Recalcul du manifeste depuis les fichiers embarqués, vérification des empreintes, puis création de l’archive à partir du staging.
- `Build-DesktopPackage.ps1` résout désormais le chemin du Cargo de toolchain avec `rustup which cargo`; un build intégral ultérieur reste nécessaire pour vérifier ce changement dans le script.

## Validation

- `test-runtime-package.ps1` a terminé avec code 0 : installation sans privilège sous `LOCALAPPDATA` temporaire, CLI lancée hors du dépôt (18 modules, 2 pages stickman, 76 scripts), fixture synthétique CapCut, export stickman décodé par FFmpeg, HyperFrames sans réseau, désinstallation et données conservées.
- `7z.exe t -tzip -mmt=2` : `Everything is Ok`, 47 583 fichiers, 4 295 dossiers, 1 901 369 683 octets décompressés.
- ZIP : 680 435 666 octets, SHA-256 `DFAF7FF108F9B87D2709E065AAC5DF45646A6A1A890E6F39834E1336D5D2FBD4`.
- Binaire inclus : SHA-256 `216AD397AE48BA0372F1A3542F94C0BE2E73C3AF5B8F9547A9C0DD85FFBA45F1`.

## Nouvel assemblage complet des sources courantes

Après les modifications de `app.rs` et `dossiers.rs`, le 1 octobre 2026, `Build-DesktopPackage.ps1` a été relancé avec le chemin Cargo de toolchain résolu par `rustup which cargo`. Le script a terminé sans reprise manuelle. D’autres assemblages ont tenu le verrou du cache Cargo; les compilations se sont sérialisées.

- Paquet : `native/track-content-desktop/dist-native-20261001-audio-workspace/TrackContentDesktop-0.1.0/`.
- ZIP : 680 482 094 octets, SHA-256 `1F99ACE930E2B6742D27A69AF6A628DBE6D7B3741F9700BAD22F45F98C1052A7`.
- 7-Zip : `Everything is Ok`, 47 581 fichiers, 4 295 dossiers, 1 901 493 312 octets décompressés.
- Exécutable empaqueté et exécutable Release : 23 468 032 octets chacun, SHA-256 identique `853594BF35C8DEB95CFB57694B5BAE07548355A2F056D8BBDCB95149342CE9BB`.
- `test-runtime-package.ps1` : code 0 avec `LOCALAPPDATA` temporaire; démarrage GUI/base SQLite, CLI 18 modules/2 références/76 scripts, dossiers en lecture seule, CapCut synthétique, export stickman/FFmpeg, HyperFrames hors réseau et données conservées après désinstallation.

## Limites

Le premier paquet reste un snapshot historique dépassé par le nouvel assemblage complet. Le paquet courant a passé le smoke test installé, mais la GUI n’a pas été inspectée visuellement; l’audio MCI n’a pas été écouté; les intégrations CapCut/Audacity sur copies réelles et les actions des matrices métier restent à valider. Ne pas rendre `/tools` consultable seulement.
