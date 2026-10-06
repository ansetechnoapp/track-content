# Organisation VS Code du panneau inférieur Desktop

## Faits observés

Les captures Track Content montrent Téléchargements dans la barre `/tools`, puis Terminal et Terminal 1 dans le panneau inférieur. Les captures VS Code montrent les onglets d’outils en haut du panneau, le terminal actif dans la zone principale et les sessions dans une liste latérale avec création et fermeture accessibles. L’interface Track Content affichait du texte sombre sur le bouton Téléchargements bleu nuit et utilisait un fond inférieur sombre forcé même en thème clair. La ligne descriptive `ui.weak` héritait donc une couleur sombre peu lisible sur ce fond. Le Terminal inférieur rendait aussi ses sessions comme des onglets horizontaux, sans liste latérale ni état par session.

## Cause confirmée

Le bouton Téléchargements utilisait la couleur de texte par défaut egui sur un fond bleu nuit personnalisé. Le panneau inférieur définissait son remplissage en `#0f172a`, alors que les couleurs faibles venaient du thème actif de l’application. `terminal::Workspace::show_in_bottom_panel` réutilisait le rendu d’onglets du terminal et ne présentait pas de vue de sessions dédiée.

## Résolution appliquée

Le panneau inférieur suit maintenant le thème Desktop, marque l’onglet actif par un soulignement bleu et conserve le canevas du terminal en sombre. La vue terminal place la session sélectionnée dans la zone principale et une colonne Sessions à droite, avec icône, état, sélection, création par **+** et fermeture par session. Le statut du terminal suit le thème dans cette surface. La hauteur du panneau se règle en tirant sa bordure supérieure et se conserve dans les préférences de disposition entre 135 et 380 points (228 par défaut). Les boutons Terminal et Téléchargements de `/tools` associent icône vectorielle, libellé, contraste blanc sur fond sombre et infobulle. Le terminal du panneau droit reste dans son workspace distinct.

## Prévention

Pour une surface personnalisée, accorder son texte à son fond : ne pas combiner `ui.weak` du thème clair avec un panneau bleu nuit forcé. Garder les onglets d’outils distincts de la liste des sessions; une action **+** doit rester le seul déclencheur de création PowerShell dans le panneau inférieur. La visibilité du panneau ne démarre, n’arrête ni ne partage ses processus.

## Validation

`cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le bail partagé `cargo-target:native-track-content-desktop`; cinq avertissements `dead_code` sans lien avec les composants modifiés restent affichés. `rustfmt --edition 2024 --check` passe sur `bottom_panel.rs`, `terminal.rs` et `shell_icons.rs`. Aucun test automatisé ni essai visuel en fenêtre Windows/WebView2 n’a été exécuté.

## Audit correctif — contraste des commandes et vue Terminal — 6 octobre 2026

Les premières captures framebuffer à 980 × 680 et 1280 × 820 ont révélé que Retour, Avancer et Recharger héritaient de la couleur de texte du thème clair sur le bandeau bleu nuit. Les icônes étaient presque invisibles à 980 points. Les boutons Téléchargements et Terminal, eux, avaient un contraste suffisant et leur libellé apparaissait dans les deux tailles.

Les trois icônes de navigation utilisent maintenant du blanc quand la WebView est prête et un gris bleu clair quand les commandes sont désactivées. Le diagnostic natif ajoute la surface `tools-terminal` : elle montre Terminal et la colonne Sessions sans démarrer PowerShell. Cette vue rend directement vérifiables les onglets du bas, le terminal actif, **Démarrer**, **+**, l’état de session et la fermeture.

Validation : les tests Rust avec `gui-diagnostics` passent (**196 réussis, 0 échec, 1 ignoré**), le binaire de diagnostic se reconstruit et `cargo check` standard sans feature réussit. Les captures `tools-terminal` à 980 × 680 et 1280 × 820 ont été inspectées; elles montrent la navigation contrastée, les onglets et la liste latérale sans chevauchement. Le manifeste confirme que la fixture de projet reste à la même révision; aucun shell n’a été démarré. `git diff --check` et rustfmt ciblé passent. La fenêtre Windows/WebView2 reste à vérifier.

Une vérification intermédiaire de `cargo check` a échoué sur un `map_err` alors que l’extraction concurrente de l’écran Comparaison était encore en cours. Le fichier a été corrigé dans la version courante pendant l’inspection; après stabilisation, test, `cargo check` et build diagnostics passent sans modification de ce module par cet audit. L’instantané qui a échoué n’est donc pas la version finale. Prévention : relancer Cargo une fois les écritures concurrentes terminées avant de conclure à une régression persistante.

## Limites

Le panneau inférieur reste ancré en bas; il n’ajoute ni fractionnement de terminal ni profils de shell. Les captures framebuffer vérifient le rendu egui, mais pas le glisser de redimensionnement, les interactions de PTY, ni le comportement de la fenêtre installée et de WebView2.
