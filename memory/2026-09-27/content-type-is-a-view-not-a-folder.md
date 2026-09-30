# Le type de contenu est une vue, pas une arborescence — 27 septembre 2026

## Contexte

L’utilisateur a demandé ce qu’est « un projet » dans `project/`, puis une réorganisation classant les dossiers-projets dans des dossiers par type. La première réponse envisagée (physique : `00-non-classe/`, `01-tutoriel-demo/`, `02-transformation/`, `03-recit-enquete/`, `04-types-personnalises/`) a été refusée après analyse ; l’utilisateur a ensuite demandé d’exécuter la contre-proposition en trois temps : normaliser les types, les exposer comme des vues, contrôler la dérive.

## Faits observés

- Trois couches distinctes : **identité** (dossier numérique ↔ `projectId` Studio ↔ `draftId` CapCut, 1:1:1, titre exactement égal), **classification** (champ `Type de contenu` du projet Studio), **présentation** (`project/Index.md`, panneau « Dossiers et prompts » de `/tools`).
- La classification ne vit pas dans le système de fichiers : `app/domain/content-production.ts` déclare `contentType: string` (L216) lu par un `readString` libre (L748-752). Les six types de `PRODUCTION_CONTENT_TYPES` ne sont pas validés côté serveur.
- Sur les cinq dossiers : `00000001` et `00000002` sans type (« À renseigner »), `00000003` une description libre non canonique, `00000004` un libellé `Type confirmé : vidéo de formation` (ligne hors convention), `00000005` un type personnalisé très long.
- Fait nouveau, non documenté : `Formation Codex — prise en main en 1 minute` (`00000004`) porte `archived: true` dans D1 alors que `Index.md` indiquait « Actif ».
- `customProductionTypes` est stocké dans `window.localStorage` (`app/store/store.ts` L121-126, `CUSTOM_TYPES_KEY`) : un agent ne peut pas déclarer un type personnalisé sans le navigateur, ce que les règles du projet interdissent.
- Sept scripts `tools/*.mjs` codent en dur le chemin `project/<id>` (dont `render-codex-training.mjs` L12 figé sur `project/00000004`) et `identifyNextId` ne balaie que la racine : une migration physique aurait cassé à la fois les chemins et le compteur d’identifiants.
- Contrat d’écriture vérifié avant usage : `PUT /api/content-production/projects/[projectId]` avec verrou optimiste `revision` (`content-production-project-service.ts` L290-293), récépissés d’idempotence sur `requestId` (`safeId` : `^[a-zA-Z0-9][a-zA-Z0-9._-]*$`, ≤ 150), titre immutable tant qu’un brouillon CapCut est lié.

## Cause confirmée

Classer physiquement par type revient à faire du rang de dossier une seconde autorité pour un champ texte libre, non validé et appelé à évoluer. L’axe « type » est le pire des axes disponibles : instable alors que l’identifiant numérique est immuable, vocabulaire non borné (un type personnalisé crée un nouveau dossier), dossier poubelle pour les non classés, cas limites pour le compteur et l’audit, et rupture des sept consommateurs de chemins si le layout migre avant les outils. La solution est de réparer les données et de déplacer la vue, pas les dossiers.

## Résolution appliquée

