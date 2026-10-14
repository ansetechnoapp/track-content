# L15b — Workers Sites/Flow, navigateur CEF et transitions Studio

**Date : 14 octobre 2026**  
**Statut : lot clôturé après revue et validation; la suite de L15 est en pause à la demande de l’utilisateur.**

## Portée et constats

Le lot traite les accès Sites/Flow, le registre projet, l’acteur de favoris, les changements de projet du Studio et le cycle de session CEF qui restaient atteignables depuis les rendus et callbacks egui. Les opérations SQLite et fichiers pouvaient attendre le `busy_timeout`; des réponses tardives pouvaient remplacer l’état d’un autre projet; un processus CEF pouvait conserver son profil après une fermeture demandée; et certaines transitions perdaient un brouillon non encore rattaché à une révision.

## Changements validés

- **Sites et Flow :** les polls et lectures asynchrones capturent `project_id` et génération; les résultats périmés sont ignorés. Les erreurs de poll restent visibles jusqu’à une requête réussie du même projet. La réclamation d’un job attend que l’état précédent soit durablement classé. Le superviseur relit l’état SQLite quand une mutation affecte zéro ligne et distingue une transition concurrente, une ligne absente et un résultat incertain.
- **Favoris et registre projet :** un acteur unique possède le journal SQLite des favoris; commandes et accusés sont bornés. Une opération n’est acquittée qu’après une preuve durable ou idempotente. Les refreshs de registre sont coalescés, exécutés hors rendu, rattachés au projet et à la génération, et peuvent être relancés après erreur transitoire.
- **Studio :** un brouillon non rattaché est conservé lorsqu’une première révision est sélectionnée. Un changement de projet est refusé si le brouillon n’a pas de cible de persistance; le texte et l’identité courante restent alors intacts.
- **Cycle CEF :** le nouveau `flow_browser/session_worker.rs` possède le processus `Child`, le fichier de verrou du profil et le fichier de configuration. Préparation du profil, lecture/écriture du reçu de session, contrôle du processus antérieur, démarrage et supervision du processus sont effectués par ce worker. Le thread UI garde les appels egui, la géométrie et les opérations sur `HWND`; les réponses de démarrage portent la génération qui les a demandées.
- **Verrou et fermeture CEF :** `File::try_lock` distingue une contention (`TryLockError::WouldBlock`) d’une vraie erreur d’E/S. Avant le spawn, chaque annulation ou erreur libère le verrou avant de notifier l’UI. Après le spawn, même un démarrage qui échoue passe par le superviseur et garde le profil jusqu’à ce que `Child::try_wait` confirme la fin du processus. Une fermeture demandée ne vaut pas confirmation de sortie.
- **Canaux et écritures CEF :** le transport utilise une file d’événements de capacité 256; l’UI en consomme au plus 128 par frame, y compris pendant la fermeture. L’envoi de `Close` ne perd pas la commande si la file est pleine. Les reçus de session sont coalescés et limités à un flush toutes les 250 ms.
- **Snapshots du navigateur :** leur lecture, sauvegarde et suppression s’exécutent par jobs asynchrones; générations et séquences écartent les réponses périmées, avec reprises après échec. La restauration n’est demandée que lors d’une ouverture vierge prévue pour elle. Une URL saisie garde la priorité; un échec de lecture conserve le fichier et laisse la navigation demandée continuer.
- **Panneau Flow :** `workspace_panel` soustrait maintenant de sa largeur de contenu les marges et les deux côtés du trait du cadre. Cela empêche le panneau droit de dépasser sa largeur demandée de 2 points.

## Recommandations générales et décisions du projet

### Recommandations générales vérifiées

