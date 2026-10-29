# Montage vidéo — proposition experte V3

**Statut : conception non implémentée.** Cette V3 remplace la V2 comme proposition de présentation. Elle ne qualifie pas le build ouvert ni l’usage au clavier ou dans WebView2. Aucun code produit n’est modifié par cette tâche.

## Direction retenue

Scénario : retrouver la source du montage, sélectionner son second passage, contrôler l’image à 10,800 s, ajuster les bornes si nécessaire, sauvegarder puis exporter. Les commandes de ce parcours existent; la réorganisation reste proposée.

État représenté : montage enregistré, second clip sélectionné, aimantation inactive et historique d’annulation vide après chargement. Les actions Annuler et Rétablir sont donc dessinées désactivées. Les données du média et des bornes reprennent la capture utilisateur; il ne s’agit pas d’une observation de ces actions en fenêtre.

La V2 donnait encore environ 65 % de la largeur aux panneaux latéraux et répétait le contexte. La V3 compacte la navigation et les actions dans une rangée en grande largeur, déplace le sélecteur de composition dans cette rangée, réduit les panneaux latéraux et garde les champs de l’Inspecteur alignés. Le sélecteur reste identifiable entre la navigation et la sauvegarde; il n’est plus répété dans le bac.

À 1919 × 1031, les dimensions de conception sont : bac 420 px, centre 1080 px, Inspecteur 375 px; timeline 429 px et aperçu portrait 370 px de haut. Ces valeurs appartiennent au PNG de conception, pas à des points egui mesurés. Les limites natives 260/300 points des panneaux constituent des contraintes d’implémentation à recontrôler.

Le nombre de pistes suit les données. Une seule piste est montrée pour la composition après élagage des pistes vides; la capacité d’en ajouter demeure visible.

## Maquettes corrigées

### Clip sélectionné, grande largeur

![Montage sélectionné](01-montage-selection-1919x1031.png)

### Même format de montage, sans médias

![Montage sans médias](02-montage-sans-media-1919x1031.png)

Il s’agit du format portrait conservé après retrait des médias, pas du format par défaut d’une nouvelle composition. L’affichage de Montage vidéo est maintenu par le mécanisme existant de visibilité manuelle des vues. Exporter et les actions dépendantes de la sélection sont désactivés.

### Fenêtre 1280 × 820, docks masqués

![Fenêtre compacte](03-montage-selection-1280x820.png)

Le bandeau revient sur plusieurs rangées. Cette fenêtre laisse une largeur locale supérieure à 920 points à échelle 1 : les trois panneaux peuvent rester visibles dans la proposition. Sous 920 points locaux, le code actuel utilise déjà les onglets Médias / Aperçu / Inspecteur, avec Aperçu par défaut. Le présent PNG ne constitue pas une preuve de cette variante ni de son comportement DPI.

### Comparaison avec CapCut

![CapCut et V3](04-comparaison-capcut-v3.png)

La référence CapCut montre Transitions, un aperçu noir et des détails de projet; Track Content montre un clip sélectionné. On compare la composition des zones, la densité des commandes et la place disponible, pas la parité fonctionnelle.

CapCut place davantage d’outils de ressources dans sa barre supérieure; sa bibliothèque est remplie de transitions. Reproduire cette grille avec un seul fichier réel fabriquerait du contenu. La V3 réduit donc la largeur du bac tout en laissant l’aperçu et la timeline occuper le travail principal.

| Mesure dans les images larges | CapCut fourni | V2 | V3 proposée |
| --- | ---: | ---: | ---: |
| Bac / bibliothèque | ~648 px | ~632 px | 420 px |
| Inspecteur / Détails | ~595 px | ~588 px | 375 px |
| Timeline visible | ~463 px | ~364 px | 429 px |

La V3 restitue ainsi environ 65 px de hauteur à la timeline par rapport à la V2. Son écart avec la référence CapCut tombe d’environ 99 à 34 px. La coque native Track Content conserve sa place. Ces mesures décrivent des compositions graphiques différentes et ne mesurent pas une performance d’utilisation.

## Code courant relu — faits discriminants

| Élément | Source et constat |
|---|---|
| Panneaux | `editing_studio_composition_ui.rs:450` : gauche 32 %, Inspecteur 30 %, avec minima et plafonds; le centre prend le reste. |
| Hauteur timeline | Même fichier autour de 401 : 42 % standard, 46 % agrandie, 34 % compacte; plafonds de 450/320 points, hauteur réglable. |
| Variante locale sous 920 | Même fichier autour de 482 : onglets Médias / Aperçu / Inspecteur; `app_state.rs:574` définit Aperçu par défaut. |
| Statut de rendu | Même fichier, lignes 256–258 : appelle toujours `composition_render_status_ui` sous le bandeau. Le centre de messages est un accès supplémentaire. |
| Pistes | `composition_editor.rs` : élagage à l’ouverture et après certaines éditions. `+ Piste` ajoute immédiatement une piste vide; elle ne doit pas être confondue avec des pistes toujours présentes. |
| Cadenas / œil / son | `editing_studio_composition_ui.rs:2303` et 3073 : pictogrammes peints, sans commandes individuelles opérationnelles. Leur zone sélectionne la piste. |
| Navigation | `editing_studio_editor_ui.rs:175` : cinq vues possibles, visibilité conditionnelle et overrides. Les quatre vues de la maquette reprennent l’état de la capture native b95; Lecteur vidéo est masqué dans cet état. |
| Bornes | Position timeline 8.96667 s, entrée source 8.96667 s, durée 11.03333 s. La tête de lecture à 10.8 s est une valeur distincte. |
| Deux imports | `editing_studio_ui.rs:561` : le menu supérieur importe vidéo MP4 et trois types audio. Le menu local `editing_studio_composition_ui.rs:929` ajoute aussi Image fixe. Les deux accès sont conservés; ils ne peuvent pas être fusionnés en supprimant cette option. |

