# Sélection de passages à partager — 28 octobre 2026

Cette proposition étend les actions de partage de contexte au montage par plages et clips entiers. L’agent reçoit les cibles exactes quand l’utilisateur colle le contexte dans son chat habituel. Le panneau de conversation intégré n’est pas concerné par cette proposition.

## Références et statut

- Baseline native : [`editing-studio-timeline.png`](../studio-capcut-visual-2026-10-28/baseline/timeline/editing-studio-timeline.png), capture 1920 × 1028 du Studio de montage, fixture diagnostique synthétique.
- Proposition : [`selection-de-passages-1920x1028.png`](selection-de-passages-1920x1028.png), composition déterministe fondée sur cette capture.
- Génération de la proposition : [`render-proposal.mjs`](render-proposal.mjs).
- Contrat fonctionnel : [`implementation-spec.md`](implementation-spec.md).

La capture de référence montre les commandes existantes et la disposition de la timeline. La proposition est un état simulé, pas une capture d’un build implémenté. Les plages A et B et le clip C sont des exemples synthétiques.

## Revue de la proposition

Le mode reste accessible depuis la barre de la timeline. La bande « À partager » garde les cibles en vue, permet d’identifier leurs bornes et leurs pistes, et donne un retrait direct. Les plages visibles se distinguent des clips entiers par leur couleur et leurs repères A/B/C. La liste conserve les chevauchements parce que deux cibles peuvent porter une intention différente.

## Vérification après intégration

- Le build natif avec `gui-diagnostics` passe et la suite de tests native a réussi. Les tests de sélection couvrent les plages séparées et chevauchantes, le mélange plages/clips entiers, le filtre de pistes, le retrait et l’état vide; le service couvre le snapshot non enregistré et le mapping source vidéo avec décalage de source et vitesse de lecture. Les détails et limites de la capture sont consignés dans le [dossier du partage](../agent-context-share-2026-10-28/README.md).
- [Capture large post-build](../agent-context-share-2026-10-28/postbuild-wide-verified/editing-studio-timeline.png) : A/B/C, retraits individuels, filtres de pistes et action de partage dans l’inspecteur sont visibles.
- [Capture compacte post-build](../agent-context-share-2026-10-28/postbuild-compact-verified/editing-studio-timeline.png) : les cibles longues défilent avec ‹/› et l’action « Partager cette sélection » reste dans l’inspecteur, qui s’atteint en faisant défiler les panneaux empilés. Le partage d’un ensemble reste une action unique une fois le bouton atteint.
- La fixture de geste vérifie qu’un glissement de sélection ne change pas le montage. Les captures synthétiques ne démontrent pas à elles seules le clic réel sur les flèches ou la copie presse-papiers; ces limites sont précisées dans le dossier du partage.

## Audit live et corrections — 29 octobre 2026

- L’audit a corrigé trois problèmes d’interface/état : la dernière image partielle rendue pouvait être omise par une plage; l’avis d’effacement disparaissait quand un autre avis d’édition le remplaçait; le changement de mode pouvait annoncer « Sélection normale activée » même sans liaison de clips en attente. Les bornes de plage incluent maintenant la dernière image rendue avec une fin exclusive alignée. Pour une durée de `10 020 000 µs` à 30 i/s, cette borne est `10 033 333 µs`, soit la frontière après l’image dont le début est à `10 000 000 µs`.
- Les avis d’effacement ont un état persistant propre à la sélection, visible dans la bande tant que le mode reste actif et dans l’éditeur quand il est désactivé. Une liaison de clips annulée utilise un message distinct et n’affiche rien quand aucune liaison n’était en attente.
- La suite native finale passe à **594 réussis, 0 échec, 3 ignorés**. Le build natif avec `gui-diagnostics` a produit le binaire vérifié ci-dessous.
- [Preuve live du logiciel](../agent-context-share-2026-10-28/live-proof/README.md) : PNG capturés depuis la fenêtre native compilée sur le vrai projet Mirinda. Le statut live confirme deux plages, un clip entier, `dirty=false`, la révision `61` et aucun clip sélectionné pour l’édition.
- Les PNG `postbuild-*` ci-dessus restent des diagnostics de disposition. Les captures live documentent séparément les gestes dans l’application sur le projet utilisateur.
