# Audit du code Visuels du script et des preuves média

Date : 17 novembre 2026

## Contexte

Audit de la livraison qui ajoute l’import local vérifié, le transfert `transfer-all`, la galerie distante, le transport partagé de Visuels et les aperçus de composition par plage. Audit parallèle du compte rendu de recherche du projet 16.

## Symptômes observés

- La capture GUI prescrite échouait avant de lancer Desktop.
- Le rapport du projet 16 décrivait une shortlist, tandis que l’état média du projet comportait des répétitions de sources et aucun export MP4 de contrôle.
- `desktop status` ne trouvait aucune fenêtre live. L’audit du registre projet n’a pas pu interroger Tools/D1 ni CapCut.

## Causes confirmées

- `packaging/test-gui-snapshots.mjs` déclarait deux fois `scriptVisualMediaPath`; après suppression de la première déclaration, le premier essai a aussi révélé que `userProfile` et `local` n’étaient pas initialisés après la création du profil temporaire.
- Les six médias acquis le 12 novembre sont présents et leurs empreintes correspondent. Le relevé `timeline-placement.json` contient 66 placements issus de six médias : vidéo 1 fois, quatre images 13–17 fois, image du lac 4 fois. Les répertoires de prévisualisation 240p/360p ne contiennent que `.gitkeep`.
- Le rapport du 17 novembre n’a acquis aucun des nouveaux candidats; il était une shortlist de recherche et non une livraison visuelle validée.

## Résolution

- Le harnais de capture utilise maintenant un profil temporaire isolé avec `UserProfile`, `LocalAppData` et `Roaming`; la fixture image reste sous le projet synthétique canonique.
- Le rapport média précise maintenant la date des six acquisitions existantes, les comptes de réutilisation, l’absence de MP4 et son statut de shortlist.
- Aucun transfert réel ni changement d’identité de projet n’a été exécuté.

## Prévention

- Exécuter `node --check native/track-content-desktop/packaging/test-gui-snapshots.mjs` avant le harnais GUI.
- Distinguer la recherche, l’acquisition vérifiée, le placement dans la composition et l’inspection d’un MP4. Une liste de liens ne prouve pas une livraison média.
- Vérifier la diversité par identifiant média dans les placements; une couverture temporelle sans trou ne garantit pas la diversité des sources.

## Validation

- `cargo test --package track-content-desktop --locked --offline --jobs 2` : 1 116 tests réussis, 4 ignorés; tests d’intégration : 7 réussis.
- Suites Node ciblées du rendu : 57 réussies.
- Build `gui-diagnostics` réussi; captures synthétiques 1920×1080 et 1280×820 inspectées dans `work/audit-script-visuals-wide-20261117/` et `work/audit-script-visuals-compact-20261117/`. Le PNG large montre la carte média locale, l’inspecteur narratif et le transport/playhead partagé.
- Six fichiers acquis le 12 novembre : 6/6 présents, taille et SHA-256 conformes aux reçus.
- `rustfmt --check`, `node --check` et `git diff --check` réussis.

## Limites / risques

- Les captures utilisent une fixture synthétique et ne prouvent ni l’état du projet 16 dans une fenêtre live, ni les clics Play/Espace, ni les téléchargements distants. Le manifeste de capture garde `actionParityTested: false` et `releasePackageTested: false`.
- Les médias du projet 16 ne sont pas conformes à la règle de diversité et aucun aperçu MP4 n’a été inspecté. La passe média reste incomplète.
- Le candidat local sélectionné dans l’UI conserve le chemin canonique du fichier d’origine jusqu’au transfert; le transfert revalide l’empreinte puis copie l’asset de composition. Le candidat reste dépendant de la présence de ce fichier avant transfert.
- Le registre local a 16 dossiers dans `project/`, `Index.md` et Desktop, mais sa parité Studio/D1/CapCut est non vérifiée, car les services locaux étaient hors ligne.
