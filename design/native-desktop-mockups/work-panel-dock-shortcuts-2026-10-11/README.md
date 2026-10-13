# Raccourcis du panneau commun — 11 octobre 2026

## Demande et portée

Dans le bandeau supérieur, remplacer le bouton texte **Panneau** par son icône seule et ajouter juste à côté une icône de panneau inférieur. Supprimer le menu **Position** de l’en-tête du panneau commun. Les deux icônes du bandeau deviennent les commandes de disposition : l’icône droite ouvre/masque le panneau à droite; l’icône bas ouvre/masque le panneau en bas. Cliquer sur une autre position déplace le même panneau et le laisse ouvert.

Le terminal, l’onglet actif et les sessions restent les mêmes pendant le déplacement. Le bouton **Terminal**, `Ctrl+J`, le menu `+`, l’agrandissement, la fermeture, les autres onglets et leurs contenus conservent leurs parcours actuels.

## Capture courante et comparaison au code

Les captures de référence ont été prises le 11 octobre 2026 avec le build Debug courant, le diagnostic natif `--gui-snapshot`, à 1600 × 1000 points, sur profil temporaire isolé. Elles montrent l’accueil sans projet, en thème clair, avec `Terminal 1` arrêté. Les valeurs sont un état de diagnostic projectless, pas les données du profil utilisateur.

- [État courant, panneau à droite](baseline-right.png)
- [État courant, panneau en bas](baseline-bottom.png)

Le code et les captures concordent : `src/app/shell_ui.rs::tools_mode_bar` et `menu_bar` dessinent le contrôle texte **Panneau**; `src/app/work_panel_ui.rs::work_panel_contents` dessine **Position** avec les options **En bas** et **À droite**. La capture fournie dans la demande montre ces mêmes libellés sur l’accueil avec projet actif et thème sombre; son binaire n’est pas identifiable. Les images de référence ci-dessus vérifient le build du dépôt et l’état de diagnostic actuel.

## Maquettes pré-code

Ces images raster déterministes conservent le contenu des captures courantes et ne redessinent que les contrôles concernés. Le script [make_mockup.py](make_mockup.py) dessine les deux icônes selon les formes du module `shell_icons.rs` et retire le bouton de position. La reconfiguration exacte de l’espacement sera vérifiée sur la capture du build après modification.

- [Proposition, panneau à droite](proposed-right.png)
- [Proposition, panneau en bas](proposed-bottom.png)

### Spécification de mise en œuvre

- Garder `Icon::RightPanel` comme commande d’ouverture/masquage du dock droit, sans le texte **Panneau**.
- Ajouter `Icon::BottomPanel` immédiatement à côté. Il ouvre le dock inférieur ou y déplace le panneau droit visible.
- Les deux commandes sélectionnent l’orientation active; cliquer sur l’orientation déjà ouverte masque le panneau sans fermer ses contenus.
- Le menu **Position** disparaît de l’en-tête. Le menu `+`, l’agrandissement et la fermeture restent en place.
- Garder une infobulle française explicite pour chaque icône, même sans libellé visible.
- La sélection d’un autre dock ne ferme pas la session ConPTY, ne change pas l’onglet actif et conserve séparément largeur et hauteur mémorisées.

## Revue pré-code

Les deux propositions ont été comparées aux captures du même build et à leurs propriétaires Rust. Tous les contrôles, textes, états et contenus visibles hors de la zone changée restent présents; aucune donnée projet n’a été ajoutée. Le seul changement présenté est l’icône de dock dédiée en haut et le retrait du menu **Position**.

## Captures après modification

Le build Debug avec `gui-diagnostics` a compilé et produit les captures suivantes avec `--gui-snapshot`, à 1600 × 1000 points :

- [Audit final, panneau à droite](audit-final-right.png)
- [Audit final, panneau en bas](audit-final-bottom.png)
- [Audit final, Outils web et dock droit](audit-final-tools-right.png)
- [Audit final, Outils web et dock inférieur](audit-final-tools-bottom.png)

Les quatre captures utilisent le profil temporaire isolé des captures de référence : accueil sans projet, thème clair, `Terminal 1` arrêté. Elles vérifient le rendu dans les deux barres d’outils et les deux orientations; elles ne reproduisent pas le projet actif ni le thème sombre de la capture utilisateur. Le code sélectionne le dock correspondant au clic : une autre position déplace le panneau et le laisse ouvert; l’orientation déjà ouverte le masque. L’état actif du dock apparaît sur l’icône correspondante. La capture confirme l’absence du mot **Panneau** et du menu **Position**.

L’audit a centralisé la transition des icônes dans `work_panel::Workspace::toggle_dock`; le test de régression couvre masquer, rouvrir, déplacer dans les deux sens et conserver l’onglet, les sessions et les dimensions. Le module `work_panel::tests` passe (4/4). La suite native complète sous `gui-diagnostics` passe (**304 réussis, 0 échec, 1 ignoré**). Le build Debug et les quatre captures GUI réussissent aussi; `rustfmt --check` ciblé et `git diff --check` passent. Les captures statiques ne simulent pas une session `/tools` active dans WebView2.
