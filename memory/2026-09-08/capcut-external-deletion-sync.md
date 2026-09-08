# Synchronisation après suppression externe CapCut

## Contexte

Le 8 septembre 2026, le comportement attendu a été appliqué lorsqu’un projet CapCut lié est supprimé directement dans CapCut.

## Symptôme observé

Sans réconciliation dédiée, le projet Studio pouvait conserver une liaison vers un `draftId` absent de l’inventaire CapCut et rester visible comme si le montage existait encore.

## Cause confirmée

L’inventaire local CapCut était déjà disponible via `/api/capcut/control/projects`, mais il ne signalait pas si un inventaire vide correspondait à une bibliothèque réellement accessible. Aucun traitement automatique ne comparait cet inventaire aux liens Studio persistants.

## Résolution

- Le service local renvoie `inventoryReady` et `checkedAt` avec l’inventaire CapCut.
- RTK Query interroge cet inventaire toutes les 30 secondes lorsque le workspace est hydraté.
- Une suppression n’est reconnue que si l’inventaire CapCut est confirmé accessible.
- Le projet Studio concerné est détaché du `draftId`, les références comparatives héritées sont nettoyées, puis le projet est archivé avec `archivedAt`.
- Le projet actif supprimé est retiré de la route et un autre projet actif est choisi uniquement s’il n’est pas lui-même candidat à l’archivage.
- La transformation reste réversible depuis « Archives » et aucune nouvelle liaison n’est déduite d’un titre similaire.

## Prévention

Ne jamais traiter une erreur réseau, un service CapCut arrêté ou une racine CapCut absente comme une suppression confirmée. Ne pas effacer les données Studio ni recréer automatiquement un projet CapCut.

## Validation

- `pnpm typecheck` réussi.
- ESLint ciblé réussi.
- `pnpm test` réussi : build de production et 178/178 tests.
- Test domaine ajouté pour le détachement complet et l’archivage après suppression externe.

## Limites / risques

La réconciliation dépend du service local CapCut sur `127.0.0.1:8789` et de la présence d’au moins une racine CapCut configurée. L’état local speech historique n’est pas supprimé physiquement ; il devient inaccessible par la liaison Studio détachée et peut être nettoyé séparément après sauvegarde.
