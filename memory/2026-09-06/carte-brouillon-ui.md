# Correction de la carte de brouillon — 6 septembre 2026

## Contexte

- Surface concernée : carte de l’Inbox `Brouillons` dans le Track Content Studio.
- Demande : corriger les défauts visibles sur la capture de la carte.
- Action réalisée le 6 septembre 2026, sans nouvelle dépendance ni service payant.

## Symptôme observé

- Les boutons de déplacement haut/bas se superposaient au troisième bouton d’action et pouvaient masquer `Archiver`.
- Une carte courte affichait un grand espace vide entre la source et l’alerte de doublon.
- Le bloc de tags vide réservait de la hauteur.
- Les textes secondaires et les contrôles étaient trop petits et peu contrastés.
- Le titre par défaut `Nouvelle carte`, le symbole `⌁` et l’alerte `Doublon possible` manquaient de clarté visuelle.

## Cause confirmée

- `.idea-draft-card-reorder` était positionné en absolu au-dessus de la zone d’actions.
- `.idea-draft-card-open` utilisait `flex: 1`, forçant le contenu court à occuper tout l’espace disponible.
- `.idea-draft-card-tags` était toujours rendu avec une hauteur minimale, même sans tag.
- La carte utilisait des tailles de texte et de zones de clic trop faibles pour une interface consultée sur petit écran.

## Résolution

- Déplacement des commandes haut/bas dans la grille d’actions, avec le libellé visible `Ordre` et des infobulles.
- Suppression de la croissance artificielle du bloc de contenu et de la hauteur réservée aux tags absents.
- Remplacement de `Nouvelle carte` par `Sans titre` dans l’affichage d’une carte non renseignée.
- Remplacement du symbole de source vide par un séparateur neutre et du texte par `Aucune source liée`.
- Renforcement de la hiérarchie typographique, des contrastes, des espacements, des états de focus et des zones de clic.
- Mise en forme de l’alerte doublon avec un indicateur visuel explicite.
- Fichiers concernés : `app/components/idea-drafts-inbox.tsx`, `app/globals.css`.

## Prévention

- Ne jamais positionner un contrôle d’action au-dessus d’un autre contrôle interactif.
- Ne pas conserver de hauteur minimale pour un sous-bloc vide.
- Les commandes doivent afficher leur intention ; les contrôles iconographiques doivent conserver un libellé accessible et une infobulle utile.
- Vérifier la carte en largeur mobile avant toute validation visuelle.

## Validation

- `pnpm typecheck` : réussi.
- ESLint ciblé sur `app/components/idea-drafts-inbox.tsx` : réussi.
- `node --experimental-strip-types --test tests/browser-drafts.test.mjs` : 5 tests réussis.
- `pnpm build` : réussi, routes Inbox conservées.
- `git diff --check` : réussi ; les avertissements restants concernent uniquement la conversion de fin de ligne Windows du dépôt.

## Limites / risques

- La validation interactive authentifiée dans le navigateur n’a pas été exécutée, car elle n’était pas demandée dans ce tour.
- Les changements restent limités à l’affichage et à la structure de la carte ; la détection de doublons et la persistance existantes n’ont pas été modifiées.
