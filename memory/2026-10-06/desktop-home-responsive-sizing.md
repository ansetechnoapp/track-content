# Accueil Desktop : dimensions et disposition responsive — 6 octobre 2026

## Faits observés

- La capture utilisateur mesure 1275 × 843 pixels. Son DPI Windows n’étant pas connu, cette dimension physique ne permet pas de déduire les points egui.
- Le shell natif réserve une navigation gauche, un rail, un panneau de contexte à droite, puis la zone centrale. Le calcul de disposition protège une largeur centrale d’au moins 420 points en repliant des panneaux lorsque nécessaire; la fenêtre de départ est de 1280 × 820 points et son minimum est 980 × 680.
- À la largeur visible dans la capture, la carte du projet superposait « Aucun projet importé ou sélectionné », sa description et l’action de création. Le tableau des deux cartes de pilotage restait lisible.

## Cause confirmée

- `home_screen` mettait le résumé vertical et l’action dans la même rangée sans partager explicitement leur largeur. La zone centrale dépend de la taille de fenêtre et des panneaux; egui ne réservait donc pas de colonne au résumé.
- Après empilement, la carte conservait sa largeur minimale intrinsèque et laissait une partie de la zone centrale vide. Corriger uniquement la superposition aurait donc laissé une seconde anomalie de largeur.

## Résolution appliquée

- Sous 720 points disponibles dans la carte, le résumé et le bouton sont empilés; à partir de 720 points, ils occupent deux colonnes distinctes. Les libellés du résumé autorisent explicitement le retour à la ligne.
- La carte réserve maintenant toute la largeur centrale disponible. L’état actif du bouton et sa navigation n’ont pas changé.
- Le diagnostic framebuffer accepte les fenêtres 980 × 680, 1280 × 820 et 1600 × 1000 points. Sa fixture peut montrer un projet actif ou l’état sans projet sélectionné et ouvre le panneau de contexte à droite.
- Le démarrage automatique de `project.registry-sync` est repoussé de 60 secondes uniquement dans le mode `gui-diagnostics`. La capture se ferme avant ce délai, donc elle ne déclenche pas un worker métier.

## Incident pendant la vérification

- La première capture a déclenché la synchronisation normale depuis un processus portant seulement le verrou `native-gui-diagnostic`. Le script `project.registry-sync` exige aussi `project-registry-write`; le gestionnaire a refusé le sous-processus avant l’exécution métier et l’accueil affichait une erreur de diagnostic. Les captures finales n’affichent plus cette erreur et leurs manifestes confirment que la fixture n’a créé aucun plan et gardé sa révision.
- Une commande PowerShell de lecture avait une borne de boucle autoréférentielle (`$i -le $i+18`) et a répété des lignes au-delà du fichier jusqu’à la troncature de sortie. Elle n’a écrit aucun fichier. Pour une plage bornée, définir une variable de fin séparée avant la boucle.

## Prévention

- Pour une rangée egui, mesurer la largeur disponible après les panneaux, attribuer une largeur à chaque bloc, et empiler sous le seuil requis par le contenu. Le minimum du panneau central n’est pas la garantie qu’une action longue et son résumé tiennent sur une ligne.
- Garder les tailles de capture exprimées en points egui et rapporter les pixels réels séparément; une capture à 100 % ne valide pas les facteurs DPI 125 % ou 150 %.
- Une fixture de rendu doit suspendre les workers métier automatiques, utiliser un profil temporaire et vérifier qu’aucune révision ni aucun plan ne change.

## Validation

- `cargo build --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit sous le scheduler partagé avec le verrou `cargo-target:native-track-content-desktop`. Cinq avertissements `dead_code` sans rapport avec cette correction persistent.
- `rustfmt --edition 2024 --check native/track-content-desktop/src/gui_diagnostics.rs`, `node --check native/track-content-desktop/packaging/test-gui-snapshots.mjs` et `git diff --check` ciblé réussissent.
- Les captures finales, avec le panneau droit ouvert et aucun projet actif, sont à 980 × 680, 1280 × 820 et 1600 × 1000 points; le texte et le bouton ne se recouvrent pas et la carte remplit sa largeur. Les manifestes gardent `fixtureRevisionUnchanged: true` et `agentPlansOrHumanDecisionsCreated: false`.
- Aucun test Rust n’a été lancé. Les captures valident la composition egui synthétique, pas les clics dans la fenêtre installée, WebView2 ni les facteurs DPI 125 %/150 %.
