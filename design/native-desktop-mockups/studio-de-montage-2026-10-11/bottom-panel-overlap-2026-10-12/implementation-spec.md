# Studio de montage — panneau inférieur visible

**État visé :** 1275 × 844, projet actif « La discipline bat la motivation », aucun rendu sélectionné, panneau partagé « Accueil » ouvert en bas. La capture de l’utilisateur sert de référence de l’état fautif; le second visuel montre le Studio quand le panneau partagé est masqué.

![Mockup déterministe de l’état Studio avec panneau inférieur](studio-work-panel-no-overlap-1275x844.png)

## Constat comparé au code

La capture fautive fournie par l’utilisateur montre le panneau Accueil qui commence à y≈246 pendant que le lecteur noir du Studio descend jusqu’à y≈310. La capture d’un Studio sans panneau montre l’état vide et les commandes attendues. Le build exact des captures fournies n’est pas identifié.

Dans le code actuel, `render_work_panel` (`native/track-content-desktop/src/app/work_panel_ui.rs`) peut laisser seulement 180 px au contenu central, même sur l’écran Studio. `editing_studio_screen` (`native/track-content-desktop/src/app/editing_studio_ui.rs`) force ensuite ses colonnes à au moins 220 px, tandis que `reader_ui` réserve aussi un lecteur et une timeline de taille minimale. Le panneau inférieur peut donc empiéter sur la zone de revue quand il est grand.

La capture Studio sans panneau confirme que l’état vide, le projet actif et les commandes de revue sont cohérents lorsque l’espace central garde sa hauteur. Les captures de la suite avec Terminal en bas montrent aussi un panneau correctement séparé quand il reste environ 240 px de hauteur.

## Correction proposée

- Quand le Studio utilise le panneau inférieur, plafonner celui-ci pour conserver environ 590 px au Studio, y compris son en-tête et la timeline. Appliquer la même limite au mode agrandi afin que le bouton de focus ne puisse pas réintroduire le chevauchement.
- Sur les autres écrans, garder la limite actuelle.
- Laisser le Studio mesurer l’espace vertical réellement alloué au lieu d’imposer une hauteur artificielle minimale.
- Quand la timeline dispose de moins de 180 px, réduire sa zone de tracé pour garder son en-tête, son aide et sa bordure dans la hauteur allouée.
- Quand aucun commentaire n’existe, ne pas étirer la liste vide sur tout le panneau; garder « Demande groupée » et son état désactivé visibles.
- Garder les libellés, la sélection du projet, l’état vide, les commandes et les actions existants.

## Vérification du mockup

Le mockup a été dessiné de façon déterministe avec les libellés exacts observés dans les captures et le code. Il conserve les deux zones présentes dans la capture fautive et déplace la limite du panneau partagé sous le lecteur et la timeline. Aucun rendu, commentaire ou donnée de projet fictifs ne sont ajoutés.
