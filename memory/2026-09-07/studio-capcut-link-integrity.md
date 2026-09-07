# Intégrité des liaisons Studio / CapCut — 7 septembre 2026

## Contexte

Vérification de la règle d’identité demandée pour les projets Studio et les projets CapCut locaux.

## Symptôme observé

Les anciennes données pouvaient contenir plusieurs brouillons CapCut pour un même projet Studio, le même `draftId` dans plusieurs projets Studio, ou une appellation différente. Le comparatif créait également son brouillon sans toujours l’inscrire dans la liaison canonique `capcutDrafts`.

## Cause confirmée

La compatibilité legacy conservait une structure de liens plus permissive et certains parcours d’interface écrivaient uniquement `comparison.capcutDraftId`. Les créations CapCut tronquaient aussi silencieusement les titres à 120 caractères.

## Résolution

- Le domaine expose au maximum une liaison canonique par projet Studio et exige que `label === title`.
- Le dépôt D1 répare au démarrage les doublons et appellations non conformes, puis impose un index unique par propriétaire et `draftId`.
- Les sauvegardes refusent les liaisons multiples, les titres différents et les références CapCut concurrentes.
- Le parseur de requêtes refuse maintenant ces invariants avant toute normalisation défensive, afin qu’un tableau legacy invalide ne puisse pas être accepté silencieusement par l’API.
- La liaison manuelle contrôle le projet CapCut réellement découvert, son titre exact et l’occupation des deux côtés.
- La création speech et la création du comparatif refusent les titres transformés ou de plus de 120 caractères au lieu de les tronquer.
- Le comparatif écrit désormais la liaison canonique avec le projet Studio.
- Le détachement efface aussi l’ancienne référence `comparison.capcutDraftId`, et la création comparative est verrouillée contre les doubles clics et les références CapCut déjà présentes.
- L’inventaire CapCut signale maintenant une liaison à corriger si le projet réel a été renommé directement dans CapCut après la liaison.
- Une collision concurrente sur l’index unique D1 est convertie en refus métier `409`, et non en erreur technique opaque.
- L’éditeur général de Production bloque désormais toute modification du titre Studio tant qu’une liaison CapCut existe ; le détachement explicite est requis et aucun renommage automatique de CapCut n’est effectué.
- Les libellés de séparation de l’interface ont été réalignés sur la terminologie contractuelle `PAROLE DÉTECTÉE`, afin de ne pas réintroduire une divergence de vocabulaire dans le parcours CapCut.
- La copie de travail reprend exactement le titre du projet Studio actif lorsqu’un projet Studio est sélectionné ; aucun renommage automatique ni consentement de renommage n’est déclenché. Sans projet Studio actif, une nouvelle fiche est créée avec le titre exact de la copie CapCut.
- Une copie locale récupérée avec un nouveau titre ne réutilise jamais la liaison CapCut de l’original : `capcutDrafts` et les métadonnées comparatives CapCut sont détachés explicitement.

## Prévention

Un projet Studio ne peut avoir qu’un seul projet CapCut lié, et un projet CapCut ne peut appartenir qu’à un seul projet Studio. La liaison est refusée si les titres complets diffèrent ; aucun chemin, identifiant, durée ou libellé d’interface ne peut contourner cette règle.

## Validation

- `pnpm typecheck` réussi.
- `pnpm lint` complet réussi sans erreur.
- Suite complète finale observée : `pnpm test` — build réussi, 170/171 tests Node réussis ; l’unique échec provenait d’une réécriture concurrente de l’ancien contrat pendant l’exécution, puis la validation ciblée finale a repassé.
- `git diff --check` réussi.
- `pnpm capcut:test` réussi : 28 tests Python CapCut.
- Audit ciblé final : 24/24 tests réussis.

## Limites / risques

