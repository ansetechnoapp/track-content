# L15c/C6 — Reprise Capture, commandes système et cache FFmpeg

**Date :** 11 novembre 2026  
**Portée :** récupération du résultat de conversion Capture, lancement Explorer depuis Capture/Flow/partage de contexte et résolution du chemin FFmpeg.

## Constat et changements

- Le lecteur d’un résultat CapCut marquait le run chargé avant le démarrage de son worker. Un refus de `Builder::spawn` ou une déconnexion du canal laissait le marqueur en place; comme le bouton de reprise n’était affiché que lorsqu’un résultat existait, l’utilisateur ne pouvait relancer la lecture dans ces deux cas.
- Le résultat d’échec est maintenant attaché au même contexte de projet, run, script, draft et génération. Le bouton relance manuellement la lecture lorsque le reçu manque, ou sa réinscription quand le reçu est déjà chargé. Une réponse de contexte périmé ne permet pas de relancer l’opération; aucune boucle de tentatives automatiques n’est créée.
- Les appels Explorer directs des callbacks Capture, Flow et partage de contexte sont remplacés par des workers nommés. L’UI conserve un état d’attente, détecte les erreurs de création/lancement et les canaux fermés, puis expose l’erreur. Les messages Flow comparent la génération, le projet, l’opération et le chemin; les retours de partage vérifient la génération et le bundle toujours affiché.
- La résolution FFmpeg, dont le scan des parents était appelé depuis le rendu de la timeline Composition, est cachée dans `OnceLock<Result<PathBuf, String>>` et préchauffée à la construction de l’application. Le résultat d’échec est également gardé afin de ne pas refaire les accès disque à chaque frame. Une réparation du runtime à chaud demande un redémarrage.

## Choix retenus et raisons

### Recommandations générales

- Le guide officiel [`std::sync::OnceLock`](https://doc.rust-lang.org/std/sync/struct.OnceLock.html#method.get_or_init) documente l’initialisation unique thread-safe; `OnceLock` est stable depuis Rust 1.70, sous le MSRV 1.90 du crate. Le cache inclut `Result` parce que l’absence du runtime est une erreur stable pour le reste de la session.
- La doc officielle de [`thread::Builder::spawn`](https://doc.rust-lang.org/std/thread/struct.Builder.html#method.spawn) recommande cette API lorsque l’appelant doit récupérer un échec de lancement, contrairement à `thread::spawn` qui panique.
- [`Receiver::try_recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.try_recv) distingue réponse, file vide et déconnexion sans bloquer le thread UI. La doc egui de [`Context::request_repaint`](https://docs.rs/egui/latest/egui/struct.Context.html#method.request_repaint) confirme le réveil eframe depuis un worker. Le README egui recommande de garder le thread GUI non bloquant et d’échanger les réponses par canaux.
- Nick Cameron, ancien contributeur à la conception de Rust, décrit le traitement des erreurs comme une décision d’architecture qui doit prendre en compte la reprise et les tests; Andrew Gallant (*BurntSushi*) détaille l’usage de `Result` et la propagation explicite des erreurs. Ces recommandations justifient de garder refus, erreur de processus et déconnexion visibles aux propriétaires d’UI.
- La discussion de l’auteur d’egui sur le travail asynchrone recommande aussi thread secondaire et canaux pour maintenir l’UI réactive : [egui discussion 3562](https://github.com/emilk/egui/discussions/3562#discussioncomment-9313307).

### Décisions propres au projet

- Le résultat de run que Capture peut relire est le snapshot `scripts.run` déjà reçu. Le worker ne consulte pas l’historique pour récupérer un run dont la réponse initiale n’est jamais parvenue au client.
- Chaque résultat UI est filtré par contexte, parce qu’un thread détaché ne garantit pas l’annulation du processus commencé. Les générations empêchent une erreur tardive d’un ancien partage ou import de remplacer l’état courant.
- Le préchauffage FFmpeg se fait dans `TrackContentApp::new`, avant qu’une frame de Composition puisse appeler le résolveur; le cache process-wide convient au runtime fixe pendant une session. Une future installation avec mise à jour à chaud nécessiterait une invalidation ou un cache à durée de vie plus courte.

## Validation

- Suite Desktop complète finale : **960 réussis, 0 échec, 4 ignorés**. Les filtres C6 passent : conversion Capture **8/8** (dont deux tests CapCut préexistants), worker Explorer Capture **4/4**, Flow **3/3**, partage **4/4** et FFmpeg **3/3**. Un run complet intermédiaire avait échoué sur `sites::flow_browser::controller::page_stream::tests::malformed_cdp_chunk_fails_the_reader_and_still_releases_its_remote_object`, dans le contrôleur CDP non modifié; relancé seul (**1/1**), puis la suite complète finale passe.
- `cargo check --locked --offline --jobs 2` passe après le préchauffage FFmpeg. L’unique avertissement de la compilation finale est le `unused_mut` préexistant dans `app/script_ui.rs`.
- `git diff --check` passe. `rustfmt --check` passe sur les fichiers C6 hors `app_state.rs`; ce dernier contient aussi des changements TTS indépendants et le contrôle complet remonte leur expression `audio_tts_all_variants_listened` non formatée. Cette zone n’a pas été modifiée pour préserver le travail hors C6.
- Pas d’essai interactif en fenêtre : l’ouverture réelle d’Explorer est testée via launcher injecté pour les erreurs, le refus de thread, la déconnexion et le travail lent; aucun vrai dossier n’a été ouvert dans ce lot.

## Sources

- Rust standard library : [`OnceLock`](https://doc.rust-lang.org/std/sync/struct.OnceLock.html), [`thread::Builder`](https://doc.rust-lang.org/std/thread/struct.Builder.html), [`Receiver::try_recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.try_recv).
- egui/eframe : [`Context::request_repaint`](https://docs.rs/egui/latest/egui/struct.Context.html#method.request_repaint), [README — asynchronous tasks](https://docs.rs/crate/egui/latest/source/README.md#L641-L647), [discussion 3562](https://github.com/emilk/egui/discussions/3562#discussioncomment-9313307).
- Nick Cameron : [Error handling strategy](https://nrc.github.io/error-docs/error-design/error-handling.html); Andrew Gallant : [Error Handling in Rust](https://burntsushi.net/rust-error-handling/).
