# Remontée d’échec d’enregistrement du rapport Reuse — 3 octobre 2026

## Faits observés

Dans `/tools?tool=reuse`, la conversion CapCut peut réussir alors que l’écriture du rapport dans le registre d’artefacts échoue. L’opération restait correctement marquée comme conversion terminée et `proof.persisted` valait `false`, mais le composant jetait l’erreur de registre. Le panneau Opérations n’affichait alors qu’un avertissement générique. Le rapport était présent dans l’état de la page, sans action dédiée pour le copier ou le récupérer.

## Cause confirmée

Le `catch` autour de `createToolsArtifact(...).unwrap()` n’utilisait pas son argument d’erreur. Il masquait donc le diagnostic du service, même si l’échec de persistance n’était pas entièrement silencieux grâce à `proof.persisted: false`.

## Résolution appliquée

- Le journal conserve le statut `completed` lorsque l’écriture CapCut a réussi, mais ajoute au champ d’erreur de l’opération la cause exacte renvoyée par RTK Query. `proof.persisted: false` reste explicite et la prochaine action demande de préserver le rapport jusqu’au rétablissement du registre.
- L’écran Reuse montre cette erreur et propose de copier ou télécharger le rapport JSON conservé en mémoire.
- L’échec de conversion continue d’être distinct de l’échec de persistance; son message exact est aussi enregistré dans l’opération.

## Prévention

- Garder séparés le résultat de l’écriture métier CapCut et celui de l’enregistrement de son artefact.
- Ne jamais remplacer une erreur de persistance par un statut ambigu : conserver l’état du traitement, attacher le diagnostic au run et laisser l’utilisateur récupérer le résultat encore disponible.

## Validation

- `pnpm typecheck` : réussi.
- `git diff --check` sur l’espace de travail : réussi; Git n’émet que des avertissements de conversion LF/CRLF.
- Aucun service local n’étant démarré dans cette session, l’interface n’a pas été parcourue en direct et aucun brouillon CapCut n’a été modifié.