- Garder `App::update` court; l’UI doit sonder les canaux sans attendre et le worker réveille egui avec `Context::request_repaint` ([eframe 0.33.3 — `App`](https://docs.rs/eframe/0.33.3/eframe/trait.App.html), [egui 0.33.3 — `Context`](https://docs.rs/egui/0.33.3/egui/struct.Context.html), [Rust — `Receiver::try_recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.try_recv)).
- Le mainteneur egui recommande également `try_recv` pour qu’un thread d’interface ne reste pas bloqué à attendre un worker; cette recommandation s’applique directement aux polls Desktop ([README egui](https://github.com/emilk/egui)).
- Une file `sync_channel` borne la mémoire et `try_send` rend la saturation et la déconnexion explicites; un `send` bloquant ne doit pas être exécuté sur le thread de rendu ([Rust — `sync_channel`](https://doc.rust-lang.org/std/sync/mpsc/fn.sync_channel.html), [`SyncSender::try_send`](https://doc.rust-lang.org/std/sync/mpsc/struct.SyncSender.html#method.try_send)).
- Détruire `Child` ne termine ni n’attend son processus. Garder le handle du processus dans un superviseur et vérifier la sortie avec `try_wait` avant de libérer une ressource qu’il peut encore utiliser ([Rust — `Child`](https://doc.rust-lang.org/std/process/struct.Child.html)).
- Classifier un verrou avec l’erreur structurée (`WouldBlock` ou erreur système) plutôt qu’avec son texte; `File::try_lock` est stable depuis Rust 1.89 et le MSRV local est 1.90 ([Rust — `File::try_lock`](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock), [`TryLockError`](https://doc.rust-lang.org/std/fs/enum.TryLockError.html)).
- Préserver les causes d’E/S et séparer absence attendue, contention, corruption et erreur d’accès; un échec ne doit pas être transformé en état vide susceptible d’écraser une donnée valide ([Rust Book — erreurs récupérables](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html), [Rust API Guidelines — erreurs utiles](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err), [Rust — `ErrorKind`](https://doc.rust-lang.org/std/io/enum.ErrorKind.html)).

### Décisions propres à Track Content

- Le worker est le propriétaire unique du processus CEF et du verrou de profil; egui garde l’ownership de la fenêtre et de sa géométrie. Le verrou n’est relâché qu’après confirmation de sortie du processus, y compris après un échec survenu après le spawn.
- Les résultats asynchrones transportent projet, génération ou séquence selon l’opération. Les lectures répétables se coalescent; une mutation n’est ni abandonnée silencieusement ni acquittée sans preuve durable.
- Les files et le travail exécuté par frame sont bornés. Pour les actions de fermeture, une file pleine déclenche un envoi différé hors du thread UI.
- La restauration du snapshot est une intention explicite liée à une ouverture vierge; la navigation fournie par l’utilisateur ne doit pas être remplacée par une restauration implicite.
- Le rapport CEF consulté pour les détails de cycle de vie est la documentation 152.0, tandis que le runtime livré est 154.0.34. Les invariants d’ownership reposent ici sur Rust et le code local; les détails d’API CEF doivent encore être rapprochés de la version livrée pendant l’audit L15d.

## Revue et validation

- Revue indépendante de `l15b_code_review` et audit UI/runtime : aucun défaut CEF bloquant restant. L’audit a relevé le vidage non borné à la fermeture et le maintien bref du verrou sur certaines erreurs pré-spawn; les deux ont été corrigés. Il a aussi relié les 3 échecs de géométrie au trait omis dans `workspace_panel`; le calcul a été corrigé sans relâcher les assertions.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` via `tools/local-process.mjs` et le scheduler partagé : réussi.
- Suite native complète via le scheduler partagé : **368 réussis, 0 échec, 1 ignoré** en exécution séquentielle; même résultat en exécution parallèle standard.
- `rustfmt --edition 2024 --config skip_children=true --check` sur les six fichiers Rust concernés : réussi. `git diff --check` ciblé : réussi; seuls les avertissements habituels de conversion LF→CRLF restent affichés.
- Cargo signale la cible `src/main.rs` présente dans deux binaires, trois variables inutilisées dans `terminal.rs`, ainsi que des méthodes/champs Flow non utilisés dans le binaire principal. Aucun Clippy n’a été lancé; ces avertissements restent à trier dans leur lot propriétaire.
- Aucune fenêtre CEF réelle, authentification Google, fermeture interactive ni runtime Release n’a été qualifié manuellement. La validation confirme la compilation et les contrats testés, pas le comportement d’un compte ou d’une fenêtre de production.

## Suite du plan — en pause

1. **L15c :** déplacer les opérations de reçus, persistance, imports/exports et validations fichier de Comparaison, Capture/conversion, CapCut, Media et Voix hors des callbacks egui; garder les reprises liées au projet/run/révision et borner les lectures avant allocation.
2. **L15d :** terminer l’audit des frontières OS/UI restantes, dont Credential Manager, commandes fichiers/processus, fermeture réelle CEF et correspondance documentation/runtime; vérifier les erreurs et délais sur Windows, puis refaire l’inventaire des callsites UI.
3. **L16 :** commencer l’audit FFI seulement après la clôture de L15.

À la demande de l’utilisateur, aucune tâche de L15c ni L15d n’est commencée dans ce cycle; la réforme reste documentée comme inachevée et en pause après L15b.