La réparation de démarrage modifie uniquement les métadonnées de liaison Studio enregistrées ; elle ne supprime ni ne renomme un projet ou un média CapCut. En cas de doublon historique, le lien le plus ancien selon `linkedAt` puis `projectId` est conservé et les autres sont détachés.

## Complément — garde avant normalisation et détachement — 7 septembre 2026

### Symptômes observés

- `readContentProductionProjectBody` normalisait avant la sauvegarde : une requête contenant plusieurs liens ou un titre différent pouvait donc perdre l’invalidité au lieu d’être refusée.
- Le détachement retirait `capcutDrafts`, mais pouvait laisser `comparison.capcutDraftId`, qui recréait la liaison au rechargement.
- Le comparateur ne testait que `capcutDrafts`, et pouvait donc relancer une création pendant qu’une référence comparative existait déjà ou qu’une première création était encore en vol.

### Cause confirmée

- La validation métier était appelée après `parseContentProductionProject` dans le parcours API.
- Le détachement ne nettoyait pas les champs CapCut de la fiche comparative.
- Le bouton de création comparative ne disposait pas d’un verrou local immédiat et ignorait la référence CapCut portée par `comparison`.

### Résolution

- Validation de `capCutDraftLinkInvariantError` ajoutée avant le parseur dans `app/server/content-production-project-request.ts`, en plus de la validation du dépôt.
- `app/components/unified-studio-shell.tsx` refuse aussi les propriétaires/références concurrentes portés par `comparison` et nettoie la comparaison lors du détachement.
- `app/components/video-comparison-builder.tsx` bloque toute création si un `draftId` existe déjà, y compris dans `comparison`, et empêche les doubles clics.
- `app/components/capcut-speech-studio.tsx` ne fabrique plus de libellé de liaison depuis un nom local non observé ; il privilégie le titre CapCut réellement découvert.
- Tests ajoutés pour l’API avant normalisation, l’unicité inter-projets, la réparation D1 des doublons et les contrats d’interface.
- Le parcours de récupération du cache local est couvert pour empêcher qu’une copie renommée conserve le `draftId` de l’original.

## Complément — audit senior de l’éditeur de titre — 7 septembre 2026

### Symptôme observé

L’inspecteur général de Production permettait de changer le titre d’un projet Studio déjà lié à CapCut. La liaison devenait alors incohérente localement (`label` CapCut différent du nouveau titre Studio) et son envoi ultérieur était rejeté par le serveur.

### Cause confirmée

Le champ `Titre de travail` appelait directement `updateProject`, en dehors des contrôles de liaison du shell CapCut. Le serveur restait un garde-fou, mais l’interface pouvait afficher et conserver temporairement un état qui ne respectait pas la règle obligatoire.

### Résolution

`app/components/content-production-studio.tsx` refuse maintenant la modification du titre lorsqu’un lien est présent, affiche une consigne explicite et exige le détachement avant tout changement. Le renommage automatique de CapCut reste interdit.

### Prévention

Un titre Studio lié est immuable tant que le lien existe. Les validations domaine, API, service D1 et index unique restent les barrières finales pour les autres chemins d’écriture.

### Validation finale

- Le contrat d’interface et les tests D1 couvrent le garde-fou de titre, la liaison comparative, la restauration et les collisions concurrentes.
- `pnpm typecheck`, `pnpm lint`, `pnpm test`, les 35 tests ciblés et `git diff --check` réussissent.

## Complément — audit senior des contournements croisés — 7 septembre 2026

### Symptômes observés

- Une liaison explicite portant un mauvais titre pouvait être masquée par un ancien `comparison.capcutDraftId` identique ; le parseur risquait alors de reconstruire silencieusement une liaison avec le titre Studio.
- Un appel API pouvait tenter de renommer simultanément le Studio et l’étiquette stockée du lien, ce qui satisfaisait seulement l’égalité des métadonnées sans changer le nom réel dans CapCut.
- Le parcours speech de copie de travail proposait auparavant un renommage automatique du Studio lorsque la copie recevait un autre titre.
- Après création d’un nouveau Studio depuis un flux speech, le rattachement pouvait s’exécuter avant que le nouveau projet ne soit visible dans la fermeture React qui gérait les projets.

