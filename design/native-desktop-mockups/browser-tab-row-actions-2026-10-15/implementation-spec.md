# Spécification — actions de l’onglet sélectionné

## Périmètre et preuve

- Écran : **Navigateur intégré**, état **Google sélectionné** dans le rail compact.
- Capture utilisateur : 1919 × 1032 px, reçue le 15 octobre 2026. `baseline-user-annotated.png` reprend le cadre rouge demandé; `baseline-user-screen.png` montre les mêmes pixels sans annotation.
- La capture ne contient pas d’identifiant de build. Les labels et contrôles correspondent à `page_row` dans `native/track-content-desktop/src/sites/browser_tab_rail.rs`; l’identité exacte du binaire de la capture reste à confirmer.
- La capture montre deux commandes sur la page active : `…` ouvre cette page dans une autre session; `×` ferme la page. Le code courant confirme ces actions et leurs infobulles. Le retour utilisateur signale que les deux boutons paraissent pâles et que leur rôle est difficile à lire.

## Proposition

- Préserver la ligne compacte de 38 px, la sélection aubergine, le repère corail, le badge de session `P`, le titre **Google**, l’ordre et le comportement des deux actions.
- Remplacer les deux cibles actuelles de 18 px par des cibles carrées de 25 px, alignées au centre de la ligne, séparées de 3 px.
- Distinguer leurs fonds : bouton d’actions aubergine clair avec `…` blanc; bouton de fermeture lin clair avec `×` aubergine foncé. Ajouter un contour discret sur chaque bouton afin que leur forme reste visible sur le fond sélectionné.
- Dessiner les trois points et la croix avec des formes egui afin qu’ils gardent un trait lisible à petite taille et ne dépendent pas des glyphes chargés par la police.
- Garder les infobulles explicites existantes : « Ouvrir cette page dans une autre session » et « Fermer cette page ». Donner au contrôle `…` le même nom accessible que son action.
- Réserver l’espace des commandes avant de peindre le titre afin qu’un titre long soit tronqué et ne passe pas sous les boutons.
- Aucun contrôle, menu, raccourci ou comportement nouveau.

## Vérification avant code

- Correspondance code/capture : l’état sélectionné et les deux glyphes visibles correspondent à la branche compacte et aux réponses `open_menu_clicked` / `close_clicked` de `page_row`. La capture montre des fonds presque blancs et des glyphes peu contrastés sur le fond aubergine; le code emploie bien des glyphes blancs sans fond dédié.
- Maquette : `proposition-actions-onglet.png` modifie uniquement ces deux boutons dans la capture fournie. `comparaison-detail-actions.png` agrandit le détail avant/après pour inspecter la lisibilité et l’alignement.
- Après la maquette, le code et cette image ont été comparés au code source courant, à la capture utilisateur et à une capture egui post-build. Le build `gui-diagnostics` a le SHA-256 `026bf2b128e364eb6ffd222439033379af8ac7ea3af586462b9e1aeeda8877dd`.

## Revue post-code

- `postbuild-egui-browser-1280x820.png` est la capture framebuffer egui du build compilé. `agent-control status` confirme `screen: browser`, un viewport de 1280 × 820 points et un profil temporaire isolé.
- La capture confirme que les deux zones de clic font 25 × 25 px, restent séparées, et que les trois points et la croix se voient à l’échelle réelle. `postbuild-actions-detail.png` est un agrandissement du même framebuffer.
- Le framebuffer egui n’inclut pas les pixels de la fenêtre enfant CEF. Le contenu web et les infobulles ouvertes ne sont donc pas attestés par ces captures; leur texte est confirmé dans le code.
- `rustfmt --edition 2024 --config skip_children=true --check` et `git diff --check` réussissent. La compilation a réussi; aucun test automatisé n’a été lancé.
