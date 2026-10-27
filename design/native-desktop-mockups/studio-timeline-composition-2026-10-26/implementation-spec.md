# Spécification — Timeline de composition

## Objectif et parcours

L’agent lit d’abord la composition et sa révision, applique une suite d’opérations déclaratives par la CLI, puis inspecte le résultat dans l’aperçu et les courbes de la vue **Timeline**. Le parcours humain équivalent est : sélectionner un calque, choisir une propriété, régler sa valeur à la tête de lecture, poser une clé, puis ajuster la courbe vers la clé suivante. En cas de conflit de révision, recharger la composition et réémettre le lot.

## Proposition d’interface

- La barre de timeline identifie la vue comme **TIMELINE DE COMPOSITION** et expose **+ Calque**. Les commandes existantes de sélection, annulation/rétablissement, coupe, suppression, navigation, zoom et ajustement restent disponibles.
- Chaque rangée devient un calque ordonné, nommé **Calque 1**, **Calque 2**, etc. Chaque clip garde son badge de type. Déplacer un clip entre rangées change son ordre de composition; il ne change pas son type.
- Le chevron d’un calque développe les propriétés animées sous son clip. Chaque ligne de propriété porte les clés aux temps correspondants; la couleur de la propriété distingue ses clés.
- L’Inspecteur affiche le calque/clip sélectionné, un sélecteur **Propriété animée**, sa valeur au playhead, **Clé au curseur**, le mode d’interpolation et une courbe normalisée. La courbe montre l’interpolation allant de la clé sélectionnée vers la suivante.
- Un clic sur **Clé au curseur** ajoute une clé à la propriété et à l’image courantes; si une clé est déjà présente, le bouton la supprime. Modifier la valeur à une image crée ou met à jour la clé à cet endroit. Les propriétés de cette tranche sont position X/Y, échelle X/Y, rotation et opacité des calques visuels.
- Les clés sont rattachées à l’image locale du clip (index démarrant à zéro, calculé à la cadence de la composition), pas au temps source du média. Le déplacement d’un clip déplace ses clés avec lui; scinder un clip copie ses clés dans chaque segment et recale leur temps local. La suppression du clip supprime ses clés.
- Le rendu de l’aperçu et l’export évaluent la même fonction de courbe sur les temps d’image explicites du rendu.

## Correspondance des actions

| Contrôle | Résultat |
|---|---|
| **+ Calque** | Crée une rangée avec un `track_id` stable. |
| Glisser un clip vers une autre rangée | Met à jour son `track_id` et donc son ordre visuel. |
| **Propriété animée** | Choisit le canal dont la valeur et la courbe sont affichées. |
| Valeur | Dans l’interface actuelle, modifier la valeur pose ou met à jour directement une clé à l’image courante. |
| **Clé au curseur** | Upsert une clé au couple calque/clip, propriété et image. |
| Interpolation | Choisit maintien, linéaire ou Bézier cubique pour le segment vers la prochaine clé. |
| Courbe | Affiche les poignées Bézier; l’Inspecteur accepte `x1/x2` de 0 à 1 et `y1/y2` de -8 à 8. |
| **Enregistrer / Rendre la vidéo** | Conserve le parcours existant du Studio. |

## État appliqué et limites de cette tranche

La première tranche met en œuvre le modèle, la CLI agent, l’évaluation commune aperçu/export et le panneau d’animation dans **Timeline**. La CLI accepte ajouter, renommer, réordonner et supprimer les calques vides, déplacer les clips entre calques et modifier les clés en lot avec contrôle de révision. L’ordre de liste est du haut vers le bas; les index plus élevés sont au premier plan dans le rendu.

L’interface montre pour l’instant les clés en losanges colorés superposés à la rangée du clip. Les sous-lignes de propriété dépliables dessinées dans la maquette restent une étape ultérieure. Le graphe montre l’interpolation de la clé exacte à la tête de lecture et les poignées Bézier restent modifiables numériquement. Les contrôles et marqueurs d’animation sont conditionnés à la vue **Timeline**; la vue **Montage vidéo** conserve ses rangées et son Inspecteur actuels.

Le moteur compose en aperçu/export les clips vidéo actifs de calques distincts selon leur ordre de calque; les clips vidéo d’un même calque ne peuvent pas se chevaucher. Les calques image et texte se superposent aussi. L’animation du volume audio est différée : le volume et les fondus existants restent statiques afin que l’aperçu et l’export ne divergent pas.

Au split/ripple, les segments `hold` et `linear` sont conservés; les courbes Bézier sont reparamétrées par sous-courbe. Si cette sous-courbe dépasse la plage des poignées `y` (-8 à 8) ou arrive sur une étendue verticale nulle, la représentation retombe à une interpolation bornée et peut légèrement changer la courbe. Un point de coupe qui n’est pas aligné sur une image est ramené à la grille d’images des clés.

