# Spécification d’implémentation

## Écran et état

- Surface : Track Content Desktop natif, écran `Screen::EditingStudio`, fenêtre Windows.
- Sous-vues concernées par le bandeau : **Montage vidéo**, **Timeline**, **Texte & audio**, et autres vues du Studio.
- Sous-vue concernée par le second retrait : **Montage vidéo**, Inspecteur avec la composition active.
- Référence utilisateur : `baseline-user-capture.png`, 1932 × 1033 pixels, build non identifié, panneau global Projets masqué, **Texte & audio** sélectionné.
- Baselines synthétiques du build source courant : `baseline-text-audio/` et `baseline-montage-video/`, 1920 × 1028 points; manifeste et empreinte dans chaque `snapshots.json`.

## Changements exacts

1. Dans `src/app/shell_ui.rs::top_toolbar`, retourner avant la création de `application-toolbar` uniquement sur Windows et lorsque `self.shell.screen == Screen::EditingStudio`. Ne pas modifier `workspace_tab_strip`, l’ordre, l’état actif, les fonctions de sélection/fermeture, ni les autres plateformes.
2. Dans `src/app/editing_studio_composition_ui.rs::inspector_panel`, masquer l’appel au bouton **Partager cette sélection** lorsque `editor_ui.view == EditingStudioView::MontageVideo`. Garder le bouton en **Timeline** et le partage de sélection déjà présent dans l’en-tête de la composition.
3. Ne pas modifier le bandeau de titre Windows, les vues locales du Studio, le panneau Projets, les données persistées ni la navigation des autres écrans.

## Revue du reflow et des accès

- La rangée globale occupe environ 30 points egui dans la capture diagnostique source. Sans le panneau, les panneaux du Studio commencent plus haut et utilisent la zone verticale ainsi libérée.
- La barre de titre reste l’en-tête natif : le menu **Affichage** donne accès à **Accueil agents**; le bouton navigateur conserve son action. La rangée d’onglets réapparaît hors du Studio pour sélectionner ou fermer les espaces ouverts.
- Pas de nouveau menu ni de nouvel état à persister. Les autres plateformes gardent leur barre d’outils et leurs commandes.
- Le partage conserve son libellé, son payload, son worker et son accès dans l’en-tête de la composition; seul son emplacement dans l’Inspecteur de **Montage vidéo** disparaît.

## Points de contrôle post-build

- À 1920 × 1028 : aucune rangée globale entre la barre de titre Windows et le Studio; les onglets locaux restent visibles; le panneau Projets et les panneaux du Studio gardent leur géométrie fonctionnelle.
- En **Montage vidéo** : l’en-tête de l’Inspecteur ne contient plus **Partager cette sélection**; l’en-tête de la composition conserve l’action.
- En **Timeline** : le bouton de partage dans l’Inspecteur reste visible.
- Hors Studio : les onglets globaux restent visibles et sélectionnables.
- À 980 × 780 : aucun chevauchement ou clipping créé par la rangée masquée.
- Aucun essai de clic live n’est déduit des captures synthétiques; la session Desktop utilisateur n’était pas connectée lors de la baseline.

## Revue pré-code

La proposition déterministe représente les deux retraits sans changer les autres labels ni contrôles. Le premier encadré correspond directement à `top_toolbar`. La correspondance du petit encadré au bouton de partage est une inférence : dans la capture fournie, l’Inspecteur appartient à **Texte & audio** et ce sous-écran ne possède pas ce bouton. Le retrait est limité à **Montage vidéo** pour conserver le comportement de **Timeline** et du partage dans l’en-tête.
