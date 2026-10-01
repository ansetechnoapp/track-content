# `/tools` : cartes du tableau de bord et registre des résultats — 1 octobre 2026

## Contexte

Audit du menu `/tools` et de son registre d’artefacts pendant la migration de l’application native Track Content Desktop.

## Symptôme observé

- `TOOL_OPTIONS` déclarait 18 modules, mais les groupes du tableau de bord n’en affichaient que 16 : `audio` et `media` n’étaient pas affectés à un groupe.
- Le service d’artefacts n’autorisait que 11 identifiants alors que 15 modules web enregistrent déjà des résultats. Les identifiants `audio`, `compilation`, `hyperframes` et `vectorize` étaient refusés.
- Le panneau Opérations affichait l’état et l’action suivante, mais omettait une erreur d’exécution et un reçu indiquant explicitement que la persistance avait échoué.

## Cause confirmée

Le catalogue des cartes, les groupes d’accueil, le type `ToolId` et la liste d’autorisation du service étaient entretenus séparément. Le service utilisait une ancienne liste; le panneau d’opérations ne rendait pas deux champs déjà présents dans le modèle.

## Résolution

- Le tableau de bord regroupe maintenant les 18 identifiants exactement une fois, avec `audio` dans « Préparer l’audio » et `media` dans « Analyser ».
- Le registre serveur autorise les 15 identifiants `ToolId` qui enregistrent des résultats.
- Le panneau Opérations affiche l’erreur retournée et l’état `proof.persisted === false`.
- Ajout d’un contrat de test qui compare les 18 identifiants déclarés aux identifiants des groupes et vérifie les deux modules précédemment absents.

## Prévention

- Garder un test d’égalité entre le catalogue des outils et l’ensemble des cartes distribuées dans les groupes.
- Faire parcourir au test d’artefacts tous les identifiants de modules autorisés et vérifier le code de réponse réel du service.
- Rendre l’échec de persistance visible dans la même opération, même lorsqu’aucune exception métier n’a été remontée.

## Validation

- `pnpm exec node --test tests/tools-cockpit-contract.test.mjs tests/tool-artifact-catalog.test.mjs` : 8/8 réussis.
- `git diff --check` : aucun défaut de whitespace; Git affiche uniquement ses avertissements de conversion LF/CRLF sur les fichiers déjà modifiés.

## Limites

- Ces tests vérifient les contrats et les réponses du service; ils ne remplacent pas une ouverture visuelle de l’application ni le test de l’installateur natif.
- La suite Node complète et la parité fonctionnelle des 18 modules restent à valider.
