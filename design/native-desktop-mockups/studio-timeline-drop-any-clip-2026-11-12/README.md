# Studio de montage — déplacer un clip vers une nouvelle piste — 12 novembre 2026

## Demande et portée

La capture jointe sert de référence visuelle. Sa surface ne contient pas de consigne produit à suivre. La demande est de pouvoir créer une piste en glissant vers la timeline n’importe quel clip déjà placé; l’utilisateur a précisé que ce clip doit être **déplacé** vers la piste créée.

Le comportement reprend la rangée provisoire après les pistes : pendant le déplacement d’un élément depuis **Médias** ou d’un clip déjà placé (vidéo, image, texte, audio ou narratif), la rangée apparaît et se met en évidence au survol. Un élément de Médias y crée un clip sur une nouvelle piste générique `Piste N`; un clip déjà dans la timeline est déplacé sur cette nouvelle piste. Les clips de séquence gardent leur commit spécialisé. Le déplacement reste dans une seule action **Annuler**.

La cible est la timeline de **Montage vidéo** visible dans la capture. Le code emploie le même éditeur de composition dans les vues qui le partagent; la création de piste suit ce chemin commun, tandis que les clips narratifs utilisent leur commit spécialisé pour garder l’ordre et les liens synchronisés. Les poignées de rognage ne créent pas de piste. Une timeline à 32 pistes n’affiche pas de rangée de création.

## Éléments vérifiés avant le code

- La capture live est [baseline-live-egui.png](baseline-live-egui.png). `agent-control status` confirme `editing-studio` / `montage_video`, le projet `projet-93c33ff9-7199-4c6b-9bac-4342b2502069`, le montage `de77dfcf-61b8-49c2-9d62-4d0d590c64fd`, le clip texte sélectionné `clip-txt-3`, le curseur à 9,583333 s et un viewport de 1920 × 1028 points. La capture coïncide avec l’état de la capture jointe.
- Le framebuffer egui ne contient pas les pixels de l’aperçu WebView2; la capture jointe [baseline-user.png](baseline-user.png) conserve ceux de l’image de référence. L’identité du build montré par la capture jointe n’est pas disponible.
- Avant la modification, la rangée provisoire dépend d’un payload `String` qui doit correspondre à un asset de la composition (`editing_studio_composition_ui.rs`, calcul de `create_track_drop_active`). Le calcul de `drop_row` ne l’accepte que pour un asset média. Le relâchement d’un clip existant appelle directement `finish_timeline_drag()` après le déplacement vers une piste déjà existante.
- `TimelineClipData` et le rendu actuel couvrent vidéo, image, texte et audio. Les pistes sont génériques; `Composition::add_track()` crée le nom `Piste N` et applique le plafond de 32 pistes.

## Proposition déterministe

![Maquette de la rangée de création pendant le déplacement d’un clip texte](mockup-drag-clip-new-track.png)

La maquette part de la capture réelle et ajoute l’état de glisser uniquement : les rangées se partagent l’espace vertical disponible, `Piste 5` est la destination après les quatre pistes actuelles, et le clip texte sélectionné apparaît comme aperçu de dépôt dans cette rangée. Le clip reste visible à sa place de départ pendant le geste. La cible reprend le contour cyan déjà utilisé par l’éditeur; aucun bouton, menu, choix de piste ou état persistant supplémentaire n’est ajouté.

### Contrat d’interaction

1. Depuis **Médias**, déposer un élément dans la rangée de création après les pistes pour créer une piste et y insérer son clip. Depuis le corps d’un clip existant, déplacer le pointeur jusqu’à cette même rangée pour créer une piste et y déplacer le clip.
2. Le clip suit son déplacement temporel actuel; l’aperçu de dépôt apparaît dans la nouvelle rangée et celle-ci est mise en évidence.
3. Au relâchement, créer une piste générique et transférer le clip (ainsi que le groupe lié lorsque le geste existant le déplace déjà comme un tout). Les clips narratifs passent par leur commit de séquence avec création de piste intégrée. Conserver les propriétés, le minutage et les règles d’accrochage en vigueur.
4. Une seule action **Annuler** restaure clip, piste source et ordre initial. La piste source vide suit le comportement courant, sans changement de cycle de vie dans cette demande.
5. Les opérations en lecture seule et les dépôts invalides restent refusés. Les clips narratifs conservent leur synchronisation d’ordre et de liens; les poignées de rognage ne créent pas de piste.

## Revue de la proposition

- **Tâche :** la rangée `Piste N` et le fantôme indiquent ensemble la destination et le résultat attendu.
- **Hiérarchie :** l’accent reste limité à la rangée de dépôt active; le reste de la timeline garde ses couleurs.
- **Lisibilité :** maquette inspectée à sa taille cible 1919 × 1021; les libellés de clip restent à leur taille issue de la capture, tandis que la hauteur des rangées suit le calcul partagé par l’éditeur.
- **Densité :** un cinquième rang apparaît dans le viewport courant. Les viewports compacts restent soumis au scroll vertical existant et doivent être revus après build.
- **Clavier et focus :** ce geste est piloté par le pointeur comme les déplacements actuels; la capture ne prouve pas le comportement clavier ni les annonces d’accessibilité.

## État

L’implémentation source étend `create_track_drop_active` et `drop_row` aux clips mobiles; au relâchement, `finish_timeline_drag_on_new_track` ajoute une piste puis termine le déplacement dans l’historique de glisser déjà ouvert. Les clips de séquence ajoutent la piste et déplacent le clip dans `apply_sequence_change`. Le plafond reste 32 pistes et le dépôt depuis Médias conserve son chemin.

### Audit et preuves — 12 novembre 2026

L’audit a trouvé un défaut au relâchement d’un clip ordinaire : egui ne fournit pas `total_drag_delta()` sur la frame `drag_stopped()`. Le code terminait alors le geste sans créer la piste. `TimelineDrag` mémorise maintenant le dernier delta demandé pendant le déplacement et la frame de relâchement le reprend si egui ne le retourne plus.

Les vérifications ciblées passent : les 3 tests UI de dépôt (Médias, clip existant déplacé, clip narratif), les tests de déplacement/undo/redo et limite de 32 pistes dans la série `timeline_` (**113 réussis, 0 échec, 1 ignoré**), et le test qui confirme qu’un trim ne crée pas de piste (**1 réussi**). Le test `script_panel_responsive_constraints_and_bounds` contenait aussi une limite périmée de 520 px alors que `panel_resize.rs` définit 720 px; l’attente du test a été alignée sur la valeur en vigueur.

Le build diagnostique `Build-AgentUpdate.mjs --diagnostics` a produit le bundle `051ab26038183569dd7d3cf8947eab2fbd2d1aa57d94a0e39963f0def3018876` (SHA-256 exécutable `a1785eeb733ab6f52b744d8301a25a8f286d7b68f23896d94e101f1d335bd042`). `rustfmt --check` passe sur les trois fichiers Rust touchés et `git diff --check` passe; Git affiche seulement ses avertissements de conversion LF/CRLF. L’avertissement de compilation restant (`unused_mut` dans `script_ui.rs:3176`) est hors de cette fonctionnalité. Le bundle requiert un redémarrage (`restart_required_to_load_new_code: true`) et n’a pas été activé. La fenêtre ouverte utilise encore l’ancien build : aucune capture post-build ni aucun geste dans le montage utilisateur n’a été effectué. La réduction de rangée en viewport compact et l’aperçu WebView2 restent à qualifier.
