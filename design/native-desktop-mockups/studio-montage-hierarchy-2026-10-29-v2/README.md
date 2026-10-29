# Montage vidéo — revue V2 contre CapCut

**Revue ultérieure : cette direction est remplacée par la [V3 experte](../studio-montage-expert-2026-10-29-v3/README.md).** La V2 reste archivée. Le code courant conserve encore le statut de rendu inline, possède maintenant des onglets locaux sous920 points et élague certaines pistes vides; les quatre pistes de cette ancienne maquette ne décrivent donc pas nécessairement le projet après réouverture.

**Statut : maquettes de conception, non implémentées.** Une capture native de contrôle du 29 octobre documente l’ordre et les libellés observés sur le bundle b95afc890052c145fc731c986e7c84b4c60c4d7b0a8046d5a91a1bdec75b8d9f. Elle utilise une fixture synthétique avec les docks Projets/Contexte ouverts et un aperçu noir; elle ne valide pas l’état pleine largeur avec média réel. Cet état reste une proposition basée sur la capture utilisateur et le code relu. Les visuels reconstruisent l’interface en SVG déterministe. Le premier rendu ImageGen a servi à explorer la direction, puis a été écarté parce qu’il inventait des commandes et un bac média rempli. Les images finales gardent les commandes du produit exactes.

## Maquettes

### Clip vidéo sélectionné

![Montage vidéo V2 avec média, aperçu portrait, inspecteur et timeline](01-montage-selectionne-1919x1031.png)

### Premier montage sans média

![État sans média avec export désactivé et piste vide](02-premier-montage-sans-media-1919x1031.png)

### Échec de rendu

![Erreur de rendu dans une bannière compacte](03-echec-rendu-1919x1031.png)

### Comparaison directe

![Comparaison visuelle CapCut et Track Content](04-comparaison-capcut-track-content.png)

### Capture native de contrôle du bundle b95afc…

![Capture native avec docks et fixture synthétique comparée à la V2](05-comparaison-capture-native-v2.png)

Les SVG sont éditables; `render_mockups.mjs` régénère les cinq PNG avec Sharp. La coque supérieure vient de la capture native archivée; le photogramme vient de la capture utilisateur Track Content. Aucun contrôle généré par ImageGen n’est repris.

## Ce que montre le code actuel

- **Montage vidéo** est la vue `EditingStudioView::TextAudio`; sa barre de navigation précède le bandeau de composition. Ce bandeau contient le projet, le titre de la vue, le nom du montage, **Enregistrer / Enregistré**, puis le contrôle des vues, **Importer des médias**, **Bibliothèque** et **Exporter la timeline**. La maquette suit cet ordre.
- La composition actuelle répartit les panneaux autour de **32 % Médias / 38 % aperçu / 30 % Inspecteur**. La timeline standard de cette vue vise **42 %** de la hauteur disponible, plafonnée à **450 pt**; le mode agrandi vise **46 %** et le mode compact **34 %** avec un plafond de **320 pt**. La V2 donne un peu plus de largeur au bac média et à l’Inspecteur : sa proposition large vise environ **34 % / 35 % / 31 %**. Les médias longs et les valeurs de l’Inspecteur gagnent de la place; l’aperçu reste proche de CapCut.
- Le bac affiche **MONTAGE**, le sélecteur **Montage des rushs**, **Séquences / Médias**, **MÉDIAS DE LA COMPOSITION**, le menu **＋ Importer**, puis les cartes médias. Aucun champ de recherche ni filtre n’est dessiné comme s’il existait déjà.
- L’Inspecteur garde les vrais contrôles : **Partager cette sélection**, le nom du fichier, **Position timeline**, **Entrée source**, **Durée** et **Appliquer les bornes**. Les temps de la capture sont conservés à leur précision visible : `8.96667 s` et `11.03333 s`.
- La barre de timeline montre les commandes existantes comme icônes : ajout de piste, sélection, annuler/rétablir, couper, supprimer, supprimer avec raccord, image précédente/suivante, position du curseur, voix off, aimantation, liaison et zoom. **Sélection de passages** conserve son libellé. Les icônes verrou/œil/son à côté de **Piste 1** sont visibles dans le code, mais leur comportement n’est pas connecté.
- La maquette d’état vide garde **Aucun média importé dans ce montage**, le lecteur **Ajoute une vidéo pour démarrer l’aperçu**, une piste vide et un bouton **Exporter la timeline** désactivé. L’erreur garde les textes **Le rendu a échoué.** et **La page de rendu du logiciel a été fermée.**; sa bannière compacte est une proposition de présentation, pas le rendu source.

