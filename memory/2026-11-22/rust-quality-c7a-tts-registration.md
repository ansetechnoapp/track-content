# Reprise de l’inscription des résultats TTS — 22 novembre 2026

## Défaut observé

`enqueue_voice_result_io` marquait un run comme déjà vu dès son envoi au worker. Un refus de démarrage, une file fermée, un délai dépassé, une déconnexion ou une erreur de stockage empêchait donc tout nouvel essai via le callback terminal. L’historique des scripts ne redéclenche pas cette inscription. Le run et son reçu pouvaient rester absents de SQLite même si la synthèse avait déjà produit le résultat.

## Correction

- `seen_runs` signifie désormais uniquement que le worker a terminé le traitement de persistance. Les runs envoyés et ceux qui attendent une action explicite ont des ensembles distincts (`in_flight_runs`, `retryable_runs`).
- Les échecs de lancement/envoi et les erreurs de worker, de délai ou de persistance conservent le run terminal et ses métadonnées dans l’état TTS.
- Le bouton « Réessayer l’inscription du résultat » reste accessible quel que soit le statut de génération quand l’inscription échoue. Il réenvoie le run conservé au worker d’inscription; il ne rappelle ni le générateur TTS ni le runner de scripts. Les runs retryables ne sont pas réexpédiés automatiquement par les callbacks dupliqués.
- Le succès durable retire l’état en vol et retryable et marque le run vu. L’identité opération `voice-agent-{run_id}` et les identités d’artefacts restent stables; les garanties d’idempotence et de conflit sur reçu modifié sont celles consignées dans le plan C7.

## Validation

- `cargo test --locked --offline --jobs 2 --bin track-content-desktop voice_result_io::tests -- --test-threads=1` sous le scheduler partagé : **3 réussis, 0 échec**, 1 366 filtrés. Ils vérifient les résultats d’admission injectés, la reprise, l’état en vol, la déduplication et le passage à « vu » seulement après succès durable. Le chemin d’erreur commun testé est aussi utilisé par les réponses produites lors d’une déconnexion ou d’un délai dépassé.
- `cargo test --locked --offline --jobs 2 --bin track-content-desktop storage::tests::saves_multiple_outputs_atomically_with_their_operation -- --test-threads=1` sous le même bail : **1 réussi, 0 échec**, 1 368 filtrés. Le test répète l’écriture du même résultat multi-artefacts et confirme une opération et deux artefacts uniques; il vérifie aussi le rollback en cas de collision de contenu.
- `rustfmt --edition 2024 --config skip_children=true --check` passe sur `voice_result_io.rs` et `tts_generation.rs`; `git diff --check` ciblé passe.
- Les tests isolent la machine d’état; ils n’injectent pas un vrai refus OS de `thread::Builder::spawn`, une vraie déconnexion de canal ni l’écoulement réel des délais de 60/120 secondes. Ces branches acheminent leurs requêtes au même helper testé; une simulation intégrée reste une amélioration possible.

## Suite

C7.a est implémenté et validé; le lot suivant est C7.b. Le correctif de sync externe Composition est utile et déjà testé, mais C7.c reste ordonné après C7.a et C7.b; il ne fait pas avancer le lot de plan.
