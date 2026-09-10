# Synchronisation après suppression externe CapCut

## Contexte

Le 8 septembre 2026, le comportement attendu a été appliqué lorsqu’un projet CapCut lié est supprimé directement dans CapCut.

## Symptôme observé

Sans réconciliation dédiée, le projet Studio pouvait conserver une liaison vers un `draftId` absent de l’inventaire CapCut et rester visible comme si le montage existait encore.

## Cause confirmée

L’inventaire local CapCut était déjà disponible via `/api/capcut/control/projects`, mais il ne signalait pas si un inventaire vide correspondait à une bibliothèque réellement accessible. Aucun traitement automatique ne comparait cet inventaire aux liens Studio persistants.

## Résolution

- Le service local renvoie `inventoryReady` et `checkedAt` avec l’inventaire CapCut.
- RTK Query interroge cet inventaire toutes les 30 secondes lorsque le workspace est hydraté.
- Une suppression n’est reconnue que si l’inventaire CapCut est confirmé accessible.
- Le projet Studio concerné est détaché du `draftId`, les références comparatives héritées sont nettoyées, puis le projet est archivé avec `archivedAt`.
- Le projet actif supprimé est retiré de la route et un autre projet actif est choisi uniquement s’il n’est pas lui-même candidat à l’archivage.
- La transformation reste réversible depuis « Archives » et aucune nouvelle liaison n’est déduite d’un titre similaire.

## Prévention

Ne jamais traiter une erreur réseau, un service CapCut arrêté ou une racine CapCut absente comme une suppression confirmée. Ne pas effacer les données Studio ni recréer automatiquement un projet CapCut.

## Validation

- `pnpm typecheck` réussi.
- ESLint ciblé réussi.
- `pnpm test` réussi : build de production et 178/178 tests.
- Test domaine ajouté pour le détachement complet et l’archivage après suppression externe.

## Limites / risques

La réconciliation dépend du service local CapCut sur `127.0.0.1:8789` et de la présence d’au moins une racine CapCut configurée. L’état local speech historique n’est pas supprimé physiquement ; il devient inaccessible par la liaison Studio détachée et peut être nettoyé séparément après sauvegarde.

## Complément — création comparative et inventaire obsolète — 8 septembre 2026

### Contexte

Le bouton « Créer et ouvrir dans CapCut » a été testé sur le comparateur A/B avec une source A de 60,07 s et une source B de 74,67 s.

### Symptôme observé

La création échouait avec « Le plan “Reste A · séquence 22” dépasse la durée de Vidéo A ». Après correction de la timeline, le brouillon CapCut était créé, puis la liaison Studio était immédiatement archivée par une réconciliation utilisant un inventaire lu avant la création.

### Cause confirmée

Une timeline alignée persistée pouvait être ancienne et incohérente avec les durées réelles. En parallèle, l’inventaire CapCut en mémoire ne contenait pas encore le nouveau `draftId` au moment où la liaison était enregistrée.

### Résolution

- Le comparateur reconstruit la timeline alignée lorsque le mode, les segments ou la durée cible persistés ne correspondent plus aux sources.
- La sauvegarde de réparation est déclenchée uniquement lorsqu’une différence est détectée, ce qui supprime la boucle de PUT concurrents.
- La réconciliation ignore temporairement un lien dont `linkedAt` ou `capcutCreatedAt` est postérieur à `checkedAt` de l’inventaire utilisé.

### Prévention

Une création CapCut doit être protégée contre le faux positif « supprimé » tant que l’inventaire n’a pas pu observer le nouveau `draftId`. Le lien reste soumis aux contrôles d’unicité et de titre exact.

### Validation

Le clic réel a renvoyé HTTP 200, ouvert CapCut et produit le brouillon `test2` (`1D8CDCAC-1E29-4383-A23F-62370E034388`) de 87,67 s avec deux pistes vidéo et trois segments de texte. Après un cycle d’inventaire, le projet Studio est resté actif et lié.

## Complément — visibilité des erreurs de création — 8 septembre 2026

### Symptôme observé

Les captures affichaient `7/7 contrôles validés` alors que la requête de création CapCut avait renvoyé HTTP 500. Le bouton pouvait rester libellé « Création dans CapCut… » et le serveur ne consignait pas l’exception dans son terminal.

### Cause confirmée

Les contrôles validaient uniquement les prérequis du plan, pas l’acceptation de l’écriture par CapCut. L’état d’erreur était mélangé à la notification générale et aucune limite n’interrompait une requête de création qui ne répondait plus.

### Résolution

- Ajout d’un état d’erreur CapCut dédié avec le message serveur exact et une alerte accessible.
- Le bouton revient à « Réessayer dans CapCut » après échec.
- L’étape « Création » n’est validée qu’après réception d’un `draftId` et d’un chemin de projet.
- Ajout d’un délai d’annulation de 120 secondes et d’un message spécifique pour le service local indisponible ou silencieux.
- Les erreurs de copie des sources, de l’audio et de l’intro motion utilisent le même message explicite que la création CapCut.
- Le serveur écrit maintenant la méthode, la route, le statut, le message et la pile des erreurs non typées dans son journal.

### Prévention

Ne jamais présenter un plan prêt comme une création CapCut réussie. Toute réponse sans `draftId` ou sans chemin doit être refusée et expliquée sans créer de liaison Studio.

### Validation

Le contrôle navigateur après rechargement affiche zéro erreur console sur le parcours lié. Une requête volontairement invalide a renvoyé `La timeline du comparatif est vide.` et a produit une trace serveur complète sur `127.0.0.1:8789`. Typecheck, lint ciblé et 53 tests ciblés passent.

## Complément — persistance de la liaison après création CapCut — 8 septembre 2026

### Symptôme observé

La création du brouillon CapCut pouvait réussir alors que la sauvegarde de la liaison Studio échouait ensuite. Une confirmation de succès prématurée aurait laissé le brouillon réel sans association persistante, avec un risque de recréation en double au clic suivant.

### Cause confirmée

La liaison était auparavant envoyée en sauvegarde sans attendre la fin de `upsertProject`. Une erreur de persistance ou de synchronisation pouvait donc rester invisible après la réponse positive du service CapCut.

### Résolution

- La création attend maintenant `upsertProject`, puis `flushWorkspaceDocument`, avant d’annoncer le succès.
- Si CapCut a déjà renvoyé un `draftId`, l’interface conserve le résultat et affiche « Liaison Studio en attente ».
- « Réessayer la liaison Studio » ne recrée pas de brouillon ; il rejoue uniquement l’enregistrement du lien exact `projectId` / `draftId`.
- La reprise utilise le résultat CapCut conservé localement, même si le store Studio n’a pas encore reçu le `draftId`.
- La contrainte un-à-un et l’égalité exacte des titres restent appliquées avant la persistance.

### Prévention

Ne jamais afficher un succès CapCut avant la confirmation de la persistance Studio. En cas d’échec après création, reprendre la liaison existante et ne jamais relancer automatiquement la création d’un second brouillon.

### Validation

Typecheck, ESLint ciblé, `git diff --check` et 53 tests ciblés passent. Le parcours navigateur rechargé affiche 0 erreur JavaScript, le projet `test2` reste actif, et son `draftId` `1D8CDCAC-1E29-4383-A23F-62370E034388` est retrouvé par l’inventaire CapCut local.
