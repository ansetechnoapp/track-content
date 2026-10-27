# Spécification — organisation du Studio de montage

## Demande et périmètre

Améliorer l’organisation de **Studio de montage → Montage vidéo / Timeline** à partir de la capture CapCut fournie : médias à gauche, aperçu au centre, propriétés à droite et timeline pleine largeur en bas. Le travail porte sur la page native eframe/egui; le lecteur vidéo reste une surface WebView2 distincte.

Décision utilisateur du 26 octobre 2026 : dans **Montage vidéo**, placer les ajouts **Texte**, **Vidéo…** et **Audio** (voix off, musique, effet sonore) dans le menu **+** au début de la barre de timeline, comme dans **Timeline**. Conserver **Enregistrer** et **Rendre la vidéo** dans l’en-tête. La proposition de suivi est [`proposal-montage-add-menu.png`](proposal-montage-add-menu.png).

## Éléments de preuve

- `baseline/studio-video-user.png` et `baseline/studio-timeline-user.png` : captures fournies par l’utilisateur, 1920 × 1080, build non identifié. Elles montrent respectivement **Montage vidéo** et **Timeline** avec le dock partagé masqué.
- `baseline/capcut-reference-user.png` : référence CapCut fournie par l’utilisateur, 1920 × 1080.
- `baseline/studio-timeline-live-egui-9496a012.png` : capture du Studio natif à 1920 × 1032, 1 point par pixel, build/bundle `9496a012db7ac441f5713279ea4be23ff8b71a01ecf01dd578b24b337ba88bac`, projet **Expérience avec une bouteille Mirinda**, vue Timeline et dock droit ouvert. Le framebuffer egui ne contient pas les pixels WebView2; ils ne sont pas interprétés comme une page blanche.
- L’implémentation avant cette proposition est dans `native/track-content-desktop/src/app/editing_studio_ui.rs`, `editing_studio_editor_ui.rs` et `editing_studio_composition_ui.rs`. La capture native précède les modifications non compilées déjà présentes dans la timeline; ces changements sont consignés séparément dans `studio-capcut-timeline-2026-10-26`.

## Comparaison code et captures

Les vues fournies montrent quatre onglets, une barre d’actions, une zone de séquences/pistes à gauche, le lecteur au centre, l’inspecteur à droite et une timeline basse. Les composants et leurs actions correspondent aux fonctions `render_editor_workspace`, `render_view_navigation`, `composition_editor_ui`, `composition_list_panel`, `preview_panel`, `inspector_panel` et `draw_timeline_panel`. La liste Assets de la Bibliothèque affiche déjà les médias de la composition active et un menu d’import; elle n’offre aucune action pour ajouter un asset existant comme nouveau clip.

Les différences visuelles ciblées sont la colonne de séquences étroite et courte, l’aperçu très dominant, la timeline réduite en vue Montage vidéo, l’onglet de navigation étiré sur toute la largeur et l’absence d’un bac média dans la page principale. La capture egui ne permet pas de vérifier les pixels du lecteur WebView2. La nouvelle proposition s’appuie sur les valeurs et labels présents dans les captures utilisateur et dans le code; les mesures runtime restent à faire après compilation.

## Composition proposée

- Barre Studio compacte : titre et sous-titre à gauche; **Importer des médias**, **Bibliothèque** et **Exporter la timeline** restent groupés à droite. Le badge statique « Éditeur de montage » n’est pas repris.
- Ordre visuel des actions à droite : **Importer des médias**, **Bibliothèque**, **Exporter la timeline**. Quand la timeline est visible, le menu **+** apparaît à son début dans **Montage vidéo** et **Timeline**; **Enregistrer** et **Rendre la vidéo** restent dans l’en-tête. Si aucun montage n’est actif ou si l’aperçu agrandi masque la timeline, le menu **+** reste dans l’en-tête; **Texte** y est désactivé tant qu’aucun montage n’est actif.
- Quatre vues existantes sous forme de boutons segmentés compacts, alignés à gauche; l’espace vide à droite n’est plus encadré comme un grand onglet. Sous 660 points, les noms sont abrégés et l’info-bulle donne le libellé complet; les rangées s’agrandissent si les boutons doivent passer à la ligne.
- Trois colonnes de même hiérarchie : panneau de gauche autour de 30 %, aperçu central flexible, inspecteur autour de 28 %. La largeur réelle du contenu gouverne les proportions. Sous 920 points, la mise en page compacte conserve l’aperçu et l’inspecteur; les médias restent accessibles via Bibliothèque.
- Panneau gauche pleine hauteur avec le sélecteur de composition puis les onglets locaux **Séquences** et **Médias**. **Séquences** garde la liste qui sélectionne les clips. **Médias** réutilise les assets de la composition active et la commande d’import existante; la vue Médias est la valeur par défaut pour faire apparaître le bac source demandé dans la référence.
- L’aperçu garde son format et ses commandes. L’inspecteur conserve ses champs, son bouton désactivé **Appliquer les bornes** et les messages actuels.
- Timeline basse plus haute : environ 34 % de la hauteur disponible en vue Montage vidéo et 46 % en vue Timeline, sous réserve des minima/maxima du conteneur. La proposition de timeline reprend la barre d’icônes documentée dans `studio-capcut-timeline-2026-10-26`; la position reste blanche et les clips vidéo affichent des vignettes.
- Avec le dock droit ouvert, les trois colonnes restent visibles à la largeur principale d’environ 1120 points. La maquette annote le contenu WebView2 comme non représenté, car les captures egui n’en contiennent pas les pixels.

