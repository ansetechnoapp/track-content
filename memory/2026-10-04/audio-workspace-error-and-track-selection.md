# États d’erreur et sélection de piste Audacity — 4 octobre 2026

## Faits observés

- Le cockpit lisait l’état santé Audacity et le statut du pipeline sans consommer leurs erreurs. Une panne initiale pouvait donc être présentée comme « aucune installation », « Audacity fermé », « pipe indisponible » ou « En veille ».
- La lecture des erreurs des projets et des pistes ne donnait pas toujours une action de reprise.
- `linkProject()` enregistrait systématiquement `tracks[0]`, même quand l’utilisateur avait choisi une autre piste; le changement de projet pouvait aussi garder l’identifiant de piste précédent.
- La mutation d’approbation invalidait un tag générique que la query de statut ne fournit pas. Le composant compensait par un refetch manuel après mutation, ce qui mélangeait le résultat de mutation et celui de l’actualisation.
- Le service d’approbation refuse déjà un run dont l’état n’est plus `awaiting-validation`; une seconde requête pouvait donc afficher un échec après le succès de la première.

## Cause confirmée

Le composant ne distinguait pas l’absence de données, une erreur de query et un vrai état vide. Il maintenait séparément l’identifiant et le nom de piste, réutilisait le premier élément au moment d’enregistrer, et invalidait un tag sans correspondance. L’approbation pouvait être déclenchée plusieurs fois avant que l’état d’interface soit rendu.

## Résolution

- Les queries santé, projets, projet/pistes et statut consomment leurs erreurs RTK Query; elles affichent le détail disponible, indiquent si le dernier résultat reste affiché et proposent une nouvelle tentative.
- `currentData` borne la santé, les projets, les pistes et le pipeline à l’argument courant. Le bandeau de statut dit « Chargement… » ou « Statut indisponible » au lieu d’annoncer une veille non vérifiée.
- Le changement de projet efface la sélection de piste, sauf si l’utilisateur revient au projet déjà lié. La liaison exige une piste présente dans le projet actuellement chargé et transmet son identifiant et son nom exacts.
- Un verrou synchrone et des boutons désactivés empêchent les doubles soumissions d’approbation. Le garde d’état du service reste en place.
- Les mutations d’approbation et d’écriture CapCut invalident le tag de statut du `projectId` concerné. L’approbation n’ajoute pas `projectId` au corps envoyé au service; les erreurs d’actualisation restent visibles dans l’état de query et ne sont pas rapportées comme un échec de la mutation.

## Liaison hydratée après montage

Une revue de la sélection a trouvé un autre cas de désynchronisation : l’état local du chemin Audacity et de la piste n’était initialisé qu’au montage. Si le composant était monté avant l’hydratation du projet Redux, l’arrivée ultérieure de `audacityLink` ne corrigeait pas la sélection et l’interface pouvait garder des champs vides ou périmés.

La sélection manuelle est maintenant un override local associé à l’identité exacte du projet, du chemin lié et de la piste liée. Le rendu utilise cet override tant que cette identité ne change pas; dès que le store fournit une liaison plus récente, l’override ancien cesse de s’appliquer et la valeur persistée devient visible. Cette logique pure est isolée dans `app/domain/audacity-selection.ts` et couverte par deux tests : hydratation tardive, puis invalidation d’une sélection locale quand le projet ou la liaison change.

Une première tentative de synchronisation avec `useEffect` a été rejetée par ESLint (`react-hooks/set-state-in-effect`) parce qu’elle appelait `setState` directement depuis l’effet et pouvait provoquer un rendu en cascade. La résolution par dérivation d’identité évite cette boucle et garde l’état utilisateur strictement local.

## Incident de validation traité

La première passe ESLint a rejeté la variable `_projectId` utilisée uniquement pour retirer cette clé du corps HTTP : la configuration applique `no-unused-vars` même aux identifiants préfixés d’un soulignement. Le corps d’approbation est maintenant construit avec une liste explicite de champs (`variantProfile`, `audioApproved`, `transcriptionApproved`), ce qui exprime la séparation entre l’argument de cache et la requête réseau sans variable inutilisée.

## Prévention

- Pour chaque query RTK Query, afficher explicitement chargement, erreur/reprise, donnée conservée, résultat vide et statut réellement confirmé.
- Pour les opérations de projet, utiliser `currentData` lors d’un changement d’argument afin de ne pas présenter les pistes ou l’état d’un autre projet.
- Ne jamais choisir implicitement le premier élément d’une liste quand l’interface expose une sélection explicite.
- Faire correspondre les tags `invalidatesTags` aux `providesTags` exacts et construire explicitement les corps HTTP lorsque certains champs servent uniquement à l’invalidation locale.
- Garder une protection d’interface contre les clics répétés en plus du garde d’état serveur.
- Quand des props persistées peuvent arriver après le montage, dériver l’état affiché de leur identité et d’un override local borné; éviter un effet qui réécrit synchroniquement le state à chaque mise à jour des props.

## Validation

- `pnpm exec node --test tests/agent-script-manager-contract.test.mjs tests/audacity-pipeline-contract.test.mjs tests/audacity-pipeline.test.mjs` : 40/40 réussis.
- `pnpm run typecheck` : réussi après les derniers changements.
- `pnpm exec eslint app/components/agent-script-manager.tsx` : réussi.
- `pnpm exec eslint app/components/audio-pipeline-workspace.tsx app/store/api.ts` : réussi après correction du corps explicite.
- `pnpm exec node --test tests/audacity-selection.test.ts` : 2/2 réussis pour la liaison hydratée tardivement et l’isolation de l’override.
- `pnpm exec node --test tests/audacity-pipeline-contract.test.mjs tests/audacity-pipeline.test.mjs tests/audacity-selection.test.ts` : 27/27 réussis.
- `pnpm exec eslint app/components/audio-pipeline-workspace.tsx app/domain/audacity-selection.ts tests/audacity-selection.test.ts` : réussi après remplacement de l’effet signalé par ESLint.
- `pnpm typecheck` : réussi après le correctif de sélection hydratée.
- `git diff --check` : réussi.

## Limites / risques

- Les tests audios sont des contrats et des fixtures; aucun projet `.aup3` réel, aucune prise, ni écriture de brouillon CapCut réel n’a été utilisé.
- Aucune vérification visuelle de `/tools` ni de la fenêtre Desktop n’a été faite.
