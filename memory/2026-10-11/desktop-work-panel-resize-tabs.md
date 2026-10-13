# Redimensionnement des onglets du panneau partagé

## Demande et contexte

11 octobre 2026. L’utilisateur signale que le panneau regagne sa largeur lorsqu’il est rétréci, possiblement seulement avec certains onglets ajoutés. Il demande une vérification active de chaque onglet avec le dock à droite et en bas, en déplaçant la poignée sur plusieurs dimensions.

Le précédent incident du navigateur, consigné dans [Redimensionnement du panneau droit](../2026-10-10/desktop-right-panel-resize.md), venait du champ de barre d’adresse qui dépassait de 2,9 points. La nouvelle régression n’a pas la même cause : la matrice la reproduit uniquement dans l’onglet Terminal.

## Défaut reproduit

Avant correction, le Terminal faisait croître le panneau droit depuis la largeur mémorisée de 800 jusqu’à 849 points. Après réduction à 500, l’agrandissement demandé à 720 finissait à 729. En bas, la hauteur mémorisée de 600 atteignait le plafond disponible (665 à 674 selon la taille cliente observée); la réduction à 430 pendant le glisser remontait vers 470–570 au relâchement.

Les autres onglets — Accueil, Journal, Ports, Sortie, Aperçu vidéo, Média et Navigateur — ne montraient pas cette dérive dans les contrôles synthétiques initiaux. Le navigateur possède en plus les anciens rapports CEF pixels réussis référencés dans la note du 10 octobre.

## Cause confirmée et correction

Le layout Terminal allouait une rangée horizontale à une sidebar et à une colonne principale. Le calcul de largeur ne réservait pas un séparateur de 6 points et les trois espacements horizontaux de la rangée egui. À chaque passe de layout, ce dépassement augmentait la taille minimale du dock droit.

En bas, les mesures internes ont montré un deuxième excédent : la colonne principale mesurait 14 points de plus que sa hauteur allouée (9 points d’espacement egui plus le `add_space(5)` situé sous le canevas). Le parent ne réservait que les 9 points de la rangée. Il restait donc 5 points de dépassement par passe et le dock montait jusqu’au maximum autorisé. Le Terminal remplissait déjà toute la hauteur restante; la marge externe de 5 points était redondante.

Correction dans `src/terminal.rs` : calculer la largeur de la colonne après retrait du séparateur et des trois espacements horizontaux, réserver l’espacement vertical de la rangée dans la hauteur allouée, conserver le séparateur de sessions horizontal et retirer l’espace de 5 points après le canevas plein hauteur. Les rapports diagnostic incluent les tailles demandées et mesurées dans les colonnes pour rendre ce type de débordement plus facile à repérer.

## Validation

Build verrouillé/hors ligne `cargo build --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussi sous le scheduler partagé, bail 4 096 Mio / 2 threads / verrou `cargo-target:native-track-content-desktop`. Rustfmt ciblé et `git diff --check` réussissent. Le test de géométrie ciblé passe, puis toute la suite du binaire passe : **310 réussis, 0 échec, 1 ignoré**.

La [matrice finale](../../work/gui-diagnostics/unified-work-panel-2026-10-11/active-tabs-resize-verified-2026-10-11T20-32-30-842Z/summary.json) réussit les **16/16** combinaisons de huit onglets et deux orientations sur le binaire reconstruit. Chaque cas vérifie l’état initial, réduction et relâchement, agrandissement et relâchement, préférence SQLite, plus 240 mouvements continus. Le consolidateur refuse une couverture incomplète, des dimensions hors tolérance ou un nombre insuffisant de mouvements. Les dimensions restent exactes : droite 800 → 500 → 720; bas 600 → 430 → 620. Terminal réussit isolément dans les deux directions.

Navigateur utilise une page CEF en boucle locale. Le contrôle récent `browser-geometry` vérifie les bornes du HWND à 800/500/720 à droite et 600/430/620 en bas, ainsi que les dimensions enregistrées; il ne prend pas de capture GDI. Dans cette session Windows, la fenêtre de diagnostic n’a pas toujours obtenu le premier plan et les contrôles CEF pixel relancés ont échoué au focus ou à la capture après relâchement. Ces limites d’affichage sont distinctes des mesures de géométrie. Les rapports complets pixels CEF antérieurs avaient réussi : `work/gui-diagnostics/unified-work-panel-2026-10-11/cef-right-run6/reports/report.json` et `.../cef-bottom-run3/reports/report.json`.

Les sept vues hors CEF sont des états synthétiques dans le vrai shell : aucun projet, média, run de tâche ou terminal PowerShell n’a été démarré. Les événements egui sont injectés par le diagnostic; aucun glisser physique dans la fenêtre de l’utilisateur ou dans une session Flow connectée n’a été vérifié. Les échecs exploratoires de focus/pixels et les rapports d’origine sont conservés dans les dossiers `work/gui-diagnostics/unified-work-panel-2026-10-11/active-tabs-final-*`.

## Prévention

Le calcul des colonnes du Terminal est maintenant partagé par le rendu et un test unitaire : il échoue si la largeur ne réserve plus le séparateur et les trois espacements de la rangée, ou si la hauteur oublie l’espacement vertical. Les rapports exposent des champs nommés pour les tailles disponibles, demandées et mesurées; les nombres ne dépendent donc plus d’indices dans un tableau opaque. Le script de consolidation choisit les rapports récents et vérifie la couverture complète, les dimensions cibles, la dérive et les 240 mouvements au lieu d’utiliser des chemins de sessions codés en dur.

Lorsqu’un enfant egui remplit toute la place restante, ne pas ajouter ensuite un espacement extérieur sans le retrancher de la hauteur disponible. Calculer l’enveloppe des rangées en tenant compte de chaque widget et de l’espacement réellement consommé, puis vérifier l’état initial, plusieurs tailles, le relâchement et des mouvements continus pour chaque onglet et orientation.
