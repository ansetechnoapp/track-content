# Pertes possibles pendant les sauvegardes Comparison — 3 octobre 2026

## Faits observés

- L’autosauvegarde de Comparison capturait un projet Studio complet, attendait 900 ms puis remplaçait le document workspace. Une liaison CapCut ou un autre champ modifié entre-temps pouvait être écrasé par ce snapshot périmé.
- Une garde CapCut peut refuser `saveProject` avant la mise en file locale. Dans ce cas, un message disant que la modification est conservée localement était faux : le formulaire seul détenait encore le changement.
- Les erreurs de flush D1 se produisent après l’écriture locale et doivent rester distinctes d’un rejet avant la file locale.
- Une deuxième course concernait la récupération automatique des chemins : pendant une requête réseau lente, l’utilisateur pouvait remplacer une source ou éditer d’autres champs. Le retour appliquait ensuite le `comparison` ancien en entier et pouvait effacer le changement utilisateur.
- L’état du workspace distingue aussi `error` distant et `cacheError` IndexedDB. Leur présence simultanée ne garantit aucune copie durable.

## Cause confirmée

Les callbacks conservaient une fermeture sur l’objet Studio au début de l’action, et la récupération des sources reconstruisait la comparaison depuis le draft hydraté avant `fetch`. Le marqueur dirty était auparavant effacé avant que l’écriture locale ne réussisse. Enfin, l’interface ne considérait pas toujours `cacheError` en plus de l’état D1.

## Résolution appliquée

- Ajout du thunk `patchProject` : il lit le projet workspace le plus récent, fusionne le patch de premier niveau, vérifie l’invariant de liaison CapCut avant toute mise en file, puis écrit la fusion. Comparison persiste maintenant `{ comparison, updatedAt }` sans remplacer les autres champs du projet par un snapshot complet.
- L’autosauvegarde conserve le formulaire dirty pendant la tentative locale. Un rejet local laisse le changement dans le formulaire, bloque la boucle automatique et explique qu’il faut corriger puis réessayer. Une erreur après la mise en file est signalée comme synchronisation D1 en attente.
- Une référence synchrone `draftRef` suit toutes les mises à jour Comparison. Le retour de récupération repart de ce brouillon courant, vérifie que le nom du fichier est resté le même et applique seulement les chemins encore manquants. Une source remplacée pendant le fetch n’est pas reconnectée à l’ancien fichier.
- L’indicateur Comparison donne maintenant priorité à l’échec local IndexedDB, en distinguant copie locale indisponible et double échec D1/IndexedDB.
- Le contrat `tests/comparison-persistence-contract.test.mjs` couvre la fusion sur projet récent, le refus avant enregistrement et le maintien du dirty; il vérifie aussi que la récupération source fusionne l’état courant.

## Prévention

- Lors d’une sauvegarde différée, transmettre un patch métier minimal et le fusionner avec l’objet persistant courant.
- Ne marquer propre un brouillon qu’après résolution de l’écriture locale; traiter ensuite le flush D1 comme un état séparé.
- Pour chaque continuation réseau qui modifie un formulaire, fusionner dans l’état courant et vérifier l’identité de la ressource demandée avant d’appliquer son résultat.
- Si D1 et IndexedDB échouent ensemble, ne jamais annoncer que les modifications sont conservées localement; pointer vers l’export de récupération et une nouvelle tentative.

## Validation

- Tests ciblés : 13/13 réussis après la correction de la seconde course.
- ESLint ciblé sur les fichiers web modifiés : code 0.
- `pnpm typecheck` a passé avant la correction de la seconde course; le rerun global après celle-ci reste à faire sous le scheduler partagé après gel de `app/store`.
- Les tests et ESLint ciblés après la course source ont été lancés sans bail scheduler explicite alors qu’un run Cargo partagé pouvait être actif; la validation doit être rejouée sous bail. Aucun chiffre de durée n’est retenu.
- Aucun parcours GUI ni serveur web n’a été utilisé; aucun projet CapCut ou fichier média utilisateur n’a été modifié.