## Mesure et comparaison

La maquette sélectionnée reprend les quatre pistes visibles dans la capture utilisateur; l’état vide conserve une piste, comme une nouvelle composition vierge.

La capture CapCut fournie est dans l’onglet **Transitions**, avec un navigateur d’effets à gauche, un aperçu noir et les détails du projet à droite; sa timeline est vide. La capture utilisateur Track Content montre au contraire un média portrait sélectionné avec ses bornes dans l’Inspecteur. Les captures ne représentent donc pas la même tâche. La comparaison porte sur la hiérarchie générale des zones, leurs proportions et la lisibilité, pas sur la parité des outils ou des interactions.

| Zone | CapCut (capture 1919 × 1025) | Track Content V2 |
|---|---:|---:|
| Médias / bibliothèque | environ 648 px (34 %) | environ 632 px (34 %) |
| Aperçu / lecteur | environ 645 px (34 %) | environ 655 px (35 %) |
| Détails / Inspecteur | environ 595 px (31 %) | environ 588 px (31 %) |
| Timeline | environ 463 px visibles | environ 364 px dans la maquette |

La capture CapCut consacre davantage de hauteur à la timeline qu’en montre la maquette V2 (environ 463 px contre 364 px). Le code Track Content vise 42 % de la zone de travail en vue standard; le ratio passe à 46 % avec la timeline agrandie. La barre d’application et le lecteur intégré occupent aussi leur propre espace vertical. La V2 déplace légèrement la largeur vers le bac média et l’Inspecteur, garde le lecteur portrait centré et rend les noms plus lisibles. Les mesures des bordures restent approximatives; la capture native archivée ouvre les docks Projets/Contexte et ne contient pas le média de la maquette.

## Options à ajouter ensuite, par ordre d’utilité

1. **Recherche et filtres du bac Médias** (Tout / Vidéo / Image / Audio), à envisager quand les montages contiennent plusieurs dizaines de sources. CapCut rend ce repérage immédiat; Track Content n’a pas encore ces contrôles.
2. **Transitions** avec catégories, vignettes et aperçu avant insertion, inspirées de l’onglet Transitions de CapCut. À intégrer dans un panneau de bibliothèque dédié plutôt que dans l’Inspecteur.
3. **Réglages visuels** (exposition, contraste, saturation) dans l’Inspecteur, uniquement après définition d’un modèle non destructif et de commandes d’annulation.
4. **Pistes opérantes** : connecter les commandes verrouiller, masquer et couper le son, puis rendre leur état visuel explicite. Les pictogrammes actuels ne doivent pas promettre ces comportements.

Le texte & audio existe déjà comme vue distincte; formes d’onde et fondus existent également dans le code. Ils ne sont donc pas proposés comme nouvelles options.

## Relecture et limites

Sources principales : `editing_studio_composition_ui.rs`, `editing_studio_rush_ui.rs`, `editing_studio_editor_ui.rs`, `editing_studio_ui.rs` et `studio_message_center.rs`. Les pièces jointes de référence sont archivées dans `baseline/`. La capture native archivée dans le dossier baseline provient du bundle diagnostique b95afc890052c145fc731c986e7c84b4c60c4d7b0a8046d5a91a1bdec75b8d9f, SHA-256 exécutable c582400b9820277b8ef897edb23f896637126433c88103f34922d1e29d1a231e; son PNG a pour SHA-256 7331713985c4fab971f4606ab9d5bf1fe7899bc5a1dbc75984f6a2df5414ef4c. La capture utilisateur Track Content n’identifie pas son build; elle fournit le projet et le photogramme. Les maquettes n’évaluent pas le lecteur WebView2, le clavier, le focus ni les tailles DPI.

Les options de recherche/filtres, transitions et réglages visuels sont des propositions produit. La bannière d’erreur compacte est une proposition visuelle qui conserve les deux messages source. Aucun code applicatif n’a été modifié.
