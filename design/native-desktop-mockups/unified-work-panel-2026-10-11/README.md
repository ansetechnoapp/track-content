# Panneau commun repositionnable — 11 octobre 2026

## État

Maquettes pré-code pour la fusion du panneau inférieur et du dock droit. Elles reprennent le même état d’accueil et la même session terminal, et montrent le déplacement du panneau complet.

- [Panneau en bas](proposed-bottom.png)
- [Panneau à droite](proposed-right.png)
- [Capture utilisateur de référence — panneau bas](baseline-bottom-user.png)
- [Capture utilisateur de référence — panneau droit](baseline-right-user.png)

Les captures de référence proviennent des deux images jointes à la demande. L’inspection du code confirme les onglets du panneau bas (Terminal, Journal, Ports, Sortie), les contenus conditionnels du dock droit (Navigateur, Aperçu vidéo, Média) et les sessions terminal. Le tableau de bord et l’identité de projet de la maquette reprennent les valeurs visibles dans la capture utilisateur; aucune nouvelle donnée de projet n’est inventée. L’empreinte du binaire de la fenêtre ayant produit les captures utilisateur n’est pas disponible.

## Correspondance des contrôles

- La commande supérieure **Panneau** affiche ou masque le conteneur commun; **Terminal** l’ouvre sur l’onglet Terminal. `Ctrl+J` garde le raccourci d’affichage.
- La barre du panneau contient les onglets **Terminal**, **Journal**, **Ports**, **Sortie**, **Navigateur**, **Aperçu vidéo** et **Média**. Les trois derniers apparaissent selon leur disponibilité; en orientation droite, une barre de défilement montre que les onglets continuent hors de la largeur visible.
- **Position : En bas / À droite** change l’ancrage du conteneur. **Agrandir** et **×** contrôlent l’agrandissement temporaire et le masquage.
- Le terminal actif est **Terminal 2**, avec les sessions **Terminal 1** (arrêté) et **Terminal 2** (en cours), états repris de la capture inférieure fournie. Le terminal est le même dans les deux maquettes.
- En bas, les sessions occupent une colonne à droite du terminal. À droite, elles passent en onglets au-dessus du contenu terminal.

## Source de rendu

`render_mockups.py` génère les deux PNG avec Pillow à 1920 × 1034. Le rendu déterministe garde les libellés français lisibles et évite les éléments de l’interface inventés par une génération d’image. Ces maquettes sont des propositions de disposition, pas des preuves de comportement du build.

## Revue pré-code

Comparaison de contenu réalisée contre les deux captures utilisateur et les propriétaires Rust avant fusion. Les commandes affichées sont soit existantes, soit explicitement proposées pour cette demande. Les captures utilisateur servent de baseline visuelle; le build d’origine n’a pas d’identifiant vérifiable.

## Captures après implémentation

Les captures du build viennent d’un profil isolé sans données utilisateur, à 1600 × 1000 puis 980 × 680. Il utilise l’apparence claire par défaut du profil, l’accueil sans projet et une session terminal arrêtée.

- [Build, panneau en bas — 1600 × 1000](build-bottom-1600x1000.png)
- [Build, panneau à droite — 1600 × 1000](build-right-1600x1000.png)
- [Fenêtre réduite, panneau en bas — 980 × 680](build-bottom-980x680.png)
- [Fenêtre réduite, panneau à droite — 980 × 680](build-right-980x680.png)
- [Outils web, panneau en bas — zone centrale libérée](tools-panel-bottom-1600x1000.png)
- [Outils web, panneau à droite — zone centrale libérée](tools-panel-right-1600x1000.png)

Les captures CEF proviennent du contrôle natif `--gui-dock-resize-check`, avec une page loopback synthétique. Elles montrent la vue initiale puis sa géométrie après déplacement et une série de 240 glissements.

- En bas : [initial](cef-bottom-initial.png), [après redimensionnement](cef-bottom-resized.png), [glissements continus](cef-bottom-continuous-resize.png).
- À droite : [initial](cef-right-initial.png), [après redimensionnement](cef-right-resized.png), [glissements continus](cef-right-continuous-resize.png).

Les deux contrôles CEF réussissent : les bornes HWND correspondent aux dimensions demandées, SQLite relit la nouvelle hauteur ou largeur, 240 mouvements n’ont pas quitté le panneau et les pixels de Chromium sont présents. À droite, le panneau passe de 800 à 500 puis 720 points; ce parcours a permis de corriger le plafond de largeur qui empêchait de réagrandir le panneau après réduction. En bas, il passe de 600 à 430 puis 620 points. La poignée supérieure est au-dessus des commandes navigateur : le contrôle vérifie qu’elle ne recouvre pas CEF, puis valide les pixels après redimensionnement.

