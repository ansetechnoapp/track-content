# Requêtes et reprise d’erreur de l’animation des captures

## Faits observés

- **Date** : 4 octobre 2026.
- **Surface** : module `/tools` « Transformer les plans de la timeline en animation ».
- L’inventaire, le rapport du brouillon, l’état de capture et l’état du rendu étaient lus par RTK Query sans afficher leurs échecs. Une panne initiale de rapport ressemblait à une liste média vide et la capture restait cliquable même sans rapport courant. Les queries session/rendu pouvaient aussi exposer `data` de l’ancien identifiant pendant le changement d’argument.
- Les erreurs des mutations et les statuts de job `failed` étaient déjà présentés. La phrase du rapport du 12 septembre selon laquelle les erreurs RTK/API conservaient leur message décrivait ces chemins, mais ne couvrait pas les erreurs de query/polling.

## Cause confirmée

Le composant ne lisait pas `isError`/`error` pour ses quatre queries, et utilisait `data` à la place de `currentData`. Sans état de query visible, le code ne distinguait pas un rapport vide ou absent d’un échec réseau. Le garde de capture dépendait uniquement de la sélection des médias, pas de la disponibilité du rapport courant.

## Résolution appliquée

- Les queries d’inventaire, de rapport, de capture et de rendu utilisent `currentData`, exposent leur chargement initial et leur erreur, conservent l’information déjà reçue du même argument et proposent une action de reprise.
- La capture est désactivée et son handler refuse de démarrer tant que le rapport du projet n’est pas disponible.
- Les erreurs de query n’étiquettent pas à tort une capture ou un rendu comme échoué : le message invite à relire le statut; les états métier `failed` restent pilotés par les jobs du service.
- Le rapport précédent est clarifié ici : sa validation des erreurs concernait les mutations et les jobs en échec, pas toutes les queries RTK Query.

## Prévention à conserver

- Dans les écrans par projet, brouillon ou job, employer `currentData` pour ne pas afficher l’argument précédent après un changement d’identifiant.
- Distinguer la panne d’une query de la liste vide et de l’échec métier d’un job; conserver le dernier résultat seulement pour le même identifiant, et donner une action de reprise.
- Une action qui dépend du rapport courant doit attendre sa réponse ou fournir un précontrôle équivalent côté service.

## Validation réalisée

- `pnpm exec eslint app/components/capcut-frame-animation-studio.tsx app/components/tools-query-error.tsx app/components/video-capture.tsx app/components/content-media-classifier.tsx` : succès, aucun diagnostic.
- `pnpm typecheck` : succès.
- `git diff --check` sur les composants concernés : succès.
- Aucun test automatisé ni essai CapCut n’a été lancé dans cette tâche.