La relecture directe par l’orchestrateur confirme les ratios, le seuil local, les onglets compacts et l’appel du statut inline. L’audit complémentaire couvre les pistes et les commandes. Les captures diagnostiques apportent une preuve visuelle limitée aux états synthétiques décrits plus bas.

## Changements proposés, à distinguer de l’existant

- Fusion visuelle du contexte, de la navigation et des commandes en largeur suffisante; reflow par groupes en fenêtre plus étroite. Le sélecteur de montage est déplacé, avec la même action.
- Réduction des panneaux latéraux et augmentation de la hauteur utile de timeline par économie de rangées d’en-tête.
- Une seule occurrence visible de chaque titre utile; le libellé actif Montage vidéo identifie la vue.
- **Consolidation éventuelle des messages** : le popover Contexte actif peut devenir le point unique, avec indication d’erreur persistante. Cela exige de retirer explicitement l’appel inline; les maquettes normales ne montrent aucune erreur car leur état n’en contient pas. Ce changement n’est pas acquis.
- **Ajouts produit futurs** : recherche et filtres Médias, puis navigateur de transitions avec aperçu, puis réglages visuels non destructifs. Ils ne sont pas dessinés comme fonctions existantes.
- Rendre les commandes de piste réellement opérantes avant de leur donner un état actif trompeur.

## Sources visuelles et provenance

Les baselines restent archivées dans [le dossier V2](../studio-montage-hierarchy-2026-10-29-v2/baseline/README.md) : capture utilisateur1919×1031 sans identité de build, CapCut1919×1025, et capture native diagnostique1920×1080 du bundle `b95afc890052c145fc731c986e7c84b4c60c4d7b0a8046d5a91a1bdec75b8d9f`. Cette dernière utilise une fixture synthétique, des docks ouverts et un aperçu noir. Le photogramme portrait des maquettes vient de la capture utilisateur, la coque supérieure de la capture native; leur assemblage est une proposition, pas une nouvelle capture logicielle.

Les captures plus récentes du bundle diagnostique `ca98b9d3cff319b94486cfddb0bf3ad7d79f122e46f11d73b14939792e472bcc` ont aussi été inspectées directement : [1920 × 1080](../studio-montage-hierarchy-2026-10-29/diagnostics-compact-tabs-1920/editing-studio-montage-video.png) et [980 × 680](../studio-montage-hierarchy-2026-10-29/diagnostics-compact-tabs-980/editing-studio-montage-video.png). Le PNG large est identique à celui de b95, SHA-256 `7331713985c4fab971f4606ab9d5bf1fe7899bc5a1dbc75984f6a2df5414ef4c`; le compact, SHA-256 `06a9f295bf76b7f5bc752d5d77e31be620507217bd5cab1090475f0ca91a3efe`, confirme les trois onglets locaux et l’Aperçu actif. Le manifeste donne l’exécutable SHA-256 `c64efe2b595827c0b1c67478f4d16535524950ac1f78686f3355adb32c923ee2`, une fixture synthétique et une révision inchangée. Le panneau Projets est ouvert, ce qui réduit la largeur locale du Studio. Aucun pixel de média réel n’est disponible dans ces captures.

## ImageGen et revue

Outil intégré `image_gen`, deux appels : [première direction](explorations/01-imagegen-premiere-direction.png), puis [affinage](explorations/02-imagegen-affinage.png). Les [prompts exacts](PROMPTS.md) sont conservés. Les sorties ne sont pas retenues comme spécification : elles altèrent proportions, icônes, quelques chiffres et géométrie temporelle. Les maquettes finales sont rendues en SVG/PNG avec Sharp pour conserver les commandes exactes.

La [revue](REVIEW.md) distingue ce qui a été corrigé de ce qui reste non vérifié. `render_mockups.mjs` régénère les maquettes et la planche comparative; aucun build ni test applicatif n’est requis pour ce livrable de conception.

Les couleurs viennent de `editing_studio_theme.rs`. Contrastes calculés sur les valeurs opaques : texte principal sur panneau 11,90:1, texte secondaire 5,51:1, turquoise 6,85:1 et texte du bouton turquoise 7,06:1. Cela ne certifie pas l’accessibilité native, le focus ou l’arbre d’accessibilité.

