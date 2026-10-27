# Spécification — notification de relecture du Studio

## Portée

Déplacer le retour de lecture du Studio (`review_reads_pending` et `visible_review_error`) de la rangée de flux située après l’en-tête vers une pastille très compacte, attachée au coin inférieur droit du viewport du Studio. La capture de la première implémentation montrait une carte de 380 px qui couvrait inutilement la timeline; l’utilisateur a explicitement demandé un format beaucoup plus petit.

## Comportement

- Lecture en cours : afficher au premier plan un petit indicateur d’attente et **Actualisation…**. Le libellé complet **Actualisation des données du Studio…** apparaît au survol.
- Erreur de lecture : afficher **Erreur** et conserver **Réessayer** avec son action actuelle. Le message complet apparaît au survol.
- Aucun message et aucune lecture en attente : ne rien dessiner. Aucun espace n’est alloué dans le flux; les onglets et la timeline gardent leur position.
- La notification de lecture reste visible pendant l’état `pending` et disparaît dès que cet état est résolu. Une erreur reste visible tant que `visible_review_error()` la retourne; elle disparaît lorsque l’erreur est résolue.
- Position : `egui::Area` de couche `Foreground`, alignée à 4 points du coin inférieur droit du rectangle du Studio. Le cadre se dimensionne au contenu, sans largeur fixe, avec un plafond de 180 points; un dock voisin ne devient pas son parent.
- L’état de chargement ne consomme pas les clics sur la timeline. En erreur, la surface devient interactive pour exposer **Réessayer**; le message long est tronqué visuellement mais complet au survol.

## Style

- Réutiliser le cadre popup egui et l’accent existant du thème; la bordure et le libellé d’erreur utilisent la couleur d’erreur existante.
- Réduire le cadre aux contenus : spinner 10 points, marge intérieure 6 × 3 points, libellé petit. Ne pas ajouter de progression chiffrée, de fermeture ou de délai arbitraire.
- L’image de proposition place la notification au-dessus du coin inférieur droit de la timeline, sans reflow du reste de l’écran.

## Éléments et preuves

- Baseline initiale : capture utilisateur, 1518 × 858 pixels; identité du build, dimensions logiques egui et facteur DPI inconnus.
- `baseline-current-notification.png` : capture utilisateur de la première implémentation; elle montre la carte large rejetée.
- `proposal-pending.png` : composition déterministe montrant une pastille compacte dans le coin indiqué. Les annotations jaune/rouge du screenshot initial sont masquées.
- `proposal-error-synthetic.png` : même composition pour le chemin d’erreur. Le texte d’erreur de l’image est synthétique; l’implémentation utilisera le contenu réel de `visible_review_error()`.
- Source propriétaire : `native/track-content-desktop/src/app/editing_studio_ui.rs`, appel de `review_status_ui` et présentation locale.

## Limites de revue

Les screenshots utilisateur correspondent à la zone et au problème, mais leurs builds ne sont pas identifiés. La vidéo jointe n’a pas pu être lue par le processus local, qui reçoit « Access denied » sur le chemin ScreenSketch. Les propositions sont des compositions, pas des captures natives. Le rendu d’un build modifié, le redimensionnement, le hit-testing egui et le facteur DPI restent à qualifier.
