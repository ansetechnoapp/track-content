# Texte — garder les rangées des pistes source — 12 novembre 2026

> **Maquette pré-code, précision utilisateur du 12 novembre :** aucun regroupement automatique. La rangée **Passages** reste indépendante; les clips texte et audio restent sur leurs pistes source et à leurs timecodes.

## Décision utilisateur

Le regroupement appartient à l’utilisateur : **aucun élément n’est regroupé automatiquement**. Dans la vue **Texte**, chaque `TextClip` et chaque `AudioClip` visible reste dans une rangée portant le nom de sa piste source et garde son timecode. Si l’utilisateur regroupe ou déplace des éléments dans **Montage vidéo**, la vue Texte reflète ensuite cette piste source. La vue Texte n’ajoute pas d’action de regroupement.

La rangée **Passages** affiche uniquement les objets de passage déjà présents; elle ne récupère ni ne fusionne les clips des pistes source. Une piste mixte vidéo/texte est représentée par sa rangée source, avec ses clips texte à leurs positions; le clip vidéo lui-même n’est pas ajouté à cette vue. Le champ **Script** reste modifiable et synchronisé comme décrit dans le README parent.

## État observé et écart

- La capture `baseline-live-text.png` a été prise dans la fenêtre Desktop active le 12 novembre 2026, après ouverture de l’onglet **Texte**. Le statut live indiquait 1920 × 1028 points, `pixels_per_point = 1`, la composition `de77dfcf-61b8-49c2-9d62-4d0d590c64fd`, `dirty = false`, 9 clips texte sur 3 pistes.
- L’écran actuel conserve le Script modifiable, mais sa timeline inférieure utilise les rangées fixes **Texte · narration**, **Sous-titres**, **Texte graphique** et **Voix (repère)**. Cela classe les textes par rôle et rassemble plusieurs pistes audio/voix.
- Le code correspondant est `native/track-content-desktop/src/app/editing_studio_text_audio_ui.rs`: `timeline_panel` construit ces rangées fixes; `timeline_items` classe les `TextClip` selon leur traitement et dessine les voix dans une rangée globale.
- `proposed-screen.png` reprend la capture live et remplace seulement le contenu des rangées sous la règle. Les noms « Piste texte 1/2/3 » et les exemples de clips sont des libellés de démonstration, pas l’inventaire confirmé de la composition réelle.

## Spécification avant implémentation

- Conserver la barre, la règle, le zoom, le playhead, le panneau Script et le transcript de revue.
- Garder une rangée **Passages** indépendante, puis afficher une rangée par piste source réelle, dans son ordre de montage, dès qu’elle contient au moins un `TextClip` ou un `AudioClip`.
- Utiliser le nom et l’identité de la piste source. Ne pas trier par narration, sous-titre, texte graphique, voix, musique ou effet sonore. Un track_id inconnu reçoit une rangée propre; il ne doit pas être fusionné avec une autre piste inconnue.
- N’afficher sur ces rangées que les éléments texte et audio de la piste correspondante. Ne pas inférer de texte depuis l’image ou le son d’un clip vidéo.
- Dessiner texte et audio avec les couleurs déjà utilisées par la timeline Texte. Si plusieurs éléments d’une même piste se chevauchent, conserver leurs timecodes; ne pas les réorganiser ni créer automatiquement de sous-pistes.
- Garder les interactions existantes de sélection, déplacement horizontal, trim et playhead. Tout changement de piste reste une action de montage séparée dans **Montage vidéo**.
- Garder le Script editable et synchronisé avec le texte des clips. Cette projection ne change ni `track_id`, ni timecode, ni durée, ni passages.
- Si le nombre de pistes dépasse la hauteur disponible, garder une hauteur de rangée lisible et permettre le défilement vertical synchronisé des noms et des éléments.

## Comparaison de la proposition

La proposition conserve le viewport, le thème, la règle, les contrôles et le Script observés. Seule la zone des rangées de timeline change : la hiérarchie par rôle disparaît au profit des pistes de montage réelles, sous une rangée **Passages** indépendante. Les exemples de trois pistes texte et deux pistes voix sont synthétiques et matérialisent le cas discuté; ils ne prétendent pas reproduire l’état des données réelles.

La maquette a été inspectée avant modification du code. La capture post-build de [`post-build-passage-row-check`](post-build-passage-row-check/editing-studio-text-audio.png) confirme une rangée **Passages** séparée de **Piste 1**, où les trois clips source restent visibles. La fixture est synthétique, contient une seule piste source et n’exerce ni plusieurs pistes simultanées, ni le défilement vertical, ni les track_id absents, ni les interactions natives. Son manifeste confirme que la révision de fixture est restée inchangée; les actions utilisateur et le paquet Release ne sont pas évalués.
