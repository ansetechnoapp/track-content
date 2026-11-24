# Spécification — Sidebar Option 1

## Page, état et preuves

- Surface : Track Content Desktop natif, `Screen::EditingStudio`, vue `Montage vidéo`, panneau Projets ouvert.
- État observé : projet réel « Maison dans la forêt », recherche fermée, panneau Projets replié à 15 projets, panneau droit masqué.
- Capture live pré-code : [baseline-live-studio-1920x1028.png](baseline-live-studio-1920x1028.png), 1920 × 1028 points, `pixels_per_point: 1`, SHA-256 `445f4b4e01b6b91e4eb2686ed039b80426df30b6fa2f4c020dec96ae060c9b79`.
- Build observé : `native/track-content-desktop/target/debug/track-content-desktop.exe`, SHA-256 `D01F5AA7B950C5BB05E90128082E330B080F909E8A7A4AE55889AE18D04E9E61`, démarré le 23 novembre à 22:43:19. Le source `project_selector_ui.rs` observé avait été modifié le même jour à 19:23:18; les positions visibles correspondent à son code courant.
- Source propriétaire : `native/track-content-desktop/src/app/project_selector_ui.rs::active_project_sidebar`; jetons de coque dans `studio_shell_theme.rs`; navigation appliquée par la coque existante.
- État initial dans le code et la capture : en-tête Studio de 56 px avec sélecteur et actions sur deux lignes, raccourcis globaux en trois rangées de texte de 31 px, CTA après les vues du Studio, liste Projets limitée par une réserve basse de 72 px.

## Layout cible

- Sidebar Studio : `SidePanel::exact_width(205.0)`; trait de cadre 1 point et marge intérieure horizontale 10 points. La largeur disponible mesurée par `ui.available_width()` dans le dock est 185 points.
- En-tête : une seule rangée fixe de 28 px. `Track Content ˅` reste à gauche; la cloche et la loupe restent deux boutons de 26 × 26 px alignés à droite avec 4 px d’écart.
- Recherche : conserve le bouton loupe, le champ de 28 px et son comportement. Quand elle est ouverte, le champ vient juste sous l’en-tête; le CTA suit le champ. La fermeture efface encore la requête.
- CTA : texte exact `Nouveau projet / montage`, largeur utile complète, hauteur 30 px et espacement supérieur de 6 px. Un seul appel le rend avant les destinations globales, sur les écrans Studio et hors Studio.
- Destinations globales : après 4 px, une seule rangée de quatre capsules de 43 × 26 px, espacées de 4 px et centrées dans les 185 px disponibles (0,5 px de marge logique de chaque côté). Le calcul `floor((185 − 3 × 4) / 4)` donne 43 px; les rectangles ont pour bords gauches x=11,5, 58,5, 105,5 et 152,5 dans la capture 1920 × 1028. Ordre : `Icon::Home`, `Icon::AgentScripts`, `Icon::Production`, `Icon::Settings`. L’ajout de `Scripts agents` a été conservé à la demande de l’utilisateur pendant l’audit; le calcul réduit donc les capsules par rapport aux ~57 px proposés pour trois destinations.
- Capsules : fonds et traits normaux issus des jetons existants; état actif avec `ACTIVE_CAPSULE_BG()` et liseré `ACCENT()`; survol avec `ROW_HOVER_BG()`. Icône 14 px. Les tooltips et noms accessibles sont `Accueil agents`, `Scripts agents`, `Nouvelle production`, `Paramètres`; `WidgetInfo::selected` publie l’état actif.
- Séparation : 4 px, séparateur, puis 4 px avant les vues du Studio.
- Les neuf destinations actuellement déclarées dans `STUDIO_VIEWS`, leur ordre et leur état actif, la navigation, l’accordéon Projets et les actions de projet restent ceux des modules existants. Le plan fourni parle de huit vues, mais la source en déclare neuf (dont **Lecteur vidéo**); aucune suppression n’étant demandée, elles sont toutes conservées. La réserve basse de 72 px disparaît puisque le CTA n’occupe plus le bas du panneau.

## Mapping et états

| Contrôle | Résultat conservé |
|---|---|
| `Track Content ˅` | Ouvre le sélecteur d’espace existant. |
| Cloche | Ouvre le centre de messages du Studio existant. |
| Loupe | Ouvre/ferme la recherche; le repli vide la requête. |
| `Nouveau projet / montage` | Ouvre le menu existant : projet complet, montage vide si un projet est actif, et Dossier & Prompts. |
| Capsule Accueil agents | Émet `ProjectSidebarRequest::NavigateTo(Screen::Home)`. |
| Capsule Scripts agents | Émet `ProjectSidebarRequest::NavigateTo(Screen::AgentScripts)`. |
| Capsule Nouvelle production | Émet `ProjectSidebarRequest::NavigateTo(Screen::Production)`. |
| Capsule Paramètres | Émet `ProjectSidebarRequest::NavigateTo(Screen::Settings)`. |

L’état actif est déterminé par `active_screen`; les icônes seules gardent un tooltip natif et un nom accessible. Aucun changement de route, de données ou de projet n’est introduit. Aucun mouvement n’est ajouté.

## Viewports et limites

- Proposition principale : vue Studio à 1920 × 1028, d’après la capture live; seul le panneau de gauche est recomposé.
- Proposition principale à 1920 × 1028 : [proposal-studio-1920x1028.png](proposal-studio-1920x1028.png), rendue sur la capture live pré-code. Contrôle compact à 1280 × 820 : [proposal-studio-1280x820.png](proposal-studio-1280x820.png), rendu sur la capture diagnostique de la même vue avec fixture synthétique; les baselines sont archivées dans `baseline-diagnostic-1920x1028/` et `baseline-diagnostic-1280x820/`.
- Le build diagnostique des deux baselines a pour SHA-256 `89435c3c3786719818610f7d7cfb7e6b1ef5433dca7099fdb7d0fd9df1b9baf3`; leurs manifestes confirment `fixtureRevisionUnchanged: true`. La fixture est un projet synthétique sans média ni brouillon réel. Son long titre/identifiant provoque un chevauchement dans la rangée de projet; il s’agit d’un artefact de fixture visible avant la refonte, hors géométrie des contrôles modifiés.
- Les captures finales à [1920 × 1028](post-audit-final-4capsules-1920x1028-sidebar-open/editing-studio-montage-video.png) et [1280 × 820](post-audit-final-4capsules-1280x820-sidebar-open/editing-studio-montage-video.png) sont issues du même build diagnostique. Elles montrent l’en-tête sur une ligne, le CTA, les quatre capsules, les neuf destinations du Studio et la section Projets. Elles ne prouvent pas les clics, le focus clavier, la fermeture de recherche, le rognage de menu ni le DPI physique. Les tooltips, la sélection accessible et le mapping de navigation sont des faits de code.
- Le dessin d’icônes et les couleurs reprennent les formes et jetons du thème clair observé. Les jetons restent dynamiques en mode sombre dans le code. La ligne projet de la fixture synthétique présente un chevauchement identique à la baseline; le centre montre un aperçu de préparation et des sources manquantes, hors périmètre.
