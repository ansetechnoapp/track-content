# Bascule du panneau Projets au survol — 30 octobre 2026

## Intention et périmètre

Depuis **Studio de montage**, l’utilisateur pointe la bascule située avant **Fichier** pour afficher temporairement le panneau Projets, puis déplace le pointeur vers le panneau afin d’y choisir ou rechercher un projet. Un clic garde le panneau ouvert; un autre clic le ferme. Le changement concerne le shell natif Windows et le panneau partagé de 260 points egui.

La capture de référence du 30 octobre montre **Timeline**, le panneau Projets ouvert, un projet et une timeline de fixture synthétique. Elle sert à vérifier le shell et la position du contrôle; les titres et médias du fixture ne sont pas des données utilisateur.

## État du code avant implémentation

- `app_state.rs::ShellState::project_panel_open` est un booléen d’affichage, initialisé à `true`.
- `project_selector_ui.rs::project_panel_toggle_button` choisit l’icône et l’infobulle selon cet état, puis ne renvoie que `clicked()`.
- `shell_ui.rs::window_titlebar` inverse le booléen au clic. Aucun changement d’état au survol n’est présent.
- `project_selector_ui.rs::active_project_sidebar` ne dessine le `SidePanel::left` que lorsque le booléen est vrai; sa largeur est fixe à 260 points.
- Dans **Studio de montage**, l’entrée en disposition compacte ferme actuellement Projets sous le seuil de 1510 points quand le dock droit est visible. Le panneau ne se rouvre pas simplement parce que la fenêtre s’élargit.

La capture baseline [1600 × 900](baseline/studio-timeline-1600x900.png) a été prise avant modification de code depuis le bundle `8888ee1c565b7437240616feb4b003104564b1c3c584667fa6c1690a310929e1`, construit le 30 octobre à 10:04 UTC. L’exécutable avait le SHA-256 `d0e162e73c5f93c33d5d4eb80f4f2d92b7a9603cc80473ba605d82068256851e`. Le snapshot du binaire correspond au code observé : le bouton vert précède **Fichier**, le panneau apparaît à gauche et garde la recherche, le titre actif, le projet sélectionné, le lecteur et la timeline. La capture utilise une fenêtre diagnostique isolée; elle n’inclut ni le profil ni le projet de l’utilisateur.

La capture [1280 × 820](baseline/studio-timeline-1280x820.png) est également issue de ce bundle et du même fixture. Son dock droit est fermé; elle ne déclenche donc pas la règle de disposition compacte et ne sert pas de preuve de ce seuil.

## Spécification proposée et retenue

La proposition conserve les couleurs, la géométrie, les contrôles et les libellés de l’interface existante. Les annotations de la maquette ne font pas partie du produit.

![Maquette déterministe du survol et du clic](proposal/interaction-1600x1140.png)

- **Survol :** l’entrée du pointeur sur la bascule ouvre le panneau immédiatement. L’ouverture reste temporaire tant qu’aucun clic ne l’a maintenue.
- **Trajet vers le panneau :** le panneau reste ouvert quand le pointeur quitte la bascule. Il se referme après 180 ms hors des deux zones; ce délai laisse le temps de traverser l’espace entre le bandeau et le panneau.
- **Clic sur une ouverture temporaire :** épingle le panneau ouvert. Il reste visible même lorsque le pointeur quitte la bascule et le panneau.
- **Clic sur une ouverture épinglée :** ferme le panneau. Pour éviter qu’il se rouvre sous le pointeur resté sur la bascule, le survol est ignoré jusqu’à ce que le pointeur quitte ce contrôle; un nouveau passage pourra ensuite l’ouvrir.
- **Clavier :** le contrôle garde son activation clavier; le nom accessible suit l’action courante (**Afficher le panneau Projets** / **Masquer le panneau Projets**).
- **Démarrage et responsivité :** le panneau reste ouvert au démarrage comme dans l’état existant. L’entrée en disposition compacte du Studio conserve son repli; ce repli enlève aussi l’épinglage et neutralise le survol jusqu’à la sortie de la bascule si le pointeur y est encore. La seule augmentation de largeur ne rouvre pas le panneau. Un survol ultérieur de la bascule peut toutefois l’ouvrir temporairement.
- **Mouvement :** ouverture et repli de layout immédiats; le délai de 180 ms est une garde de fermeture, pas une animation.

## Revue de la maquette

Le panneau, le titre **PROJETS**, la recherche, le projet actif, la ligne sélectionnée, les menus **Fichier / Modifier / Affichage / Aide**, les onglets et la timeline correspondent aux éléments visibles dans le snapshot et au code préexistant. Aucun contrôle ni état métier n’est ajouté. Le repère orange souligne le contrôle existant; le contour vert décrit la zone de maintien proposée. Les trois cartes en pied de page exposent les états et leurs transitions, sans simuler un rendu ou une animation non implémentés.

## Implémentation et validation — 30 octobre 2026

`project_selector_ui.rs::ProjectPanelInteraction` porte désormais l’épinglage, la suppression temporaire du survol après fermeture et le délai de 180 ms. `shell_ui.rs` observe la bascule de la barre de titre, puis évalue la présence du pointeur dans le contrôle ou le rectangle réel du `SidePanel`. Les changements d’état demandent un nouveau frame pour actualiser l’icône accessible et peindre la fermeture différée. L’entrée en disposition compacte retire aussi l’épinglage et neutralise le survol tant que le pointeur n’a pas quitté la bascule. L’état initial ouvert est conservé.

Le contrôle publie **Afficher le panneau Projets** ou **Masquer le panneau Projets** au lecteur d’écran; son activation clavier et son clic passent par le même bouton egui existant.

La compilation diagnostique `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` a été lancée après l’implémentation, mais Cargo s’arrête sur une incohérence présente dans le travail local hors de ces trois modules : `editing_studio_composition_ui.rs` appelle `share_mode_icon_button` avec 10 arguments, tandis que `agent_context_share/share_menu.rs` en déclare 7. Les fichiers concernés étaient déjà modifiés/non suivis et n’ont pas été altérés ici. Aucun bundle post-implémentation ni capture du nouveau rendu n’a donc pu être produit; les seules captures disponibles sont la baseline pré-implémentation et la maquette. `rustfmt --check` sur `project_selector_ui.rs`, `app_state.rs` et `shell_ui.rs`, ainsi que `git diff --check`, passent. Aucun test automatisé n’a été lancé.
