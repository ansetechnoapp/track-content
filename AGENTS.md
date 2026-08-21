1 - inmportant ,je ne dépenserais aucun sous dans ce projet , tous simplement parce que j'ai pas d'argent
2 - Le fichier OUTILS_VIDEO_OPEN_SOURCE.md contient l'analyse de la machine et la liste des outils open source utiles au projet vidéo. Il doit être consulté avant de choisir ou d'installer un outil.

## Découvertes du projet — 20 août 2026

3 - La machine est adaptée au montage vertical 1080p simple, mais pas à la génération locale régulière de vidéos IA : HP ProBook 640 G5, Intel UHD 620 sans carte graphique dédiée, 32 Go de RAM.

4 - La vidéo de référence analysée dure environ 61 secondes, est en 576×1024 (9:16) à 30 fps et montre une visite subjective d'une cabane dans un arbre. Les textes visibles sont incrustés dans les pixels de la copie MP4 ; il n'y a pas de piste de sous-titres séparée. Pour publier, créer des images originales plutôt que supprimer le texte de la vidéo d'un autre créateur.

5 - Un prototype local a été produit avec des images originales générées puis assemblées par FFmpeg. Le résultat est utile comme animatic, mais des images fixes avec zooms/transitions donnent encore un effet de diaporama. Pour un mouvement de caméra crédible, il faut un outil image-vers-vidéo en ligne ou une machine équipée d'un GPU adapté.

6 - Options image-vers-vidéo gratuites en ligne vérifiées le 20 août 2026 :
   - Pika — https://pika.art/ : offre gratuite avec crédits mensuels, image-vers-vidéo et sortie limitée à 480p selon l'offre affichée ; premier choix à tester.
   - Adobe Firefly — https://firefly.adobe.com/ : générations gratuites quotidiennes limitées ; permet d'utiliser une image comme première image d'une vidéo. La disponibilité peut varier selon le pays et le compte.
   - Runway — https://app.runwayml.com/ : 125 crédits gratuits uniques ; watermark sur le forfait gratuit et modèles disponibles variables.
   - Luma Dream Machine — https://dream-machine.lumalabs.ai/ : crédits gratuits limités ; résolution brouillon, watermark et usage non commercial sur l'offre gratuite.

7 - Ordre recommandé sans budget : Pika, puis Adobe Firefly, puis Runway ou Luma pour quelques essais. Ne jamais ajouter de carte bancaire ; si un service demande un paiement, arrêter et choisir une autre option. Les offres gratuites et leurs limites peuvent changer.

8 - Workflow recommandé : générer 5 à 10 clips image-vers-vidéo de quelques secondes avec les images originales du projet, puis assembler les clips dans Kdenlive/FFmpeg en 9:16. Utiliser uniquement une musique de la bibliothèque TikTok ou une piste dont la licence autorise l'usage.
