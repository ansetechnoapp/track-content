# Largeur du terminal bas entre les panneaux

## Contexte

Le 6 octobre 2026, l’utilisateur a signalé que le terminal intégré ne respectait pas la disposition montrée par sa deuxième capture : comme dans VS Code, il doit occuper la colonne de travail centrale entre les panneaux latéraux.

## Symptôme observé

Dans la capture de Track Content Desktop, le terminal docké en bas partait au bord gauche de l’espace de travail central et s’étendait aussi sous le panneau de contexte droit.

## Cause confirmée

`render_bottom_terminal` appelait un `TopBottomPanel::bottom` avant `render_right_panel`. egui déclare le premier panneau comme le plus extérieur; le terminal réservait donc sa bande avant que le panneau droit ne réduise le rectangle disponible. Les captures et la séquence d’appels du code concordent.

## Résolution

Dans `native/track-content-desktop/src/app.rs`, le panneau droit est maintenant déclaré avant le terminal bas. Ce dernier est ainsi calculé dans la largeur restante après les panneaux latéraux. Le panneau central continue d’être déclaré en dernier.

## Prévention

Pour un panneau terminal bas qui doit rester entre les panneaux latéraux egui, réserver d’abord les panneaux gauche et droit puis déclarer le terminal bas. L’ordre des appels de panneaux définit leur emboîtement et leur rectangle disponible; vérifier cet ordre avant d’ajuster des largeurs persistées.

## Validation

Inspection statique du code appelant et de la documentation/source locale egui : l’ordre actuel réserve le panneau droit avant le terminal; le terminal est ensuite suivi du `CentralPanel`. Aucun test, formatage, build ou essai de fenêtre n’a été exécuté après le changement. Le rendu avec le binaire reconstruit reste à confirmer.

## Limites

La position est corrigée au niveau des rectangles egui selon leur ordre de réservation; la capture du résultat après reconstruction n’est pas disponible dans cette tâche.
