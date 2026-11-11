# L15c/C7 — Audit et plan de réforme des workers Studio/Voix

**Date :** 11 novembre 2026  
**Portée :** gestion des erreurs de lancement, reprise, volumes de données et travail par frame des workers Rust Studio/Voix.

## Contexte et constat

L’audit statique des chemins Voice/TTS, Paroles, Composition, Visuels du script et Creative System ne trouve pas d’appel direct `thread::spawn` ni de `Builder::spawn(...).ok()` dans les zones examinées. Plusieurs chemins utilisent déjà des workers nommés, affichent le refus de démarrage, comparent projet/génération/révision et/ou annulent leurs travaux. Le risque C7 vient surtout des reprises perdues, des volumes non plafonnés et de la quantité de réponses appliquées dans une frame.

Constat prioritaire : `visual_variation_ui.rs::enqueue_voice_result_io` insère `(project_id, run_id)` dans `seen_runs` avant de démarrer le worker et d’envoyer le résultat. Un refus de lancement ou un canal fermé affiche une erreur, mais le run reste dédupliqué; le callback terminal de `scripts.status` est le seul chemin courant qui transmet ce run au registre TTS, tandis que `scripts.history` ne redéclenche pas le traitement TTS. L’opération et ses artefacts SQLite ne sont enregistrés qu’ensuite dans `process_voice_tts_run`. L’idempotence du même run/reçu a été vérifiée : l’opération utilise `voice-agent-{run_id}` et les artefacts des IDs dérivés des requêtes; SQLite effectue les mises à jour sous garde de projet/outils/hash, et les écritures groupées opèrent dans une transaction. Une collision avec un reçu modifié est rejetée. La correction garde donc le résultat disponible pour une reprise explicite, sans masquer les erreurs de validation ou de stockage.

Autres constats, documentés par l’audit des fichiers :

- TTS/Variations visuelles vident des canaux non bornés dans une seule frame; les maps de runs/tâches n’ont pas de plafond explicite.
- `speech_ui.rs` et `voice_tts.rs` créent des threads par action et parcourent toutes les tâches au polling; l’historique Voice charge les opérations du projet sans `LIMIT` avant filtrage.
- Composition et Visuels du script chargent des collections SQLite sans pagination/limite et peuvent les appliquer en une frame. Le scan de chemins Composition accepte jusqu’à 10 000 éléments, sans quota d’application par frame.
- Les jobs d’aperçu Composition et de statut/preview Visuels du script n’ont pas d’annulation complète lors du changement de contexte. `composition_editor.rs` contient aussi un `thread::spawn` et une erreur de sync masquée par `.is_ok()`.
- Le loader de Creative System expose les erreurs, mais un refus ou une déconnexion empêche une nouvelle tentative sur le même contexte. Les chemins de rendu/import et d’import candidat ont déjà des gardes d’annulation/génération et ne sont pas à réécrire sans preuve d’écart.
- Les limites de 128 Mio pour les fichiers audio TTS et de 8 Gio pour l’import candidat existent déjà; elles ne bornent pas nécessairement les logs, les collections SQLite ni le coût de décodage.

## Recommandations générales

- `thread::Builder::spawn` permet de retourner l’erreur de création à l’appelant; propager cette erreur et conserver l’état reprenable est préférable à une panique ou à un échec silencieux. Source : [documentation Rust `thread::Builder::spawn`](https://doc.rust-lang.org/std/thread/struct.Builder.html#method.spawn).
- `sync_channel`/`SyncSender::try_send` permettent de borner une file sans bloquer le thread UI; `Receiver::try_recv` permet un polling non bloquant. Les capacités et la politique de coalescence sont des décisions propres au flux. Sources : [Rust `sync_channel`](https://doc.rust-lang.org/std/sync/mpsc/fn.sync_channel.html), [`try_send`](https://doc.rust-lang.org/std/sync/mpsc/struct.SyncSender.html#method.try_send), [`try_recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.try_recv).
- `Read::take` permet de limiter les octets effectivement consommés; `metadata().len()` seul ne garantit pas une lecture plafonnée si le fichier change entre contrôle et lecture. Source : [Rust `Read::take`](https://doc.rust-lang.org/std/io/trait.Read.html#method.take).
- Dans une boucle d’interface, les messages doivent être traités par quotas ou budgets mesurés puis repris à une frame ultérieure; les réponses doivent porter un ID/génération de contexte et être annulables quand le travail le permet. Source UI : [egui asynchronous tasks](https://docs.rs/crate/egui/latest/source/README.md#L641-L647). La limite exacte reste à mesurer pour Track Content.
- Les recommandations de retry exponentiel et jitter de l’[AWS Builders’ Library](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) visent principalement les systèmes distribués et les erreurs transitoires. Le projet ne les transpose pas aux jobs locaux déterministes : reprise explicite, bornée et idempotente seulement.

## Décisions et plan ordonné

1. **C7.a — Inscription durable TTS reprenable.** Traiter d’abord les refus de spawn/envoi et la déconnexion avant inscription SQLite. Le run terminal est gardé à portée d’une action utilisateur; pas de boucle automatique. Avant réinscription, prouver l’idempotence des IDs opération/artéfact et conserver les erreurs métier visibles.
2. **C7.b — Chargements et scans Composition/Visuels.** Borne SQL en nombre et en octets, pagination/continuation, quota par frame et annulation de l’ancien contexte. Valider données maximales et réponse périmée avant d’étendre les capacités à d’autres modules.
3. **C7.c — Durée de vie des workers Studio.** Plafonner/annuler les previews, remplacer le spawn panic-prone et exposer l’erreur de synchronisation; permettre la reprise du loader créatif dans le même contexte. Garder les chemins déjà correctement annulables.
4. **C7.d — Charge Voice et Paroles.** Coalescer les chargements, limiter les tâches actives et le polling par frame, paginer les historiques sans supprimer d’anciennes opérations. Le contrat de persistance des brouillons n’est pas établi : ne pas changer sa portée session/redémarrage sans décision produit étayée.
5. **Validation de chaque sous-lot.** Ajouter des tests déterministes de refus/coupure, bornes, reprise et fraîcheur; ensuite exécuter filtres ciblés, suite Desktop complète, `cargo check`, rustfmt ciblé et `git diff --check` sous le scheduler Cargo partagé. Aucun sous-lot ultérieur ne commence avant validation du précédent.

## Validation et limites

Ce document consigne un audit et un plan, pas une validation de code C7. Les audits des agents sont en lecture seule; ils n’ont exécuté ni tests ni Cargo. Les durées de workers sont des risques inférés lorsqu’elles dépendent de changement rapide de contexte. Le point d’injection de test existant manque : le test C7.a doit isoler l’admission/reprise de façon déterministe sans dépendre d’un refus OS non contrôlable.

## Sources

- Rust standard library : [`thread::Builder::spawn`](https://doc.rust-lang.org/std/thread/struct.Builder.html#method.spawn), [`sync_channel`](https://doc.rust-lang.org/std/sync/mpsc/fn.sync_channel.html), [`SyncSender::try_send`](https://doc.rust-lang.org/std/sync/mpsc/struct.SyncSender.html#method.try_send), [`Receiver::try_recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.try_recv), [`Read::take`](https://doc.rust-lang.org/std/io/trait.Read.html#method.take).
- egui : [README — asynchronous tasks](https://docs.rs/crate/egui/latest/source/README.md#L641-L647).
- AWS Builders’ Library : [Timeouts, retries, and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/); utilisé seulement pour distinguer les retries de systèmes distribués d’une reprise locale explicite.
