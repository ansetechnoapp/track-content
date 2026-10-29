# Spécification — sélecteur « Espace » dans le panneau Projets

## Écran et tâche

- **Surface :** shell natif Windows de Track Content Desktop.
- **Exemple observé :** Studio de montage avec le panneau Projets ouvert, projet actif **Expérience avec une bouteille Mirinda**, viewport 1920 × 1032 points à `pixels_per_point = 1`.
- **Tâche :** choisir une destination principale; retrouver le projet reste une tâche distincte dans le panneau Projets.
- **Entrée / action / résultat :** ouvrir le menu **Espace**, choisir **Atelier natif**, **Studio de montage** ou **Navigateur**, puis retrouver la destination sélectionnée dans l’interface. Les actions et messages existants sont conservés.

## Rendu demandé

1. Quand `project_panel_open` est vrai sous Windows, rendre l’appelant existant `primary_section_selector` dans le premier rang vertical de `active_project_sidebar`, au-dessus du rang **PROJETS / nombre**.
2. Garder le texte exact défini par l’écran actif, son indicateur de sélection, son chevron, le style et les options de `primary_section_selector`. Largeur existante : 210 points.
3. Ajouter un espacement inférieur de 8 points, puis le rang actuel **PROJETS / nombre**. Recherche, **PROJET ACTIF**, séparation et liste gardent leurs contrôles et ordre. Ils se décalent d’environ 36 points au total; aucune taille de police ou largeur de panneau n’est modifiée.
4. Quand le panneau est masqué ou replié automatiquement, ne rendre **Espace** nulle part sous Windows. L’utilisateur rouvre Projets avec le bouton de la barre de titre pour changer d’espace.
5. Dans **Navigateur** et **Outils web** Windows, ne rendre aucune instance Espace dans leur rangée supérieure. Le seul rendu Windows est celui de `active_project_sidebar` quand le panneau est ouvert; la navigation lancée depuis Projets garde le garde de départ de `/tools`.
6. Garder l’interface non-Windows inchangée. Ne pas modifier le sélecteur de projet, les noms de projet, l’ordre des onglets ou leurs actions.

## Dimensions et adaptation

- Panneau Projets : `PROJECT_SIDEBAR_WIDTH = 260` points.
- Marges horizontales existantes : 12 points de chaque côté; largeur utile nominale 236 points.
- Sélecteur : 210 points; garder ce libellé complet et ce contrôle sans réduire sa police.
- Rangée du sélecteur : hauteur mesurée sur le contrôle existant; ajouter 8 points avant le titre Projets. La proposition utilise environ 36 points verticaux.
- Sous la règle responsive existante (panneau fermé en disposition compacte), masquer le sélecteur Espace avec le panneau. Le bouton de titre reste disponible pour rouvrir Projets. Ne pas ouvrir le panneau automatiquement en élargissant la fenêtre.
- La liste de projets garde son `ScrollArea`. Le viewport central gagne la largeur libérée par le contrôle dans la barre des onglets tant que Projets est ouvert.

## Interactions et états

- Menu fermé, ouvert, actif, survol, focus clavier : employer le composant et l’état existants.
- Sélecteur ouvert dans le panneau : son menu reste dans la largeur du panneau; il peut temporairement masquer le titre/recherche sous son ancrage. Ne pas envoyer ce popup au viewport CEF comme une occlusion couvrant la page.
- Sélection pendant l’écran **Outils web** : garder les résultats d’autorisation /tools et le comportement de sauvegarde existants; ne pas permettre au déplacement de contourner `tools_departure_authorized`.
- Transition panneau ouvert/masqué : afficher Espace dans Projets à l’ouverture et le masquer à la fermeture, sans instance de repli. Le bouton de titre reste visible. Le toggle ferme l’état précédent via l’ID egui partagé.
- Aucun nouveau mouvement animé. Le rangement suit instantanément le changement d’état du panneau.

## Sources propriétaires