- Nouveau `tools/project-content-type-reconcile.mjs` (seule voie autorisée pour changer un type) : `preview` puis `apply`, garde sur le titre et le `draftId` déjà conformes, écriture Studio via l’API locale, relecture de la réponse avant toute touche à `Info.md`, refus de déplacer ou renommer un dossier. Options `--folder --type [--from <libellé actuel>] [--subject-to --subject-value]`.
- Normalisation exécutée : `00000003` → « Transformation avant / après » (révision 3), `00000004` → « Tutoriel » (révision 4), `00000005` déjà conforme (type personnalisé conservé tel quel). Les descriptions libres d’origine n’ont pas été supprimées : repliées sur la ligne « Sujet confirmé » avec ` · `.
- `project/Index.md` : préambule « vue », état daté 2026-09-27, colonne « Type de contenu », nouvelle section `## Répertoire par type` (canoniques, puis personnalisés, puis « Non classés » en dernier), mesure « Dossiers dont le type de contenu est confirmé | 3 », ligne Studio de `00000004` corrigée en « Archivé ».
- `tools/project-dossier-manager.mjs` : `contentType` lu dans `scanFolders`, `confirmedType`/`typeDirectoryRows`, colonne Type + rafraîchissement du répertoire + mesure dans `updateIndex`, et **contrôle bloquant** de dérive Info.md ↔ Studio dans `auditInventory`.
- `tools/project-dossier-server.mjs` : expose `contentType` en liste et en détail, port configurable par `PROJECT_DOSSIER_PORT`. `app/components/project-dossier-panel.tsx` : bascule « Identifiant » / « Par type » (défaut : par type), groupes, type sous chaque dossier et dans l’en-tête.
- Consigne durable ajoutée à `project/AGENTS.md` (« Le type de contenu est une vue, jamais un rang de dossier »), entrée `project.type-reconcile` dans `tools/agent-script-registry.mjs`, script `project:type-reconcile` dans `package.json`, section « Classer un projet par son type de contenu » dans `tools/video-production/README.md`.
- Tests `tests/project-type-view-contract.test.mjs` (4) dont un qui **interdit** tout dossier non numérique/non `espace-editorial` à la racine du registre et vérifie que chaque dossier référencé apparaît aussi dans le répertoire par type.

## Prévention à conserver

- Ne jamais créer de dossier de type sous `project/` ni renommer un dossier d’après son type. Le registre reste plat ; le type se regarde dans `Index.md` ou `/tools`.
- Un changement de type passe par `project-content-type-reconcile.mjs` : éditer seulement `Info.md` fait échouer l’audit (dérive), écrire en SQL direct crée une seconde autorité.
- Un libellé court de type personnalisé doit d’abord être déclaré par l’utilisateur dans Studio (Bibliothèque · Types, stockage navigateur) ; tant que ce n’est pas fait, `--type` doit reprendre exactement la valeur Studio déjà confirmée.
- Un type inconnu reste « Non classés » (`À renseigner`) : jamais deviné. `00000001` et `00000002` sont dans cet état en attente de confirmation par l’utilisateur.
- Une hiérarchie physique ne redevient envisageable qu’avec une dispersion réelle (~15-20 dossiers et plus) et sur un axe stable (état de production, niche), derrière un unique helper de chemins, avec migration simultanée des sept consommateurs et du compteur d’identifiants.
- Le sandbox interdit `pnpm` : exécuter `node node_modules/typescript/bin/tsc`, `node node_modules/eslint/bin/eslint.js`, `node --test` directement.

## Validation réalisée

- `node tools/project-dossier-manager.mjs audit` : `errors: []`, `checkedAt 2026-09-27T10:22Z`, 5 dossiers ↔ 5 projets Studio, inventaire CapCut 23, prochain `00000006`.
- `node --test` ciblé : 9/9 (4 vues de type + 3 registre des scripts agents + 2 déduplication).
- `tsc --noEmit` : 4 erreurs, toutes préexistantes dans `remotion/overlay-illustrations-index.tsx` (L34-37) ; aucune dans les fichiers touchés.
- `eslint app tools tests` : 7 erreurs, toutes préexistantes et vérifiées hors de mes diffs (`project-dossier-panel.tsx:122` `set-state-in-effect` sur un `useEffect` non modifié ; variables inutilisées dans `capcut-overlay-insert.mjs`, `render-overlay-illustrations.mjs` et `project-dossier-manager.mjs:570`).
- Vérification vivante du service documentaire sur une instance temporaire (port 8791) : les cinq dossiers remontent le bon `contentType`; instance arrêtée depuis, l’instance 8790 de l’utilisateur n’a pas été touchée.
