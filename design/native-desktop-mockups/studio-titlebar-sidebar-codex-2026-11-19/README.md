# Refonte Barre de titre, Suppression Sous-bandeau et Panneau Latéral Codex — 19 novembre 2026

## Demande et contexte utilisateur

L'utilisateur a demandé d'effectuer la refonte de l'interface du Studio de montage selon deux axes précis illustrés par des captures annotées et des captures de référence de l'application Codex :
1. **Déplacement des zones jaunes vers les zones rouges** :
   - **Titre du projet actif (Image 5)** : quitte le sous-bandeau du Studio pour se placer au centre de la barre de titre native.
   - **Actions Export & Disposition (Image 6)** : quittent l'extrémité droite du sous-bandeau pour rejoindre l'extrémité droite de la barre de titre native (à gauche des contrôles de fenêtre).
   - **Onglets des vues du Studio (Image 4)** : quittent le centre du sous-bandeau pour s'intégrer dans le panneau latéral gauche.
   - **Conséquence directe** : Le sous-bandeau intermédiaire entier disparaît, libérant environ 38 à 44 pixels verticaux au bénéfice du lecteur vidéo et de la timeline multipiste.
2. **Modernisation du panneau latéral gauche basée sur Codex (Images 1 & 2)** :
   - Abandon des gros blocs/cartes blancs rectangulaires avec doubles lignes de texte et bordures vertes criardes.
   - Introduction d'une hiérarchie fine :
     - Rail d'activité vertical fin à l'extrême gauche (icônes monochromes discrètes, point d'état, profil utilisateur en bas).
     - En-tête de panneau compact avec titre déroulant (`Track Content ▾` ou `Studio de montage ▾`), icône de notification cloche et loupe de recherche.
     - Bouton d'action proéminent `[+ Nouveau projet / montage]` en haut du panneau.
     - Section dédiée aux vues du Studio (déplacées du haut) avec sélection élégante en capsule sombre et accent cyan.
     - Sections pliables en accordéon avec chevrons : `Épinglés >`, `Projets ▾` (avec bouton d'ajout et options), `Récents >`.
     - Arborescence épurée des projets avec icônes de dossiers `📁`, troncature propre, sous-éléments indentés si applicable, et surbrillance discrète sur le projet actif.

---

## Confrontation Code existant / Capture de référence

| Élément | Dans la capture baseline (`track-content-baseline.png`) | Dans le code existant | Comportement visé dans la maquette |
|---|---|---|---|
| **Titre du projet actif** | À gauche sous la barre de titre : `"L'énigme de Chevaline : 8 minutes, 25 douilles, 0 ..."` | `studio_project_heading()` dans `src/app/editing_studio_ui.rs:224` | Centré dans `application-window-titlebar` (`src/app/shell_ui.rs:1378`), dans une capsule sobre avec chevron de sélection rapide. |
| **Bouton d'export** | À droite du sous-bandeau : bouton cyan `"Exporter la timeline"` | `composition_export_button()` dans `src/app/editing_studio_ui.rs:2724` | À droite dans `application-window-titlebar` à côté des utilitaires de fenêtre. |
| **Bouton visibilité vues** | À gauche du bouton export : icône `[≡]` | `studio_view_visibility_control()` dans `src/app/editing_studio_editor_ui.rs` | À droite dans `application-window-titlebar`, juste avant le bouton d'export. |
| **Onglets de vues** | 7 onglets au centre du sous-bandeau : Montage vidéo, Timeline, Texte, Audio, Visuels, Frame sélectionnée, Lecteur vidéo | `render_view_navigation()` dans `src/app/editing_studio_editor_ui.rs:742` | Intégrés dans la colonne latérale gauche en section `Vues du Studio`, avec capsule active `#282830` et accent cyan. |
| **Sous-bandeau supérieur** | Bandeau complet d'environ 40 px sous la barre de titre | Rendu inline dans `editing_studio_ui.rs:498` | **Supprimé**. Le lecteur vidéo et la timeline s'étendent immédiatement sous la barre de titre. |
| **Sélecteur d'espace** | Gros bouton vert encombrant `"Espace - Studio de montage ▾"` | `draw_global_workspace_selector()` dans `project_selector_ui.rs:196` | Remplacé par l'en-tête de panneau compact avec titre et chevron déroulant (style Codex). |
| **Liste des projets** | Gros boutons blancs/clairs `00000001\n0911` avec contour vert sur l'actif | `active_project_sidebar()` dans `project_selector_ui.rs:317` | Arborescence fine avec dossiers `📁`, sélection capsule sombre et points d'état discrets. |

---

## Fichiers de la maquette

- [mockup-proposal-1920x1080.svg](mockup-proposal-1920x1080.svg) : Source vectorielle complète de la maquette à l'échelle 1920 × 1080.
- [mockup-proposal-1920x1080.png](mockup-proposal-1920x1080.png) : Rendu PNG haute résolution de la maquette d'interface complète.
- [mockup-sidebar-focus.png](mockup-sidebar-focus.png) : Zoom détaillé sur le rail d'activité, la barre de titre et le nouveau panneau latéral.
- [implementation-spec.md](implementation-spec.md) : Spécification des tokens, dimensions, composants et états d'interaction pour l'implémentation egui.
