# Structuration des projets Studio et CapCut — 12 septembre 2026

## Contexte

Le parcours `/tools` devait repartir sur une organisation claire après la suppression des anciens projets Studio. Le besoin confirmé est une relation stricte entre un projet Studio et un projet CapCut local réel, avec un seul propriétaire de chaque côté. Les surfaces historiques Brouillons, Idée, Production, Opérations et Atlas sont obsolètes pour le parcours actif.

## Symptôme observé

Le gestionnaire pouvait créer un projet Studio sans brouillon CapCut. Le cockpit Outils conservait aussi un mode rapide et des appels d’outils pouvant être enregistrés sans `projectId` ni `draftId`. L’ancienne route `/studio` exposait encore la navigation détaillée retirée du périmètre.

## Cause confirmée

Les contrôles d’unicité et de titre exact existaient déjà dans le domaine et D1, mais les chemins de création et les contrats d’artefacts acceptaient encore une liste `capcutDrafts` vide pour un projet actif. La navigation des outils n’appliquait pas systématiquement la validité de cette liaison avant le rendu.

## Résolution

- Le gestionnaire de projets propose soit un projet CapCut existant, dont le titre devient exactement le titre Studio, soit la création d’un brouillon CapCut vertical vide automatiquement lié.
- La création du brouillon vide est idempotente, protégée quand CapCut est ouvert, atomique sur les miroirs et l’index CapCut, et n’efface jamais un projet CapCut.
- Le domaine, les thunks Redux, les routes serveur et D1 refusent tout projet Studio actif sans exactement une liaison canonique.
- Les résultats d’outils et les opérations exigent désormais un `projectId` et un `draftId` explicites ; le mode rapide a été retiré.
- Un dossier archivé sans liaison affiche « Remplacer CapCut » et permet de conserver ses données Studio en recréant ou sélectionnant un brouillon au titre identique.
- Les restaurations texte, les restaurations de sauvegarde sans liaison et les promotions legacy sans CapCut sont archivées automatiquement jusqu’à une liaison explicite, au lieu d’échouer ou de créer un projet actif incohérent.
- Les perdants d’une liaison CapCut en doublon sont archivés pendant la réparation de démarrage ; le gestionnaire n’affiche plus d’action « Restaurer » impossible sur un dossier archivé sans CapCut.
- Le flux Paroles & humains peut créer une copie protégée puis remplacer explicitement la liaison Studio existante, avec confirmation et conservation de l’original.
- Le changement d’archivage attend maintenant la sauvegarde locale avant de changer de dossier actif, afin d’éviter une navigation en avance sur la persistance.
- La route `/studio` redirige vers `/tools`. Les anciens composants restent hors du parcours actif pour préserver la compatibilité et l’historique, mais ne sont plus navigables depuis la surface prioritaire.
- L’ancien artefact Track Content restant associé à un projet supprimé a été retiré. Aucun fichier du répertoire CapCut n’a été modifié.

## Audit senior de correction

La revue a confirmé que l’invariant exact devait s’appliquer après normalisation, et pas seulement à la forme brute reçue : le domaine vérifie aussi que le libellé persisté du brouillon CapCut est strictement égal au titre Studio. La réparation de démarrage conserve un seul gagnant par `draftId`, archive les perdants et détache les comparaisons contradictoires. Les parcours legacy sans identité CapCut restent récupérables dans Archives.

## Prévention

Toute création future doit passer par le gestionnaire central. Une liaison est acceptée uniquement si `projectId` et `draftId` sont uniques et si les titres sont strictement identiques. Toute disparition ou incohérence du brouillon CapCut archive le Studio et attend une action explicite de remplacement.

## Validation

Le typecheck TypeScript, le lint complet, le build Vinext, les 59/59 contrats ciblés et la suite complète de 251/251 tests passent. La vérification server-side confirme que `/studio` renvoie `307` vers `/tools` et que `/tools` est rendu en `200`. Les tests de création CapCut réels ont été exécutés avec CapCut fermé ; la protection reste active si CapCut est ouvert.

## Limites / risques

La création d’un brouillon CapCut vide dépend du service local `127.0.0.1:8789`, de la présence d’un modèle CapCut vertical lisible et de CapCut fermé. Le titre exact reste une contrainte volontaire. Les composants historiques conservés ne doivent pas être réintroduits dans la navigation active sans nouvelle décision de périmètre.
