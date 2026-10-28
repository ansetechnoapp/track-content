# Projet actif dans le panneau Projets — 28 octobre 2026

Cette correction déplace le titre du projet actif de la rangée commune vers l’espace entre la recherche et la liste du panneau Projets, à l’endroit indiqué par la pointe de la flèche. Elle conserve la recherche, la liste et la sélection.

## Capture utilisateur

![Capture de référence fournie](capture-utilisateur-baseline-1919x1031.png)

La capture montre **Studio de montage**, le projet **Expérience avec une bouteille Mirinda**, le panneau Projets ouvert et le dock Outils web. Le rectangle et la flèche jaunes sont des annotations de la demande, pas des éléments de l’application. La capture fait 1919 × 1031; son build n’est pas identifié.

## Maquette pré-code

![Proposition avec le projet actif en haut du panneau Projets](proposal.png)

La proposition est un montage déterministe de la capture : la recherche reste à sa place et le projet actif apparaît juste en dessous, avant la première ligne de la liste. Les lignes conservent leur ordre et leur état sélectionné, décalés pour laisser cette place. Le texte et les contrôles hors de cette zone viennent directement de l’image source.

La comparaison code/capture, la correspondance des éléments, les limites du build non identifié et les points de revue figurent dans [la spécification](implementation-spec.md).

## Capture native après build

![Capture diagnostique post-build du panneau Projets](postbuild-diagnostic-97d71c1c-1919x1031.png)

Cette capture utilise un profil temporaire isolé, une fixture synthétique et le thème sombre. Elle confirme le nom complet sous la recherche, le champ visible, la sélection dans la liste et l’en-tête du Studio conservé. Les détails de build, empreintes et limites sont consignés dans la [spécification](implementation-spec.md).
