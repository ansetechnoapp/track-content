# Vidéo réelle : femme comparant deux maisons

## Contexte

Le preset `house-5s-pro` du Motion Studio devait utiliser la vidéo fournie par l’utilisateur pour produire une séquence verticale de 5 secondes. La source est `media/Download/Woman_choosing_between_houses_202609032353.mp4`. Le contrôle technique a confirmé une durée de 8,000 secondes, une image 720×1280 à 24 fps et une piste audio AAC.

## Symptôme observé

Le preset affichait auparavant une scène graphique synthétique avec une maison et un personnage. Après import de la source, le plan réel montrait bien une femme entre une maison contemporaine blanche et une maison en pierre, mais les questions déjà incrustées dans les premières images de la source transparaissaient derrière les nouveaux overlays.

## Cause confirmée

Les deux questions de la vidéo source sont gravées dans les pixels du MP4 et ne constituent pas une piste de sous-titres séparée. Une simple superposition de texte ne pouvait donc pas les supprimer. Le fichier source contient également 8 secondes alors que le preset vise exactement 5 secondes.

## Résolution

Le preset utilise désormais la vidéo réelle importée localement, recadrée en `object-fit: cover` au format 9:16 et limitée aux 5 premières secondes lors de l’export. Deux zones sombres animées masquent les textes gravés avant l’ajout des deux seuls textes autorisés : « Laquelle choisiriez-vous pour vivre ? » puis « Combien pensez-vous que ces constructions valent ? ». Les overlays entrent par glissement avec easing fluide et sont aussi rendus dans l’export Canvas/WebM. Le nom du fichier, le prompt détaillé et les actions de copie/téléchargement restent visibles dans l’interface du studio.

Le parcours `Comparateur de deux constructions` propose maintenant une option explicite `Intro motion réelle`. Le fichier WebM sélectionné depuis l’interface est recopié localement, affiché avec son nom, ses dimensions, sa durée et une action de téléchargement, puis injecté par le générateur CapCut sur la piste basse de 0 à 5 secondes. L’accroche texte CapCut de cette période est omise pour éviter un doublon ; l’alternance A/B et les textes de fin sont conservés. Le mode texte seul reste le comportement par défaut pour les nouveaux comparatifs.

## Prévention

Toujours inspecter les pixels d’une source vidéo avant d’ajouter des overlays. Pour une source portant du texte, prévoir une zone de masquage dédiée dans l’aperçu et dans le rendu final, conserver le texte demandé avec sa casse exacte et vérifier la durée exportée avec FFprobe. Ne pas transmettre la vidéo à un service externe.

## Validation

Typecheck, lint ciblé et build réussis. La version Site 20 a été poussée sur le dépôt lié et déployée sur le studio privé. Import vérifié dans l’interface avec le fichier réel ; l’aperçu montre la vraie femme et les deux maisons. Export local vérifié dans `C:\Users\kevin\Downloads\motion-studio-house-5s-pro (4).webm` : VP8, 720×1280, durée 4,980684 secondes.

Les tests ciblés du 4 septembre passent. Depuis `http://localhost:3100/studio?environment=tools&tool=comparison&projectId=maquette-maison-luxe-60s`, le brouillon CapCut séparé `Maquette-d-une-maison-de-luxe-60-secondes-1788483542782` a été créé et ouvert sans modifier les anciens projets. Son JSON confirme 1080×1920, 61 secondes, 3 pistes vidéo, intro motion de 5 secondes à `0`, démarrage des pistes A/B à `5 000 000` microsecondes et 2 textes CapCut de fin.

## Limites / risques

L’import du fichier reste local au navigateur et doit être refait après rechargement de la page si le chemin n’est pas enregistré dans la fiche. CapCut doit être fermé pendant toute nouvelle génération automatique ; le service crée toujours un nouveau brouillon et conserve les anciens. L’audio de la source n’est pas inclus dans l’export Canvas/WebM ; une piste audio séparée peut être ajoutée dans le studio puis montée manuellement dans CapCut. Les droits de publication des vidéos sources restent à confirmer par l’utilisateur.
