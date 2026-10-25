# Responsivité, dimensions et plusieurs écrans

Lire avant de concevoir les variantes de taille d'une page, de modifier ses panneaux ou de diagnostiquer des débordements. Cette référence décrit la méthode; les dimensions acceptées du produit et les preuves restent dans l'inventaire canonique et les briefs.

## Mesurer le bon espace

Une résolution de moniteur n'est pas la taille disponible pour une page. Distinguer : résolution physique, zone de travail Windows hors barre des tâches, rectangle extérieur de fenêtre, zone cliente, viewport egui et rectangle local du composant. Retrancher une décoration uniquement si elle appartient encore au rectangle considéré. Le rail, les docks, séparateurs, marges et barres de défilement consomment ensuite cet espace.

Dans egui, les points logiques et les pixels physiques sont distincts. La documentation 0.33.3 définit `pixels_per_point = zoom_factor × native_pixels_per_point`. Relever les valeurs effectivement reçues par le viewport; ne pas supposer que le pourcentage Windows décrit aussi le zoom applicatif.

Pour un même rectangle : `taille physique = taille logique × pixels_per_point`. Par exemple, un rectangle physique de 1920 × 1080 avec un facteur effectif de 1,5 représente environ 1280 × 720 points, avant toute soustraction non déjà prise en compte. Inversement, un écran 4K à 200 % n'offre pas automatiquement davantage d'espace logique qu'un Full HD à 100 %. Ces exemples sont des calculs, pas des observations de Track Content.

Choisir la composition depuis le rectangle local disponible. `Context::content_rect` ne soustrait pas à lui seul les rails et docks de l'application. Dans un parent borné, examiner `ui.available_width()` et la hauteur restante après allocation des panneaux. Éviter d'utiliser la largeur du moniteur, une ancienne dimension persistée ou une largeur non bornée de ScrollArea pour décider du nombre de colonnes.

## Concevoir des transformations, pas une réduction uniforme

Pour les rangées d'icônes, menus longs et zones comparables à une largeur mobile, suivre [Navigation et actions compactes](compact-navigation-and-actions.md), qui possède les critères de priorisation, de débordement et de charge cognitive.

Pour chaque groupe, préciser sa largeur minimale lisible, sa croissance autorisée, son comportement au manque de place et l'accès aux actions. Privilégier les transformations utiles au travail :

| Élément | Variante avec espace réduit | Variante avec espace supplémentaire |
| --- | --- | --- |
| Formulaire | Libellés et champs empilés, groupes lisibles | Largeur de lecture plafonnée; groupes liés côte à côte |
| Liste et détail | Sélection puis détail identifiable, si ce parcours est autorisé | Deux zones avec proportions et bornes explicites |
| Cartes | Moins de colonnes, puis une colonne | Colonnes calculées depuis une largeur minimale utile |
| Commandes | Rangées réorganisées ou menu secondaire nommé | Actions secondaires plus visibles sans concurrencer la principale |
| Tableau ou timeline | Défilement horizontal local si l'alignement est essentiel | Colonnes adaptées et espace utile, sans distordre les données |
| Menu flottant | Position ajustée, hauteur limitée et choix accessibles | Ancrage au déclencheur conservé |
| Prévisualisation média | Ratio conservé, cadrage explicite | Agrandissement utile sans étirement |

Rendre l'accès conservé identifiable : un bouton caché sans remplacement n'est pas une adaptation. Un nouveau menu, un détail exclusif ou un dock fermé automatiquement modifie l'interaction et doit être proposé explicitement si le produit ne le fait pas déjà. Ne pas déplacer une commande sous le pointeur ou supprimer le champ qui possède le focus au milieu d'une saisie.

Les seuils se déduisent du contenu. Pour deux colonnes, estimer `minimum gauche + minimum droite + espacement`, puis contrôler avec les libellés, champs et boutons réels. Pour une grille homogène bornée, une estimation initiale est `n = max(1, floor((largeur utile + écart) / (largeur minimale carte + écart)))`; vérifier ensuite que la plus petite carte et ses contenus tiennent effectivement. Ces calculs ne remplacent pas les contraintes du composant.

Ne pas importer automatiquement les seuils « mobile/tablette/desktop » d'un site Web. Une fenêtre sur un grand écran peut être étroite. Examiner aussi les points immédiatement avant, sur et après chaque seuil, dans les deux sens du redimensionnement. Si une oscillation apparaît, rechercher notamment une largeur modifiée par la scrollbar ou par la variante choisie; stabiliser la mesure avant d'ajouter une marge d'hystérésis explicite.

## Traiter la hauteur et les extrêmes

Une page peut être assez large et trop basse, notamment en partage d'écran ou avec un panneau inférieur. Définir le propriétaire du défilement et l'accès au bas du formulaire. Éviter les ScrollArea imbriquées sans raison claire et les boutons fixés qui recouvrent les derniers champs. Examiner erreurs sur plusieurs lignes, listes longues, navigation clavier jusqu'au dernier élément et remontée vers l'état concerné.

Sur un écran ultralarge, plafonner la largeur de lecture et utiliser l'espace pour une comparaison ou un aperçu réellement utile; ne pas étirer les champs, les paragraphes et les cartes jusqu'aux bords. En portrait, réorganiser selon le contenu et la largeur utile plutôt que traiter l'orientation comme un autre produit. Avec des noms et chemins longs, préciser où revenir à la ligne, où tronquer et comment accéder au texte complet. Ne pas réduire la police pour faire tenir une composition inadéquate.

