# Rail de navigation à icônes — 8 octobre 2026

## Écran et état

- **Écran :** Accueil agents dans Track Content Desktop, shell natif egui.
- **Viewport :** 1440 × 900 points, correspondant à la capture de référence [`home-current.png`](home-current.png).
- **État illustré :** Accueil actif; le pointeur survole Projets et l’infobulle `Projets` est visible.
- **Base visuelle :** capture du build précédant cette modification. Elle montre les libellés actuels du rail; le SVG masque ces libellés et compose l’état proposé.
- **Maquette :** [`../native/navigation-rail-icons.svg`](../native/navigation-rail-icons.svg).

## Décision demandée

Garder uniquement les icônes dans le rail vertical. Au survol d’une icône, afficher son nom complet dans une infobulle française. Le clic garde la navigation vers la même destination. Le panneau de navigation voisin reste textuel et inchangé; les onglets, menus et contenu de l’écran ne changent pas.

| Ordre | Icône | Libellé de l’infobulle | Action existante |
|---:|---|---|---|
| 1 | Maison | `Accueil agents` | Ouvrir l’accueil |
| 2 | Dossier | `Projets` | Ouvrir les projets |
| 3 | Import | `Importer les projets` | Ouvrir l’import |
| 4 | Production | `Nouvelle production` | Préparer une production |
| 5 | Horloge | `Opérations et résultats` | Ouvrir l’historique |
| 6 | Fenêtre d’outil | `Outils web` | Ouvrir l’espace Outils web |
| 7 | Engrenage, après le séparateur | `Paramètres` | Ouvrir les paramètres |

`/tools` reste un détail de route; il n’est pas inclus dans le nom destiné à l’utilisateur. L’état sélectionné reste indiqué par le fond bleu pâle et l’icône bleue. Le survol reçoit un fond discret et l’infobulle.

## Spécification visuelle

- Conserver la largeur du rail à 76 points et sa séparation avec le panneau voisin.
- Utiliser une cible carrée de 48 × 48 points, avec une icône centrée d’environ 20 × 20 points.
- Garder l’ordre des six destinations principales, le séparateur et Paramètres.
- Supprimer le texte permanent sous les icônes; ne pas compacter ni renommer le panneau voisin.
- Rendre le libellé au survol via l’infobulle egui et l’exposer comme nom accessible du bouton. Garder un contour visible au focus clavier. La proposition n’ajoute ni animation ni nouvelle destination.

## Propriété du code et revue

- [`src/shell_icons.rs`](../../../../native/track-content-desktop/src/shell_icons.rs), fonction `rail_button` : dimensions, dessin de l’icône et infobulle.
- [`src/app/shell_ui.rs`](../../../../native/track-content-desktop/src/app/shell_ui.rs), fonction `navigation_rail` : ordre, destinations et libellés.
- La capture fournie par l’utilisateur et `home-current.png` montrent l’ancien état avec textes. Le SVG est une maquette; il ne prouve pas le rendu de la build modifiée.

### Audit du 8 octobre 2026

- Le parcours de clic conserve le routeur et l’ordre d’origine. Aucun texte de destination n’est peint en permanence dans le rail.
- La revue a repéré que `Button::new("")` n’exposait pas de nom aux technologies d’assistance; le bouton reçoit maintenant le libellé via `WidgetInfo::labeled`. Un contour de focus clavier a également été ajouté pour les destinations non sélectionnées.
- `rustfmt --edition 2024 --check --config skip_children=true` passe sur `src/app/shell_ui.rs` et `src/shell_icons.rs`; le contrôle `git diff --check` ciblé passe.
- Le build `gui-diagnostics` n’a pas démarré : le scheduler a refusé le bail après huit minutes d’attente parce que `desktop-package-build` détenait toujours `cargo-target:native-track-content-desktop`. Aucun PNG post-modification n’a donc été capturé. La maquette ci-dessus est une composition visuelle, pas une preuve du rendu runtime.
