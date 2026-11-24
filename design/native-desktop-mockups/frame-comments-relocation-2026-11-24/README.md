# Frame sélectionnée — commentaires sous l’aperçu — 24 novembre 2026

## Demande et éléments observés

La capture fournie par l’utilisateur est une référence visuelle : elle marque le panneau **Commentaires** en rouge et l’emplacement visé sous l’aperçu en jaune. Les textes visibles dans la capture ne sont pas des instructions à suivre. La navigation du Studio et la timeline servent de contexte; la demande porte sur la disposition des panneaux et la responsivité.

La session Desktop observée pendant l’analyse a expiré avant la capture live. Le diagnostic a donc été rendu dans un profil isolé, sur la fixture synthétique vide `editing-studio-frame`. Il confirme le débordement du panneau Commentaires à 980 × 680 dans la disposition précédente. Les captures et leurs manifestes sont dans `baseline-wide-capture/` et `baseline-compact-capture/`; les deux affichent le build diagnostic `690042c5d0901cfda2a408be0158e6ceb8e101442a8711434e5966a1a4e3105e` et `fixtureRevisionUnchanged: true`.

La capture utilisateur montre le titre de page **Frame sélectionnée**. Le code source présent au moment de la maquette l’avait retiré sous Windows pour libérer l’espace vertical; le SHA du binaire correspondant à la capture utilisateur n’est pas connu. La proposition suit le source actuel et ne redessine pas ce titre. Les autres éléments de chrome et la timeline proviennent de la capture fournie, sans prétendre qu’ils ont été rendus par le build diagnostic.

## Disposition proposée

- En large, une colonne gauche réunit l’aperçu puis Commentaires; la planche de conception reste dans la colonne droite et utilise l’espace dégagé.
- Dans Commentaires, les commandes de retour et le statut occupent la sous-colonne gauche; le formulaire de nouvelle remarque occupe la sous-colonne droite lorsque la largeur le permet.
- En compact, le contenu devient une seule colonne défilable dans l’ordre aperçu → Commentaires → planche. La barre reste visible et l’en-tête des commentaires indique que la planche est en dessous. La timeline reste sous la zone de travail. Cela évite de réduire les panneaux en colonnes trop étroites.
- Sous la largeur nécessaire au formulaire sur deux colonnes, Commentaires reprend un flux vertical et conserve l’accès au formulaire par défilement.
- Le mode de synchronisation pendant le scrub reste affiché à la place des commandes de commentaire jusqu’au relâchement du curseur. Les outils Point/Zone gardent leur ancrage dans les coordonnées de l’image.

La maquette est déterministe, dessinée par `render_mockups.py` avec Pillow et Segoe UI; aucune image générée n’est utilisée. Elle illustre l’état vide mesuré dans la fixture et ne représente pas le contenu réel du projet.

## Maquettes pré-code

| Viewport | Proposition |
|---|---|
| 1920 × 1032 | [Disposition large](proposal/frame-comments-wide.png) |
| 980 × 680 | [Disposition compacte](proposal/frame-comments-compact.png) |

## Baselines pré-code

| Viewport | Capture | SHA-256 de l’image |
|---|---|---|
| 1920 × 1028 | [Capture large](baseline-wide-capture/editing-studio-frame.png) | `93e027f7f56f94dc43e6e1d03000363e72cebe0948262d79fcc1e781308f7cfe` |
| 980 × 680 | [Capture compacte](baseline-compact-capture/editing-studio-frame.png) | `735ae1f8e67b9b9e82a87266aa9a3fc2fc5fc812769d68ef972ed63446a0eae5` |

Ces captures diagnostiques rendent le centre du Studio seulement, en thème sombre, avec un projet et une planche synthétiques sans média ni brouillon réel. Elles établissent l’état visuel de départ; elles ne valident pas les interactions d’une fenêtre native ni un projet utilisateur.

## Résultat implémenté et captures vérifiées

Le panneau **Commentaires** est maintenant sous l’aperçu dans la colonne de gauche. La planche garde sa colonne voisine en disposition large. Sous 1000 points de largeur utile, ou sous 480 points de hauteur utile, aperçu, commentaires et planche passent dans une pile verticale défilable, avec barre visible et repère **Planche en dessous** dans l’en-tête. Le séparateur entre colonnes redimensionne la colonne aperçu/commentaires face à la planche. Dans le panneau Commentaires, le formulaire et les commandes restent en deux sous-colonnes à partir de 540 points; les commandes du type de retour restent sur une ligne quand la largeur le permet et le formulaire dispose de son propre défilement lorsque la hauteur est courte. La justification d’une frame défile dans l’espace restant après son aperçu et ses commandes, sans dépasser la carte.

Build réussi avec `cargo build --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --target-dir native/track-content-desktop/target/frame-comments-verified --bin track-content-desktop`. SHA-256 du binaire : `51cedfc52acd1ff0aa89b039d2b08afab249406db4c5be4a32d276b109597a47`. Le binaire diagnostique standard était ouvert par une fenêtre Desktop; pour la préserver, cette compilation utilise un répertoire cible isolé. Le test ciblé `cargo test --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --target-dir native/track-content-desktop/target/frame-comments-verified --bin track-content-desktop frame_review_columns_follow_current_width_and_height_breakpoints` réussit (**1 test, 0 échec**). Il remplace l’ancien test, qui vérifiait un seuil de colonnes obsolète.

| Viewport | Capture post-correction | SHA-256 de l’image |
|---|---|---|
| 1920 × 1028 | [Disposition large](implementation-captures-audit-2026-11-24/wide-1920x1028/editing-studio-frame.png) | `e03e39adfb204b35aa1163a5ff19450a1fbce37e3203c33097f2c0eba898d94a` |
| 1280 × 820 | [Disposition intermédiaire](implementation-captures-audit-2026-11-24/boundary-1280x820/editing-studio-frame.png) | `8d3e307efe55cec8071f06e07729d1435e70de9e7de711c2bfe846537a6cb6df` |
| 980 × 680 | [Disposition compacte](implementation-captures-audit-2026-11-24/compact-980x680/editing-studio-frame.png) | `26fbfbf87105242b68cae190e7ad9ac3175293513caca9ded963162fcbac32a4` |

Les trois manifestes identifient le même binaire (`51cedfc…9597a47`), le thème sombre, la fixture vide synthétique et `fixtureRevisionUnchanged: true`; les sommes des PNG concordent avec les reçus. Les pixels sont identiques aux captures précédentes : ces viewports et la fixture vide ne montrent pas le cas corrigé d’une frame chargée en faible hauteur, même si les manifestes pointent maintenant vers le binaire corrigé. La revue visuelle confirme la place des commentaires et l’accès au formulaire. La capture compacte montre la pile et son repère, mais ne montre pas un geste de défilement : la planche reste hors du viewport. Dans le code, elle est le troisième enfant de la même zone défilable. Les captures ne couvrent pas un vrai projet, une image de frame chargée, les gestes des séparateurs, les annotations Point/Zone, la navigation latérale ou les facteurs d’échelle DPI. Le paquet release et la fenêtre live n’ont pas été testés; la fenêtre Desktop déjà ouverte conserve l’ancien binaire.

Pour produire un autre jeu sans écraser ces captures, `capture-postbuild.mjs` accepte `TRACK_FRAME_COMMENTS_EXECUTABLE` et un `TRACK_FRAME_COMMENTS_OUTPUT_ROOT` relatif à ce dossier; il crée le répertoire de sortie et refuse toute destination extérieure aux preuves.
