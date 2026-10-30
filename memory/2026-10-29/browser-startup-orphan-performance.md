# Démarrage CEF : orphelin et coût de vérification du runtime

## Contexte et symptôme

Le 29 octobre 2026, le navigateur principal reste sur « Ouverture de la page d’accueil… » avec « Le précédent composant navigateur ferme encore son profil ». La session Desktop `989eaea6-b8bb-4904-ad98-df7cb7bd96fd`, PID 43200, expose `state=stopped`, génération 1 et aucun nouveau helper principal. Outils web et HyperFrames sont connectés.

## Causes confirmées et incertitude

`session.json` (schema 4) identifie toujours le helper PID 47364, création FILETIME `134377253557677942`, ancien bundle `726c77b6…`. Le processus est vivant, mais son parent PID 27608 a disparu. Le journal de cette tentative rapporte `Browser IPC: An existing connection was forcibly closed by the remote host. (os error 10054)`. Le garde de démarrage refusait tout helper précédent vivant, sans récupération d’orphelin. La raison interne exacte pour laquelle l’ancien CEF n’a pas terminé après cette rupture reste inconnue; la seule présence de `ParentWatch` ne prouve pas sa terminaison.

Une mesure séparée reproduit le code de `hash_file` (buffer de 128 Kio, bibliothèque `sha2` liée au build dev) sur les mêmes 316 303 360 octets de `libcef.dll`. Avant optimisation : 47 133 et 46 785 ms. Après `[profile.dev.package.sha2] opt-level=3` : 3 599 et 3 576 ms. Les quatre empreintes sont identiques : `66397adf92e7a9265e50d89e14d16fdf00f34b96bec35aca8099e16658e80534`. Ces mesures de vérification ne sont pas une comparaison du démarrage complet; les autres travaux et le cache disque ne sont pas contrôlés strictement. Le code du benchmark et les sorties sont conservés sous `work/browser-startup-20261029/`.

## Résolution

- Frontière `flow_browser/profile_recovery.rs` : fermeture gracieuse puis récupération bornée du seul processus identifié, uniquement après preuve d’absence du parent; verrou conservé pendant la récupération et annulation vérifiée.
- `windows.rs` : identité parent schema 5 par PID et création, parent historique retrouvé par ToolHelp et comparé à la naissance du helper; accès refusé bloquant. Lecture compatible avec les schemas 3–5.
- `session_worker.rs` : attente de verrou bornée à 30 s, annulable, et logs de récupération.
- `browser-runtime/src/orphan_watchdog.rs` : thread indépendant du message loop, handle du parent, perte IPC, demande de fermeture et secours après 15 s limité au processus courant. La surveillance couvre initialisation, boucle UI et `shutdown()`.
- `flow_browser/browser_job.rs` : chaque helper est créé suspendu, affecté à un Job Object, repris, puis reçoit un handle de job non héritable. Desktop et le helper racine maintiennent ce groupe vivant; le dernier handle ferme les descendants. Cette disposition conserve la grâce CEF après fermeture normale de Desktop au lieu de tuer immédiatement le helper.
- `Cargo.toml` : optimisation ciblée de `sha2` dans les builds de développement, sans supprimer la vérification d’intégrité. `embed.rs` journalise les durées et le résultat de chaque empreinte.
- Harnais `browser-embedding-smoke.mjs --parent-loss-only` : perte du Desktop créé par le test, relance immédiate du même profil synthétique, contrôle des descendants, restauration et pixels écran. Le probe conserve aussi le CPU cumulé des processus vérifiés.

Le contrat opérationnel propriétaire est [le guide live](../../native/track-content-desktop/docs/agent-first/live-control.md). Aucun boost global de priorité Windows ni changement de plan d’alimentation n’a été appliqué.

## Validation

