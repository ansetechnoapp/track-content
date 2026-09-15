# Gestionnaire de projets compact — 12 septembre 2026

## Faits observés

- Les cartes du gestionnaire affichaient simultanément le statut, le libellé CapCut, le format, la niche, le type, la progression et la date.
- La grille et la liste utilisaient des hiérarchies différentes et la grille imposait une largeur fixe de six colonnes sur grand écran.
- La demande utilisateur était de rendre le résumé immédiat compact et de déplacer les informations secondaires dans un modal.

## Cause confirmée

Le rendu de `studio-project-manager.tsx` plaçait toutes les métadonnées dans `studio-project-item-meta`, avec un badge `Actif` séparé et une ligne de progression visible dans chaque carte. Les styles correspondants occupaient une hauteur et une densité excessives.

## Résolution appliquée

- Les cartes affichent maintenant le titre, `CapCut lié · [nom] · [8 premiers caractères du draftId]`, le format et les actions.
- Les projets sans liaison affichent `CapCut manquant`; les archives conservent leur indicateur `Archivé`.
- Une icône d’information ouvre un modal avec le statut, la liaison CapCut, l’identifiant complet, le format, la niche, le type, la progression et la dernière mise à jour.
- Le modal gère Échap, clic extérieur, focus initial sur la fermeture et restauration du focus sur son bouton d’origine.
- Grille et Liste restent disponibles avec une grille fluide et des cartes compactes.
- Les styles clair/sombre et les seuils mobiles ont été adaptés sans changer Redux, les API, la persistance ni les règles d’identité Studio/CapCut.

## Prévention

- Maintenir les détails non essentiels dans le modal afin d’éviter le retour des métadonnées redondantes dans les cartes.
- Conserver le libellé CapCut issu de la liaison canonique et ne jamais déduire une liaison depuis un titre approximatif.
- Garder l’état du modal local au composant; ne pas placer de référence DOM ou d’état d’interface transitoire dans Redux.
- Toute nouvelle vérification visuelle doit couvrir Grille, Liste, clair/sombre, mobile, CapCut manquant et archive.

## Validation

- 251/251 tests projet réussis via `pnpm test`.
- Typecheck et lint ciblés réussis.
- Build Vinext réussi.
- Contrats ciblés de navigation et de projets réussis à 38/38.
- Le contrôle navigateur n’a pas pu être finalisé: le serveur Vinext local existant reste bloqué pendant son optimisation et le démarrage production signale un manifeste d’action manquant; aucune modification de configuration n’a été ajoutée pour contourner ce problème.
