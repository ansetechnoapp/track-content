# Correction des projets dupliqués — 6 septembre 2026

## Contexte

- Gestionnaire de projets du Track Content Studio et surface Production.
- Correction demandée après constat de 9 copies identiques de « La maison oubliée reprend vie ».
- Aucun service payant ni nouvelle dépendance utilisé.

## Symptôme observé

- La base locale contenait 13 projets actifs, dont 9 projets `maison-renovee-verticale-recup-*` portant le même contenu.
- Production rendait une bibliothèque « Mes projets » en plus du gestionnaire global « Gérer tes projets vidéo ».

## Cause confirmée

- La migration legacy vérifiait uniquement l’identifiant d’origine. En cas de collision avec un projet différent, elle fabriquait un nouvel identifiant avec `Date.now()`.
- L’indicateur `migrated` dépendait de la copie IndexedDB ; pendant l’incident IndexedDB, chaque nouvelle session recréait donc une copie.
- Le composant Production possédait son propre filtrage, sa recherche, son archivage et sa création de projets alors que `StudioProjectManager` fournissait déjà ces fonctions globalement.

## Résolution

- Ajout d’une empreinte de migration qui ignore les champs volatils et les identifiants ; une fiche équivalente existante est maintenant ignorée.
- Remplacement des identifiants de récupération horodatés ou aléatoires par un identifiant stable dérivé de l’empreinte.
- Suppression de la seconde bibliothèque de projets, du sélecteur local et de la création/archivage dupliqués dans `content-production-studio.tsx` et `globals.css`.
- Conservation du gestionnaire global comme point unique de recherche, création, sélection et archivage.
- Conservation de `maison-renovee-verticale-recup-1788630962300`, renommé « La maison oubliée reprend vie » ; archivage réversible des 8 autres copies.
- Audit senior complémentaire : empreinte rendue indépendante de l’ordre des clés JSON et du suffixe technique de récupération ; suppression de l’ouverture redondante dans chaque fiche du gestionnaire.

## Prévention

- Toute récupération legacy doit être idempotente même lorsque la copie navigateur est indisponible.
- L’empreinte doit être canonique et conserver le titre métier ; seul le suffixe technique « copie locale récupérée » est normalisé.
- Un projet ne doit avoir qu’un seul gestionnaire global ; les surfaces métier ne doivent pas réimplémenter sa bibliothèque.
- Une fiche ne doit exposer qu’une seule action d’ouverture explicite ; les autres actions restent séparées et nommées.
- Préférer l’archivage réversible à la suppression immédiate pour les doublons historiques.

## Validation

- API locale : 18 projets au total, 5 actifs, 13 archivés, une seule copie active du projet récupéré.
- `pnpm typecheck` : réussi.
- ESLint ciblé : réussi.
- `pnpm test` : build réussi, 142 tests réussis.
- Audit après correction : lint ciblé et typecheck réussis ; état API inchangé à 18 projets, 5 actifs, 13 archivés, 1 récupération active.
- Contrat ajouté : `tests/project-deduplication-contract.test.mjs`.
- `git diff --check` : réussi.

## Limites / risques

- Les 5 archives techniques existantes ont été conservées volontairement.
- La validation visuelle interactive du navigateur n’a pas été exécutée dans ce tour ; le build, les contrats et l’API locale ont été contrôlés.
