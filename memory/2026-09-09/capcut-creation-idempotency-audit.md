# Audit senior — création CapCut idempotente

## Contexte

Le 9 septembre 2026, le bouton « Créer et ouvrir dans CapCut » restait sans résultat visible alors que les 7 contrôles de l’interface étaient validés. Le parcours concerne le comparateur Vidéo A + Vidéo B du projet Studio actif.

## Symptôme observé

La validation affichée dans l’interface confirmait seulement que le plan était complet. Elle ne confirmait ni l’acceptation de la requête par le serveur local, ni l’écriture du nouveau brouillon CapCut, ni la persistance de la liaison avec le projet Studio. En cas de délai d’attente du navigateur, une nouvelle tentative pouvait aussi relancer la création.

## Cause confirmée

1. Le contrôle « 7/7 » était un prérequis de formulaire, pas un accusé de création.
2. Une requête longue pouvait dépasser le délai du navigateur pendant que le serveur continuait à écrire le brouillon. Sans clé stable, un clic de reprise pouvait créer un second dossier CapCut.
3. La persistance Studio devait être attendue et vidée explicitement après la création ; sinon l’interface pouvait afficher un résultat CapCut sans liaison fiable.
4. Certaines erreurs de timeline remontaient comme erreur serveur générique, sans statut HTTP ni message exploitable par l’utilisateur.

## Résolution appliquée

- Le client impose un délai explicite de 120 secondes, transforme les erreurs réseau/timeout en message lisible et affiche l’erreur dans une zone `role="alert"`.
- Chaque création reçoit une `requestId` stable. Elle est réutilisée après un timeout et réinitialisée seulement lorsque le plan ou ses paramètres changent.
- Le service CapCut sérialise les créations et déduplique les requêtes identiques pendant 10 minutes. Une même clé avec un contenu différent est refusée afin d’éviter une reprise ambiguë.
- Le serveur journalise le début, l’échec et la fin avec `requestId`, `draftId` et durée ; les erreurs de précondition sont rendues en `409` ou `422` au lieu d’un `500` opaque.
- La liaison Studio est sauvegardée puis `flushWorkspaceDocument` est attendu. Si cette étape échoue, l’interface conserve le résultat CapCut et propose « Réessayer la liaison Studio » sans recréer de brouillon.
- Un `projectId` explicitement invalide n’est plus remplacé silencieusement par un autre projet. La timeline alignée est réparée à partir des durées réellement inspectées.

## Prévention à conserver

- Garder CapCut fermé pendant l’écriture automatique d’un brouillon.
- Ne jamais interpréter « contrôles validés » comme « opération terminée ».
- Conserver la clé de reprise jusqu’à succès ou modification du plan.
- Pour toute nouvelle action locale longue, prévoir un timeout visible, une clé d’idempotence, des logs corrélés et une reprise séparée de la persistance.
- Ne pas lancer deux créations CapCut simultanées sans passer par le verrou du service.

## Validation réalisée

- `pnpm test` : build terminé, 201 tests réussis, 0 échec, 0 annulation, 0 test ignoré.
- `pnpm exec tsc --noEmit` : réussi.
- ESLint ciblé sur le client, le service CapCut et le serveur : 0 erreur, 0 avertissement.
- Le test de service lance maintenant deux créations concurrentes avec la même clé et vérifie un seul `draftId` et un seul dossier généré.
- Une requête HTTP avec une timeline vide retourne `422` avec le message exact « La timeline du comparatif est vide. », et le journal serveur contient le début, l’échec, le statut et la durée.
- Le contrôle navigateur précédemment réalisé sur le comparateur affichait 7/7, le projet actif et le lien CapCut sans erreur JavaScript dans la console.

## Limite connue

La déduplication est conservée en mémoire par le processus du serveur pendant 10 minutes. Un redémarrage du serveur après une création terminée efface cette mémoire ; une reprise post-redémarrage demanderait un registre persistant supplémentaire. La protection couvre le cas observé : timeout client, serveur encore actif et nouvelle tentative.

## Complément — audit des captures, du code et du journal (2026-09-09)

### Contexte

Les quatre captures fournies ont été comparées au code, à l’inventaire CapCut local, à l’API Studio et aux logs navigateur après l’échec de liaison du comparateur.

### Symptôme observé

Le brouillon `test3-1788913927583` existait réellement dans CapCut avec le `draftId` `9A7B0020-74BC-4902-A5CF-BCA4D4DA69DA`, deux pistes vidéo et 87,7 secondes, alors que Track Content affichait une erreur générique de création et aucune liaison Studio. Le projet Studio `test3` n’existait pas dans l’API persistante ; aucune liaison automatique sûre ne pouvait donc être déduite.

### Cause confirmée

Le rejet de `dispatch(...).unwrap()` traversait Redux sous forme d’objet `SerializedError`, pas sous forme d’instance native `Error`. Le composeur ignorait alors son champ `message` et affichait à tort le fallback « création CapCut échouée ». Le journal initial était aussi écrit sans attente et classait « La timeline du comparatif est vide. » en `500` alors que la réponse HTTP était `422`.

### Résolution

- Ajout de `failureMessage()` pour lire les erreurs natives, sérialisées et imbriquées sans afficher `[object Object]`.
- Séparation explicite entre échec de création CapCut et échec de persistance Studio après création ; la reprise réutilise le brouillon existant.
- Création d’un nouveau projet Studio durable avant navigation vers son comparateur.
- Journal `work/capcut-control/comparison-creation.log` rendu séquentiel (`start`, `failed`, `done`) et statut d’erreur centralisé (`409`, `422`, `500`).
- Assertions de timeline mises à jour pour conserver le reliquat de la source la plus longue, y compris le dernier bloc partiel.

### Prévention

Conserver le message des erreurs Redux, journaliser toute opération locale longue avec la même clé de reprise et attendre chaque écriture du journal. Ne jamais créer ou lier automatiquement un projet Studio absent à partir d’un dossier CapCut seul : le titre exact et l’unicité Studio/CapCut restent obligatoires.

### Validation

- `pnpm exec tsc --noEmit` : réussi.
- `pnpm lint` : réussi.
- `pnpm build` : réussi.
- 198 tests JavaScript/TypeScript hors test d’intégration qui exige CapCut fermé : réussis ; 29 tests Python CapCut : réussis.
- Scénario de couverture intégrale : test isolé réussi avec 47 secondes, 14 segments, timecodes continus et reliquat de 2 secondes.
- Contrôle HTTP local sans création de brouillon : réponse `422`; le journal contient désormais `start` puis `failed` avec `status: 422` et le message exact.
- Service local redémarré après modification ; inventaire CapCut lisible ; rechargement navigateur sans overlay ni nouvelle erreur JavaScript.

### Limites / risques

Le brouillon CapCut `test3-1788913927583` a été conservé intact, mais reste orphelin tant qu’un projet Studio de titre exactement identique n’est pas créé ou retrouvé explicitement. CapCut était ouvert pendant le test d’intégration réel ; son refus `409` est le garde-fou attendu et n’a pas été neutralisé. Le journal persistant est actif après redémarrage du service, mais la déduplication des requêtes reste en mémoire pendant 10 minutes.
