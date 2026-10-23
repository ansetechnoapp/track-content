# HyperFrames Studio — commandes locales — 22 octobre 2026

Écran ciblé : **HyperFrames Studio**, état hors ligne, maquette 1920 × 1027. La proposition reprend la capture fournie par l’utilisateur, puis ajoute la navigation d’historique, le rafraîchissement et le démarrage du Studio.

![Maquette hors ligne avec commandes HyperFrames Studio](hyperframes-studio-offline-controls.png)

## Sources et statut

- [Capture utilisateur](baseline-user-capture.png) : état hors ligne, adresse, bouton « Réessayer », carte vide et erreur de connexion visibles. Le build de cette capture n’est pas identifié.
- [Capture native avant correction des flèches](references/post-build-before-ascii-fix-1280x820.png) : fenêtre du build Debug, SHA-256 `3797538378A5E395232119538073DF01D43F5B6BCBEA8C24B6C846D765556246`, 1280 × 820 px, dock partagé visible. Elle montre que Segoe UI rendait `←` et `→` comme des carrés.
- Source actuelle : `native/track-content-desktop/src/hyperframes_studio.rs`; appel d’écran dans `native/track-content-desktop/src/app.rs`.
- Maquette finale composée en SVG puis rendue en PNG pour conserver les libellés exacts. Elle a été relue avec le code courant et la capture utilisateur. Les éléments existants restent inchangés; les quatre commandes du bandeau constituent la proposition. Cette comparaison n’établit pas l’identité du build de la capture.
- `agent-control status` n’a trouvé aucune fenêtre Desktop active pendant la préparation. La capture baseline ne permet donc pas de revendiquer une observation de la fenêtre correspondant au binaire courant.

La capture live post-build a ensuite révélé les carrés Unicode. Le code et la maquette utilisent maintenant les libellés ASCII `<-` et `->`. L’exécutable Debug n’a pas pu être remplacé car une autre fenêtre Desktop le gardait chargé; le bundle d’update officiel était en attente derrière une compilation CEF déjà propriétaire du budget du scheduler partagé. Aucune fenêtre n’a été fermée pour contourner ce verrou, donc le rendu live après correction reste à confirmer.

Voir [la spécification](implementation-spec.md) pour les actions, états et limites de vérification.
