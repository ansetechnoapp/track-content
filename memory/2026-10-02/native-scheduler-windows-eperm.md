# Scheduler Desktop : contention Windows `EPERM`

## Contexte

Le 2 octobre 2026, le smoke Windows du paquet Track Content Desktop r35 a été exécuté depuis son ZIP dans un `LOCALAPPDATA` temporaire. Le contrôle exerçait le rendu HyperFrames et interrogeait périodiquement les processus inscrits au bail.

## Symptôme observé

L’installation no-profile, le démarrage GUI/SQLite, le catalogue et l’export des références HyperFrames réussissaient. Le test de rendu échouait sur `getResourceSchedulerStatus()` : Node renvoyait `EPERM` en ouvrant `resource-scheduler/scheduler.lock` avec le mode exclusif `wx`. La pile venait de la sonde périodique du test; elle n’indiquait pas un échec du rendu ou des artefacts.

## Cause confirmée

Le scheduler ne traitait `EEXIST` que comme une contention. Windows a fourni `EPERM` pour une ouverture exclusive au moment où un autre processus détenait le fichier. L’erreur se reproduit avec un test qui simule `EPERM` et un mutex déjà présent.

## Résolution

`tools/resource-scheduler.mjs` vérifie le chemin après `EPERM`. Si le fichier existe, le processus attend comme pour une contention normale; si le fichier a disparu, il retente une fois; si le chemin reste absent et l’ouverture échoue de nouveau, l’erreur réelle remonte. Le test `tests/resource-scheduler-inheritance.test.mjs` vérifie ce scénario.

Les scripts `Install-TrackContentDesktop.ps1` et `Uninstall-TrackContentDesktop.ps1` chargent explicitement les modules inbox Windows PowerShell depuis `$PSHOME`, car les modules d’un processus `-NoProfile` n’étaient pas tous découvrables avec le `PSModulePath` du poste. Le harnais appelle désormais les scripts contenus dans le ZIP avec un nouveau processus `powershell.exe -NoProfile`, afin que ce contrat soit effectivement testé.

## Prévention

- Lors d’une ouverture exclusive du mutex, traiter `EPERM` comme une contention seulement après avoir confirmé que `scheduler.lock` existe; ne pas masquer une vraie erreur d’accès.
- Les tests du paquet doivent extraire et appeler ses propres helpers dans des processus sans profil, plutôt que de substituer ceux du dépôt.
- Un rendu HyperFrames installé doit continuer à sonder le scheduler pendant son exécution, vérifier les trois artefacts et tester l’annulation pendant que le moteur est actif.

## Validation

- `pnpm exec node --test tests/resource-scheduler-inheritance.test.mjs` : 4/4.
- ESLint ciblé sur `tools/resource-scheduler.mjs` et `tests/resource-scheduler-inheritance.test.mjs`; les trois scripts PowerShell modifiés se parsèrent sous Windows PowerShell 5.1.
- r36 : 7-Zip vérifie 47 619 fichiers; smoke complet du ZIP avec code 0, Install/Uninstall no-profile, GUI/SQLite, CLI 18/2/83, 32 points d’entrée, fixtures CapCut, rendu/annulation HyperFrames et Whisper/VAD. Les données persistent après désinstallation.

## Limites

Le smoke utilise un `LOCALAPPDATA` temporaire sous le compte `kevin`, pas un compte Windows distinct. Il ne valide pas les 18 parcours GUI, les approbations humaines, le flux CapCut complet, l’import des bases D1/IndexedDB ni les pics mémoire. `/tools` reste la surface active; la migration intégrale n’est pas terminée.
