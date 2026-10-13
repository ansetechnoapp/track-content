# Retrait du raccourci Bibliothèque supérieur — 11 octobre 2026

## Demande et périmètre

La capture fournie montre une flèche rouge pointant vers l’icône Navigation située après « Outils web » dans la barre supérieure du shell natif. Dans `native/track-content-desktop/src/app/shell_ui.rs`, ce bouton appelle `toggle_navigation_panel()` pour ouvrir ou fermer la Bibliothèque.

La demande porte sur cette icône de la barre supérieure. La commande Bibliothèque reste disponible avec la même icône et la même action en première position du rail gauche; le menu `Affichage` conserve aussi sa commande pour ouvrir ou fermer la bibliothèque. Le menu « + » du panneau commun est un contrôle distinct.

## Capture de référence et comparaison au code

La capture de référence est celle jointe par l’utilisateur. Elle montre la barre supérieure de l’Atelier natif et la barre latérale, avec le raccourci Navigation visé. La source courante `shell_ui.rs` place les boutons Contexte et Navigation avant les libellés « Outils web » et « Atelier natif » dans une disposition de droite à gauche; l’ordre rendu correspond à la capture. `navigation_rail()` conserve un accès « Bibliothèque des modules et ressources » en première position, et le menu `Affichage` garde l’action correspondante.

## Maquette ciblée avant code

![Extrait schématique de la barre supérieure après retrait du raccourci](proposed-toolbar-preview.png)

Le fichier source éditable est [`proposed-toolbar.svg`](proposed-toolbar.svg).

L’image est un SVG déterministe, limité au cadre natif, aux menus, aux onglets et aux contrôles supérieurs concernés. Elle reprend les libellés visibles de la capture et montre Contexte, Panneau et Terminal conservés. Le bouton Navigation supérieur est absent; l’accès dans le rail est décrit ci-dessus et n’est pas dessiné dans ce recadrage. Le menu « + » du panneau est hors champ. Cette image est une proposition avant code, pas une capture du build.

### Spécification

- Retirer uniquement le bouton `Icon::Navigation` de la barre supérieure de l’atelier natif.
- Garder son bouton d’accès au premier rang du rail, son infobulle et son action.
- Garder la commande Bibliothèque dans le menu `Affichage`.
- Garder sans changement les boutons Contexte, Panneau et Terminal, les onglets, les destinations et Outils web.
- Ne modifier ni le menu `+` du panneau ni la barre propre à Outils web.

### Revue pré-code

Les libellés visibles de l’extrait reprennent ceux de la capture : Fichier, Modifier, Affichage, Aide, Accueil agents, Projets, Nouvelle production, Atelier natif, Outils web, Panneau et Terminal. Le bouton Contexte reste présent; seul le bouton Navigation dans le groupe supérieur disparaît. La commande de Bibliothèque sur le rail et celle d’Affichage sont justifiées par les contrôles correspondants dans le code. Le menu « + » n’est pas représenté dans ce recadrage et n’est pas concerné.

## Implémentation et revue

La fonction `menu_bar()` de `native/track-content-desktop/src/app/shell_ui.rs` ne rend plus le bouton `Icon::Navigation`. Les boutons Bibliothèque du rail (`navigation_rail()`) et du menu `Affichage` gardent leur appel à `toggle_navigation_panel()`. Contexte, Panneau, Terminal et la barre Outils web ne sont pas modifiés.

Le build de diagnostic a réussi avec `cargo build --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --target-dir native/track-content-desktop/target/context-active-review`, sous le bail Cargo partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`). Aucun test n’a été lancé. L’application déjà ouverte depuis la cible habituelle n’a pas été remplacée.

![Capture native diagnostique après modification](after-build-home.png)

La capture vient de `--gui-snapshot home`, sur la build ci-dessus, à 1920 × 1000 points. Elle utilise un profil temporaire isolé, un accueil projectless synthétique et le thème clair Auto; ce n’est pas une capture de la fenêtre de l’utilisateur ni de ses données. Elle confirme que le raccourci supérieur a disparu, que l’icône Contexte le suit désormais, que Panneau et Terminal restent visibles et que Bibliothèque demeure en première position du rail. Le menu « + » et le clic interactif dans la fenêtre n’ont pas été rejoués.