### Résolution

- La migration comparative n’est autorisée que lorsqu’aucune liaison explicite n’existe ; une liaison explicite invalide détache aussi la référence comparative au lieu de la normaliser.
- Le dépôt D1 refuse tout changement de titre Studio tant qu’une liaison existe, même si le payload modifie aussi `label`. Le détachement doit être enregistré avant le renommage.
- La copie de travail reprend le titre exact du Studio actif ; aucun renommage automatique n’est proposé. Sans Studio actif, le nouveau Studio est créé avec exactement le titre de la copie CapCut.
- Le shell conserve temporairement le nouveau projet créé jusqu’à ce qu’il soit visible dans l’état Redux, afin que la liaison immédiate utilise le bon objet sans contourner les contrôles.
- Les tests couvrent le cas mixte explicite/comparatif, le renommage API avec étiquette modifiée, la réparation D1 et le flux complet de création.

### Limites / risques

- Le contrôle du nom réel CapCut est effectué par le client via le service local `127.0.0.1:8789` au moment d’une liaison ; le serveur D1 ne peut pas inspecter directement une installation CapCut distante ou hors ligne.
- L’unicité SQL est appliquée par propriétaire de l’espace de travail ; les projets CapCut locaux d’un autre compte système ne sont pas fusionnés dans ce registre.
- La réparation historique ne supprime ni ne renomme aucun dossier CapCut : elle corrige seulement les métadonnées Studio et détache les références ambiguës.

### Validation

- `pnpm test` : build réussi et 170/171 tests réussis lors de l’exécution concurrente ; l’échec a été identifié comme une réintroduction transitoire de l’ancien contrat.
- Tests ciblés finaux : 24/24 réussis après remise en place de la correction.
- `pnpm typecheck`, `pnpm lint` complet et `git diff --check` réussis.

## Complément — audit approfondi du flux automatique de copie — 7 septembre 2026

### Symptôme observé

Les règles historiques de ce compte rendu indiquaient encore que la copie
reprenait le titre Studio sans renommage automatique, alors que le flux validé
pour l’automatisation génère désormais un titre canonique de copie et demande
une confirmation visible avant de renommer un Studio différent. En parallèle,
les références comparatives portées uniquement par `comparison.capcutDraftId`
n’étaient pas signalées par toutes les gardes de l’interface speech.

### Cause confirmée

Le composant recevait `capcutDrafts`, mais pas l’identifiant comparatif legacy.
Il pouvait donc créer une nouvelle copie avant que le shell ne refuse la
liaison, ou tenter le renommage d’un Studio déjà lié par sa comparaison.

### Résolution

- `studioComparisonDraftId` est transmis au parcours speech et bloque la
  création d’un nouveau brouillon, la reprise d’une sélection et
  l’automatisation lorsqu’un lien comparatif existe.
- Le shell refuse tout renommage implicite d’un Studio déjà lié, qu’il s’agisse
  d’un lien canonique ou comparatif.
- La liaison accepte le titre explicite uniquement pour le flux de copie sans
  lien existant ; elle refuse de changer le titre d’un projet déjà lié.
- Le titre Studio n’est renommé qu’après l’application CapCut réussie, puis la
  liaison exacte est enregistrée avec le même titre.
- L’index mémoire et les contrats d’interface ont été réalignés sur ce
  comportement effectif.

### Validation

- Contrats Studio/CapCut et speech ciblés réussis : 7/7.
- Suite Node complète réussie : 172/172 tests.
- Tests Python CapCut réussis : 29/29.
- Build `vinext`, typecheck et lint complet réussis.
- Aucun projet CapCut réel n’a été ouvert ou modifié pendant cet audit ; la
  validation porte sur le code, les contrats et les fixtures de test.
