# Corrections des écritures concurrentes dans l’interface web

## Faits observés

- `linkCapcutDraft` et `replaceCapcutDraft` faisaient un appel HTTP avant d’enregistrer un objet projet capturé avant cet appel. Une modification du projet ou une nouvelle liaison arrivée entre les deux pouvait être perdue ou rendre obsolètes les contrôles d’unicité.
- La réconciliation automatique d’un brouillon absent de l’inventaire CapCut travaillait aussi depuis un instantané de projets. Une liaison plus récente pouvait être archivée à tort si elle changeait après le calcul des candidats.
- Le classement média et l’import du catalogue `/tools` écrivaient une liste complète construite depuis un instantané React. Une autre mise à jour pouvait être remplacée par cette liste.
- Dans Creator Studio, `projectQuery.data` pouvait encore contenir le résultat d’un projet précédent pendant le changement de projet.

## Cause confirmée

Les opérations réseau et les files de persistance sont asynchrones, mais leurs écritures reprenaient des objets capturés avant leur attente. Un remplacement complet du document effaçait alors les champs modifiés depuis cette capture; les préconditions d’un lien CapCut étaient également vérifiées sur un état ancien.

## Résolution appliquée

- Les liaisons et remplacements CapCut mutent les projets synchroniquement depuis le dernier état de `productionWorkspace`, revérifient le titre exact, l’identifiant source et l’unicité des propriétaires, puis fusionnent l’inventaire média visible dans le catalogue courant.
- Une liaison explicite actualise son horodatage. L’archivage après suppression revérifie l’inventaire observé et l’horodatage du lien dans la mutation.
- La synchronisation `/tools` fusionne les actifs avec le catalogue courant. Le classement compare la base et les champs édités, les applique au document courant et signale un conflit de même champ au lieu d’écraser silencieusement une autre édition.
- La liaison Audacity n’écrit plus le document entier. Creator Studio affiche `currentData` uniquement si `plan.projectId` correspond au projet actuellement ouvert.

## Prévention à conserver

- Après tout appel réseau ou toute attente, ne pas réenregistrer un objet projet complet capturé auparavant.
- Faire les contrôles d’unicité, titre, ownership et archivage dans la même mise à jour synchrone que l’écriture.
- Pour des listes éditables, fusionner par identifiant stable à partir de l’état de persistance le plus récent et signaler les changements concurrents portant sur le même champ.
- Associer explicitement les réponses de requête à l’identifiant demandé avant de les afficher.

## Validation

- Deux fichiers de tests de contrat ciblés ont été ajoutés pour les mutations atomiques et le changement de projet Creator Studio.
- Les contrats ciblés passent 30/30 avec `node --experimental-strip-types --test-concurrency=1` sous `runLocalCommand` (bail 1 024 Mio / 1 thread). Une assertion de `browser-drafts.test.mjs` qui attendait l’ancien traitement d’erreur a été corrigée, puis la suite étendue est repassée.
- ESLint passe sans avertissement sur les fichiers web, thunks, store et tests concernés, sous `runLocalCommand` (bail 1 024 Mio / 1 thread).
- `pnpm typecheck` passe (`tsc --noEmit`, code 0) sous `runLocalCommand` (bail 3 072 Mio / 2 threads), après gel de `app/store` par QA.
- QA a aussi validé `tests/local-persistence.test.ts` séparément : 5/5 sous bail 512 Mio / 1 thread.
- `git diff --check` ciblé passe; Git affiche seulement ses avertissements habituels de normalisation LF/CRLF sur Windows.
