# Redimensionnement des panneaux des autres vues du Studio — 4 novembre 2026

Cette fiche étend le contrôle de glissement horizontal de **Montage vidéo** aux vues du Studio qui ont des colonnes côte à côte. L’inventaire avant code et les limites visuelles sont dans [implementation-spec.md](implementation-spec.md); les références sont dans `baseline/` et les superpositions proposées dans `mockup/`.

## Portée

- **Frame sélectionnée** : largeur du panneau commentaires et séparation interne entre l’aperçu Frame et la Planche lorsqu’ils tiennent côte à côte.
- **Lecteur vidéo** : largeur de la liste de revue.
- **Timeline** : largeur des panneaux latéraux Médias/Calques et Inspecteur, seulement lorsqu’ils sont ouverts.
- **Texte & audio** : largeur Script et Inspecteur lorsque les trois colonnes tiennent; l’aperçu prend l’espace restant.
- **Montage vidéo** : comportement existant conservé avec le même contrôle partagé.
- **Visuels du script** : aucun changement; Script, Recherche et Timeline dédiée sont des onglets exclusifs sans séparateur comparable.

Chaque poignée est interactive sur 16 points, indique le curseur de redimensionnement, annonce son rôle et expose une infobulle. Les largeurs réglées sont temporaires à la session et indépendantes d’une vue à l’autre; elles sont clampées quand l’espace change. Les poignées horizontales existantes au-dessus des timelines restent indépendantes.

## Références et propositions

- `baseline/text-audio-wide-1920x1028.png` : fixture synthétique large de Texte & audio issue du 2 novembre.
- `baseline/timeline-media-inspector-open.png` : proposition historique avec Médias et Inspecteur ouverts; ce n’est pas une capture du build courant.
- `mockup/text-audio-wide-hover.png` et `mockup/timeline-media-inspector-open-hover.png` : overlay cyan des emplacements visés, rendu par `render-mockups.mjs`.

Les superpositions représentent les poignées survolées pour expliquer leur placement; elles ne prétendent pas simuler une interaction.

## Vérification post-build

Le build diagnostics final a réussi le 4 novembre 2026. Bundle : `d2223b5f8e35236d65ac8a5b535bfee1648a4b41d449b19ccedc5a1cb2eb60fb`; SHA-256 de l’exécutable : `cb1eda7ccf7efc8a014c72e052e3c911bae8c86fc2f8ec85a32950cf217a054c`. Le bundle n’a pas été activé. La compilation conserve des avertissements Rust dans des modules de classement vocal, de navigateur et de stockage déjà présents dans l’arbre; elle ne signale pas d’erreur.

Les huit captures diagnostiques proviennent toutes de ce bundle, ont été relues visuellement et sont conservées avec leur manifeste dans `post-build/` :

- [Frame sélectionnée](post-build/frame-wide/editing-studio-frame.png) — 1 920 × 1 028; poignées scène/commentaires et aperçu/planche visibles.
- [Lecteur vidéo](post-build/video-wide/editing-studio-video.png) — 1 920 × 1 028.
- [Timeline large](post-build/timeline-wide/editing-studio-timeline.png) — Médias et Inspecteur ouverts, 1 920 × 1 028.
- [Timeline compacte](post-build/timeline-compact/editing-studio-timeline.png) — disposition empilée, 980 × 780.
- [Texte & audio large](post-build/text-audio-wide/editing-studio-text-audio.png) — Script / aperçu / Inspecteur, 1 920 × 1 028.
- [Texte & audio compact](post-build/text-audio-compact/editing-studio-text-audio-compact.png) — onglets Script / Aperçu / Inspecteur, 980 × 780.
- [Montage vidéo](post-build/montage-wide/editing-studio-montage-video.png) — contrôle existant, 1 920 × 1 028.
- [Visuels du script](post-build/script-visuals/editing-studio-script-visuals.png) — onglets exclusifs, 1 920 × 1 028.

Les manifestes confirment que les fixtures sont restées inchangées; `visualInspectionComplete` est vrai. Les aperçus média synthétiques peuvent être noirs ou présenter des sources absentes; ces captures valident la disposition et la présence des poignées, pas le rendu des médias. Aucun glissement physique n’a été exécuté dans une fenêtre utilisateur, le paquet release n’a pas été testé et le bundle n’est pas activé.
