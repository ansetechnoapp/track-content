# Diagnostic framebuffer des écrans natifs

## Faits observés

Les captures GDI ne rendent pas correctement la surface OpenGL sur ce poste. Un diagnostic eframe natif, sans navigateur, produit des PNG 1280×820 de l’accueil, des projets, opérations, production/import, des 18 modules et des deux ressources stickman. La première série de 25 captures utilise un projet synthétique, sans média ni brouillon réel.

La capture d’accueil révèle des cartes de largeurs variables avec chevauchement vertical. Speech montre des alertes jaunes/pastel peu lisibles sur le thème clair. Audacity présente le long inventaire de parité avant ses commandes exécutables; le module légendes utilise la même disposition.

## Causes confirmées

- La grille recalculait la largeur dans chaque cellule et imposait une hauteur de 112 points, insuffisante pour certains résumés.
- Les couleurs `LIGHT_RED`, `YELLOW` et `LIGHT_GREEN` étaient fixes, même sur fond clair.
- Les modules génériques plaçaient leurs formulaires après toutes les rubriques d’inventaire.

## Résolution appliquée

- Colonnes de largeur calculée une fois par rangée, hauteur déterminée par la carte la plus haute; capture d’accueil corrigée inspectée.
- Palette d’erreur/avertissement/succès adaptée au thème dans `src/ui_theme.rs`; remplacement des couleurs de statut dans `app.rs`. Test de contraste ≥4,5 sur les fonds natifs clairs/sombres, avec composition des fonds translucides/additifs.
- Inventaire/limites dans un panneau repliable par défaut; commandes Audacity et conversion des légendes immédiatement accessibles après le contexte.
- Feature `gui-diagnostics`, absente des builds ordinaires : commande fermée `--gui-snapshot <surface> <sortie.png>`, profil explicitement isolé sous TEMP, sortie sans écrasement, capture du framebuffer, délai et entrée clavier/pointeur neutralisée. Aucune approbation humaine simulée.
- Helper `packaging/test-gui-snapshots.mjs` : catalogue commun, baux partagés, captures sérielles, manifestes et empreintes; contrôle d’absence de plans/tâches et de révision modifiée.

## Validation et prévention

Les deux séries passent chacune 25/25 pour la production des PNG et l’intégrité de la fixture. Les 25 vues de la seconde série ont été inspectées visuellement. Trois captures après la retouche de l’aperçu sombre confirment aussi la lisibilité de Texte dynamique et Quiz vidéo et le libellé corrigé de Motion. Ces captures et les nouvelles actions HyperFrames restent des builds de diagnostic source, postérieurs à r33; aucune action d’approbation n’est exécutée.

L’inspection de la navigation révèle que sa hauteur fixe de 390 points cachait les deux ressources stickman sur la fenêtre 1280×820. Les quatre ScrollArea de l’historique partageaient l’identifiant egui par défaut, visible par des avertissements rouges. La navigation utilise maintenant la hauteur réellement disponible et les quatre listes ont des identifiants distincts. Trois captures corrigées de l’historique et des pages stickman confirment l’absence des avertissements et l’accès aux ressources sous les modules.

`cargo test --locked --jobs 2 --features gui-diagnostics` : 121 réussis, 0 échec, 1 test D1 local ignoré. `cargo build --locked --jobs 2 --features gui-diagnostics` passe; les trois captures de confirmation passent avec révision de la fixture inchangée, sans tâche ni décision humaine.

Conserver une capture framebuffer comme preuve du rendu OpenGL; ne pas conclure à une fenêtre vide à partir de GDI. Distinguer capture produite, contrôle visuel et parité des actions. Ces sources sont après r33; elles ne sont pas dans le ZIP installé r33. Le diagnostic ne remplace pas le contrôle du paquet Release, les médias/résultats réels, les validations humaines, les actions CapCut sur copies et le flux complet demandé.
