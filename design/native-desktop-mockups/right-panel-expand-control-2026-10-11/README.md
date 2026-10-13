# Déplacer la commande d’agrandissement — 11 octobre 2026

## Demande et portée

Déplacer l’icône indiquée par la flèche bleue vers le coin supérieur droit indiqué par la flèche rouge. Le contrôle concerné est l’action d’agrandissement du panneau latéral droit dans l’en-tête qui contient « Infos projet », « Terminal » et « + ».

Seule la position de cette action change. Sa disponibilité, son icône en mode normal/agrandi, ses infobulles et son action restent identiques. Les onglets, leur contenu, le projet actif et les autres panneaux ne changent pas.

## Capture de référence et comparaison au code

![Capture live avant modification](baseline-live.png)

Capture faite le 11 octobre 2026 depuis la fenêtre visible du processus Track Content Desktop PID `14756`, lancé depuis `native/track-content-desktop/target/debug/track-content-desktop.exe`. Taille de la fenêtre : 1936 × 1044 px. Écran « Accueil agents », projet actif « La discipline bat la motivation », onglets « Infos projet » et « Terminal », puis « + ».

La capture montre le contrôle à droite de « + ». Le code correspondant est `src/app/shell_ui.rs::render_right_panel` : le contrôle `Icon::FocusPanel`/`Icon::RestorePanel` est dessiné en dernier dans le même `ui.horizontal_wrapped` que les onglets. Sa garde, ses infobulles et son effet sur `right_panel_focused` sont propres à ce contrôle. L’image et le code concordent sur son emplacement et son état; le binaire capturé vient du dépôt courant.

## Maquette pré-code

![Maquette avant modification du code](proposed-before-code.png)

Cette image raster déterministe reprend la capture live complète. Elle déplace uniquement le glyphe rendu du contrôle jusqu’au bord droit de la rangée, dans l’espace libre aligné sur le séparateur du panneau. La taille, la couleur, les pixels antialiasés, le contenu et les données visibles sont repris de la capture. Le script reproductible est [make_mockup.py](make_mockup.py).

### Spécification

- Garder le contrôle dans la même rangée que les onglets et le menu « + ».
- L’aligner au bord intérieur droit du panneau, à l’opposé des onglets.
- Conserver sa cible de 28 × 26 points, son icône Focus/Restore, sa garde d’activation, ses infobulles et sa logique.
- Les onglets et le menu « + » restent groupés à gauche et gardent le comportement actuel.
- Quand la largeur manque, l’action reste visible et atteignable; aucun onglet ne doit recouvrir le bouton.
- Le contrôle n’apparaît toujours que lorsque `right_panel_focus_control_enabled()` l’autorise.

## Revue après implémentation

Le contrôle est maintenant rendu par un helper commun au produit et au test de géométrie. Le test egui `focus_control_stays_at_panel_edge_without_overlapping_tabs_at_narrow_widths` réussit pour 260, 360, 520 et 840 px, dans les états agrandi et restauré, sur trois frames chacun. Il vérifie l’alignement au bord intérieur droit, l’absence de chevauchement avec `+`, la cible 28 × 26 et l’activation du bouton. La suite du binaire Desktop passe : 301 réussis, 1 ignoré.

Le build Release courant réussit (`cargo build --locked --manifest-path native/track-content-desktop/Cargo.toml --release --bin track-content-desktop --jobs 2`). Le test exact de géométrie est `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop focus_control_stays_at_panel_edge_without_overlapping_tabs_at_narrow_widths`.

La suite complète a aussi mis en évidence un test de migration qui inspectait les préférences avant normalisation, contrairement au chemin de chargement de `app_state`. Le test appelle maintenant `normalized()` après désérialisation; cette correction concerne uniquement sa fixture et ne change pas le comportement de production.

`cargo fmt --manifest-path native/track-content-desktop/Cargo.toml --all -- --check` et `git diff --check` réussissent.

La [capture du build modifié](release-review-projectless.png) vient d’une fenêtre Release à 1296 × 859 px, démarrée avec un profil temporaire isolé sous `work/gui-diagnostics/right-panel-control-review-2026-10-11/TrackContent/Desktop`. Elle montre l’accueil projectless. Comme aucun projet ni terminal n’est sélectionné, le panneau droit et son bouton sont masqués : cette capture confirme le rendu du shell compilé, mais ne permet pas de vérifier visuellement la nouvelle position du bouton. Le test egui confirme la géométrie sur plusieurs largeurs; la capture visuelle du bouton déplacé reste à faire dans un état où le panneau droit est ouvert.

Une première tentative de capture a affiché une fenêtre blanche parce que le chemin temporaire ne respectait pas le contrat vérifié par `desktop_data::root()` : il doit finir par `TrackContent/Desktop`. Le profil de revue a ensuite été relancé avec la structure correcte; la capture ci-dessus vient de cette seconde tentative.
