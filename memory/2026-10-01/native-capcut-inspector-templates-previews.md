# Inspecteur natif, templates et aperçus CapCut

## Contexte

Le 1 octobre 2026, la migration native du module CapCut a été poursuivie dans Track Content Desktop.

## Symptôme observé

Après l’ajout de la CLI `capcut cut-preview`, une première suite Rust a compilé mais échoué sur une assertion qui attendait l’ancien libellé « éditeur des raccords », alors que le catalogue expose maintenant un inspecteur par raccord.

## Cause confirmée

L’assertion de `tool_catalog.rs` n’avait pas été mise à jour avec le statut natif du module CapCut; les autres tests de cette exécution avaient réussi.

## Résolution

- L’inspecteur Desktop sélectionne un raccord et conserve une remarque SQLite dans une clé limitée aux `projectId` et `draftId` exacts.
- Le service natif résout les médias locaux du brouillon lié, extrait une image avant et une image après avec FFmpeg, vérifie les JPEG et leurs empreintes, puis la GUI enregistre une opération et deux artefacts dans SQLite.
- La CLI fermée `capcut cut-preview` utilise le même pont et renvoie les références vérifiées; elle ne modifie pas la timeline.
- Les templates personnalisés sont créés, modifiés et supprimés avec confirmation, stockés dans SQLite, et importés/exportés via le contrat `track-content-capcut-templates-v1`. Leur préparation charge une séquence dans l’action de plan; toute écriture exige ensuite une approbation Desktop distincte.
- L’assertion de catalogue vérifie désormais la présence de l’inspecteur.
- Le README Desktop décrit les actions et limites constatées.

## Prévention

Quand le catalogue natif évolue, garder ses assertions alignées sur les capacités réellement implémentées. Maintenir les aperçus CapCut en lecture seule et vérifier identité, chemin autorisé, type, taille et SHA-256 avant l’enregistrement des fichiers.

## Validation

- Service et runner Node : 6/6 tests, dont génération de JPEG à partir de petits médias synthétiques et comparaison octet pour octet du brouillon avant/après.
- Rust : 78/78 tests après mise à jour de l’assertion de catalogue.
- `pnpm run scripts:doctor` : 76 scripts, 5 raccourcis et 60 commandes pnpm valides.
- `git diff --check` n’a signalé aucune erreur de whitespace (avertissements Git sur la conversion LF/CRLF seulement).

## Limites / risques techniques

Aucun brouillon CapCut réel n’a été lu ou modifié dans cette validation. L’import d’historique métier de l’ancien `/tools`, l’essai sur copie de brouillon, le contrôle visuel de la GUI installée et la validation finale de l’installateur restent à faire. Cette tranche ne valide pas la parité complète des 18 modules.