- `src/app/shell_ui.rs::primary_section_selector` — libellé, choix et activation.
- `src/app/shell_ui.rs::top_toolbar`, `tools_mode_bar`, `active_project_sidebar` — emplacement unique et routage des actions.
- `src/app/project_selector_ui.rs::active_project_sidebar` — composition du panneau et ordre de ses rangs.
- `src/app.rs::App::update` — propagation d’une demande de navigation depuis le panneau.

## Revue UX et contrôle après implémentation

**Décision :** garder **Espace** dans un rang dédié au-dessus de **PROJETS**. La navigation globale reste distincte de la sélection d’un projet, le libellé complet tient dans 236 points de contenu, et la barre d’onglets récupère la largeur du sélecteur quand Projets est ouvert.

**Trade-off :** le panneau perd environ 36 points de hauteur utile. La liste conserve son défilement vertical. Quand Projets est masqué, Espace n’est plus immédiatement accessible; il faut rouvrir le panneau avec le bouton de la barre de titre.

**Code actuel :** sous Windows, le seul rendu de `primary_section_selector` est dans `active_project_sidebar`, quand Projets est ouvert. `top_toolbar`, **Navigateur**, **Outils web** et `tab_bar` ne rendent pas Espace. Lorsque Projets est masqué, le sélecteur est absent de l’interface. Le toggle de la barre de titre reste l’accès pour rouvrir le panneau. Les plateformes non-Windows gardent leurs emplacements antérieurs.

**Build de la première implémentation (historique) :** `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` et le build correspondant passaient. SHA-256 du binaire debug de ce build : `09604C366C84EA62E1BF831D4595AFA57C43547B921158188BE0EEEDC66C4EFB`. Cette première version rétablissait Espace dans la barre quand Projets était masqué; elle ne représente pas la règle actuelle.

**Capture post-build du comportement retenu :** [Projets masqué, Espace absent — 1280 × 820](post-build/project-panel-hidden-no-selector-1280x820.png). Elle vient du bundle `311ae89c46e89fc0599abefed6eb10abcc8fa117058b112bcdadbecab4d7f19e`, SHA-256 exécutable `12b4ddbfee25a0a1c373f65f8007b6f9cb74a46c8eaba1a018d09e865cb016d3`, lancé dans un profil isolé. Cette capture du framebuffer egui confirme que la rangée supérieure n’affiche pas Espace quand Projets est masqué. Les anciennes images de Projets replié et de la rangée Outils web reflètent le premier comportement de repli; elles ne sont pas des preuves du code corrigé.

**État du profil et limites :** l’instance de capture isolée montre un contexte de projet diagnostique et un panneau Navigateur avec avertissement. L’image vérifie seulement la présence des onglets, l’absence du panneau Projets et l’absence d’Espace dans la rangée supérieure. Elle ne valide pas les données d’un projet utilisateur, le rendu enfant WebView2/CEF, l’ordre de tabulation, l’accessibilité clavier ni les autres DPI Windows.

**Revue indépendante du code :** l’unique appel Windows à `primary_section_selector` est dans le panneau Projets; les appels de la barre d’outils, de Navigateur, de la barre générique et de `tab_bar` ne rendent pas Espace sous Windows (`shell_ui.rs:1177–1181, 1689–1699, 1805–1818, 2039–2071, 2095–2119`; `project_selector_ui.rs:38–40`). L’audit statique confirme l’absence du sélecteur si le panneau est fermé. Il ne constitue pas une qualification de clic ou de navigation.

**Bundle utilisateur — 29 octobre :** le bundle corrigé `311ae89c46e89fc0599abefed6eb10abcc8fa117058b112bcdadbecab4d7f19e` est activé dans le raccourci du menu Démarrer; un redémarrage charge le code. La fenêtre utilisateur encore ouverte tourne sur le bundle `02435c4362757650b62649c5d98cc263b4f59c710859133b6e369fabd0784fec`. Elle n’a pas été relancée : le garde de fermeture de la page `/tools?tool=reuse` a expiré et confirme que le document reste ouvert avec récupération disponible. La fermeture forcée a été évitée. Le chargement dans la fenêtre utilisateur reste à faire après résolution de ce garde et relance normale.
