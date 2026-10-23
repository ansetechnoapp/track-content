# Comparaison vidéo A + vidéo B — implémentation et preuve visuelle — 23 octobre 2026

## Résultat

La refonte a été appliquée dans `native/track-content-desktop/src/app/comparison_ui.rs` et `src/app.rs`. Le bundle natif `c2ad23cd9216fafcbcdc048b9500005503d9119257a5683a3224c58a25d6540a` a été compilé, lancé et capturé dans l’écran Comparaison, projet **Une minute pour commencer**, brouillon révision 1, viewport `1280 × 820`.

Les quatre captures ci-dessous distinguent l’ancien écran live et le nouvel écran live. Les captures après proviennent du bundle compilé, pas des maquettes SVG pré-code. Le dock était réellement masqué ou affiché lors de chaque capture; `agent-control` rapporte les deux états. La capture egui n’inclut pas les pixels de la fenêtre enfant CEF : lorsque le dock est affiché, son viewport paraît blanc.

## Preuve visuelle avant / après

### Avant — panneau droit masqué

Le module est une longue page : le contexte et les actions sont suivis de **Modèle et format**, puis **Sources**. Les réglages consomment la largeur centrale.

![Avant — panneau droit masqué, capture native](references/before-panel-hidden-live.png)

### Après — panneau droit masqué

**Sources** devient l’étape d’entrée. La navigation prend la forme d’un rail à gauche et les fiches A et B utilisent deux colonnes. Le dock masqué rend toute la largeur au module.

![Après — panneau droit masqué, capture native du bundle compilé](implementation/after-panel-hidden-live.png)

### Avant — panneau droit affiché

Le dock Navigateur prend la droite; la longue page du module se comprime et ses sections restent empilées.

![Avant — panneau droit affiché, capture native](references/before-panel-visible-live.png)

### Après — panneau droit affiché

Le dock reste à droite et le module s’adapte à la largeur restante : la navigation devient une grille `2 × 2`, et les fiches A/B s’empilent dans la largeur réduite. Le statut de capture confirme `panel.visible: true`.

![Après — panneau droit affiché, capture native du bundle compilé](implementation/after-panel-visible-live.png)

## Changements appliqués

1. **Contexte projet plus lisible.** Le nom du projet prend la première ligne; `projectId`, révision de comparaison et `draftId` restent visibles sous le nom. L’action **Changer de projet actif…** est dans la même carte.
2. **Actions de fiche regroupées en haut.** Enregistrer, exporter et recharger restent accessibles au-dessus des étapes, avec leur état de disponibilité existant.
3. **Quatre étapes locales ajoutées.** **Sources**, **Séquence**, **Données & récit** et **CapCut & résultats** affichent leur groupe de contrôles dans le même module. **Sources** est l’étape initiale.
4. **Disposition pilotée par la largeur disponible.** À partir de `900 pt`, les étapes sont un rail vertical; sous ce seuil, elles sont une grille `2 × 2`. À partir de `700 pt`, A/B sont côte à côte; en dessous, elles s’empilent. Les sélecteurs A et B du registre s’empilent également sous `700 pt`.
5. **Contrôles existants répartis sans changer leurs actions.** Modèle, format et timeline sont dans **Séquence**; prix, textes, audio et intro dans **Données & récit**; précontrôle, sorties, historique et raccourcis dans **CapCut & résultats**. Les imports/FFprobe et leur progression restent visibles pendant le changement d’étape.
6. **État du dock indépendant de l’étape.** Le dock conserve son onglet et sa session. `Ctrl+J` masque ou affiche le panneau; la largeur centrale recomposée déclenche les dispositions ci-dessus.

## Implémentation et vérifications

- Le modèle garde l’étape active dans `ComparisonTaskState`; les tâches et la fiche continuent d’utiliser l’état du module existant.
- Bundle compilé : `c2ad23cd9216fafcbcdc048b9500005503d9119257a5683a3224c58a25d6540a`; SHA-256 de l’exécutable `63233ec7eb7af1d7fbd6c94d894b7e25b52cbc2592607778aa8ba38bde7fa501`.
- Pour débloquer la compilation d’un changement UI préexistant dans `src/app/script_ui.rs`, la closure `render_contents` est passée en `mut`, requis par son emprunt mutable. Ce correctif de compilation ne change pas le rendu.
- Capture après dock masqué : SHA-256 `41e6f52d1446dc64517ca7b1e3d889ba18ac3f833ba321dac3926f090a0749b2`.
- Capture après dock affiché : SHA-256 `388d911f7cde417a84b47a46d01c1235d977db88d124320c5ea117be4e9628c6`.
- La compilation du bundle a réussi. `rustfmt --check` passe pour `comparison_ui.rs`. Aucun test n’a été lancé.
- Le statut Desktop expose encore `Le pont des scripts agents ne répond plus.`; la capture et la navigation native vers le module Comparaison ont fonctionné. Cette erreur du pont n’a pas été corrigée ici.

## Maquettes pré-code conservées

Les fichiers `after-panel-hidden.png`, `after-panel-visible.png` et leurs SVG restent les propositions statiques faites avant l’implémentation. Les captures natives post-build, qui servent de preuve de l’écran réellement compilé, se trouvent dans `implementation/`.

## Fichiers

- [Avant, dock masqué](references/before-panel-hidden-live.png)
- [Après compilé, dock masqué](implementation/after-panel-hidden-live.png)
- [Avant, dock affiché](references/before-panel-visible-live.png)
- [Après compilé, dock affiché](implementation/after-panel-visible-live.png)
- [Spécification d’implémentation](implementation-spec.md)
- [Ancienne maquette SVG statique](after-panel-hidden.svg)
