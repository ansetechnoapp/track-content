# Montage vidéo — remplissage de la hauteur de timeline

**Date : 4 novembre 2026.** Cette correction répond à la zone vide encadrée en rouge dans la capture utilisateur. Le fond du panneau timeline descendait jusqu’en bas, mais le contenu des pistes s’arrêtait au-dessus.

## Observation et cause

La [capture utilisateur sans annotation](user-reference/capture-unmarked.png) montre deux pistes existantes — Vidéo et Texte graphique — puis une grande zone vide dans le même panneau. La [version annotée](user-reference/capture-red-box.png) identifie cette zone. Le diagnostic source et la capture de référence sont archivés dans [baseline-current-source](baseline-current-source/editing-studio-montage-video.png).

`draw_timeline_panel` plafonnait les rangées à 64/48 points en **Montage vidéo** et à 88/58 points dans la vue **Timeline** dédiée. `timeline_panel` utilisait, lui, des rangées fixes de 24 points (18 en compact) dans **Texte & audio**. Ces hauteurs laissaient un espace vide sous les pistes.

## Décision visuelle et comportement

Dans **Montage vidéo** et **Timeline**, la hauteur disponible est partagée entre les rangées existantes. La hauteur minimale reste de 22 points; les compositions denses défilent verticalement. Dans **Texte & audio**, les sept rangées se partagent la hauteur restante après la règle, en réservant l’espace de la barre horizontale quand le contenu déborde. À 980 × 680, le minimum de 18 points laissait encore deux rangées hors champ; il est abaissé à 13 points et le retrait des clips passe à 1 point lorsque les rangées font moins de 18 points. Cette logique n’ajoute aucune piste. L’ordre temporel, les positions et les durées des clips ne changent pas.

La maquette déterministe [proposal-expanded-track-rows.png](mockup/proposal-expanded-track-rows.png) reprend le contenu de la capture utilisateur et étend visuellement les deux pistes existantes. Les deux autres vues et leurs captures sont documentées dans le [suivi complémentaire](followup-views.md). Le premier rendu ImageGen, [conservé comme exploration rejetée](history/imagegen-exploration.png), déformait l’image Mirinda et n’a pas servi de maquette de référence.

## Implémentation

Le calcul partagé est dans `editing_studio_composition_ui.rs::draw_timeline_panel`: `max(22, hauteur_disponible / nombre_de_rangées)`. `editing_studio_text_audio_ui.rs::timeline_panel` calcule la hauteur à partir de l’espace sous la règle et réserve la barre horizontale au besoin.

## Vérification visuelle

- [Baseline synthétique, 1920 × 1028](baseline-current-source/editing-studio-montage-video.png) : le panneau descend jusqu’en bas, les trois rangées s’arrêtent tôt.
- [Capture post-build large, 1920 × 1028](postbuild-large-capture/editing-studio-montage-video.png) : les trois rangées remplissent l’aire utile; le vide sous les pistes a disparu.
- [Capture compacte, 980 × 780](postbuild-compact-tall-capture/editing-studio-montage-video.png) : les trois rangées restent visibles et la barre de défilement horizontale reste au bas du panneau.
- [Viewport très court, 980 × 680](postbuild-compact-capture/editing-studio-montage-video.png) : le shell et l’aperçu laissent peu de hauteur à la timeline; la capture ne permet pas de conclure que toute la composition tient à cette hauteur.
- Les captures post-build des vues **Texte & audio** et **Timeline** sont dans le [suivi complémentaire](followup-views.md) (1920 × 1028 et 980 × 780).
- L’audit final sur le même binaire couvre maintenant les trois vues en large et en compact. La [capture Texte & audio après correction à 980 × 680](audit-text-audio-980x680-after-fix/editing-studio-text-audio.png) montre ses sept rangées; la [capture Timeline à 980 × 680](audit-timeline-980x680/editing-studio-timeline.png) montre ses trois pistes et le scrollbar.

Les captures post-build sont des diagnostics framebuffer avec une composition synthétique, pas une capture live du projet Mirinda. Le build `gui-diagnostics` isolé courant a réussi; l’exécutable SHA-256 et les limites des captures sont détaillés dans le [suivi complémentaire](followup-views.md).

La compilation diagnostique consolidée des trois vues, le formatage ciblé et `git diff --check` passent. Les interactions de glissement, l’action réelle du scrollbar, l’application live et le paquet Release ne sont pas qualifiés par les captures.
