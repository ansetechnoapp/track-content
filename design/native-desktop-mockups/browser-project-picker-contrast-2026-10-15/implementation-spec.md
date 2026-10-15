# Spécification — contraste du sélecteur de projet Flow

## État observé

- Écran : **Navigateur intégré**, bandeau Flow, aucun projet actif.
- La capture utilisateur reçue le 15 octobre 2026 mesure 1284 × 843 px. Elle ne contient pas d’identifiant de build.
- La flèche pointe vers « Choisir un projet ». Dans `native/track-content-desktop/src/sites/flow_browser/ui.rs`, le bouton est rendu dans la barre sombre, où une couleur de texte claire est forcée par le conteneur; son fond reste celui du bouton standard. Le contraste est donc faible.
- Le bouton ouvre déjà la sélection de projet via `project_selection_request`; ce comportement est conservé.

## Proposition avant code

- Garder le libellé, l’emplacement et la taille compacte du contrôle.
- Définir explicitement un fond lin, un texte aubergine gras et un contour aubergine arrondi. Le contraste fond/texte visé dépasse largement 4,5:1.
- Ne changer ni le flux de sélection, ni les infobulles, ni les autres commandes du bandeau.
- `comparaison-bouton-projet.png` est une maquette déterministe du détail de la capture utilisateur. Elle a été créée avant la modification du code.

## Revue après implémentation

`FlowBrowser::project_identity_ui` applique le style explicite seulement au bouton du bandeau `Screen::Browser`: fond lin, texte aubergine gras, contour aubergine, rayon de 6 px et hauteur minimale de 28 px. Le comportement, la place et l’infobulle restent inchangés; les rendus du panneau Sites gardent leur style existant.

Le build diagnostic SHA-256 `e8d13888820e6192d672479900a41ebb2d842dd5b2fc0b8e841126ff0497fac6` compile et la capture native post-build montre le résultat dans `Screen::Browser`. `cargo fmt --all -- --check` et `git diff --check` passent. Aucun test automatisé n’a été lancé.
