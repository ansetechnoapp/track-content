# 2026-09-04 — Interface du composeur A/B

## Contexte

- Première tranche d’implémentation de la refonte UX du composeur de deux vidéos.
- Les modifications existantes du shell et du comparateur ont été conservées avant l’ajout de la présentation latérale.

## Symptôme observé

- Le suivi de préparation occupait la première zone du formulaire sous forme de pastilles.
- Les actions secondaires (nouveau montage, plan CapCut, mémoire) encombraient l’en-tête.
- Une action incomplète ne renvoyait pas directement vers la section à corriger.

## Cause confirmée

- Le composant `video-comparison-builder.tsx` rendait toutes les sections dans une colonne unique.
- Les contrôles existaient déjà dans `readinessItems`, mais aucun panneau sticky ne les exposait comme navigation contextuelle.

## Résolution

- Ajout d’un panneau latéral sticky alimenté par les validations réelles : sources, fichiers, structure, textes, droits, paramètres, audio et intro.
- Ajout d’un bouton d’action contextuelle qui renvoie vers la section concernée.
- Regroupement des actions secondaires dans un élément repliable « Plus d’actions ».
- Ajout d’un aperçu compact des deux sources et du profil d’assemblage dans la première vue, sans recopier les champs avancés.
- Ajout d’une ancre dédiée pour la section de narration.
- Ajout du responsive : le panneau passe au-dessus du contenu sous 1000 px et les actions deviennent empilées sur mobile.
- Remplacement du défilement continu par un parcours progressif en six étapes : Sources, Fichiers locaux, Structure & contenu, Paramètres & audio, Prévisualisation et Création.
- Une seule étape détaillée est visible à la fois ; les contrôles métier restent montés pour préserver l’état, mais les étapes inactives ne contribuent plus à la hauteur de la page.
- Ajout d’un état « Validée / En cours / À faire » calculé depuis les validations réelles, de boutons Retour/Continuer et d’une zone défilante limitée pour la timeline détaillée.
- Correction responsive du shell principal : sous 760 px, la navigation devient un ruban compact sur deux niveaux, le menu des outils défile horizontalement dans sa propre zone, et l’en-tête projet passe en colonne pour éviter les débordements.
- Ajout de la déclaration viewport `device-width` dans `app/layout.tsx` afin que le rendu mobile utilise bien la largeur réelle de l’appareil.

## Prévention

- Ne pas afficher de pourcentage statique : le panneau doit rester dérivé des contrôles métier.
- Ne pas répéter tous les réglages avancés dans la navigation permanente.
- Conserver les avertissements de droits et le statut local explicites.
- Distinguer les défilements horizontaux intentionnels (ruban d’outils, parcours d’étapes, timeline) d’un débordement horizontal global lors des contrôles mobiles.

## Validation

- `pnpm typecheck` réussi.
- ESLint ciblé sur le shell, le gestionnaire de projets et le composeur réussi.
- `pnpm build` réussi.
- 20 tests contractuels du studio, des routes vidéo et du comparateur réussis.
- `pnpm test` réussi : 118 tests passés, 0 échec.
- `git diff --check` réussi.
- Vérification navigateur à 589 × 842 puis 360 × 800 : le shell mobile commence son contenu principal vers 169 px, sans débordement horizontal global ; le composeur conserve une largeur de 574 px correspondant à la zone viewport utile et son panneau de suivi passe en position statique.
- Vérification desktop après réinitialisation du viewport : structure conservée et journal navigateur sans erreur.

## Limites / risques

- La timeline reste volontairement éditable et peut donc demander un défilement interne lorsque les segments sont nombreux.
- La vérification visuelle navigateur et les interactions réelles de la sidebar restent à effectuer dans une prochaine étape dédiée.
- Le ruban d’outils et le parcours d’étapes restent volontairement défilables horizontalement sur mobile lorsque tous les choix ne tiennent pas dans la largeur disponible.
