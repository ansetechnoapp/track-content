# Bouton plein écran de l’aperçu — 30 octobre 2026

## Demande et portée

La capture [fournie par l’utilisateur](reference-user.png) montre la vue **Timeline** du Studio de montage. Elle demande de déplacer le bouton visé par la flèche rouge vers le cadre jaune. Le bouton est la commande **Passer en plein écran** de la rangée de lecture; le bouton déjà à droite ouvre le menu **Panneaux du montage**. La proposition place le plein écran juste à gauche de ce menu.

La capture est un diagnostic sur fixture synthétique, de 1573 × 844 pixels. Son build et son facteur d’échelle ne sont pas identifiés. Les repères rouge et jaune sont des annotations de la capture, pas des éléments de l’application.

## Proposition avant code

La [maquette](proposal.png) conserve la capture comme fond, retire les deux annotations et déplace seulement le bouton plein écran à l’emplacement demandé. Le menu des panneaux, la lecture, l’arrêt, le curseur et le timecode gardent leur position. Le visuel montre le bouton existant à taille constante; le déplacement est statique, sans animation.

## Contrat d’implémentation

- Dans **Timeline** avec un montage actif, ancrer le bouton plein écran dans la rangée de lecture, immédiatement à gauche du bouton **Panneaux du montage**, avec l’espacement courant.
- Conserver son action native de bascule plein écran, son icône selon l’état, son infobulle et son nom accessible.
- Garder les dimensions compactes et l’alignement vertical quand la rangée se replie; éviter le chevauchement avec le timecode ou le menu.
- Les autres vues et les états sans menu gardent le bouton dans sa position actuelle.

## Implémentation et vérification

`editing_studio_composition_ui.rs::preview_panel` ancre maintenant le bouton au bord droit de la rangée complète, juste avant le menu. `transport_controls` garde le même espace réservé pour le curseur et ne dessine plus le bouton à son ancien emplacement dans cet état. Les tailles et l’espacement compact sont partagés avec le calcul de géométrie. L’action et les noms accessibles restent ceux du code existant.

La revue de la [maquette](proposal.png) confirme le seul déplacement sur la capture source : les libellés, l’état Timeline, le timecode, le curseur, la lecture et le menu sont conservés. `rustfmt --check` et `git diff --check` passent. `cargo check --locked --offline --jobs 2` échoue sur huit erreurs d’API dans les modifications locales « Continuer les découpes » (`agent_context_share.rs` et `share_menu.rs`), donc aucun binaire ni capture post-changement n’a été produit. Le premier contrôle avait aussi révélé un emprunt immuable/mutable dans la liste de séquences; les nombres d’éléments liés sont maintenant pré-calculés avant la fermeture egui, sans changer leur affichage.

La capture native utilisateur ne donne ni l’empreinte du build ni le facteur DPI. Aucun test automatisé n’a été lancé. Le rendu final en fenêtre, le mode compact, le focus clavier et l’activation réelle restent à vérifier une fois le crate compilable.

## État de preuve

Le code établit l’action du bouton; la capture utilisateur établit la position demandée, mais pas l’identité de son build. `proposal.png` est une composition déterministe comparée au code et à cette capture, pas une preuve du rendu compilé. La limitation de compilation et les états restant à vérifier sont consignés ci-dessus.
