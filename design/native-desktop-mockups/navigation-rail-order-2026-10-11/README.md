# Réordonner le rail de navigation — 11 octobre 2026

## Demande et portée

L’utilisateur demande de déplacer l’icône actuellement séparée sous les destinations vers la première position en haut du rail. Le code identifie cette icône comme « Bibliothèque des modules et ressources » : elle ouvre ou ferme la bibliothèque latérale sans changer l’écran actif.

Seul le rail natif de l’écran Accueil agents est concerné. Les destinations, leurs actions, le projet actif, les onglets, les panneaux et la WebView ne changent pas.

## Capture actuelle avant modification

![Capture live de l’accueil agents avant modification](baseline-live.png)

La capture live vient du processus Track Content Desktop PID 18116, exécuté depuis native/track-content-desktop/target/debug/track-content-desktop.exe. Fenêtre capturée : 1936 × 1044 px. État visible : Accueil agents sélectionné, projet « La discipline bat la motivation » actif, historique de scripts à 5 et reprises à 4. La capture a été prise avec PrintWindow sur la fenêtre native; ce n’est pas une maquette.

Le rail observé correspond à native/track-content-desktop/src/app/shell_ui.rs, fonction navigation_rail : Accueil agents, Projets, Importer les projets, Nouvelle production, Opérations et résultats, Outils web, séparateur, Bibliothèque des modules et ressources, séparateur, Paramètres. La source définit une cible de 48 × 48 points avec une icône centrée d’environ 20 × 20 points dans native/track-content-desktop/src/shell_icons.rs, fonction rail_button. Les icônes seules de la capture et leurs infobulles attendues correspondent aux destinations de la source.

Le contenu de l’accueil visible correspond à home_dashboard_ui.rs : le titre et l’action de création, les quatre métriques dynamiques, les sections Plan et tâches, Échecs et validations à reprendre et Exécutions récentes. Le panneau droit affiche le contexte « Accueil agents » et le projet actif avec son état CapCut, conformément à shell_ui.rs. La capture est dans le thème sombre avec une fenêtre large; aucune donnée de projet n’a été modifiée pour cette maquette.

## Maquette pré-code

![Maquette pré-code : Bibliothèque en première position, Accueil agents en deuxième](proposed-rail-order.png)

Cette image est une composition raster déterministe faite à partir de la capture live. Seuls les pixels du rail ont été réordonnés. Les libellés, cartes, métriques, statuts, menu supérieur, onglets, panneaux et dimensions reprennent la capture actuelle. L’image a été comparée au code et à la capture de référence avant tout changement Rust.

### Spécification

Ordre proposé :

1. Bibliothèque des modules et ressources — même icône Navigation, même infobulle, même action d’ouverture/fermeture.
2. Accueil agents.
3. Projets.
4. Importer les projets.
5. Nouvelle production.
6. Opérations et résultats.
7. Outils web.
8. Paramètres après le séparateur final.

Le séparateur qui encadrait auparavant la Bibliothèque est placé après celle-ci; le second reste avant Paramètres. La largeur de 76 points, les cibles de 48 × 48 points, les icônes, la sélection actuelle d’Accueil agents et les comportements clavier restent inchangés. Aucun libellé permanent, état, destination ou mouvement n’est ajouté.

### Revue de la maquette pré-code

La première icône de la proposition est bien celle de la Bibliothèque et vient de la capture de référence. L’accueil reste l’écran sélectionné, déplacé à la deuxième position. Les six destinations gardent leur ordre et leur icône; Paramètres reste après le séparateur final. Aucun texte, bouton ou statut n’a été ajouté, supprimé ou dupliqué. Tout le contenu hors rail est pixel-identique à la capture de référence.

## Implémentation et revue

L’ordre a été déplacé dans navigation_rail de shell_ui.rs. Le bouton Navigation conserve la même fonction de bascule, son infobulle et son nom accessible; les boutons des destinations et Paramètres conservent leurs actions.

Le formatage ciblé avec rustfmt et git diff --check passent. cargo build --locked --jobs 2 a réussi pour la cible de revue puis pour la cible habituelle target/debug sous le bail partagé du scheduler (4 096 Mio, 2 threads, verrou cargo-target:native-track-content-desktop). Aucune suite de tests n’a été exécutée.

![Capture live du build modifié, dans le même viewport](after-live.png)

La capture post-build vient du PID 14756, lancé depuis native/track-content-desktop/target/debug/track-content-desktop.exe, au viewport 1936 × 1044 px. Elle montre la Bibliothèque en première position, le séparateur, Accueil agents toujours sélectionné en deuxième position, puis les six destinations dans le même ordre et Paramètres après le séparateur final. Le projet et les métriques visibles correspondent à la capture de base : même projet actif, 0 plan récent, 5 exécutions, 0 active et 4 reprises. L’image post-build a été comparée à la maquette pré-code : l’ordre, les icônes, la sélection et les séparateurs concordent.

Une barre verticale claire apparaît à la limite droite du panneau principal dans la capture post-build alors qu’elle est sombre dans la capture de base. Elle est hors de la zone modifiée et n’a pas été investiguée dans cette tâche.

## Critères d’acceptation satisfaits

- L’icône Bibliothèque est la première cible du rail et conserve son action d’ouverture ou fermeture sans changer l’écran.
- Accueil agents est la deuxième cible; les autres destinations conservent leur ordre et leurs actions.
- Paramètres reste la dernière cible après le séparateur.
- Les infobulles, noms accessibles, dimensions et comportement clavier des boutons sont conservés.
- La capture du build standard confirme l’ordre et l’état sélectionné dans la fenêtre Windows.