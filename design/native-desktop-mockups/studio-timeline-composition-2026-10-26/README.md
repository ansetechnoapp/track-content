# Timeline de composition — 26 octobre 2026

## Décision de portée

Faire évoluer **Studio de montage → Timeline** comme espace de composition : les rangées ordonnent les calques, chaque élément peut porter des images clés, et l’interpolation peut être réglée par une courbe. La CLI agent est le chemin de création et de modification principal; l’interface montre les calques, les clés et le résultat visuel. **Montage vidéo n’entre pas dans cette modification.**

## Comparaison code–capture avant changement

La capture de départ est [native-live-current-988b2fd8.png](../studio-capcut-timeline-2026-10-26/baseline/native-live-current-988b2fd8.png), viewport 1280 × 800, fenêtre native ouverte dans **Studio de montage → Timeline**. Elle montre l’en-tête du Studio, les commandes Importer/Bibliothèque/Exporter, les panneaux Montage/Aperçu/Inspecteur, les contrôles de timeline, la règle, le playhead et les rangées vidéo/texte/audio. L’Inspecteur vide indique qu’aucun élément n’est sélectionné dans cet état.

Le code correspondant se trouve dans `src/app/editing_studio_composition_ui.rs` (panneaux, aperçu, inspecteur et dessin de la timeline), `src/app/editing_studio_rush_ui.rs::toolbar` (commandes de montage réutilisées) et `src/editing_studio/composition.rs` (composition, pistes mixtes et clips). Le code et la capture concordent pour les commandes visibles et les trois rangées de piste. `src/agent_cli/editing_studio/timeline.rs` expose déjà création, lecture et édition atomique de clips. Le modèle et la CLI ne définissent pas encore de clés animées ni de courbes.

## Proposition avant code

La [maquette](proposal.png) reprend l’enveloppe et la taille de la capture de départ. La [spécification](implementation-spec.md) fixe les libellés, les interactions et les comportements proposés. Le titre et les calques de la maquette sont synthétiques; ils servent à montrer l’édition d’une propriété et sa courbe. La maquette ajoute intentionnellement les commandes de composition **+ Calque**, **Clé au curseur**, les lignes d’animation et l’éditeur de courbe; elles n’existent pas dans la capture de départ.

Après la maquette, sa comparaison code/capture et sa spécification, le travail peut passer au modèle, à l’évaluation, à la CLI et à l’interface. La revue finale doit distinguer compilation, capture du build et contrôle des fonctions réelles.

## Résultat de la première tranche appliquée

Le modèle v3 enregistre les clés par `clip_id`, propriété et numéro d’image local au clip. La CLI `editing-studio timeline edit` peut créer, nommer, réordonner et supprimer des calques vides, réassigner un clip, puis ajouter ou retirer des clés dans un lot vérifié par révision. Les courbes `hold`, `linear` et `cubic_bezier` sont évaluées par la même logique dans l’aperçu et l’export. Le CLI demeure l’interface principale pour les agents.

Dans la vue **Timeline** seulement, les rangées sont nommées « Calque », les images clés apparaissent en losanges colorés dans les clips, et l’Inspecteur choisit la propriété animée, crée une clé au curseur ou retire celle qui s’y trouve, puis règle l’interpolation. La courbe Bézier et ses poignées numériques y sont visibles. Modifier la valeur pose ou met à jour une clé à l’image courante; cliquer sur un losange place le playhead et sélectionne sa propriété. À cette étape, la maquette reste en avance sur l’interface : les lignes de propriétés dépliables sous les clips ne sont pas encore implémentées; les clés sont superposées dans la rangée du clip.

Les deux vues restent des présentations du même document de composition. Cette tranche ne change pas les commandes visibles dans **Montage vidéo**; les clés sont masquées dans cette vue, mais les données écrites par la CLI Timeline appartiennent à la composition partagée.

L’ordre stocké est du haut vers le bas dans la liste; un index plus élevé est au premier plan du rendu. **Montage vidéo** ne reçoit pas les marqueurs ni les contrôles d’animation de cette tranche. Les clips vidéo actifs de calques différents sont composités simultanément selon l’ordre des calques; deux clips vidéo ne peuvent pas se chevaucher sur le même calque. Les clips image et texte se superposent aussi; l’animation du volume audio reste hors de cette tranche.

## Vérification native après build — 26 octobre 2026

Le binaire diagnostique a produit la capture native [editing-studio-timeline-post-build.png](post-build/editing-studio-timeline-post-build.png) en 1280 × 820 depuis un profil temporaire isolé. Elle confirme le titre **Timeline de composition**, la commande **＋ Calque**, les commandes de panneaux repliables et les pistes mixtes. La capture montre l’Inspecteur replié et la fixture ne contient pas de clés : elle valide l’enveloppe Timeline du build courant, mais ne constitue pas une preuve visuelle des losanges, de l’Inspecteur d’animation ni de la courbe. Ces éléments restent documentés par leur implémentation et doivent être inspectés dans une fixture avec clés.
