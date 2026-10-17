# Spécification — raccord du Studio et du panneau Navigateur

## Écran et état

- Surface : application native Windows, `Screen::EditingStudio`.
- État observé : projet actif, **Frame sélectionnée**, panneau partagé à droite ouvert sur **Navigateur**; la fenêtre diagnostique affiche 1280 × 820 points, `pixels_per_point = 1`.
- Le screenshot de référence utilisateur affiche le même Studio et le même navigateur intégré, à une taille de fenêtre différente. Les pixels CEF ne sont pas inclus dans le framebuffer egui de référence.

## Changement visuel

- Couvrir la marge droite du `CentralPanel` avec le fond du Studio `#0E1416`.
- Couvrir la bande entre le bord du `SidePanel` et le viewport CEF avec le même fond, pour que la réserve de redimensionnement ne laisse pas apparaître le blanc du viewport.
- Dessiner un seul filet vertical de 1 px en `#364546` à la limite gauche du panneau. Au survol ou au glissement, utiliser l’accent teal du Studio (`#109C80`).
- Garder le rayon de capture egui du redimensionnement et l’inset CEF de 7 points. Ne pas changer la largeur du panneau, les contrôles, leur texte, l’ordre ou les données.

## Correspondance avec le code

- `editing_studio_ui.rs` possède le fond de l’écran Studio (`#0E1416`) et peint sa marge droite.
- `editing_studio_editor_ui.rs` réutilise les constantes de bordure et d’accent du Studio.
- `work_panel_ui.rs` possède le `SidePanel`, son cadre, la réserve CEF et son redimensionnement.
- `sites.rs::reserve_browser_resize_grip` réserve l’inset avant le viewport navigateur natif.

## Preuves et limites

- `baseline-native.png` : capture egui fraîche du build de référence, état décrit ci-dessus.
- `user-reference.png` : capture complète transmise par l’utilisateur; sert à confirmer la bande visible autour du navigateur.
- `mockup-pre-code.png` : composition déterministe sur la capture native, avant toute édition Rust. Le dock de cette baseline était élargi à 840 px.
- Le contenu CEF n’a pas été capturé par CDP parce que la session est en mode manuel. Aucun contrôle du navigateur n’a été tenté après ce refus.

## Résultat post-build

- `postbuild-native.png` montre le trait unique et les deux bandes de raccord au fond du Studio. Le dock a repris sa largeur normale; la capture utilisateur est la référence de disposition pour cette largeur.
- Build diagnostique : `0e0b541406feaa5a3fcc0429f1f0a9b720541cd2c3f6d49126f703eff9b17e44`.
- `rustfmt --check` ciblé et `git diff --check` passent. Aucun test automatisé n’a été lancé. Le survol et le glissement n’ont pas été capturés interactivement.
