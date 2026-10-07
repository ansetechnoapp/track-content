# Application web React et Redux Toolkit

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Architecture React et Redux Toolkit de l’application web existante

### État partagé

- Les règles de cette section s’appliquent au client web React actuel. Elles n’imposent ni React ni Redux au logiciel natif du `memory/agents/07-logiciel-de-bureau.md`.
- Le projet utilise React et Redux Toolkit (`@reduxjs/toolkit` et `react-redux`).
- Utiliser Redux Toolkit pour l’état partagé, la logique métier réutilisable, les slices, les middleware et la gestion ou le cache des données serveur avec RTK Query lorsque c’est pertinent.
- Garder dans `useState` uniquement l’état strictement local et temporaire d’un composant, par exemple l’ouverture d’un panneau ou la valeur momentanée d’un champ.
- Ne pas dupliquer l’état global dans des états locaux de composants.

### Infrastructure Redux

- L’infrastructure Redux client se trouve dans `app/store/` : `store.ts`, `provider.tsx`, `hooks.ts`, les slices de session, workspace, brouillons, préférences locales, Atlas et Motion, ainsi que `api.ts` pour RTK Query.
- Le provider est déjà monté dans `app/layout.tsx`.

### Données réseau et persistance

- Utiliser RTK Query pour les données réseau réutilisables de `/v1`, des projets de production (`api/content-production/projects`) et des comparaisons de niche. Ne pas brancher un nouveau consommateur sur l’ancienne query `studioProjects` (`api/studio/projects`) : elle lit `studio_projects`, la table du flux en échec qui n’est plus écrite.
- Les mutations doivent invalider leurs tags.
- Aucun `fetch` métier ne doit être ajouté directement dans un composant lorsqu’un endpoint RTK Query ou un thunk existant couvre le besoin.
- Utiliser les thunks Redux pour commander `workspace-store.ts` et `idea-draft-store.ts`.
- Ces stores restent les autorités de persistance. Ne pas supprimer D1, IndexedDB, les backups, les retries, le mode hors ligne, `BroadcastChannel` ni la résolution de conflits.
- Un composant ne doit pas écrire à la fois dans Redux et dans le store externe.

### Sérialisation et séparation client / serveur

- Le store Redux doit rester sérialisable.
- Ne jamais y placer `File`, `Blob`, `AbortController`, références DOM/canvas, timers, fonctions, URL temporaires, objets CapCut ou fichiers vidéo.
- Les fichiers et URLs temporaires restent locaux ; Redux ne conserve que leurs métadonnées, identifiants et statuts.
- Toute donnée partagée entre environnements doit passer par Redux : session de navigation, projet sélectionné, arbres, brouillons, états de synchronisation, opérations liées au projet, snapshot Atlas/Motion et historique undo/redo.
- Les états de focus, hover, drag en cours, lecture média et champs non sauvegardés peuvent rester locaux.
- Ne pas importer Redux dans les routes serveur, routes API, services serveur, scripts vidéo, automatisations CapCut ou fonctions du domaine pur.
- Redux est une façade client ; les domaines doivent rester testables et indépendants.

### Tests obligatoires après une migration d’état du client web

Après toute migration du store Redux du client web, ajouter ou maintenir des tests couvrant :

- la sérialisation ;
- la navigation ;
- le mode hors ligne ;
- les conflits ;
- les sauvegardes différées ;
- l’invalidation RTK Query ;
- l’isolation par `projectId`.
