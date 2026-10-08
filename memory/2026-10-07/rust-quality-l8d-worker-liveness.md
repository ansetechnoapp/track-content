# L8d — Preuve de vie du worker avant reprise

## Contexte

L’audit Rust prioritaire a repris dans `storage.rs`, où `recover_interrupted` décide si un run dont le statut reste `running_checks` peut être marqué `interrupted`. Ce code s’exécute au démarrage de l’application et pendant la reprise CLI.

## Problème confirmé

`process_is_running` lançait `tasklist /FO CSV /NH`, découpait sa sortie sur les virgules et convertissait le deuxième champ en PID. Une sortie informative de Windows, localisée ou d’un format inattendu, devenait `false` dès que le parse échouait. La récupération pouvait donc marquer un worker actif comme interrompu, autorisant une seconde exécution.

Sur la machine Windows, `tasklist` a produit pour un PID absent la phrase informative `INFO: No tasks are running which match the specified criteria.` sur stdout avec un code de sortie nul. La sortie est destinée à l’affichage humain, pas à un signal stable pour un automate.

## Modifications

- Le contrôle utilise `OpenProcess` avec le seul droit `SYNCHRONIZE`, puis `WaitForSingleObject(handle, 0)`. `WAIT_TIMEOUT` signifie que le processus est encore actif; `WAIT_OBJECT_0` signifie que son objet processus est signalé et donc terminé.
- `OpenProcess` ne donne `Ok(false)` que pour `ERROR_INVALID_PARAMETER` après le rejet explicite du PID 0. Les erreurs d’accès et autres erreurs d’ouverture gardent leur cause. `WAIT_FAILED`, les résultats inattendus et l’échec de `CloseHandle` restent également des erreurs.
- Un run en `running_checks` sans PID enregistré est aussi un état inconnu : la reprise retourne une erreur et ne marque plus le plan `interrupted`. Le claim courant écrit statut et PID dans la même transaction; une absence de PID n’est donc pas une preuve d’arrêt.
- Les déclarations Win32 sont confinées dans un petit module Windows. Chaque bloc `unsafe` a son commentaire de sûreté; aucun crate ou changement de protocole n’est ajouté.
- `recover_interrupted_with` permet d’injecter le probe dans les tests. Les runs sont ordonnés par identifiant; la récupération sonde tous les workers et décode les plans candidats avant la première écriture. Ainsi, une erreur concernant un PID tardif ne laisse pas les runs précédents partiellement marqués.
- Le test multi-run injecte un worker confirmé terminé suivi d’une erreur de sonde et vérifie que les deux lignes gardent statut `running_checks` et leur PID. Un second test vérifie qu’un run sans PID garde son état et ne déclenche pas le probe.

## Pratiques générales et choix du projet

**Pratique générale :** utiliser un signal machine vérifiable plutôt que classifier une sortie destinée aux personnes. Une valeur inconnue ou une erreur d’accès ne doit pas être transformée en absence, surtout avant une action qui permettrait de lancer un doublon.

**Décision Track Content :** une reprise n’est permise qu’après preuve que le worker est arrêté ou que son PID n’existe plus. Un run sans PID ou avec PID invalide reste non récupérable automatiquement, car son état de processus est inconnu. L’accès minimal `SYNCHRONIZE` suffit à observer l’objet processus. Tous les candidats sont contrôlés avant d’écrire leur statut terminal; le protocole persistant existant ne change pas.

Sources primaires Microsoft Learn vérifiées le 7 octobre 2026 :

- [`OpenProcess`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess) décrit l’ouverture du processus, le handle retourné et les erreurs système.
- [`WaitForSingleObject`](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject) définit `WAIT_OBJECT_0`, `WAIT_TIMEOUT`, `WAIT_FAILED` et l’usage du droit de synchronisation.
- [Droits d’accès aux processus](https://learn.microsoft.com/en-us/windows/win32/procthread/process-security-and-access-rights) définit `SYNCHRONIZE` comme le droit requis pour attendre la terminaison d’un processus.

## Validation

- Le premier gate L8d a donné **247 réussis, 0 échec, 1 ignoré**. Sa revue a ensuite révélé qu’un PID non enregistré pouvait encore être interprété comme un run arrêté; le correctif est inclus et revérifié dans la suite finale combinée L8d/L8e : `cargo test --offline --jobs 2 --bin track-content-desktop -- --test-threads=2` donne **252 réussis, 0 échec, 1 ignoré**. Les trois tests propres à Windows ont été compilés et exécutés sur Windows; les tests injectés couvrent sonde inconnue, PID manquant et absence de mutation partielle.
- `cargo clippy --offline --all-targets --jobs 2 --message-format=json`, sous le bail partagé du verrou `cargo-target:native-track-content-desktop` : code de sortie 0; 225 avertissements informatifs dans l’ensemble du crate et aucun avertissement avec span dans les fichiers Rust touchés.
- `rustfmt --edition 2024 --check` sur `storage.rs`, `storage/project_revisions.rs` et `dossiers.rs`, ainsi que `git diff --check` sur ces fichiers, passent. Git affiche un avertissement de normalisation LF/CRLF.
- Cargo est resté hors ligne; `Cargo.lock` n’a pas été modifié. `--locked` n’a pas été utilisé parce que `Cargo.toml` contient une modification locale préexistante.

## Limites et suite

Le test de processus réel observe le PID courant et un PID absent; les erreurs d’accès et d’attente sont exercées par des adaptateurs déterministes, pas par une ACL ou une panne de handle réelle. Aucun run utilisateur ni interface GUI n’a été modifié ou lancé. La suite L8e a aussi exercé le gate combiné; L8f doit examiner le nettoyage des copies temporaires SQLite avant les lots packaging et registre/CapCut.
