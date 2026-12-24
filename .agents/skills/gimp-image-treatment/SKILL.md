---
name: gimp-image-treatment
description: Prepare generated or sourced still images for Track Content in GIMP. Use when an agent must retouch images, create image derivatives for ImageMagick, or prepare a context-aware batch for a video project.
metadata:
  source: track-content-repo
---

# Retouche contextuelle avec GIMP

La règle permanente appartient à [mémoire vidéo 03](../../../memory/agents/03-video-capcut-medias.md#préparation-gimp-avant-imagemagick). Ce skill définit la méthode créative et le contrat du script.

Avant de préparer une image, lis [la méthode de traitement contextuel](references/creative-treatment-workflow.md), le `Info.md` et le `plan.md` du projet, puis le storyboard, les prompts et les références visuelles disponibles. Inspecte l’image source et les plans voisins. N’invente pas son contenu à partir du seul nom du fichier.

L’agent choisit une intervention motivée par le beat et le foyer d’attention de chaque image. Le script ne décide pas de la direction artistique : il valide le manifeste, applique ses couches autorisées dans GIMP 3 en Script-Fu batch et conserve un XCF modifiable ainsi qu’un PNG sans perte. L’original reste intact.

Utilise `video.gimp-image-treatment-preflight`, puis `video.gimp-image-treatment-apply` dans le registre agent. Le préflight contrôle les documents, les images, leurs empreintes, les effets autorisés et GIMP 3. S’il manque GIMP, arrête le traitement; ne saute pas cette étape et ne remplace pas GIMP par ImageMagick ou un autre éditeur.

Après le rendu, inspecte les exports à taille native et dans leur séquence, puis complète `review` dans `gimp-image-treatment-report.json`. Un traitement ne peut alimenter ImageMagick qu’après validation visuelle; toute commande ImageMagick doit prendre le PNG GIMP attesté par le rapport.
