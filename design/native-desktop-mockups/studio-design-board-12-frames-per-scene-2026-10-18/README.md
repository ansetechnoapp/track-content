# Studio de montage — 12 frames distinctes par scène — 18 octobre 2026

## Demande utilisateur

À partir de maintenant, chaque scène d’une planche de conception doit présenter **12 images distinctes**. Les versions v1, v2, etc. restent des révisions de la même frame et ne comptent pas comme des frames supplémentaires.

## Portée

Écran ciblé : **Studio de montage → Frames de conception**.

Le modèle comporte déjà plusieurs frames par scène et le panneau les affiche en grille. La limite actuelle est métier : la préparation et l’approbation n’exigent qu’une frame par scène. La proposition rend la règle de douze visible au niveau de chaque scène et conserve les densités de grille existantes 1/6/12, qui contrôlent seulement la disposition.

## Évidence de départ

- Capture et enregistrement d’écran fournis par l’utilisateur le 18 octobre 2026 : modal **Frames de conception**, projet « Une minute pour commencer », contrôle « Cartes par ligne » sur 1 et une frame affichée dans chacune des deux premières scènes.
- Le libellé `1 frame(s)` et les cartes visibles correspondent à `scene.frames.len()` et à la boucle des frames dans `src/app/editing_studio_design_ui.rs::scene_lane`.
- `DesignStore::board` et `approve_board` dans `src/editing_studio/design.rs` n’exigent actuellement qu’au moins une frame par scène.
- La capture n’identifie pas le hash du binaire. Les libellés et l’état visibles correspondent au code source présent; cette correspondance est constatée statiquement, pas par inspection de la build exécutée.

## Proposition visuelle

![Planche de conception avec 12 frames distinctes par scène](mockup-12-frames-per-scene.svg)

La maquette conserve les commandes existantes. Elle sélectionne la densité 12 pour illustrer une fenêtre large, affiche le compteur **12 / 12 frames** dans chaque scène, et montre une planche complète. Les vignettes sont des formes abstraites **synthétiques**, uniquement destinées à rendre visible la disposition; elles ne représentent pas des images de production.

L’[état incomplet](incomplete-scene-state.svg) montre une seule frame réelle dans une scène de démonstration : compteur `1 / 12`, onze frames manquantes et validation désactivée. Les versions de cette carte ne sont pas comptées comme des images supplémentaires et aucun emplacement vide n’est inventé.

## Correspondance et comportement

| Élément | Comportement prévu |
|---|---|
| `Cartes par ligne` 1/6/12 | Inchangé : contrôle le nombre maximal de colonnes, avec adaptation à la largeur disponible. |
| `12 / 12 frames` dans l’en-tête d’une scène | Compte les frames distinctes. Les révisions d’une frame ne font pas augmenter ce compteur. |
| Scène incomplète | Affiche `n / 12 frames`; indique le nombre de frames manquantes et empêche l’approbation. |
| Séquence des frames | Une scène complète contient une frame à chacun des rangs 1 à 12. Une présentation de frame hors de cette plage est refusée. |
| Approbation/rendu | Une planche n’est approuvable et utilisable pour une animation que lorsque toutes ses scènes ont exactement 12 frames et que les autres gardes existantes passent. |
| Données déjà présentes | Aucune frame fictive ou dupliquée n’est créée. Les planches qui ne respectent pas la nouvelle règle sont indiquées comme incomplètes et doivent recevoir les frames manquantes avant une nouvelle approbation. |

## Implémentation et revue post-build — 18 octobre 2026

La planche affiche un compteur `n / 12 frames` dans chaque scène et le quota dans sa barre de commandes. Les nouvelles frames ne peuvent utiliser que les rangs 1 à 12; un rang déjà occupé ou une empreinte d’image déjà présente dans la scène est refusé. Les versions restent rattachées à leur frame. L’approbation vérifie 12 frames, les douze rangs, 12 empreintes d’image distinctes, les fichiers courants et l’absence de corrections ouvertes; l’animation exige toujours une approbation courante. Le mode **1** étire la carte horizontale sur toute sa rangée.

Le dépôt de revue vidéo utilise maintenant le manifeste `track-content-studio-review-v2`, qui donne les douze images et les informations de conception de chaque scène. Le modèle v1 n’est plus accepté par ce flux.

Le build `gui-diagnostics` réussit. SHA-256 du binaire : `e4c547013fe027da13cfcad1606cbefa9d433dbc98e537d0ba64a3258b452354`; bundle : `1c930d189bdb1e389899cdefb048e85ec708fc67ab3cd3ab8f3ca3f8ff4b50c8`. Les captures de la [planche 1920 × 1080](post-build-final/board-1920x1080.png), de la [planche 1600 × 1000](post-build-final/board-1600x1000.png), de la [planche 980 × 680](post-build-final/board-980x680.png), de [Frame sélectionnée](post-build-final/frame-1600x1000.png), de la [bibliothèque compacte](post-build-final/library-drawer-980x680.png) et leur [manifeste](post-build-final/snapshots.json) viennent d’un profil temporaire. Les 24 médias de fixture ont des empreintes distinctes. La capture large montre les douze cartes d’une scène en deux rangées de six et les compteurs `12 / 12` des deux scènes; la seconde scène se poursuit par défilement vertical. La capture compacte conserve le défilement lorsque la grille n’affiche qu’une partie des cartes.

Ces captures sont des diagnostics de framebuffer egui avec données et images synthétiques; elles ne lisent pas le projet utilisateur ni les pixels d’une surface CEF/WebView2. La capture **Frame sélectionnée** conserve l’état `Chargement de la frame…` et ne sert pas de preuve d’affichage média. Aucun clic, changement de densité ou approbation n’a été automatisé et aucun test n’a été lancé. Le build n’a pas été activé dans la fenêtre déjà ouverte; elle doit être redémarrée pour charger cette version. Les avertissements de compilation portent sur une cible `main.rs` dupliquée et du code Flow/terminal inutilisé, sans erreur de build.