Les captures Outils web montrent l’espace central calculé par egui avant l’ouverture d’une session `/tools`; elles vérifient la disposition et non les pixels d’une WebView2 active. `ToolsWebWorkspace::sync_browser` transmet ce même rectangle à `set_bounds`. Les diagnostics CEF sont conservés sous `work/gui-diagnostics/unified-work-panel-2026-10-11/cef-right-run6/` et `.../cef-bottom-run3/`; ils portent sur le navigateur natif compact, pas sur la WebView2 de `/tools`.

## Audit de régression — 11 octobre 2026

- La poignée du panneau droit autorisait 230 points alors que les préférences bornaient la largeur à 330. Elle utilise maintenant `MIN_PANEL_WIDTH`, et le test de disposition vérifie que la préférence ne descend pas sous cette borne.
- La migration v1/v2 d’un terminal visible à droite reprenait la hauteur de l’ancien panneau utilitaire. Elle garde maintenant `terminal_height`, afin qu’un déplacement ultérieur en bas retrouve la hauteur du terminal; le test v2 vérifie cette conservation.
- Après ces corrections, la suite Rust avec `gui-diagnostics` passe : 301 réussis, 0 échec, 1 ignoré. `rustfmt --check` et `git diff --check` passent également.
- Les deux diagnostics CEF restent verts après le changement : 240 glissements continus par position, 0 frame mal placée et pixels Chromium présents. La mesure de pixels WebView2 avec une session `/tools` réellement active reste à faire; les captures Outils web de ce dossier ne la prétendent pas.

## Accueil du panneau et sélecteur des vues — 11 octobre 2026

- [Capture utilisateur de référence](panel-launcher-baseline-user.png) : panneau à droite avec les onglets existants, menu `+` ouvert et annotations de la demande.
- [Proposition pré-code](panel-launcher-home-proposal.png) et [spécification](panel-launcher-spec.md) : vue **Accueil** avec raccourcis ordonnés, activité visible, résumé compact et sélecteur près du `+` conservé.
- `render-panel-launcher-mockup.py` compose la proposition à partir de la capture utilisateur et ne sert pas de preuve du comportement du build. Les valeurs du résumé et les deux lignes d’activité reprennent celles de cette capture.

### Mise à jour des commandes de dock — 11 octobre 2026

La [révision des raccourcis](../work-panel-dock-shortcuts-2026-10-11/README.md) remplace le libellé **Panneau** par deux icônes d’orientation et retire le menu **Position**. Les captures et propositions historiques de ce dossier montrent l’étape précédente; la spécification liée décrit le comportement actuel.

### Revue finale du lanceur Accueil — 11 octobre 2026

Ces captures viennent du build natif avec `gui-diagnostics`, en thème sombre et dans un profil temporaire sans projet ni exécution. L’ordre affiché correspond au classement initial **Journal, Sortie, Ports, Terminal**; le résumé et l’activité présentent leurs états vides réels.

- [Panneau à droite — 1600 × 1000](audit-postfix-2026-10-11/work-panel-home-right-1600x1000/work-panel-home-right.png)
- [Panneau en bas — 1600 × 1000](audit-postfix-2026-10-11/work-panel-home-bottom-1600x1000/work-panel-home-bottom.png)
- [Panneau à droite — 980 × 680](audit-postfix-2026-10-11/work-panel-home-right-980x680/work-panel-home-right.png)
- [Panneau en bas — 980 × 680](audit-postfix-2026-10-11/work-panel-home-bottom-980x680/work-panel-home-bottom.png)

La revue visuelle confirme le retrait intérieur des cartes, la visibilité du sélecteur et du `+`, le défilement dans les deux ancrages et l’absence de chevauchement à largeur réduite. À 980 × 680, les contenus sous le bord inférieur se consultent par défilement. Les captures neutralisent les clics et ne servent pas de preuve pour l’ouverture des menus. La suite native passe (**306 réussis, 0 échec, 1 ignoré**); les tests vérifient la vue initiale, l’absence de session Terminal lancée, le comptage explicite, la persistance du classement après sérialisation, la conservation de la vue au masquage et la fermeture du Navigateur pendant une activation en attente.

### Audit de régression post-implémentation

- Une fermeture du Navigateur pendant la transition depuis Outils web pouvait laisser une activation en attente et rouvrir la vue. La fermeture efface maintenant cette activation; un test couvre le cas.
- Les identifiants des cartes Accueil suivent leur vue plutôt que leur position dans le classement, afin qu’un reclassement ne transfère pas l’état d’interaction entre cartes.
- Le scénario de capture masque la Bibliothèque pour laisser l’espace de travail dégagé. Le harnais accepte maintenant les quatre surfaces Accueil du panneau et valide les arguments avant de créer le dossier de sortie; le premier essai avait révélé sa liste blanche obsolète. Un essai avec une surface invalide confirme qu’aucun dossier de sortie n’est créé.
- Après ces corrections, la suite native complète sous `gui-diagnostics` passe (**306 réussis, 0 échec, 1 ignoré**). Les captures finales sont celles liées ci-dessus; la transition asynchrone est couverte par le test d’état, sans prétendre à un clic natif rejoué dans la fenêtre.
