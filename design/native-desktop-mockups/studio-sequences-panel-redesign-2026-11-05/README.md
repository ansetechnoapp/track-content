# Refonte du panneau Séquences — 5 novembre 2026

## Périmètre

Refonte ciblée de **Studio de montage → Montage vidéo → Séquences**, à partir des deux captures utilisateur. Le reste du Studio sert de contexte visuel et de shell de référence; ses commandes et dispositions ne sont pas redessinées.

Les captures utilisateur montrent une longue suite de noms presque identiques, les heures et durées au même niveau visuel, de petites flèches à droite et une info-bulle qui couvre la ligne suivante. La tâche à préserver est de lire l’ordre, sélectionner un clip, le réordonner ici ou le glisser vers la timeline.

## Preuves de départ

- `capture-utilisateur-liste.png` (497 × 506) montre les onze éléments au début de la liste.
- `capture-utilisateur-selection-tooltip.png` (506 × 505) montre les éléments 04 à 11, le clip 09 sélectionné et l’info-bulle de glissement.
- `baseline-live-2026-11-05.png` (1920 × 1028) est une capture native du Studio ouvert, prise le 5 novembre par `agent-control.mjs snapshot` dans la session live identifiée par `agent-control.mjs status`. Le viewport était de 1920 × 1028 points à `pixels_per_point = 1`. Le projet et la composition affichés sont ceux de la fenêtre de l’utilisateur; aucun état n’a été modifié pour cette capture.
- Le build exact de cette fenêtre n’est pas indiqué par le reçu de statut. Les contrôles visibles et les textes du panneau correspondent à la source lue; cette comparaison n’établit pas une empreinte identique du binaire.

La source actuelle est `native/track-content-desktop/src/app/editing_studio_composition_ui.rs`, dans le rendu de l’ordre narratif et l’aide de glissement. La capture live confirme les onglets, le titre, l’aide, les lignes, les valeurs et les deux flèches. Le premier plan visible dans la fenêtre live n’est pas sélectionné; le deuxième visuel de l’utilisateur documente l’état sélectionné.

## Proposition

La proposition conserve les mêmes onglets, séquences, valeurs, sélection, glissements, verrous et flèches. Elle donne un repère de rang plus visible, sépare le type vidéo du nom de source, distingue **DÉBUT** et **DURÉE**, donne plus de présence aux flèches et limite leur info-bulle aux situations où le nom est tronqué. L’aide permanente en haut explique déjà le glissement; l’info-bulle redondante sur chaque ligne disparaît pour ne plus recouvrir la ligne voisine.

![Montage vidéo avec la proposition appliquée au panneau Séquences](proposition-grand-ecran.png)

La vue étroite ci-dessous est une proposition locale de 384 × 504 pixels, recadrée sans shell. Elle montre le même défilement que la deuxième capture utilisateur et la sélection du clip 09. Cette dimension est simulée; elle ne constitue pas une capture de l’application ni un point de rupture mesuré.

![Détail compact du panneau Séquences](proposition-panneau-compact.png)

Les visuels déterministes sont produits à partir de la capture live et des valeurs visibles par `render-proposal.mjs`. `proposition-panneau-large.svg` et `proposition-panneau-compact.svg` gardent les compositions éditables.

## Contrat et état

Le contrat détaillé est dans [`implementation-spec.md`](implementation-spec.md). Il conserve la sélection, le glisser-déposer, les déplacements par flèches, le nombre de clips, les liens éventuels, les états de verrouillage et les actions de création/ajout. Il définit aussi la troncature, l’accès au nom complet et les tailles de ligne.

Les images de proposition ne prouvent pas les interactions. La capture post-build et les limites de revue sont consignées ci-dessous.

## Implémentation et revue post-build

L’implémentation est dans `sequence_clip_drag_label` et `composition_sequence_list` de `native/track-content-desktop/src/app/editing_studio_composition_ui.rs`. Les lignes gardent leur sélection, glissement et mutations par flèches. Leur nom est aligné à gauche; le rang et le type média reçoivent une couleur distincte, y compris les vrais types audio **Voix off**, **Musique** et **Effet sonore**; le libellé long est mesuré avec les polices affichées et raccourci par une ellipse quand nécessaire; la deuxième ligne rend **DÉBUT**, **DURÉE** et le compte de liens. Les commandes du panneau et leurs états n’ont pas changé. Le tooltip d’action redondant a disparu; si un libellé est tronqué, le survol révèle le nom complet et, le cas échéant, la raison qui bloque le déplacement.

Le bundle diagnostique `4cc8245292ec8162855a381c88b9cc2acaf71661d1ca94d2b156171a2d5706d1` a compilé le 5 novembre 2026 avec `Build-AgentUpdate.mjs --diagnostics` et `gui-diagnostics`. SHA-256 exécutable : `36d43477e05af86baf72defbd342f6385e74e49182ed7930efa4f6ffef9304d5`. Le constructeur signale quatre avertissements dans d’autres modules Rust (imports inutilisés, code mort); aucun n’est dans le panneau retouché. Le raccourci Windows n’a pas été activé. La fenêtre live existante conserve son processus et ne charge pas ce nouveau bundle avant un redémarrage normal.

La capture large ci-dessous est une capture diagnostique native du build exact à 1920 × 1028 points. Elle utilise la fixture synthétique `composition` (deux clips narratifs, aucun média utilisateur); le manifeste confirme `fixtureRevisionUnchanged: true`. Le panneau fait environ 420 pixels dans cette fixture, car Projets est ouvert, contre 489 pixels dans la capture live et la maquette large. La capture vérifie le layout visible du panneau, sans tester l’équivalence des actions, le focus clavier ou le paquet de release.

![Capture diagnostique post-build du panneau Séquences — 1920 × 1028](capture-post-build-large.png)

Une deuxième capture du même bundle sélectionne le clip vidéo synthétique. Elle montre la sélection sur la ligne tout en gardant son ordre, ses métadonnées et ses flèches visibles.

![Capture diagnostique post-build avec un clip sélectionné](capture-post-build-selected.png)

[Détail recadré de la liste sélectionnée](capture-post-build-selected-panel.png).

À 980 × 680, le shell passe à sa navigation compacte existante (**Médias**, **Bibliothèque**, **Aperçu**, **Inspecteur**) et n’expose pas la liste **Séquences**. La capture compacte ci-dessous provient du bundle `c0e721dded067ab86d445d5a67d866d9c2cc6158b502724ac81806d832fc0bc1`, compilé juste avant le bundle final; les deux changements finaux concernent les infobulles de lignes et la couleur des libellés audio, pas le shell compact. Une tentative de recapture compacte avec le bundle final a échoué sans diagnostic fourni par le harnais. Cette refonte ne change pas la navigation ni les breakpoints.

![Shell compact existant — capture diagnostique 980 × 680](capture-post-build-compact-shell.png)

L’audit de suivi a corrigé la troncature des noms qui pouvait couper un graphème (accent combiné ou emoji composé); un test unitaire ciblé couvre ces deux cas. Les compteurs emploient maintenant le singulier au besoin, et le nombre de clips liés s’accorde correctement (`1 lien`, `N liens`). Les captures finales contiennent toujours des noms courts; un libellé réellement tronqué n’a pas été capturé. Le déplacement au clavier, le lecteur d’écran, le clic/glissement en fenêtre réelle et le redémarrage de la fenêtre utilisateur restent à qualifier.
