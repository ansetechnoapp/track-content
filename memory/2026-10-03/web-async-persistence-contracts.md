# Contrats de persistance asynchrone dans l’interface web — 3 octobre 2026

## Faits observés

- Le classeur Média appelait `onMediaChanged` comme une fonction synchrone, bien que le shell sauvegarde via le thunk asynchrone `saveProject`. L’exception était avalée dans le shell; le composant affichait ensuite un succès et un flush D1 séparé pouvait ne concerner que l’état antérieur.
- Le cockpit Audacity annonçait la surveillance active immédiatement après la configuration serveur. Le shell enregistrait ensuite la liaison en tâche de fond, sans transmettre un rejet de `saveProject`; un échec local pouvait donc laisser un watcher actif sans liaison Studio enregistrée.
- La récupération automatique des sources Comparison capturait un snapshot `comparison` avant une requête CapCut; si l’utilisateur modifiait le formulaire pendant cette attente, le retour de la requête pouvait écraser ces modifications et les autosauvegarder comme si elles étaient récentes.
- Reuse ne montrait pas d’échec de copie/téléchargement du rapport de conversion; la conversion CapCut elle-même pouvait réussir alors que le registre d’artefacts refusait le rapport.
- Un échec du flush distant D1 après une écriture locale réussie est différent : la copie locale reste dans la file de synchronisation et le statut de synchronisation indique le retard.

## Cause confirmée

Les types de callback déclaraient un retour `void`, les composants ne pouvaient pas attendre l’écriture locale, et le shell transformait le rejet du thunk en journal console uniquement. Les mutations optimistes du classeur média n’étaient pas gardées comme brouillon réessayable. Comparison avait deux courses indépendantes : l’autosauvegarde transmettait auparavant le projet complet capturé, et la récupération de chemins reconstruisait le document Comparison depuis son ancien snapshot. Reuse ne distinguait pas les erreurs de transfert du rapport de l’erreur métier de conversion.

## Résolution appliquée

- Le classeur attend maintenant `onMediaChanged(): Promise<void>`, conserve `workingMedia` en état local pendant l’écriture et à la suite d’un rejet, sérialise les sauvegardes, montre la cause d’échec et permet une nouvelle tentative avant le flush D1. Le bouton D1 ne peut plus annoncer un flush comme s’il avait persisté une édition qui a échoué avant sa mise en file.
- Le cockpit attend la persistance locale avant d’annoncer la liaison. En cas de rejet local, il restaure la liaison Audacity déjà persistée ou désactive le watcher nouvellement configuré; une erreur de rollback est jointe au diagnostic. Si seule la synchronisation D1 échoue après l’écriture locale, le message précise que la liaison est enregistrée localement et que D1 reste en attente.
- Les callbacks du shell laissent les rejets de `saveProject` remonter aux composants au lieu de les journaliser puis les masquer.
- Comparison utilise un thunk `patchProject` qui fusionne la modification métier avec le document courant, conserve le formulaire dirty jusqu’à la réussite locale, et distingue le rejet local du flush D1 différé. La récupération des sources lit le brouillon le plus récent, applique seulement les chemins dont le nom de fichier n’a pas changé et ne remplace plus les autres champs édités pendant le fetch.
- Reuse conserve l’erreur exacte d’enregistrement du rapport et rend les échecs de copie de l’identifiant, de copie JSON et de téléchargement visibles, avec actions de récupération proposées.
- Des tests de contrat protègent les parcours de rejet, le brouillon média réessayable, l’ordre sauvegarde locale→flush D1, le rollback du watcher, le patch Comparison et le retour d’erreur Reuse.

## Prévention

- Typer en `Promise` tout callback qui déclenche une persistance asynchrone; l’interface ne doit afficher le succès local qu’après résolution de l’écriture locale.
- Distinguer l’échec d’écriture locale de la synchronisation distante différée. Après une panne distante, préserver les données locales et afficher l’état D1 en attente au lieu de déclarer une perte.
- Toute mutation optimiste modifiable doit rester consultable et pouvoir être réessayée si l’autorité locale refuse l’écriture.
- Une continuation asynchrone doit soit fusionner ses résultats avec l’état courant, soit vérifier une version capturée avant d’appliquer un snapshot. Pour une récupération de fichier, vérifier aussi que le nom de la source est resté identique.
- Tout bouton de copie ou d’export doit afficher son erreur, y compris quand l’action principale a réussi et que seule la récupération de preuve échoue.

## Validation

- `pnpm exec node --test tests/audacity-pipeline-contract.test.mjs tests/media-classifier-persistence-contract.test.mjs tests/comparison-persistence-contract.test.mjs` : 13/13 tests réussis après la correction de la course de récupération.
- `pnpm exec eslint` sur les composants shell, Média, Audacity, Reuse, Comparison, le thunk workspace et ces tests : code 0 après la correction de la course.
- `pnpm typecheck` : code 0 avant la dernière correction de la récupération Comparison; le rerun global est en attente d’un créneau du scheduler après gel des changements `app/store` partagés.
- Limite de validation : les premiers tests/ESLint et le typecheck ont été lancés sans bail scheduler explicite alors qu’un run Cargo partagé pouvait être actif. Les résultats ont réussi, mais une revalidation sous scheduler reste requise et aucun chiffre de durée/performance n’en est déduit.
- `git diff --check` ciblé reste à refaire après le gel des fichiers partagés; seuls des avertissements Git LF/CRLF ont été observés jusque-là.
- Aucun serveur web n’était actif et le parcours UI n’a pas été piloté. Aucun projet CapCut ni fichier utilisateur n’a été modifié.