## Contrat des commandes et limites

Les boutons de création, import, sauvegarde, rendu, agrandissement, lecture, réglage des bornes, zoom et navigation gardent les callbacks présents dans le code. Les actions d’ajout restent disponibles dans les deux vues, à un seul emplacement : menu **+** sur la timeline quand elle est visible, menu **+** dans l’en-tête quand aucun montage n’est actif ou que l’aperçu agrandi masque la timeline. Les mêmes commandes et callbacks servent les deux emplacements; **Texte** reste désactivé sans montage actif. Les nouvelles commandes **Séquences / Médias** changent seulement le panneau affiché. L’onglet **Médias** réutilise la liste existante, sans ajouter de fonction d’insertion de clip. Les icônes de verrouillage, visibilité, sourdine, aimantation et liaison restent visuelles ou désactivées selon le comportement actuel du modèle.

## Résultat d’implémentation et revue visuelle

Les panneaux **Séquences / Médias**, la colonne d’aperçu, l’inspecteur et la timeline ont été réorganisés dans `editing_studio_composition_ui.rs`; la navigation responsive est dans `editing_studio_editor_ui.rs`; l’ordre des actions du bandeau est dans `editing_studio_ui.rs`. Le média est l’onglet gauche par défaut. La liste des assets partagée possède des IDs de défilement distincts dans le panneau de montage et la Bibliothèque. Depuis le suivi demandé le 26 octobre, le menu **+** est disponible une seule fois dans chacune des vues : dans la barre de timeline quand elle est visible, ou dans l’en-tête si aucun montage n’est actif ou si l’aperçu agrandi masque la timeline.

La compilation diagnostique finale a réussi avec 48 avertissements Rust. SHA-256 de l’exécutable : `85743af84e27f37f774e18de0e12a5bcaa65f258e7197fbe141f9806a65dc919`. Les captures de la fixture synthétique à 1920 × 1080 sont [Montage vidéo](post-build/montage-video/editing-studio-text-audio.png) et [Timeline](post-build/timeline/editing-studio-timeline.png). Le runner a renvoyé `Aucune capture framebuffer native reçue dans le délai` malgré les PNG générés; leurs dimensions et leur lisibilité ont été vérifiées séparément. Elles montrent les deux vues sur la même répartition en colonnes et la timeline plus haute en vue Timeline.

La fixture de capture est un montage 16:9 synthétique; elle ne touche pas aux projets de production. Au moment de la capture, les vignettes et le lecteur affichent encore leur état de préparation. Les pixels WebView2 ne sont pas inclus dans le framebuffer egui; la lecture du lecteur, les interactions métier, une capture dock ouvert du nouveau build et le walkthrough utilisateur restent non qualifiés. Aucun test automatisé n’a été lancé.

### Revue du suivi — 26 octobre 2026

La proposition [menu + dans Montage vidéo](proposal-montage-add-menu.png) a été comparée à la capture utilisateur et au code : elle conserve l’aperçu, l’inspecteur, les pistes et les commandes d’en-tête, et remplace seulement les trois boutons d’ajout par le menu **+** en début de barre de timeline. Le menu réutilise les callbacks existants pour **Texte**, **Vidéo…**, **Audio → Voix off / Musique / Effet sonore**. Le menu est aussi gardé dans l’en-tête quand la timeline est indisponible; **Texte** y reste désactivé sans montage actif.

