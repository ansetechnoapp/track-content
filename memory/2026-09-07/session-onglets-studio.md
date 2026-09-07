# Sessions Studio indépendantes par onglet — 7 septembre 2026

## Contexte

- Analyse de deux onglets du Track Content Studio ouverts sur des outils et projets différents.
- Objectif : conserver le projet, l’outil et les manipulations de chaque onglet afin de travailler en parallèle sans confusion.

## Symptôme observé

- Les onglets déjà ouverts étaient séparés par leur URL et leur état React/Redux local.
- La session de reprise de `/studio` était cependant écrite dans une clé `localStorage` unique, commune à tous les onglets.
- Un nouvel onglet ou un rechargement sans query string pouvait donc reprendre le dernier contexte écrit par un autre onglet.

## Cause confirmée

- `app/features/studio/studio-session.ts` utilisait `localStorage` pour `STUDIO_SESSION_KEY`.
- L’URL restait bien la source du contexte lorsqu’elle contenait `environment`, `projectId` et l’outil ; le stockage global ne servait qu’au fallback sans paramètres.

## Résolution

- Passage de la session de navigation à `sessionStorage` avec la clé `track-content:studio-session:v2`, isolée par onglet.
- L’URL reste prioritaire pour les onglets ouverts ou partagés.
- Ajout d’un garde de bootstrap dans `app/components/unified-studio-shell.tsx` afin que la sauvegarde automatique n’écrase pas la session restaurée avant sa lecture.
- Les redirections héritées conservent maintenant `capcutDraftId` et `capcutMediaId`, afin de ne pas perdre la cible CapCut lors d’un passage par une ancienne route.
- Les surfaces temporaires ou project-scoped sont remontées avec une clé liée à `activeProjectId` lors d’un changement de projet ; un aperçu ou un fichier local ne peut donc pas rester affiché sous le projet suivant.
- Un `projectId` explicite mais introuvable n’est plus remplacé silencieusement par le premier projet disponible : le shell affiche une erreur contrôlée et attend une action explicite.
- Ajout d’un contrat de régression dans `tests/studio-navigation-contract.test.mjs`.

## Prévention

- Ne pas utiliser `localStorage` pour le contexte de navigation d’un onglet.
- Garder `projectId`, `tool`, `capcutDraftId` et `capcutMediaId` dans l’URL lorsque la surface les utilise.
- Les données métier restent partagées et synchronisées par utilisateur/projet ; cette synchronisation ne doit pas être confondue avec la session de navigation.

## Validation

- `node --experimental-strip-types --test tests/studio-session.test.ts tests/studio-navigation-contract.test.mjs` : 21 tests réussis.
- Le contrat de libellé CapCut a été aligné sur l’interface actuelle tout en conservant la compatibilité avec l’ancien libellé.
- Contrats « fallback par onglet », identité CapCut héritée, isolation par projet et valeurs de navigation : réussis.
- `pnpm typecheck` : réussi.
- `pnpm build` : réussi ; les environnements client, serveur et SSR ont été générés.
- ESLint ciblé sur la session, le shell et le contrat : réussi.
- `git diff --check` : réussi.
- Vérification navigateur locale : deux onglets ont affiché simultanément leurs `projectId` respectifs (`maison-renovee-verticale` et `maquette-maison-luxe-60s`) avec leurs outils attendus ; aucune erreur console `warn`/`error` observée.


## Limites / risques

- Deux onglets qui modifient volontairement le même projet partagent toujours ses données métier et peuvent déclencher les mécanismes de conflit ou de dernier enregistrement ; c’est attendu.
- Les snapshots Motion et Atlas sont indexés par `projectId`, mais restent persistés localement : éviter l’édition concurrente du même projet dans ces surfaces.
