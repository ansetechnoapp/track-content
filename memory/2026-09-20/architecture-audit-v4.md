# Audit réel et réponse corrigée — classification média v4

## Contexte

Audit réalisé le 20 septembre 2026 sur le dépôt Track Content après comparaison
avec les deux textes d'état des lieux et de plan d'intégration fournis. Le code
présent dans le dépôt est la source de vérité ; les textes précédents mélangeaient
l'état v3 et l'état v4 en cours d'implémentation.

## Vérité actuelle

### Organisation et stockage

- Track Content est une application React/Next-compatible Vinext avec Redux
  Toolkit côté client, des domaines TypeScript testables dans `app/domain/`, des
  routes API dans `app/api/` et des services locaux pour `/tools`.
- `/tools` est la surface de production prioritaire. `/studio` est conservé
  pour compatibilité mais redirigé et ne doit plus recevoir de fonctionnalité.
- Les projets de production sont persistés dans D1/SQLite comme un document JSON
  complet dans `content_production_projects.project_json`, avec des colonnes
  indexées pour les listes. L'historique et les reçus d'écriture sont séparés.
- `workspace-store.ts` conserve le cache local/offline et la file différée dans
  IndexedDB ; Redux reste une façade sérialisable et ne contient pas les fichiers
  binaires. Les fichiers lourds restent dans les services locaux ou `work/`.
- La table `content_media_projection` est une projection D1 reconstruite à
  partir du document projet pour filtrer rapidement les médias. Le JSON du
  projet reste l'autorité métier.

### Projet de production

- Le contrat courant est `schemaVersion: 4`, pas 3.
- `ContentProductionProject` porte un catalogue `media: ContentMediaRecord[]`.
  Chaque enregistrement contient une référence source, une surface (`asset`,
  `workflow`, `tool`, `capcut`), un type de média, les segments d'origine, le
  pipeline ordonné des traitements et une éventuelle lignée.
- `classificationSummary` est calculé en lecture seule depuis les médias. Un
  projet ne possède plus de `contentOrigin` global écrit par les nouveaux
  projets.
- Le parseur reste rétrocompatible avec les documents v1 à v4. Il lit l'ancien
  `contentOrigin` uniquement pour restaurer les projets v3. Pour un ancien
  projet `mixed`, l'information par média n'existait pas dans le JSON : les
  médias restent donc à classer au lieu d'une attribution inventée.
- Une liaison Studio–CapCut canonique reste unique dans chaque sens et exige
  l'égalité exacte des titres. Un projet Studio actif doit avoir exactement un
  projet CapCut lié ; les archives peuvent être sans liaison.
- L'index D1 sur l'origine `ideaId` + `variantId` interdit encore deux projets
  du même propriétaire pour la même variante d'idée. Les `sourceIds` peuvent
  être partagés, mais « une source vers N projets » n'est pas une règle générale
  si la même variante d'origine est réutilisée.

### Axe 1 — origine par média

Les segments disponibles sont :

- existant : `brut`, `reposte`, `compilation`, `spiral-hypnose`, `histoire` ;
- IA : `trouvee-ailleurs` et `creee-par-toi`.

Le résumé calculé est :

- `source-existante` ⇒ `reused` ;
- IA trouvée ailleurs ⇒ `reused` ;
- IA créée par toi ⇒ `original` ;
- au moins deux segments sur le même média ⇒ `hybrid` ;
- aucun segment ⇒ `unclassified`.

Le résumé du projet agrège ces médias. Il peut donc être `original`, `reused`,
`hybrid` ou `unclassified`, sans redevenir une saisie globale indépendante.

### Axe 2 — traitement

Le pipeline est maintenant ordonné et accepte exactement :

`montage-improvement`, `compilation`, `reuse-adaptation`,
`derivative-generation`, `narrative-adaptation`, `voiceover-addition`,
`immersive-text`, `reaction`, `mashup`, `template-reusable`,
`satisfying-loop`, `before-after`, `listicle`, `quote-cards`, `ai-voicing`,
`other`.