La revue du code confirme que le menu partagé apparaît dans les deux vues quand la timeline est visible et dans l’en-tête pendant l’état vide ou l’aperçu agrandi. `rustfmt --edition 2024 --config skip_children=true --check` et `cargo check --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passent; aucun test n’a été ajouté ou lancé. La construction du bundle et la capture post-build restent non vérifiées : le scheduler disposait de 9 245 Mio libres, en dessous des 11 264 Mio requis (8 192 Mio de réserve + bail de build de 3 072 Mio). La tentative en attente a été arrêtée. La fenêtre Desktop existante est restée ouverte sur Flow et n’a pas chargé le nouveau code; les captures post-build antérieures montrent donc encore les boutons dans l’en-tête de **Montage vidéo**.

## Suivi — poignée verticale de timeline — 26 octobre 2026

### Besoin

Depuis **Montage vidéo** ou **Timeline**, déplacer la limite horizontale au-dessus de la timeline vers le haut pour l’agrandir et vers le bas pour la réduire. Le mouvement s’arrête à des bornes utiles afin de conserver une timeline éditable et un aperçu suffisant.

### Proposition visuelle et interaction

La capture utilisateur `baseline/timeline-resize-user-2026-10-26.png` est à 1919 × 1010; son build est inconnu. Elle montre le projet **Expérience avec une bouteille Mirinda**, **Montage vidéo**, le texte sélectionné et une timeline fixe. Le statut live confirme le même projet et la même vue, mais le snapshot de l’agent n’a enregistré qu’un viewport de 160 × 28 points; aucune comparaison pleine fenêtre post-build n’est disponible. La capture montre encore les boutons d’ajout séparés dans l’en-tête, tandis que le code local contient déjà leur déplacement vers le menu **+**. Pour cette demande, elle sert donc seulement de baseline géométrique et de contenu.

La [proposition `proposal-timeline-resize.png`](proposal-timeline-resize.png) conserve le contenu et ajoute une poignée visible de 44 × 10 points, centrée dans l’espace réel entre l’aperçu et la timeline. Sa zone de glissement à la souris mesure 96 × 32 points et déborde de façon transparente de part et d’autre de la séparation; aucune rangée supplémentaire n’est réservée. Tirer vers le haut agrandit la timeline, tirer vers le bas la réduit. Le curseur de redimensionnement vertical et l’aide apparaissent au survol.

### Contrat de hauteur

- **Montage vidéo** : hauteur automatique actuelle au premier affichage; minimum de 205 points, ou `90 + 20 × nombre_de_pistes` en mode compact; maximum de 320 points.
- **Timeline** : hauteur automatique actuelle au premier affichage; minimum de 220 points; maximum de 450 points.
- Les deux maxima sont plafonnés par `(hauteur_disponible - 210 points)`, avec le minimum de capacité actuel de 160 points. Si l’espace est trop petit, les bornes se rejoignent; la hauteur reste toujours valide et l’aperçu conserve sa réserve.
- Un réglage manuel est partagé entre **Montage vidéo** et **Timeline**, et suit le workspace au changement de projet. Le calcul automatique revient au prochain lancement. Les limites se recalculent lorsque la fenêtre ou le nombre de pistes change; une valeur sauvegardée hors de la plage visible reste bornée à l’affichage.

### Contrôle de la proposition

La maquette n’ajoute ni action métier ni piste; elle ne fait qu’indiquer le contrôle de taille. Le changement est local au layout egui. Le build natif `gui-diagnostics` a été lancé dans une fenêtre de 1920 × 1032 points. Un glissement réel de souris sur la poignée a agrandi puis réduit la timeline; les deux butées ont été atteintes dans la vue **Timeline** : 220 points au minimum et 450 au maximum. La hauteur ne se règle pas au clavier. Dans une fenêtre très basse (hauteur disponible ≤ 370 points), les bornes actuelles convergent vers 160 points; la poignée reste affichée, mais le glissement ne peut plus changer la hauteur. Une adaptation dédiée sera nécessaire si ces hauteurs compactes doivent rester redimensionnables.

## Suivi — panneaux repliables dans Timeline — 26 octobre 2026

La disposition initiale décrite plus haut est conservée pour **Montage vidéo**. Dans **Timeline**, les côtés sont repliés au premier affichage; les commandes **Médias**, **Séquences** et **Inspecteur** les rouvrent. À partir de 920 points, les deux côtés peuvent être ouverts indépendamment; sous ce seuil, un seul panneau remplace l’aperçu pour garder ses commandes lisibles, tandis que la timeline reste visible. L’état de l’onglet est propre à Timeline. La [nouvelle fiche](../studio-timeline-collapsible-panels-2026-10-26/README.md) contient la comparaison et la proposition.
