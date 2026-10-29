# Spécification — nettoyage des pistes vides

## Comportement

1. Lorsqu’une composition est ouverte, sélectionnée ou actualisée depuis le stockage, retirer les pistes sans clip vidéo, image, texte ou audio.
2. Après suppression d’un clip ou déplacement d’un clip vers une autre piste, retirer les pistes devenues vides. Le nettoyage est atomique avec l’édition et peut être annulé par **Annuler**.
3. Toujours conserver au moins une piste, conformément au modèle de composition. Si tous les clips ont été supprimés, une seule piste vide reste disponible.
4. Garder les identifiants, noms et ordre des pistes restantes. Ne pas renuméroter les noms qui peuvent avoir été modifiés par l’utilisateur.
5. Conserver le glisser-déposer existant dans la zone sans piste : pendant le glisser d’un média, afficher une rangée provisoire en fin de liste; au relâchement, créer une piste puis placer le clip sur cette piste dans une seule action annulable. Respecter la limite de 32 pistes.

## État du code avant modification

- `src/editing_studio/composition.rs` définit `Composition::tracks`, `add_track`, la limite de 32 pistes et la validation d’au moins une piste.
- `src/editing_studio/timeline_edit.rs` supprime les clips, mais ne supprimait pas les pistes vides.
- `src/editing_studio/workspace/composition_editor.rs` active et sauvegarde les compositions. L’édition utilise un candidat cloné avant validation, ce qui permet de garder le retrait des rangées dans la même transaction annulable.
- `src/app/editing_studio_composition_ui.rs` rend déjà une rangée provisoire et appelle `drop_asset_on_new_track` au dépôt.

## Vérification attendue

- La composition de la baseline passe de quatre à trois rangées en retirant uniquement **Piste 3**, déjà vide.
- Une suppression du dernier clip d’une autre piste retire cette piste dès la même édition.
- Annuler l’édition restaure la composition et la piste précédente.
- Charger une composition avec une piste vide normalise et sauvegarde cette composition.
- Quand tous les clips sont supprimés, une seule rangée vide subsiste.
- Le glisser dans la rangée provisoire ajoute la nouvelle piste et son clip, retire les autres rangées vides dans la même édition annulable et permet de restaurer la composition antérieure avec **Annuler**; la rangée provisoire ne devient jamais une piste vide enregistrée.

## Audit exécuté le 29 octobre 2026

- Les tests du module `timeline_edit` passent (**12 réussis**) et ceux de `CompositionEditorState` passent (**27 réussis**), y compris le passage **4→3**, le déplacement du dernier clip, le dépôt qui retire le calque de secours vide et l’annulation qui restaure la composition précédente.
- `rustfmt --check --edition 2024` sur les fichiers Rust concernés et `git diff --check` ciblé passent.
- La capture CapCut vide montre deux rangées typées vides; la capture du projet rempli montre plusieurs rangées occupées. Ces états statiques ne montrent pas le cycle de vie d’une piste après suppression.
- Essai live dans le projet CapCut vide **1029** : après retrait du seul clip vidéo par **Backspace**, l’en-tête de piste disparaît et la zone de dépôt vide réapparaît; **Ctrl+Z** restaure le clip et la piste. Cela confirme la disparition d’une piste devenue vide dans ce scénario à une piste.
- Le bouton **+** de la timeline ajoute une chronologie (un onglet `Chronologie 02`), pas une piste. Dans l’onglet vide, ajouter le clip depuis le bouton **+** de sa carte stock a créé une piste vidéo; faire glisser cette carte vers la zone vide n’a produit aucun changement visible. Après autorisation, le MP4 fourni (0,03 s) a été importé dans le chutier puis glissé dans le drop target d’une troisième chronologie vide; aucun changement visible. Comme le drop target invite explicitement au glisser-déposer et que le fichier ne contient qu’une image, cet essai reste inconclusif. Le scénario exact à quatre pistes n’a pas été reproduit dans CapCut. Aucun build de distribution ni contrôle d’interaction live du binaire Track Content n’a été effectué.

## Cas non couverts

La capture jointe ne montre pas la séquence animée de suppression. Les sources officielles CapCut consultées ne documentent pas le nettoyage automatique des pistes vides. Le rendu live et le build après changement ne sont pas démontrés par les maquettes.
