# Snapshot d’archive Track Content Desktop 0.1.0 — r7

## Contexte

Le 1er octobre 2026, création d’un snapshot séparé r7 après mise à jour des notes de paquet afin que le dépôt reflète la création native projet/Dossier et les 77 scripts du catalogue.

## Symptôme observé

L’archive r6 était fonctionnellement validée, mais ses fichiers de documentation embarqués décrivaient encore le snapshot précédent. Il fallait publier les notes corrigées sans modifier son binaire déjà testé.

## Cause confirmée

L’assembleur inclut `native/track-content-desktop/README.md` et `packaging/README.md` dans le ZIP; toute modification de ces documents crée un nouvel instantané d’archive, même quand le binaire et les 18 fichiers critiques sont identiques.

## Résolution

`Build-DesktopPackage.ps1` a créé `native/track-content-desktop/dist-native-20261001-r7/`. Le manifeste est version 1; les 18 empreintes critiques concordent exactement avec r6. Aucun fichier du dépôt, de `project/` ni de CapCut réel n’a été transformé pour l’assemblage.

## Prévention

Conserver chaque archive vérifiée dans un dossier unique. Quand seul un document change, comparer les empreintes manifestées pour établir si la validation fonctionnelle antérieure s’applique encore, puis vérifier séparément la nouvelle archive.

## Validation

- ZIP : 680 627 779 octets; SHA-256 `35A623F80F8BEB16321F04947610941D45367032E35ED9B7F4046FC4DF2A68EF`.
- 7-Zip : `Everything is Ok`, 47 584 fichiers, 4 295 dossiers et 1 901 988 750 octets décompressés.
- Lanceur et 17 autres fichiers critiques : SHA-256 identiques au r6; lanceur de 23 815 680 octets, SHA-256 `A2623F2CA55910098696EF34651C593ECE1E6E94CB9611A4739D0FB0DFA85ABB`.
- Le smoke installation/GUI/CLI r7 (18 modules, 2 pages stickman, 77 scripts, fixtures CapCut/Dossiers, FFmpeg, HyperFrames hors réseau, désinstallation préservant les données) passe avec code 0. `test-installers.ps1` passe; la suite Rust est 96/0/1; tests Node ciblés 9/9; doctor 77/5/60.

## Limites / risques

Le r7 a passé 7-Zip et le smoke d’installation en profil temporaire. Aucune inspection visuelle egui ni validation de parité métier intégrale n’a été réalisée; `/tools` reste actif.
