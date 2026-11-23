# L15c/C7 — Audit et plan de réforme des workers Studio/Voix

**Date :** 11 novembre 2026  
**Portée :** gestion des erreurs de lancement, reprise, volumes de données et travail par frame des workers Rust Studio/Voix.

## Contexte et constat

L’audit statique des chemins Voice/TTS, Paroles, Composition, Visuels du script et Creative System ne trouve pas d’appel direct `thread::spawn` ni de `Builder::spawn(...).ok()` dans les zones examinées. Plusieurs chemins utilisent déjà des workers nommés, affichent le refus de démarrage, comparent projet/génération/révision et/ou annulent leurs travaux. Le risque C7 vient surtout des reprises perdues, des volumes non plafonnés et de la quantité de réponses appliquées dans une frame.

Constat prioritaire (corrigé dans C7.a le 22 novembre) : l’inscription marque désormais `seen_runs` après succès durable uniquement. Les erreurs de dispatch, timeout, déconnexion et persistance conservent le run pour une reprise explicite dans l’interface. Le bouton relance l’inscription locale, jamais la synthèse. Preuves et limites : [rapport C7.a](2026-11-22/rust-quality-c7a-tts-registration.md). L’idempotence du même run/reçu reste fondée sur `voice-agent-{run_id}`, les IDs d’artefacts dérivés des requêtes, les gardes SQLite projet/outils/hash et la transaction d’écriture groupée; un reçu modifié en collision est rejeté.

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

1. **C7.a — Inscription durable TTS reprenable (validé le 22 novembre).** Les refus de spawn/envoi et les échecs avant inscription SQLite gardent le run à portée d’une reprise explicite. L’idempotence de l’opération/artéfacts est vérifiée et l’erreur métier reste visible. Trois tests d’état et un test SQLite multi-artefacts passent; refus OS, coupure réelle et délais 60/120 s restent des limites de simulation. Voir [rapport C7.a](2026-11-22/rust-quality-c7a-tts-registration.md).
2. **C7.b — Chargements et scans Composition/Visuels (en cours).** (a) JSON atomique borné à 64 Mio avant désérialisation et écriture : validé par deux tests; (b) fusion d’assets `list_compositions` ramenée de O(n²) à O(n), test de lecture/révision passé; (c) worker Visuels annulable par projet/génération, compilé mais sans test dédié; (d) les API complètes Composition/reçus/opérations consomment maintenant des pages keyset dans un snapshot de lecture et préservent l’ordre/l’union des assets; les tests ciblés des pages avaient passé 16/16 avant ces adapters, mais le test de 52 compositions et le nouvel ordre des reçus doivent être exécutés; (e) quota par frame, scan médias incrémental, UI/CLI incrémentaux, usage direct de la page prioritaire de reprise et clone galerie restent à faire. L’index schéma 16 est ajouté. Le build natif Navigation/Tools est encore en raccordement; une nouvelle vérification est en cours. Voir [rapport C7.b](2026-11-22/rust-quality-c7b-payload-guards.md).
3. **C7.c — Durée de vie des workers Studio.** Plafonner/annuler les previews, remplacer le spawn panic-prone et exposer l’erreur de synchronisation; permettre la reprise du loader créatif dans le même contexte. Garder les chemins déjà correctement annulables.
4. **C7.d — Charge Voice et Paroles.** Coalescer les chargements, limiter les tâches actives et le polling par frame, paginer les historiques sans supprimer d’anciennes opérations. Le contrat de persistance des brouillons n’est pas établi : ne pas changer sa portée session/redémarrage sans décision produit étayée.
5. **Validation de chaque sous-lot.** Ajouter des tests déterministes de refus/coupure, bornes, reprise et fraîcheur; ensuite exécuter filtres ciblés, suite Desktop complète, `cargo check`, rustfmt ciblé et `git diff --check` sous le scheduler Cargo partagé. Aucun sous-lot ultérieur ne commence avant validation du précédent.

## Validation et limites

Ce document consigne un audit et un plan, pas la validation complète de C7. Les audits initiaux étaient en lecture seule; C7.a est validé par trois tests unitaires déterministes et un test d’idempotence multi-artefacts. La déconnexion et le délai réel ne sont pas provoqués par un worker OS; voir le rapport C7.a. Les durées de workers restantes sont des risques inférés lorsqu’elles dépendent de changement rapide de contexte.

## Sources

- Rust standard library : [`thread::Builder::spawn`](https://doc.rust-lang.org/std/thread/struct.Builder.html#method.spawn), [`sync_channel`](https://doc.rust-lang.org/std/sync/mpsc/fn.sync_channel.html), [`SyncSender::try_send`](https://doc.rust-lang.org/std/sync/mpsc/struct.SyncSender.html#method.try_send), [`Receiver::try_recv`](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.try_recv), [`Read::take`](https://doc.rust-lang.org/std/io/trait.Read.html#method.take).
- egui : [README — asynchronous tasks](https://docs.rs/crate/egui/latest/source/README.md#L641-L647).
- AWS Builders’ Library : [Timeouts, retries, and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/); utilisé seulement pour distinguer les retries de systèmes distribués d’une reprise locale explicite.
