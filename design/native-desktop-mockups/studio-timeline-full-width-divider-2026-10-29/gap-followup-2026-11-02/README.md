# Réduire l'espace vide au-dessus de la timeline — 2 novembre 2026

## Demande et portée

La capture de l'utilisateur encadre l'espace entre les panneaux **Séquences / Aperçu / Inspecteur** et la barre de la timeline dans **Studio de montage → Montage vidéo**. L'objectif est de réduire cet interstice au minimum utile et de remplir la surface des panneaux jusqu'à proximité de la timeline. Les commandes, la taille réglable de la timeline et le panneau droit restent identiques.

Scénario : ouvrir une composition active dans **Montage vidéo**, utiliser le panneau gauche, l'aperçu et l'inspecteur, puis reprendre le glisser vertical existant pour ajuster la hauteur de la timeline si besoin.

## Éléments de preuve

- [Capture utilisateur](reference/capture-utilisateur.png) : 1919 × 1036 pixels, datée du 2 novembre 2026. Le build et le facteur `pixels_per_point` ne sont pas indiqués. Le rectangle jaune est une annotation de la capture, pas un élément de l'interface.
- Source de la disposition : `native/track-content-desktop/src/app/editing_studio_composition_ui.rs`, fonction `composition_editor_ui`.
- Séparateur pleine largeur déjà accepté : [fiche du 29 octobre](../../studio-timeline-full-width-2026-10-29/README.md). La poignée couvre la séparation au-dessus de la timeline; ses deux traits discrets restent sur la bordure supérieure.

## Comparaison code–capture avant la correction

La capture utilisateur situe l'interstice à environ 40 px. Une capture diagnostique de référence à 1920 × 1080, prise avant la correction avec le build courant, montre la même géométrie : les panneaux s'arrêtent vers y=627 et la barre de timeline commence vers y=665. Cette capture utilise un projet synthétique; son aperçu CEF noir et ses clips ne reproduisent pas le média du projet utilisateur. Elle sert à mesurer les panneaux et la timeline. Le code correspondant est dans `composition_editor_ui`, `preview_panel` et `draw_timeline_panel`.

Le vide venait de deux réserves superposées : `inner_height` retirait 24 points au contenu supérieur et `ui.add_space(8.0)` ajoutait une marge à l'espacement vertical normal d'egui. Le calcul conserve aussi 20 points entre les rectangles alloués. Ensemble, ces espaces laissaient environ 40 px entre les panneaux et la timeline.

## Proposition pré-code

[Maquette déterministe](mockup/proposal-reduced-gap.png), composée depuis la capture fournie. Elle prolonge les panneaux jusqu'à la ligne située à 8 points du bord supérieur de la timeline, garde le séparateur pleine largeur et conserve les commandes. Le lecteur et ses commandes sont déplacés avec la surface agrandie; le contenu de la timeline garde son ordre.

Spécification visuelle :

- Le panneau supérieur remplit toute la hauteur qui lui est allouée jusqu'à la séparation.
- L'espacement vertical normal d'egui reste entre les panneaux et la timeline; l'espace supplémentaire est supprimé.
- Le panneau de timeline reste ancré au bas de la zone de travail; sa hauteur automatique et ses bornes ne changent pas.
- La poignée et sa zone d'interaction pleine largeur restent dans l'interstice; le survol garde le curseur de redimensionnement et l'info-bulle existants.
- Le ratio de l'aperçu, les textes, les autres actions, les pistes et leurs interactions sont conservés.

La maquette cible un facteur de 1 point par pixel pour illustrer l'interstice; ce facteur n'est pas mesuré dans la capture utilisateur. Elle représente une proposition de géométrie, pas une capture de build.

## Implémentation et revue

Dans `composition_editor_ui`, `inner_height` utilise maintenant toute la hauteur allouée à `content_height`, et l'appel `ui.add_space(8.0)` avant la timeline est retiré. Le calcul de `content_height`, les bornes et la hauteur réglable de la timeline, ainsi que la poignée pleine largeur, restent les mêmes.

Le build Desktop avec `gui-diagnostics` passe (`cargo build --locked --offline --jobs 1`, 79 avertissements). La capture [avant](reference/baseline-current-build-2026-11-02/editing-studio-montage-video.png) montre environ 38 px entre le bas des panneaux (y≈627) et la barre (y≈665). La capture [après](reference/after-gap-reduction-2026-11-02/editing-studio-montage-video.png) montre environ 9 px (panneaux y≈650, barre y≈659); les panneaux gagnent environ 22 px et la barre remonte d'environ 6 px. La capture [compacte à 980 × 780](reference/after-gap-reduction-compact-2026-11-02/editing-studio-montage-video.png) garde le même interstice sans chevauchement dans la disposition à onglets. Les captures utilisent une fixture synthétique; le framebuffer egui ne contient pas le rendu enfant du lecteur CEF. La proposition et les builds finaux concordent sur la réduction à une fine séparation. La zone de redimensionnement reste dans cet interstice; le code d'interaction pleine largeur n'a pas été modifié.
