# Application web React et Redux Toolkit

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Architecture React et Redux Toolkit de l’application web existante

### État partagé

- Les règles de cette section s’appliquent au client web React actuel. Elles n’imposent ni React ni Redux au logiciel natif du `memory/agents/07-logiciel-de-bureau.md`.
- La règle **Composition comme source temporelle unique** décrite dans les consignes Desktop du fichier 07 concerne uniquement le Studio natif Rust/egui. Elle ne fusionne pas l’état Redux, les stores web, les bases D1/IndexedDB, les brouillons CapCut ni le playhead de l’application web.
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

## Schéma D1 et migrations Drizzle

### Pratiques générales

- Séparer la génération, la revue et l’application d’une migration. Une migration versionnée ne prouve pas qu’une base distante l’a reçue; identifier la cible et contrôler son historique avant l’application. ([Cloudflare D1 — migrations](https://developers.cloudflare.com/d1/reference/migrations/), [Drizzle Kit — generate](https://orm.drizzle.team/docs/drizzle-kit-generate), [Drizzle Kit — migrate](https://orm.drizzle.team/docs/drizzle-kit-migrate))
- Tester les migrations sur une base locale isolée et vérifier les erreurs d’intégrité et les contraintes avant la cible distante. Les lots D1 sont transactionnels; conserver une seule histoire d’application pour une même base, car Wrangler (`d1_migrations`) et Drizzle (`__drizzle_migrations`) utilisent des registres distincts. ([D1 — développement local](https://developers.cloudflare.com/d1/best-practices/local-development/), [D1 — API `batch()`](https://developers.cloudflare.com/d1/worker-api/d1-database/), [Wrangler — commandes D1](https://developers.cloudflare.com/d1/wrangler-commands/))
- Réviser le SQL produit, notamment les index SQLite fondés sur des expressions. La génération d’un fichier ne garantit pas sa validité pour chaque forme de schéma; couvrir le SQL final par un test de migration sur SQLite.

### Décisions propres à Track Content

- `db/schema.ts` et `drizzle/*.sql` décrivent le schéma versionné du dépôt. Le choix du seul registre d’application (Wrangler `d1_migrations` ou Drizzle `__drizzle_migrations`) doit être explicite avant une opération réelle; ne pas appliquer les mêmes changements via les deux historiques.
- Ne pas déclencher de réparation métier, normalisation ou réécriture de JSON de projet depuis une lecture ou un bootstrap de service. Les lectures ne doivent pas archiver, corriger les liens CapCut, effacer des métadonnées ni remplacer une écriture plus récente.
- Une contrainte unique compatible avec une base antérieure peut être assurée au chemin d’écriture, après validation des données, mais les doublons historiques doivent bloquer l’écriture et être présentés au parcours propriétaire; aucun effacement ou arbitrage automatique.
- Toute migration générée contenant des expressions `json_extract` doit être relue et exécutée dans un test SQLite local. Ne pas régénérer `0005_l11_schema_parity.sql` sans refaire cette revue.
- La cible D1 canonique et son historique d’application restent à identifier. Ne pas appliquer `0005` avant d’avoir inspecté la base et vérifié sa correspondance exacte avec l’état `0004`.
