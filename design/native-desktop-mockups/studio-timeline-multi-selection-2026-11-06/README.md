# Multi-sélection Timeline, Lisibilité du menu de piste et Suppression de piste — 6 novembre 2026

## Contexte et demande

L'utilisateur a exprimé 3 besoins majeurs dans le Studio de montage de Track Content Desktop :
1. **Multi-sélection dans la timeline** : Pouvoir sélectionner plusieurs éléments simultanément, avec gestion rigoureuse de tous les cas de figure (gestes de sélection, déplacement groupé, suppression groupée, comportement de l'inspecteur).
2. **Lisibilité du menu « Actions de la piste »** : Le menu contextuel était quasiment illisible (texte gris très sombre sur fond sombre).
3. **Supprimer une piste** : Pouvoir supprimer directement une piste même si elle contient des clips, avec annulation immédiate (`Ctrl+Z`).
4. **Comportement de l'inspecteur pour plusieurs éléments (notamment textes)** : Recherches comparatives avec les standards industriels (Premiere Pro, DaVinci Resolve, CapCut) pour définir un comportement non-destructif et intuitif.

## Références visuelles du dossier

- `capture-user-menu.png` : Capture de référence fournie par l'utilisateur montrant le menu « Actions de la piste » assombri et illisible.
- `capture-user-timeline.png` : Capture de référence montrant la sélection unique d'un clip texte et son inspecteur individuel.
- `proposition-maquette.png` : Maquette fidèle intégrant les trois corrections (menu contrasté, multi-sélection timeline et inspecteur par lot).

## Spécification de conception appliquée

### 1. Menu contextuel de piste (Lisibilité & Suppression directe)
- **Fond et contraste** : Fond `PANEL` sombre avec bordure `SEPARATOR` (`#333742`) et espacements standard.
- **En-tête** : `Actions de la piste · [Nom de la piste]` en gras et blanc franc `TEXT` (`#EEF2F6`).
- **Actions standard** :
  - `Renommer…` (actif, couleur `TEXT`)
  - `Déplacer vers le haut` (inactif en couleur atténuée `#667085` si piste index 0, sinon `TEXT`)
  - `Déplacer vers le bas` (actif en couleur `TEXT` si index < count - 1)
- **Supprimer la piste** :
  - **Condition d'activation** : Active dès lors qu'il reste plus d'une piste (`tracks.len() > 1`) et que la piste n'est pas verrouillée (`!track.locked`). La présence de clips sur la piste ne bloque plus la suppression.
  - **Couleur** : Rouge d'alerte `ERROR` (`#F04438`) pour une identification immédiate de l'action destructive.
  - **Comportement au clic** : Supprime la piste ainsi que tous les clips qui y résident (vidéo, image, texte, son) sans boîte de dialogue modale superflue.
  - **Historique & Annulation** : L'opération est une transaction unique dans l'historique de la composition. `Ctrl + Z` ou le bouton Annuler du Studio rétablit intégralement la piste, tous ses clips et leurs réglages.

### 2. Multi-sélection Timeline (Gestes & Interactions)
- **`Ctrl + Clic` / `Cmd + Clic`** : Bascule un clip dans la sélection (l'ajoute ou le retire de `selected_clip_ids`).
- **Clic simple sans modificateur** : Sélectionne uniquement le clip cliqué (réinitialise la sélection à ce clip unique).
- **Rectangle de sélection (Marquee)** : Cliquer-glisser sur le fond de la timeline trace un rectangle semi-transparent cyan (`rgba(20, 184, 166, 0.15)`) avec contour accentué. Tous les clips dont le rectangle intersecte la boîte de sélection sont ajoutés à la sélection.
- **Bordure visuelle** : Tous les clips sélectionnés reçoivent la bordure d'accentuation cyan active (`#14B8A6` / `ACCENT`).
- **Déplacement groupé** : Glisser n'importe quel clip du groupe sélectionné translate tous les clips du groupe du même décalage $\Delta t$. Butée collective appliquée à $t \ge 0$.
- **Suppression groupée** : Touche `Suppr` ou `Backspace` supprime tous les clips sélectionnés dans une même étape Undo.
- **Scission groupée** : L'outil découper ou `Ctrl + K` scinde l'ensemble des clips sélectionnés positionnés sous la tête de lecture.

### 3. Inspecteur en multi-sélection
- **En-tête** : `Inspecteur · N clips sélectionnés` avec sous-titre de catégorie (ex. `TEXTE À L'ÉCRAN (LOT HOMOGÈNE)` ou `SÉLECTION MIXTE`).
- **Cas homogène Texte (conforme aux recherches industrie)** :
  - **Champ texte (phrase)** : Présenté en lecture seule avec le libellé `[ Textes multiples · N phrases distinctes ]` pour empêcher l'écrasement involontaire des paroles / sous-titres distincts.
  - **Taille de police** : Affiche la valeur commune (ou `—` si variée). Ajuster le curseur applique la nouvelle taille à l'ensemble des clips sélectionnés.
  - **Couleur** : Affiche la teinte commune ou mixte. Le sélecteur applique la nouvelle couleur à l'ensemble du lot.
  - **Alignement (Gauche, Centre, Droite)** : Affiche l'alignement partagé et permet d'aligner tous les clips sélectionnés.
  - **Gras** : Case à cocher collective.
  - **Position (X%, Y%)** : Coordonnées relatives partagées.
- **Cas hétérogène (clips mixtes)** :
  - Badge de décompte (`X vidéo, Y texte, Z audio`).
  - Masquage des contrôles incompatibles.
  - Bouton global de suppression groupée.
