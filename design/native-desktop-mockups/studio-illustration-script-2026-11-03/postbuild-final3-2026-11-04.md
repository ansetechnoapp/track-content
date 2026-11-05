# Revue post-build — Visuels du script — 4 novembre 2026

Le bundle diagnostique [0fa41c5e…](../../../native/track-content-desktop/target/agent-updates/0fa41c5eb09a75cc0b7cc200d148f9d7c56dfb3052b1691de77718edc363d5bc/bundle.json) a été produit par `Build-AgentUpdate.mjs --diagnostics`. SHA-256 de l’exécutable : `6b3027c5e3f42a3fc471613447930d655572b5f30f8dc27f9a8a2d6edf9e3e27`. La compilation passe avec trois avertissements dans `composition_editor.rs`, `flow_browser/embed.rs` et `storage.rs`.

Les captures proviennent de `test-gui-snapshots.mjs`, configuré en diagnostic framebuffer en lecture seule. La fixture contient un brouillon et une composition synthétiques; elle ne contient ni texte, média ou composition de l’utilisateur. `fixtureRevisionUnchanged` et `agentPlansOrHumanDecisionsCreated: false` sont consignés dans les manifestes. La revue visuelle est terminée (`visualInspectionComplete: true`); parité d’action et paquet release non vérifiés.

| État | Capture | Ce qu’elle montre |
|---|---|---|
| Script, 1280 × 820 | [PNG](postbuild-final3-2026-11-04-script-wide/editing-studio-script-visuals.png) · [manifeste](postbuild-final3-2026-11-04-script-wide/snapshots.json) | Onglets locaux Script, Recherche et Timeline dédiée; brouillon, mots repérés et passage sélectionné. |
| Timeline dédiée, 1280 × 820 | [PNG](postbuild-final3-2026-11-04-timeline-wide/editing-studio-script-visuals-compact.png) · [manifeste](postbuild-final3-2026-11-04-timeline-wide/snapshots.json) | Timeline séparée et panneau de synchronisation/transfert visibles ensemble. La surface diagnostique « compact » sélectionne l’onglet Timeline dédiée; le viewport reste large. |
| Timeline dédiée, 980 × 780 | [PNG](postbuild-final3-2026-11-04-timeline-compact/editing-studio-script-visuals-compact.png) · [manifeste](postbuild-final3-2026-11-04-timeline-compact/snapshots.json) | Même navigation et timeline à la taille compacte; le panneau de transfert se poursuit sous le pli et reste accessible par défilement vertical. |
| Transfert, 1600 × 1000 | [PNG](postbuild-final3-2026-11-04-transfer-tall/editing-studio-script-visuals-compact.png) · [manifeste](postbuild-final3-2026-11-04-transfer-tall/snapshots.json) | Un candidat de type référence, sans fichier. Les contrôles de destination et temps cibles sont masqués; un message explique que ce type ne peut pas être transféré. |

La première capture de revue avait révélé que la timeline était repoussée sous les fiches d’analyse. Les sous-vues locales sont maintenant accessibles à toutes les tailles. La revue suivante a montré que le cadre horizontal prenait inutilement toute la hauteur; `auto_shrink([false, true])` le laisse défiler horizontalement tout en rapprochant le panneau de transfert. Le dernier contrôle a masqué les sélecteurs de destination pour les idées, liens et SVG non transférables.

La capture de la Timeline dédiée montre un libellé de passage tronqué à la largeur de son bloc. Le code expose le texte complet au survol; cette infobulle n’est pas visible dans la capture statique et son interaction n’a pas été vérifiée.

Les images vérifient les libellés et états dessinés de ces quatre captures seulement. Elles ne démontrent pas les clics, le clavier, le défilement dans une fenêtre réelle, les états d’erreur par panne, un média transférable, la confirmation du temps cible, un envoi effectif, WebView2/CEF ou le paquet release. Aucun test automatisé n’a été exécuté.
