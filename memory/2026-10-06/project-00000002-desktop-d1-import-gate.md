# Projet 00000002 — contrôle de l’import Desktop D1 — 6 octobre 2026

## Contexte

L’utilisateur a demandé de reprendre le montage de « La discipline bat la motivation » et de situer l’étape de production. Le plan du 4 octobre indiquait que le projet était absent de Desktop et que l’import n’avait pas commencé.

## Symptôme observé

`pnpm run project:registry-audit` confirme sept identités dans le registre Desktop, Studio/D1 et `project/`. Le CLI Desktop source vérifie aussi le `projectId` et le `draftId` exacts de `00000002`, mais `projects show` retourne `native_business_available: false`. L’aperçu D1 trouve sept projets nouveaux, dix révisions historiques, sept liaisons sûres, zéro conflit et zéro liaison bloquée. Aucun audio n’est encore généré.

## Cause confirmée

La synchronisation de `project_registry` projette uniquement les identités; elle n’importe pas les révisions et historiques métier D1. `DossierStore::discover()` lit directement le registre canonique `project/`, donc les réponses de `dossiers list/show` ne prouvent pas qu’un import Desktop des dossiers a eu lieu. L’aperçu Dossiers échoue avant de hacher les fichiers lourds tant que le projet métier D1 correspondant manque dans SQLite Desktop.

Le binaire empaqueté `dist/TrackContentDesktop-0.1.0` était plus ancien et ne reconnaissait pas les commandes `projects`; le binaire courant `target/debug/track-content-desktop.exe` a été utilisé ensuite. L’argument de `dossiers import-preview` doit être le dossier `project/`, pas la racine du dépôt.

## Résolution

- Aperçu D1 exécuté en lecture seule sur la base locale Wrangler. Empreinte source : `35d21077bf66630889b950f53867faaceab4aa84495d6b757d8b06d7f787c224`.
- Aucune écriture n’a été faite dans SQLite Desktop, les sources D1, CapCut ou les médias.
- `project/00000002/plan.md` a été actualisé avec l’état vérifié, le résultat de l’aperçu et le portillon de confirmation Desktop.
- La confirmation d’import D1 est une action de la fenêtre Desktop; le flux ne fournit pas d’application CLI. Elle porte sur les sept projets, pas uniquement `00000002`.

## Prévention

- Contrôler `native_business_available` dans `projects show`; la présence d’un `projectId` dans `project_registry` ne prouve pas que les données D1 sont importées.
- Ne pas conclure que les documents ont été importés à partir de `dossiers list/show`, qui lit la source canonique.
- Avant l’import volumineux, prévisualiser D1 dans le Desktop et confirmer son empreinte. Une fois D1 confirmé, relancer `dossiers import-preview` avec le chemin de `project/`, puis appliquer seulement l’aperçu fingerprinté déjà autorisé.
- Utiliser le binaire Desktop construit depuis le code courant pour les commandes récentes; l’archive `dist` peut être en retard.

## Validation

- Audit du registre : 7 dossiers, 7 identités Desktop, 7 projets Studio/D1; état synchronisé.
- `projects list/show` : liaison du projet `00000002` vérifiée, `synchronization.verified: true`, données métier non disponibles.
- Aperçu D1 : 7 projets, 6 actifs, 1 archivé, 10 historiques, 7 liaisons sûres, 0 conflit, 0 liaison bloquée.
- `dossiers import-preview` avec `project/` s’arrête sur l’absence des données métier avant de hacher les médias. Aucun import ni génération n’a été lancé.

## Limites

La validation du script est acquise, mais l’audition Edge TTS, la narration complète, le minutage, l’analyse rythmique, les visuels et le rendu HyperFrames restent à faire. L’utilisateur doit confirmer l’import D1 dans Desktop, puis écouter et valider l’audition avant la suite. La timeline CapCut reste inchangée.
