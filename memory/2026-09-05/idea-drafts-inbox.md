# Inbox de brouillons avant l’angle — 5 septembre 2026

## Contexte

- Ajout de la surface `Brouillons` avant `Idée` dans le Track Content Studio.
- Objectif : capturer librement des idées, textes, sources et pièces jointes avant la transformation vers un arbre de pensée.
- Implémentation locale sans service payant ni nouvelle dépendance obligatoire.

## Symptôme observé

- Le parcours commençait directement par l’angle éditorial et ne proposait pas de boîte d’entrée globale pour les notes non structurées.
- Les cartes, champs personnalisés, exports et fichiers locaux n’avaient pas de modèle ou de persistance dédiés.

## Cause confirmée

- Le modèle existant `ContentIdea` représentait une idée déjà structurée et ne pouvait pas porter le cycle de vie d’un brouillon, ses révisions, ses sources multiples ou ses pièces jointes locales.
- La session Studio ne connaissait que les environnements existants et ne transportait pas de `draftId` partageable.

## Résolution

- Ajout du modèle validé `IdeaDraft` et des parseurs Markdown/JSON sécurisés dans `app/domain/idea-draft.ts`.
- Ajout de la surface `Brouillons`, de la grille responsive 8/6/4/2/1, de la modale plein écran, de l’éditeur Markdown, des champs typés, de la recherche, des filtres, du tri, de la sélection multiple, de la fusion, de l’archivage, de la corbeille, des modèles et des exports dans `app/components/idea-drafts-inbox.tsx`.
- Ajout de la session `environment=inbox&draftId=...` et de la reprise d’URL dans `app/features/studio/studio-session.ts` et `app/studio/legacy-redirect.ts`.
- Ajout du stockage local IndexedDB pour les documents en attente, les snapshots (20 par carte), la pile Undo (50 par session) et les fichiers binaires de 25 Mo maximum dans `app/features/ideas/idea-draft-store.ts` et `app/features/production/browser-drafts.ts`.
- Ajout de la table D1 isolée par utilisateur, de la révision optimiste, des reçus idempotents, de l’historique et des routes CRUD/import/export/merge/restore/promote dans `db/schema.ts`, `drizzle/0004_lonely_invisible_woman.sql`, `app/server/idea-draft-service.ts` et `app/api/idea-drafts/`.
- La promotion crée un nouvel arbre de pensée, conserve la carte d’origine et renseigne `promotedIdeaId`. Les fichiers restent locaux ; seules leurs métadonnées sont synchronisées dans D1.
- Correction de deux risques de persistance : le tri SQL ne référence plus `pinned` (stocké dans le JSON), et une requête rejouée est reconnue avant le contrôle de révision.

## Prévention

- Toute nouvelle fonctionnalité de capture doit utiliser `IdeaDraft` plutôt que de surcharger `ContentIdea`.
- Toutes les modifications distantes doivent conserver `expectedRevision` et `requestId`; les brouillons hors ligne doivent rester récupérables avant toute synchronisation.
- Les aperçus Markdown doivent passer par `renderSafeMarkdown`; aucun fichier joint ne doit être exécuté automatiquement.
- Maintenir la limite de 25 Mo par fichier et ne jamais synchroniser le binaire local vers un service payant sans décision explicite.

## Validation

- `pnpm build` : réussi, routes `/api/idea-drafts/*` présentes.
- `pnpm typecheck` : réussi.
- `pnpm lint` : réussi avec un seul avertissement standard sur l’élément `<img>` d’aperçu local.
- `pnpm test` : build réussi, 130 tests réussis, 0 échec.
- `git diff --check` : réussi.
- Tests dédiés : validation du modèle, champs typés, limite d’attachement, URLs, Markdown sûr, round-trip Markdown individuel et groupé, puis navigation `inbox`/`draftId`.

## Limites / risques

- Les fichiers binaires sont volontairement locaux à IndexedDB et ne suivent pas l’utilisateur sur un autre navigateur ou appareil ; l’interface indique cette limite.
- La détection de doublons est indicative et la disponibilité D1 dépend de l’environnement Cloudflare ; hors ligne, la copie locale reste la source récupérable.
- La vérification navigateur interactive finale n’a pas été exécutée dans ce tour ; le build et les tests automatisés couvrent les contrats et le rendu serveur.

## Complément — clarté des actions de cycle de vie — 5 septembre 2026

### Contexte

- Analyse de la carte visible dans les captures utilisateur : le bouton affichant `⋯` était présenté comme « Placer dans la corbeille ».
- Audit des commandes similaires dans les barres contextuelles du Studio et dans Atlas/CapCut.

### Symptôme observé

- Un clic sur le bouton faisait disparaître la carte de la vue courante, sans expliquer clairement qu’il s’agissait d’une suppression réversible.
- La vue « Corbeille » pouvait rester vide à cause d’un filtre de statut incompatible avec les cartes marquées `deletedAt`.
- Plusieurs menus affichaient seulement `···`, une action Atlas n’avait aucun effet et certaines suppressions n’avaient pas de confirmation.

### Cause confirmée

- La carte était bien marquée par `deletedAt`, mais le rendu combinait ce filtre avec le filtre de statut métier ; `trash` n’est pas un statut de brouillon.
- Le libellé accessible annonçait l’action, tandis que le texte visible ne montrait qu’une ellipse.
- Des boutons et actions voisines ne portaient pas leur intention dans l’interface ou ne déclenchaient aucun handler.

### Résolution

- Remplacement de l’ellipse par « Placer dans la corbeille », ajout d’un badge « Dans la corbeille », du compteur, d’une explication persistante et de « Restaurer ».
- Correction du filtre Corbeille, de la restauration groupée et du message après archivage.
- Menus contextuels rendus explicites (« Actions », « Configuration », « Retirer ») dans les surfaces similaires.
- Suppression de l’action Atlas inactive, branchement de la fermeture de comparaison et confirmations pour la réinitialisation/suppression de liens Atlas et la suppression de templates CapCut locaux.

### Prévention

- Toute action destructive ou réversible doit afficher son verbe et son effet ; les contrôles iconographiques seuls doivent avoir un libellé visible ou une infobulle complète.
- Une vue de cycle de vie (`trash`, archive, etc.) ne doit pas être traitée comme un statut métier dans les filtres.
- Toute nouvelle action destructive doit avoir un retour de succès/erreur et une confirmation si elle modifie plusieurs éléments ou n’est pas immédiatement réversible.

### Validation

- `pnpm test` : build réussi, 139 tests réussis, 0 échec.
- `pnpm exec tsc --noEmit` : réussi.
- ESLint ciblé : 0 erreur, un avertissement préexistant sur l’élément `<img>` d’aperçu local.
- Contrats dédiés, build et `git diff --check` : réussis.

### Limites / risques

- La vérification interactive authentifiée n’a pas pu être réalisée dans le navigateur local : la session disponible redirige vers la page de connexion. Le serveur de production local a néanmoins démarré et les contrôles automatisés sont passés.
