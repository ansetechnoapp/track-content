# Audit des replis mémoire hors D1

## Contexte

Le 3 octobre 2026, audit read-only des routes/services `/v1`, idées, recherche, projets Studio, chaînes, alertes, snapshots et analyses. But : vérifier si une panne D1 pourrait être présentée comme une réussite éphémère avant la suite des corrections d’erreurs HTTP.

## Faits observés

Huit frontières appellent un stockage mémoire lorsqu’aucun binding D1 exploitable n’est obtenu :

1. `app/lib/tracked-channels.ts` : CRUD en mémoire si `database()` échoue; certains inserts sans ligne retournée retombent également sur la Map.
2. `app/lib/snapshots.ts` : mémoire sans D1; un `RETURNING` vide retombe en mémoire; les historiques peuvent répondre `[]`.
3. `app/lib/observed-videos.ts` : mémoire sans D1; filtre mémoire erroné si `channelId` est omis (liste vide au lieu de toutes les chaînes).
4. `app/lib/change-events.ts` : mémoire sans D1 pour l’écriture/la lecture; le GET d’alertes peut renvoyer une liste vide valide.
5. `app/server/ideas-service.ts` : Map si le binding manque; les données peuvent être présentées comme sauvegardées alors qu’elles ne sont que volatiles.
6. `app/server/research-service.ts` : historique vide et sauvegarde silencieuse sans D1; des résultats persistés malformés sont ignorés.
7. `app/server/studio-project-service.ts` : écrit en mémoire d’abord et retourne cette valeur si le binding manque; avec un binding présent, l’erreur D1 remonte après cette mutation en mémoire.
8. `app/server/video-analysis-service.ts` : écrit en mémoire avant de résoudre D1; la lecture consulte la mémoire avant D1 et peut donc masquer un résultat serveur plus récent.

Contraste : `app/server/production-database.ts` convertit un binding absent en `ProductionError` HTTP 503. Pour la plupart des frontières ci-dessus, les erreurs SQL d’une base présente remontent; le retour en mémoire est principalement associé au binding/import absent ou à une anomalie `RETURNING` explicitement traitée.

## Cause et incertitude

Le code contient bien ces replis conditionnels. L’audit du dépôt ne prouve pas si le binding D1 de production est absent, instable ou toujours configuré; cette donnée dépend du déploiement Cloudflare externe. Le comportement peut servir le développement local, et la supprimer sans vérifier l’environnement pourrait casser l’usage local. Le risque est donc documenté, pas confirmé en production.

## Décision

Aucune modification des services ni de leurs tests dans cette tranche. Attendre une preuve du binding/runtime et une décision d’ownership avant de changer les replis. Corriger séparément le filtre `observed-videos` uniquement si l’équipe confirme que cette branche mémoire reste prise en charge. Les routes de mutations HTTP gardent leur lot propre : payload invalide en 400, panne durable en 503.

## Prévention et validation

- L’audit est statique/read-only; aucun binding, projet, snapshot, chaîne ou donnée D1 n’a été écrit.
- Avant une correction, vérifier avec l’API/runtime de déploiement si `env.DB` est lié, et tester explicitement les deux modes : local mémoire intentionnel et production D1 indisponible.
- Ne pas interpréter `200` + mémoire volatile, `[]` ou `201` comme preuve de persistance durable.
- Aucun test ni build n’a été lancé pour ce constat; la correction est non autorisée en attendant la preuve d’environnement.
