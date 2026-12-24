---
name: opentoonz-character-animation
description: Animate a generated or supplied 2D character illustration as a cutout rig in OpenToonz. Use for articulated poses, gestures, and expression changes; not for editing the final video timeline.
metadata:
  source: track-content-repo
---

# Animation de personnages découpés avec OpenToonz

Ce skill s'applique quand une illustration fixe doit devenir un personnage 2D articulé. Suivre aussi les règles vidéo du dépôt dans [03 — Vidéo et médias](../../../memory/agents/03-video-capcut-medias.md) et le [guide d'exécution vidéo](../../../tools/video-production/README.md#animation-2d-de-personnages-découpés-avec-opentoonz).

## Choisir le bon parcours

- Pour une photo ou une image simple, une animation stylisée et courte peut déjà être couverte par le parcours **Vectorize** de Track Content Desktop. Vérifier son contrat avant de refaire le travail dans OpenToonz.
- Choisir OpenToonz pour animer une illustration en parties distinctes, réutiliser un personnage, poser des gestes précis ou changer ses expressions. Le rigging par squelette relie des éléments dessinés séparément; il ne découpe pas proprement une image aplatie à lui seul.

## Préparer et animer

- Conserver l'image générée originale et sa provenance dans le dossier du projet. Séparer tête, tronc, bras, mains et jambes selon le geste prévu; prévoir plusieurs dessins de bouche, d'yeux ou d'expressions si l'action le demande.
- Réparer les zones cachées par les parties qui se déplacent. Ne pas étirer un membre occulté ou déformer le visage pour masquer un manque de dessin.
- Dans OpenToonz, importer les parties comme éléments séparés, placer les pivots aux articulations, construire le squelette, puis poser quelques keyframes lisibles. Utiliser des dessins alternatifs pour les expressions. Réserver l'image par image aux gestes qui gagnent réellement à être redessinés.
- Prototyper un plan court avec une pose de départ, un geste, une expression et une sortie. Vérifier la silhouette, les articulations, le rythme et la continuité avant de décliner le personnage.
- Pour un long récit, privilégier l'animation limitée aux beats utiles : poses, gestes, clignements, changements de bouche, petites réactions et caméra. Ne pas animer chaque seconde par défaut.

## Rendu et passage au montage

- Garder la scène `.tnz`, ses éléments source et le rendu dans `project/<id>/production/opentoonz/`. Documenter le plan, la provenance de l'illustration, la cadence, la définition et les paramètres d'export.
- Copier le fichier tools/video-production/opentoonz-render-manifest.example.json vers project/<id>/production/opentoonz/render-manifest.json, puis remplacer les identifiants, le contexte, la scène et les paramètres par les valeurs réellement prévues. Lire et inscrire dans la liste de documents du manifeste au minimum Info.md, plan.md et users.md; ajouter Prompts.md ou production/storyboard.md lorsqu’ils existent. Le chemin manifestPath est relatif à la racine canonique project/; si Desktop est installé hors du dépôt, TRACK_CONTENT_PROJECT_ROOT doit désigner cette racine.
- Depuis **Montage vidéo → Médias**, utiliser la carte OpenToonz pour ouvrir `opentoonz.preflight`, `opentoonz.render` ou importer le WebM produit. Le rig et les poses se préparent dans OpenToonz; Desktop automatise le rendu batch et garde son approbation fraîche.
- Pour rendre une scène enregistrée, lancer `opentoonz.preflight` avec l’identifiant local et le chemin du manifeste, puis reprendre son `preflightDigest` dans `opentoonz.render` avec le même manifeste. Le préflight interroge tcomposer avec `-version` et n’accepte que 1.8.x; il lie aussi le projet, le manifeste, la scène, les paramètres, TOONZROOT et les hashes de tcomposer, FFmpeg et FFprobe. Il exige `requireAlphaChannel: true`, FFmpeg/FFprobe, `libvpx-vp9` et `yuva420p`. Le runner rend au plus 300 images par action dans un nouveau dossier `renders/<run-id>`, vérifie nombre, signature PNG, dimensions et canal alpha, puis assemble `<outputName>.webm` en VP9 sans audio à la cadence déclarée, comprise entre 1 et 60 i/s. La durée vaut `frameCount / frameRateForAssembly`; `frameRange.step` saute des dessins et réduit donc la durée si la cadence reste inchangée. Pour préserver approximativement la durée source avec un pas `n`, diviser la cadence source par `n` (par exemple 30 i/s et `step: 2` donnent 15 i/s). FFprobe vérifie le flux et le nombre d’images; FFmpeg vérifie qu’il peut décoder le canal alpha.
- Le résultat conserve la séquence PNG, le WebM, le rapport JSON et les journaux. Contrôler visuellement les images, le cadrage, les bords et le contenu réel de l’alpha : l’automatisation vérifie la présence d’un canal alpha décodable, mais pas qu’un fond de scène opaque a bien été retiré.
- OpenToonz prépare les plans d'animation. Le montage final reste dans le Studio natif ou CapCut selon le projet. Ne jamais modifier directement un brouillon CapCut ou la base native depuis un script OpenToonz.
- Dans **Montage vidéo → Médias**, sélectionner **Importer le rendu WebM** puis le fichier `<outputName>.webm` du dossier de run. Le Studio l’ajoute comme un clip vidéo unique sur une nouvelle piste au-dessus du décor, à la tête de lecture, avec sa cadence. La vidéo est stockée dans la bibliothèque du montage; le canevas de sortie final reste opaque et composite l’alpha du personnage sur les autres pistes. Le pilotage de l’interface de création n’est pas enregistré. En cas d’annulation ou d’échec d’assemblage, les PNG déjà produits restent dans le dossier du run avec le rapport et les journaux pour diagnostic. Toute évolution suit l’entrée de registre agent, le scheduler/verrous, le précontrôle et le guide de `memory/agents/02-budget-automatisation.md`.