Les traitements peuvent être combinés et réordonnés média par média. Un média
dérivé hérite des segments du parent et ajoute le traitement générateur à sa
lignée.

### Workflow réellement adaptatif

Les règles sont codées et versionnées par `WORKFLOW_RULES_VERSION = 1`.
L'interface `/tools?tool=media` affiche les étapes nécessaires selon l'union des
traitements. Tant qu'un seul média reste non classé, le workflow affiché reste
conservateur. Les traitements d'assemblage masquent la génération, la génération
dérivée active prompts/images/animation, les traitements narratifs activent le
script, et l'ajout de voix ou la voix IA rend la voix obligatoire.

Le graphe permanent du projet conserve ses 13 étapes canoniques ; l'adaptation
actuelle est une décision d'affichage et d'orchestration dans la surface média,
pas une suppression destructive des étapes du document.

### Catalogue des surfaces média

- les assets du projet et les médias du workflow sont enregistrés
  automatiquement avec des identifiants stables ;
- les `MediaAsset` Redux des outils sont synchronisés vers le catalogue actif ;
- les artefacts médias des outils (`image`, `audio`, `video`, et les autres
  résultats comme `subtitle`/`json` avec type `other`) sont synchronisés quand
  le catalogue est ouvert ;
- la liaison ou l'import CapCut ajoute les vidéos visibles et le catalogue des
  photos et audios du brouillon ; le rapport de miroir reste volontairement
  limité aux vidéos ;
- la classification `/tools?tool=media` dispose de filtres locaux par origine,
  statut de classement, détail, surface et traitement. L'API
  `/api/content-production/media` expose les mêmes axes de filtrage côté D1.

### Réinitialisation

- `pnpm db:reset:local` identifie uniquement la base D1 Miniflare du dépôt,
  vide les tables métier et conserve le schéma et les tables de migration.
- Le script ne touche pas aux projets CapCut ni au dossier `work/`.
- Le panneau `/tools` efface séparément les clés connues de Track Content dans
  localStorage/sessionStorage et l'IndexedDB applicative ; il ne fait pas de
  `localStorage.clear()` global.

## Écarts corrigés dans le code

1. Taxonomie Axe 2 remplacée par les 16 identifiants convenus.
2. `IA trouvée ailleurs` corrigée de `original` vers `reused`.
3. Assets, workflow, outils et médias CapCut intégrés au catalogue commun.
4. Photos et audios CapCut ajoutés au catalogue sans les envoyer au miroir vidéo.
5. Sélection manuelle des médias réutilisés corrigée dans le miroir CapCut.
6. Ancien `mixed` v3 rendu prudent : il ne fabrique plus une provenance par média.
7. Projet contenant un média non classé rendu conservateur pour le workflow.
8. Filtres UI et API alignés sur les résumés calculés.
9. Route serveur de reset D1 supprimée ; le reset destructif passe par le script
   local explicitement contrôlé.

## Validation

- `pnpm typecheck` : OK.
- `pnpm lint` : OK.
- Suite complète après corrections : build OK, 380/380 tests OK.
- Le reset D1 local a été exécuté après la validation du code : aucune ligne
  métier ne restait à supprimer, les 12 tables Track Content ont été vérifiées
  vides et le schéma a été conservé. CapCut et `work/` n'ont pas été touchés.

## Limites exactes restantes

- Les règles d'adaptation ne réécrivent pas le graphe canonique des 13 étapes ;
  elles pilotent l'affichage/orchestration de la surface de classification.
- Le catalogue CapCut est rafraîchi à la liaison ou à l'import depuis l'outil
  média, pas par une surveillance permanente de chaque photo/audio.
- La synchronisation des artefacts outils est déclenchée lorsque le catalogue
  média est ouvert et que l'API locale des artefacts répond.
