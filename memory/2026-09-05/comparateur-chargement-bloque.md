# 2026-09-05 — Comparateur bloqué à l’ouverture

## Contexte

- Route locale du studio : `environment=tools&tool=comparison`.
- Incident observé après la migration de la sauvegarde navigateur vers IndexedDB version 2 pour stocker les pièces jointes des brouillons.
- Le serveur répondait correctement aux requêtes des projets et des arbres de pensée.

## Symptôme observé

- Le workspace recevait déjà le titre du projet, mais le comparateur restait sur `Ouverture du comparateur…` et le statut D1 restait en chargement.
- Une nouvelle session de navigateur a reproduit le blocage avant correction.
- Après le premier correctif, toute erreur de copie IndexedDB ouvrait automatiquement une grande carte dans l’en-tête, bien que les données D1 soient déjà synchronisées. Les libellés ne distinguaient pas la panne locale d’une perte des données distantes et ne permettaient pas de savoir si une action immédiate était nécessaire.

## Cause confirmée

- `workspace-store.ts` chargeait les projets depuis le serveur puis attendait `readDraftRecord()` avant de passer `hydrated` à `true`.
- `browser-drafts.ts` ouvrait une base IndexedDB version 2 sans gestion de `onblocked`, de délai maximal ou de fermeture sur `onversionchange`.
- Une ancienne page pouvait donc bloquer la migration, et un navigateur restreint sans IndexedDB pouvait laisser l’initialisation en erreur sans rendre l’interface métier visible.
- `production-sync-status.tsx` utilisait `open={Boolean(error || cacheError || conflicts)}` : une difficulté secondaire de cache était donc traitée visuellement comme un conflit urgent.

## Résolution

- `browser-drafts.ts` échoue rapidement si IndexedDB est absente, bloquée ou en erreur ; il ferme les anciennes connexions lors d’un changement de version et contrôle aussi les transactions interrompues.
- `workspace-store.ts` passe à `hydrated: true` dès que les données serveur sont disponibles, puis restaure le cache navigateur en arrière-plan.
- Les erreurs de cache sont affichées comme telles sans empêcher l’accès aux données D1 ; les erreurs serveur rendent aussi l’état hors ligne visible au lieu de conserver un chargement infini.
- La connexion IndexedDB peut être réinitialisée sans supprimer de contenu. Le workspace retente automatiquement la copie locale après 2 s, 7 s et 20 s, puis lors du retour sur l’onglet ou du retour de la connexion.
- Le statut reste compact pour une difficulté locale et affiche explicitement `D1 déjà synchronisée`. Seul un conflit de versions qui exige un choix ouvre automatiquement le panneau.
- L’explication utile est prioritaire, le message technique est replié, les actions deviennent `Réessayer maintenant` et `Télécharger une copie de secours`, et une restauration réussie produit une confirmation temporaire.
- Ajout de `tests/browser-drafts.test.mjs` pour couvrir l’absence d’IndexedDB, le blocage de migration et la visibilité du workspace.

## Prévention

- Aucun accès IndexedDB ne doit être indispensable au premier rendu du studio.
- Toute ouverture ou transaction IndexedDB doit avoir une voie d’échec explicite et bornée.
- Après une migration de schéma, gérer `blocked` et `versionchange`, puis proposer une nouvelle tentative sans supprimer les contenus.
- Une notification automatique ne doit s’ouvrir que si l’utilisateur doit réellement prendre une décision. Les incidents réparables restent compacts, expliquent ce qui fonctionne encore et sont retentés en arrière-plan avec un nombre borné d’essais.

## Validation

- `pnpm exec eslint app/components/production-sync-status.tsx app/features/production/browser-drafts.ts app/features/production/workspace-store.ts tests/browser-drafts.test.mjs tests/studio-navigation-contract.test.mjs` : réussi.
- `pnpm typecheck` : réussi.
- `pnpm build` : réussi.
- `pnpm test` : 133 tests réussis.
- Navigateur local après rechargement complet : comparateur visible, sources visibles, étape 1/6 visible, texte `Ouverture du comparateur…` absent.
- Navigateur local avec IndexedDB indisponible : statut compact `Copie locale limitée · D1 déjà synchronisée`, panneau fermé au chargement ; après ouverture volontaire, explication, détail technique replié et actions contextualisées visibles.

## Limites / risques

- Un onglet déjà ouvert avant le correctif peut nécessiter un rechargement manuel pour recevoir le nouveau bundle.
- Si IndexedDB reste indisponible, les données serveur restent utilisables mais les brouillons locaux et pièces jointes ne peuvent pas être sauvegardés dans ce navigateur.
