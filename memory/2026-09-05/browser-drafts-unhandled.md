# 2026-09-05 — Rejet non géré de la copie locale dans l’Inbox

## Contexte

- Route concernée : `studio?projectId=...` avec la surface `Brouillons`.
- Le navigateur signalait un rejet de promesse depuis `app/features/production/browser-drafts.ts:22` lorsque l’ouverture IndexedDB dépassait son délai ou était bloquée par un autre onglet.
- L’objectif était de garder les cartes et la synchronisation D1 utilisables sans demander à l’utilisateur de fermer ses onglets comme seule solution.

## Symptôme observé

- Après une action de sauvegarde locale, une grande alerte de développement affichait `UNHANDLED PROMISE REJECTION`.
- Le message indiquait que la sauvegarde locale était bloquée par un autre onglet.
- La page pouvait déjà afficher la carte et une modification en attente, mais l’erreur technique remontait quand même au navigateur.

## Cause confirmée

- `browser-drafts.ts` rejette volontairement après un délai borné pour ne jamais attendre IndexedDB indéfiniment.
- `idea-draft-store.ts` lançait `void cache()` depuis `enqueue` et `accept`, alors que sa chaîne `cacheQueue` ne possédait pas de gestion terminale du rejet de `writeDraftRecord`.
- Les actions de lecture d’une pièce jointe et de restauration d’une version pouvaient également rejeter depuis un gestionnaire d’événement sans message local contrôlé.

## Résolution

- La file de copie locale de l’Inbox absorbe maintenant les erreurs avec un état `cacheError`, sans les confondre avec une panne D1 ou un mode hors ligne.
- L’interface affiche `Copie locale limitée` ou `Copie locale en réparation`, précise que D1 reste accessible et propose `Réessayer maintenant`.
- La réparation est tentée automatiquement après 2 s, 7 s et 20 s, puis peut être relancée manuellement ; aucune donnée IndexedDB n’est supprimée.
- Les lectures, suppressions et restaurations de fichiers locaux reviennent dans un état contrôlé quand IndexedDB est indisponible, afin d’éviter de nouveaux rejets non gérés dans les boutons de l’Inbox.
- Fichiers concernés : `app/features/ideas/idea-draft-store.ts`, `app/components/idea-drafts-inbox.tsx`, `app/globals.css` et `tests/browser-drafts.test.mjs`.

## Prévention

- Toute promesse lancée avec `void` depuis une action ou un minuteur doit avoir un `.catch` dans la fonction appelée.
- Une copie locale secondaire ne doit jamais transformer une indisponibilité IndexedDB en erreur globale de l’application.
- Les états D1, hors ligne, copie locale limitée et conflit doivent rester séparés dans l’interface.
- Les accès aux fichiers locaux déclenchés par un bouton doivent absorber leur propre erreur avant de rendre la main au navigateur.

## Validation

- `pnpm exec eslint app/features/ideas/idea-draft-store.ts app/components/idea-drafts-inbox.tsx tests/browser-drafts.test.mjs` : réussi, avec l’avertissement `<img>` déjà présent.
- `pnpm typecheck` : réussi.
- `pnpm test -- tests/browser-drafts.test.mjs` : build réussi et 134 tests réussis.
- Le test contractuel vérifie l’absorption de la file IndexedDB, l’état visible de copie locale et le bouton de réparation.

## Limites / risques

- Un onglet déjà ouvert avant le nouveau bundle doit être rechargé pour recevoir ce correctif.
- Si IndexedDB reste bloquée, les cartes et D1 restent utilisables, mais les fichiers joints et la copie de secours locale ne peuvent pas être écrits dans ce navigateur.
