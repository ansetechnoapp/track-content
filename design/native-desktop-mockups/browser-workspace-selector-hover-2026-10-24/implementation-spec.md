# Spécification — sélecteur partagé des surfaces Navigateur

## Portée

Remplacer la navigation statique entre **Navigateur**, **Outils web** et **HyperFrames Studio** dans les trois rails actuels. Ne pas modifier le sélecteur global **Espace / projet**, les profils CEF, les commandes de page, les sessions Web ou les états métier des pages.

Les propriétaires source sont `src/sites.rs::browser_workspace_surface_picker`, `src/sites/browser_tab_rail.rs` pour le rail principal du Navigateur et `src/app/shell_ui.rs::browser_workspace_screen` pour Outils et HyperFrames. La sélection existante passe par `open_or_focus_tab(WorkspaceTab::browser(surface))`.

## Contrôle replié

- Position : première entrée du rail interne dans chacune des trois vues.
- Icône : `Icon::Browser`, `Icon::Tools` ou `Icon::Play` selon la surface active.
- Texte, exact : `Navigateur`, `Outils web` ou `HyperFrames Studio`.
- Afficher un chevron et un état de survol visible. Le bouton reste présent quand le menu est fermé. Mesurer la largeur avant d’afficher le nom complet; utiliser une forme courte et une info-bulle nommée si l’espace manque, puis une icône seule dans un rail de 44 points.
- Garder les espacements adaptés à la largeur disponible du rail (`196 pt` environ dans Navigateur, `180 pt` environ dans Outils/HyperFrames à la fenêtre de référence).

## Menu ouvert

Ouverture par survol du bouton. Ancrer le menu juste sous le bouton, au premier plan, à largeur égale à celle du contrôle avec la marge visuelle du menu. Garder le menu ouvert tant que le pointeur est dans le bouton ou dans l’emprise du menu. Il se ferme au frame suivant après sortie de toute cette zone. Ne pas mémoriser un état ouvert après la sortie du pointeur. Dans un rail compact, présenter les trois icônes dans le rail étroit et garder leurs noms/descriptions dans les info-bulles et le tree accessible.

Le même contrôle accepte aussi le focus clavier, ouvre sur Entrée/Espace et garde le menu pendant que le focus parcourt les entrées. Échapper ferme le menu même si le pointeur est resté dessus; il ne se rouvre qu’après la sortie puis le retour du pointeur. Décrire le déclencheur comme sélecteur et chaque choix par son nom complet; indiquer la sélection courante dans les métadonnées du choix.

Options, dans cet ordre et avec ces sous-titres existants :

1. `Navigateur` — `Web et sessions` — icône `Browser`.
2. `Outils web` — `Production web` — icône `Tools`.
3. `HyperFrames Studio` — `Composition vidéo` — icône `Play`.

Afficher l’option active avec les couleurs de sélection du thème courant. Les autres options restent cliquables et montrent leur état de survol. Garder la description existante comme infobulle de chaque option. Au clic, appeler le routage existant; ne pas créer de destination de premier niveau supplémentaire.

## Effets de navigation à préserver

- Outils → une autre surface passe par la préparation de sortie `/tools` et attend son reçu `saved` quand nécessaire. Tant que la sauvegarde est en attente, garder le message existant **Enregistrement de /tools avant la bascule…**.
- HyperFrames s’ouvre avec le contrôle **Démarrer** existant. Le sélecteur ne démarre pas le serveur et ne crée pas d’espace.
- Navigateur conserve ses sessions et onglets; ils deviennent visibles sous la séparation du rail quand le menu est fermé.
- L’overlay Sessions/Onglets du panneau droit garde son en-tête d’identité s’il n’a pas de `active_surface`; il ne reçoit pas ce sélecteur plein rail.

## Motion et états

- Déclencheur : le pointeur entre dans le bouton.
- But : révéler les trois destinations sans garder une liste permanente dans le rail.
- Élément affecté : le menu flottant sous le bouton, plus le retour visuel de survol du bouton et des choix.
- Durée : ouverture et fermeture au prochain frame egui; aucune interpolation ni animation ajoutée.
- État final : bouton seul après sortie du pointeur; bouton + trois options tant que le pointeur reste sur l’un ou l’autre.

## Critères d’acceptation

1. Le même composant apparaît au même endroit dans Navigateur, Outils web et HyperFrames Studio.
2. Au repos, Navigateur ne montre plus **SOURCES**, **Navigateur intégré** ni la liste permanente **ESPACES**; les rails Outils/HyperFrames n’affichent plus la liste fixe.
3. Le pointeur au-dessus du bouton ouvre le menu; le passage du bouton au menu ne le ferme pas; la sortie du menu le ferme.
4. Chacun des trois choix route vers sa surface et garde les profils et gardes de transition actuels.
5. Vérifier captures post-build avec le menu fermé et ouvert pour les trois surfaces. Les captures egui ne comptent pas comme preuve des pixels ou du rendu CEF.

## Résultat

Le build final avec `gui-diagnostics` réussit. Les six captures à `1920 × 1032` montrent les trois états repliés et ouverts; l’état ouvert place le pointeur synthétique sur le déclencheur. Une revue de code a confirmé les chemins de routage, la garde de sauvegarde Outils, l’accès clavier et le maintien du menu dans la zone; une revue visuelle distincte confirme le contraste corrigé et l’absence de texte tronqué dans les menus larges. Le rail compact n’est pas capturé visuellement. Les captures ne prouvent pas le mouvement réel du pointeur de déclencheur au menu, le clic utilisateur ni les pixels CEF. Le harnais diagnostique a sauvegardé les PNG puis rapporté un délai de fermeture. Aucun test automatisé n’a été lancé.
