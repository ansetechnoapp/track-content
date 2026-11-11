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

## Suivi du 11 novembre — portée confirmée

Cette demande ne concerne que la rangée globale encadrée dans la nouvelle capture. Le bouton **Partager cette sélection** de l’Inspecteur n’est pas dans son périmètre. Le code courant et la capture live de la session `2fdd9138-ebf9-43fb-a88e-217c252d45b0` ont été comparés avant la correction : `top_toolbar` dessinait la rangée globale alors que `Screen::EditingStudio` était actif; le live montrait **Studio de montage**, **Accueil agents**, **Navigateur** et **+**. La capture identifiée est à 1920 × 1028, sous-vue **Audio** avec la modale TTS ouverte, SHA-256 `0496079e0aa132e5552a2046cb27941aab9ab889baddf3e59a28982951230cd4`. La capture utilisateur jointe est en **Montage vidéo**, build inconnu.

La [maquette ciblée](proposal/proposal-user-capture-strip-removed-2026-11-11.png) est un recadrage déterministe de la capture utilisateur : elle ne change que la rangée globale, retire son annotation rouge, conserve le menu Windows et les onglets locaux du Studio. Elle est recadrée à 1923 × 650 pour montrer l’en-tête et le début de la zone de montage; elle n’est pas une simulation complète de la hauteur libérée.

### Contrat d’implémentation actualisé

- Sous Windows et uniquement sur `Screen::EditingStudio`, `top_toolbar` retourne avant de créer `application-toolbar`.
- La barre de titre, **Fichier / Modifier / Affichage / Aide**, le menu d’espaces **+** de la barre de titre et les panneaux locaux du Studio restent visibles.
- **Affichage** conserve les routes existantes vers les autres écrans. `workspace_tab_strip` et son état ne sont pas modifiés; la rangée reste disponible hors Studio.
- Le code de l’Inspecteur, le bouton de partage, les données, les préférences et les autres plateformes restent hors périmètre.

### Vérification post-build

- Capturer **Montage vidéo** et une autre sous-vue du Studio à 1920 × 1028 : aucune rangée globale; les menus et onglets locaux sont visibles.
- Capturer **Accueil agents** ou **Navigateur** à 1920 × 1028 : rangée globale toujours visible.
- Capturer **Montage vidéo** à 980 × 780 : vérifier l’absence de clipping après suppression de la rangée.
- Les captures diagnostiques vérifient le rendu déclaré; elles ne prouvent pas les clics dans la fenêtre live.

### Résultats du 11 novembre 2026

`Build-AgentUpdate.mjs --diagnostics` compile le bundle `62af67959b552f24b8bb42147a0f36ac6c4cd9c4e2f504c6c1581d3171ffa065` (SHA-256 exécutable `5cf8976149028e90d8515b50a10c22fbb2230057b103cf6b0739ef909b021418`). Captures visuellement inspectées : Montage vidéo large et compact, Audio large et Accueil agents large, sous `post-build-2026-11-11/`. La rangée est absente dans les deux vues Studio et visible dans Accueil. L’en-tête et les onglets locaux restent. Les captures sont synthétiques et ne valident pas les clics. La build standard sans `gui-diagnostics` compile aussi : bundle `983ff245c1338faa013365b2abd125b31e57e22a6dd4693d886680c048f34124`, exécutable SHA-256 `d7a8dd6f21919aeb7e72318c3fd7ae4133650c52b88fb96f0271f67177f67ac4`; `latest.json` le référence.

Le rendu compact replie les onglets locaux et tronque la durée de lecture de l’aperçu à droite. La largeur n’étant pas modifiée par le retrait vertical et aucun baseline compact courant n’étant disponible, ce point est consigné sans l’attribuer à cette modification. La build signale un avertissement `unused_mut` existant dans `script_ui.rs`; `rustfmt --check` signale uniquement des lignes préexistantes ailleurs dans `shell_ui.rs`. `git diff --check` passe. Aucun test automatisé n’a été lancé.

Le bundle standard est publié en staging mais non activé : le dépôt contient d’autres modifications locales hors périmètre, et l’instruction du projet interdit d’activer une build qui les inclurait sans revue. Le processus live reste sur `target/debug/track-content-desktop.exe` et requiert un redémarrage avec le bundle standard activé pour montrer le changement.