Lire les bornes de fenêtre déclarées avant de proposer des variantes. Le minimum configuré dans le code est un constat technique, pas une preuve d'utilisabilité à cette taille. Vérifier qu'il tient sur la zone de travail des configurations visées, à leur facteur effectif. Une nouvelle taille minimale doit être justifiée par les tâches et confrontée aux écrans cibles; ne pas masquer une page qui déborde en augmentant simplement cette borne.

## Plusieurs moniteurs et DPI dynamiques

Étudier le déplacement entre écrans de densités différentes, la maximisation/restauration, l'ancrage Windows, le débranchement d'un écran et la reprise d'une disposition enregistrée. Ces événements ne sont pas équivalents à redimensionner un PNG.

- Relever le moniteur et le viewport concernés, leur facteur effectif, leur rectangle et l'unité de chaque API. Une position dans le bureau virtuel peut être négative; ne pas ramener arbitrairement toutes les coordonnées à zéro.
- Pour restaurer une fenêtre, comparer son rectangle à la zone de travail d'un moniteur encore présent. Garder barre de titre et commandes récupérables après changement de configuration. Ne pas réutiliser une position physique persistée avec une autre échelle sans connaître le contrat de stockage.
- Recalculer les mesures dépendantes de l'échelle lors d'un changement effectif; distinguer valeurs logiques stables et caches physiques à invalider. Vérifier netteté du texte/icônes et correspondance entre pixels peints et zones de clic.
- Contrôler menus, dialogues et fenêtres secondaires sur le bon écran, près du déclencheur et dans la zone disponible. Leur placement doit suivre le propriétaire; l'écran principal n'est pas nécessairement celui de l'action.
- Vérifier le mode DPI du processus et l'intégration eframe/winit avant tout correctif Win32. Ne pas ajouter un gestionnaire DPI ou forcer un facteur global qui ferait concurrence à l'intégration existante.

Le shell egui, l'enfant CEF et la WebView2 n'emploient pas nécessairement les mêmes unités ni la même origine. Documenter les conversions aux frontières : points egui, pixels clients/écran et pixels CSS. Le zoom Web et `devicePixelRatio` ne sont pas des substituts directs au facteur de la fenêtre native. Éviter d'appliquer deux fois le facteur d'échelle. Tester alignement, clipping, focus et correspondance des clics après déplacement et redimensionnement; une capture egui sans pixels de l'enfant ne suffit pas. Respecter le contrat de placement des surfaces, sans déplacer directement un HWND depuis la conception UI.

## Construire une couverture proportionnée

Choisir une matrice à partir des écrans et usages visés, en distinguant dimensions de moniteur et dimensions clientes. Les cas ci-dessous sont des configurations proposées à adapter, pas une liste de supports déjà qualifiés :

| Cas | Variation à documenter | Ce qu'on cherche |
| --- | --- | --- |
| Portable courant | 1366 × 768 ou 1920 × 1080 physiques, échelle pertinente | Hauteur utile réelle, minimum de fenêtre et accès aux actions |
| Haute densité | 2560 × 1440 à 150 % ou 3840 × 2160 à 200 % | Conversion logique, netteté et lisibilité |
| Fenêtre partagée | Moitié/quart d'écran si supporté, dock droit ou bas ouvert | Largeur/hauteur locales, repli et défilement |
| Portrait/ultralarge | Rectangle client étroit/haut ou très large | Ordre de lecture, largeur plafonnée et ratio média |
| Transition entre moniteurs | Facteurs distincts, puis retour | Géométrie, alignement enfant natif et précision des clics |
| Écran retiré | Restaurer une fenêtre et ouvrir un dialogue | Accessibilité des fenêtres et positions persistées |
| Seuil de layout | Juste sous, sur et au-dessus du seuil | Aucune oscillation, perte de focus ou commande masquée |

Croiser les cas les plus risqués avec les états réels : liste vide/chargée, texte français long, erreur, champ actif et opération en cours. Ne pas multiplier mécaniquement toutes les combinaisons; couvrir chaque règle de transformation et chaque frontière d'unité. Une configuration non prise en charge doit être signalée, pas déclarée réussie par extrapolation.

Pour chaque cas consigner : écran et état, build, dimensions physiques du rectangle capturé, dimensions logiques du viewport et de la zone utile, facteur Windows, facteur effectif egui/zoom si disponible, panneaux, résultat attendu, preuve et statut. Marquer une valeur inaccessible comme inconnue. Différencier une simulation de facteur et un déplacement réel entre moniteurs.

Une maquette doit montrer chaque composition matériellement différente de la portée demandée. Une fiche de décision précise pour chaque groupe : seuil et unité, disposition de chaque côté, priorités de croissance, accès aux commandes et conservation de saisie/sélection/défilement. Pendant l'implémentation, examiner le redimensionnement continu dans les deux sens : des captures aux extrémités peuvent manquer une rupture intermédiaire. Arrêter le repaint inutile après stabilisation et ne pas attribuer de fluidité mesurée à une simple lecture du code.

## Sources primaires

Consultées le 24 octobre 2026; les principes Windows/XAML sont adaptés au contexte Rust, sans prescrire un changement de framework.

- [Windows — Responsive design techniques](https://learn.microsoft.com/en-us/windows/apps/design/layout/responsive-design) : repositionnement, reflow et adaptation des compositions.
- [Windows — High DPI desktop application development](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows) : changement dynamique d'échelle et moniteurs de densités différentes.
- [Windows — Multiple Monitor System Metrics](https://learn.microsoft.com/en-us/windows/win32/gdi/multiple-monitor-system-metrics) : bureau virtuel et géométrie des moniteurs.
- [egui 0.33.3 — Context](https://docs.rs/egui/0.33.3/egui/struct.Context.html) : `pixels_per_point`, `native_pixels_per_point`, `zoom_factor`, `content_rect`. Vérifier la version réellement utilisée avant implémentation.
