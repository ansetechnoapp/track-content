# Animation des captures CapCut — preuve après implémentation

**État :** réagencement appliqué au module natif et capturé dans le build live `dd195e584e9fdce54d334b3ef2e85dc75c4548fe3561999cae1aa095610a0ebb` (23 octobre 2026). Les quatre captures ci-dessous montrent le même écran avant et après, avec le panneau droit masqué puis visible.

## Comparaisons

![Avant et après, panneau droit masqué](comparison-panel-hidden.png)

![Avant et après, panneau droit visible](comparison-panel-visible.png)

## Changements appliqués

1. **Projet actif :** carte verticale réduite en bandeau horizontal; nom, `projectId`, `draftId`, titres Studio/CapCut et bouton de changement conservés.
2. **Panneau masqué :** capture de la timeline et vidéos regroupées dans la colonne gauche; éditeur « Templates et réglages » dans la grande colonne droite.
3. **Templates :** les six choix sont organisés en grille 3 colonnes à largeur normale et 2 colonnes quand la zone se rétrécit. Les réglages sont alignés; Intensité, Mouvement, Fond et Accent restent distincts.
4. **Sortie :** estimation, nom de piste et insertion rassemblés dans une carte dédiée sous la zone de travail; les actions natives restent en dessous.
5. **Panneau visible :** sous 760 px de largeur centrale, les colonnes s’empilent dans la page défilante pour éviter le débordement horizontal. Le panneau partagé garde sa visibilité et sa largeur habituelles.
6. **Comportement :** valeurs, contrôles, persistance, import/export JSON et actions existantes conservés. Aucun job d’extraction CapCut, rendu ni insertion n’a été lancé pour produire la preuve visuelle.

## Captures live

| État | Avant | Après |
|---|---|---|
| Panneau masqué | [baseline-no-panel-live.png](baseline-no-panel-live.png) | [after-hidden-live.png](after-hidden-live.png) |
| Panneau visible | [baseline-panel-visible-live.png](baseline-panel-visible-live.png) | [after-visible-live.png](after-visible-live.png) |

Les images avant sont les captures Desktop live du 23 octobre 2026; les images après sont les captures du bundle `dd195e58…` lancé après compilation. Chaque capture mesure 1280 × 820 px, DPR 1, sur le projet « Une minute pour commencer » (`projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705`).

La capture avec panneau montre la bande Flow et la géométrie du dock. Les captures natives du framebuffer egui n’incluent pas les pixels internes de la surface CEF; la zone blanche du navigateur intégré n’est donc pas une preuve de son contenu.

## Implémentation et vérification

L’écran est dans [`frame_animation_ui.rs`](../../../native/track-content-desktop/src/app/frame_animation_ui.rs). Le build a réussi avec le script `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs`; le nouveau bundle a été ouvert pour capturer les deux états. Aucun test n’a été lancé.

Les fichiers `after-hidden.png`, `after-visible.png`, `mockup.html` et `mockup-panel-visible.html` sont les maquettes statiques de départ; ils sont conservés comme historique. Les comparaisons présentées ci-dessus utilisent les captures après live.

ImageGen n’a pas été utilisé pour redessiner l’interface : les captures natives gardent les libellés, valeurs et contrôles réellement rendus par l’application.