## Décisions tirées de la comparaison

- **DaVinci Resolve** expose des pistes d’images clés par propriété dans la timeline et un Curve Editor commun; sa documentation décrit aussi le déplacement des valeurs et des temps de clés. On reprend cette relation explicite entre propriétés, timeline et courbe. Les sous-lignes et un graphe multi-propriétés restent à construire après cette tranche. [DaVinci Resolve 20.1 — Keyframes and Curves Tray](https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_20.1_New_Features_Guide.pdf?_v=1756105210000)
- **After Effects** sépare l’activation d’une propriété animée de l’édition des clés, puis offre un Graph Editor pour les valeurs ou la vitesse. La première version garde une propriété choisie à la fois et une courbe Bézier simple; la clé est adressée par clip, propriété et image plutôt que par coordonnées d’écran. [Adobe — Setting, selecting, and deleting keyframes](https://helpx.adobe.com/ie/after-effects/desktop/animate-in-after-effects/animation-keyframes/setting-selecting-deleting-keyframes.html), [Adobe — Editing, moving, and copying keyframes](https://helpx.adobe.com/ie/after-effects/desktop/animate-in-after-effects/animation-keyframes/editing-moving-copying-keyframes.html)
- **CapCut** met en avant les clés simples de position, échelle, rotation et opacité avec des courbes d’accélération. On conserve cette simplicité d’accès dans l’Inspecteur, sans limiter le modèle à une liste de préréglages visuels : l’agent peut composer des valeurs et courbes précises par JSON. [CapCut — Keyframe Animation](https://www.capcut.com/tools/keyframe-animation)
- **Décision produit** : reprendre les primitives communes des trois outils — calques ordonnés, propriétés animables, clés et interpolation — et privilégier pour les agents des identifiants stables, des lots atomiques contrôlés par révision et un évaluateur identique pour aperçu/export. Cette tranche ne vise pas la parité complète avec leurs éditeurs graphiques.

## Contrat agent

Les opérations de Timeline sont soumises dans un fichier JSON à `editing-studio timeline edit`. Le lot comporte `project_id`, `composition_id`, `expected_revision` et 1 à 1000 opérations. Le serveur applique tout en mémoire, valide le modèle, puis sauvegarde avec contrôle de révision dans une transaction. Les opérations de rangée utilisent des identifiants fournis par l’agent; une clé est adressée par clip, propriété et image et son upsert conserve son `keyframe_id`. Une erreur rejette tout le lot. Les unités existantes restent les microsecondes pour les bornes de clips; l’animation utilise l’image entière, indexée à zéro.

Opérations prévues : ajouter/renommer/réordonner un calque, assigner un clip à un calque, poser ou remplacer une clé, retirer une clé. L’évaluation de courbe `hold`, `linear` ou `cubic_bezier` est déterministe et partagée par aperçu/export. Les réponses restent en JSON et incluent l’ancienne et la nouvelle révision ainsi que le résultat de chaque opération.

## États et retour d’erreur

- Sans composition : garder l’état vide actuel; désactiver les actions qui exigent un élément.
- Sans clip sélectionné : l’Inspecteur décrit la sélection nécessaire; pas de clé ne peut être créée.
- Clip sélectionné sans clé : afficher la valeur de base et **Clé au curseur**.
- Clé au curseur : montrer son losange rempli et l’interpolation vers la clé suivante.
- Conflit de révision CLI : erreur explicite qui invite à relire la composition; ne pas écraser la nouvelle révision.
- Propriété incompatible avec le type du clip, clé hors de la durée du clip, doublon d’image non upsert, valeur non finie ou Bézier invalide : refuser l’opération sans enregistrer le lot.

## Critères de revue

1. `Montage vidéo` ne change pas.
2. Deux agents peuvent combiner des opérations en se basant sur des identifiants et la révision retournés, sans coordonnées d’écran.
3. L’ordre des calques dans le modèle détermine le z-order dans l’aperçu et l’export.
4. Aller directement à une image donne la même valeur animée que la lecture séquentielle.
5. Les losanges affichés correspondent aux clés persistées; l’inspecteur montre l’interpolation de la clé sélectionnée.
6. Le build diagnostique courant a produit une capture native à 1280 × 820; elle vérifie la vue **Timeline de composition**, **＋ Calque** et les commandes de panneaux. La fixture n’a pas de clés animées et l’Inspecteur est replié : le rendu visuel des marqueurs, de l’Inspecteur d’animation et de la courbe reste à vérifier sur une fixture animée. Voir [la capture post-build](post-build/editing-studio-timeline-post-build.png).