- Tests Desktop ciblés finaux : **70 réussis, 0 échec, 1 ignoré** (`desktop-tests-final-v2.log`). Le test ignoré concerne l’import média synthétique opt-in, hors démarrage.
- Watchdog CEF Release : **4 réussis, 0 échec** (`watchdog-tests.log`).
- Une première passe Desktop avait donné 66 réussis / 0 échec / 1 ignoré avant la contre-analyse finale. Une compilation intermédiaire a détecté un `;` manquant dans un `let … else`; corrigé avant publication, puis formatage ciblé vérifié.
- Le scénario réel `parent-loss-v1` a confirmé la sortie des anciens descendants, avec `cleanup.killed_pids=[]`, mais a échoué à relancer le navigateur principal : `QueryFullProcessImageNameW` a renvoyé accès refusé alors que le processus était en terminaison. Le worker refuse désormais de confondre accès refusé et sortie, puis attend au plus 2 s le signal de sortie sur le handle exact; seule cette preuve permet de continuer. Sans signal, l’erreur originale reste bloquante. Le rapport conserve le dernier runtime lors des prochaines attentes.
- `parent-loss-v2` et `v3` restaurent effectivement la page (captures écran natives revues, environ 17 s après relance), mais la fermeture du fixture vide échoue sur le contrôle Tools; `v3` exige son nettoyage forcé. Le chargement HTML seul ne prouve pas la préparation du workspace propriétaire et de la sauvegarde D1; ces rapports ne qualifient pas une fermeture normale. L’analyse statique ne prouve pas l’ACK exact, absent du rapport.
- `parent-loss-v4` relève aussi deux anciens enfants CEF encore vivants après la sortie de leur racine, au-delà du délai d’observation de 25 s. Le Job Object a été ajouté pour borner cet arbre, et pas uniquement le root. Les rapports intermédiaires restent conservés.
- Le harnais CEF est désormais explicitement « navigateur seul » dans son profil synthétique neuf; l’autodémarrage Tools est suspendu uniquement par deux variables de diagnostic et la feature `gui-diagnostics`. Il vérifie l’absence de documents Tools montés et ne fabrique aucun ACK. La validation de sauvegarde Tools exige séparément la vraie session authentifiée. Les builds ordinaires et l’ouverture normale du bundle diagnostique gardent l’autodémarrage complet.
- Tests Desktop après ajout du Job Object : **72 réussis, 0 échec, 1 ignoré** (`desktop-job-tests-v2.log`).
- `parent-loss-v5` : **18 contrôles réussis**, sans nettoyage forcé ; navigateur prêt en 16,8 s sur le premier lancement, descendants disparus en 5,4 s après perte du parent et relance du profil synthétique en 12,7 s. Ces durées concernent uniquement cet essai, pas une garantie générale.
- `ui-current` : **62 contrôles réussis** en vue complète et en panneau intégré, dont les pixels CEF et les cycles d'ouverture/fermeture du menu. Le scénario historique qui clique un ancien sélecteur fixe a été retiré car ce point correspond désormais à un autre contrôle ; l'essai `ui-final` en échec est conservé.
- Bundle diagnostique `3b0ee2d8…` activé dans le raccourci Windows. Sur le vrai profil, la première tentative a rencontré un accès refusé transitoire lors de l'identification de l'ancien helper ; après nouvelle tentative, le navigateur a été observé `running`, visible, sans erreur. Windows a confirmé la disparition du PID historique, mais le journal ne permet pas de distinguer sa sortie spontanée d'une terminaison effectivement demandée. Le rapport `user-live-v2` conserve l'échec initial et ne représente pas l'état après cette nouvelle tentative.
- Les diagnostics indiquaient cinq pages en attente au départ ; ensuite deux pages figuraient dans l'état et le fichier de restauration. Le clic « Réessayer » effectué pendant l'intervention pouvait remplacer le plan en mémoire par une page d'accueil, puis permettre l'écriture d'un snapshot réduit. Aucune sauvegarde fiable des cinq adresses n'a été retrouvée ; les fichiers Chromium Sessions ne sont pas une restauration validée par l'application. La cause exacte du snapshot final à deux pages n'est pas prouvée. Le correctif conserve désormais le plan et l'index au clic Retry, avec un test de cinq pages sur trois sessions ; une navigation saisie reste distincte.
- La récupération d'identité réessaie les erreurs d'accès refusé de façon bornée et annulable ; une sortie doit être prouvée. L'attente après demande de terminaison est de 30 s et les logs distinguent sortie déjà constatée et demande de terminaison.
- Tests finaux : **79 réussis, 0 échec, 1 ignoré** (`desktop-final-tests-v2.log`) et nouvel essai réel isolé `parent-loss-final` : **18/18 réussis**. Une erreur de compilation du test d'annulation lors de la première passe a été corrigée avant cette validation.
- Bundle diagnostique final `21dd9a1f…` construit et activé dans le raccourci Windows. Le navigateur du profil utilisateur a fonctionné après Retry avec le bundle précédent ; le nouveau bundle a été testé sur profil isolé, mais pas redémarré sur le profil utilisateur, la fenêtre ayant été fermée entre-temps.

## Limites

La terminaison forcée reste un secours après délai pour un composant dont le propriétaire est prouvé absent; elle ne garantit pas la conservation de changements Chromium encore uniquement en mémoire. Les fichiers de profil, cookies et onglets ne sont ni supprimés ni réinitialisés. Aucune promesse d’élimination de toutes les futures pannes réseau ou Chromium.
