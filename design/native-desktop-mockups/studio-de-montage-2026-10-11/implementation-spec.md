# Studio de montage — revue d’un rendu

**Proposition UI, 11 octobre 2026.** Page unique dans la troisième section principale. Le PNG correspondant est `studio-review-1280x820.png`. Les valeurs du lecteur, le rendu et le commentaire illustrés sont des fixtures synthétiques; ils ne décrivent aucun projet ou média réel.

## Vérification du shell existant

La capture `baseline-capture.png` a été faite depuis le build natif présent dans `target/debug/track-content-desktop.exe`, dans une fenêtre Windows 1280 × 820. Elle montre les menus Fichier, Modifier, Affichage, Aide; les onglets Accueil agents et Projets; la navigation Atelier natif / Outils web; et le panneau commun à droite. Le code actuel concorde sur ces deux destinations et sur le panneau partagé. Le Studio, les commandes de revue et le lecteur précis ne sont pas encore dans ce build.

L’image proposée conserve la barre de menu, les onglets, le rail global et les couleurs sombres du shell observé. Elle ajoute la troisième destination sélectionnée, un en-tête projet, une colonne version/rendu, un lecteur au ratio de l’aperçu, la timeline, les outils de montage désactivés, et un panneau de commentaires à droite. Dans le Studio, la zone partagée est illustrée en bas et fermée; le panneau de commentaire reste indépendant.

## Textes et interactions illustrés

- Navigation : « Atelier natif », « Outils web », « Studio de montage ».
- En-tête : titre Studio, aide courte, projet explicite et « Ajouter un rendu… ».
- Colonne gauche : rendus séparés de leurs versions; état, durée, dimensions et origine visibles; ouvrir et enregistrer une copie.
- Lecteur : lecture, position initiale/actuelle, numéro d’image, ±1 seconde, volume; l’aperçu garde son ratio.
- Timeline : durée du rendu, règle, curseur, marqueur sélectionnable et zoom.
- Panneau droit : filtre « À corriger », preuve figée, zone de rédaction, « Utiliser l’image courante », enregistrement, lot groupé et commande « Demander les corrections ».
- Outils futurs : visibles à faible contraste et inactifs, sans formulaire factice. Leur état final dans le code doit préciser « Prévu » pour chaque commande.
- Panneau partagé : sa disposition temporaire en bas ne doit pas réécrire la préférence globale de dock.

## Décisions visuelles et états

- 1280 × 820 : colonne de rendus 216 px; lecteur central flexible; commentaire 411 px dans la maquette. Le code borné adapte ces largeurs à la fenêtre et rend le panneau droit redimensionnable (320–520 px).
- 980 × 680 : remplacer la colonne par un tiroir « Rendus »; conserver le lecteur et le panneau droit comme zones prioritaires. La timeline se compacte sans réduire le panneau de commentaires sous 320 px.
- État vide sans projet : invite à sélectionner l’un des projets canoniques existants, sans fixture implicite. Projet sans rendu : invite « Ajouter un rendu… » et aucun clip inventé. Projet avec rendu : liste et versions persistées.
- Brouillon : pause de lecture et ancrage immuable avec instant, numéro d’image et PNG; « Utiliser l’image courante » est la seule action qui déplace l’ancrage.
- Erreur : préserver le texte et afficher l’échec près de l’action; aucune image non préparée ne peut être enregistrée comme preuve.
- Correction remise : version nouvelle, explication et repère de vérification; l’utilisateur doit valider ou rouvrir.
- Le rail des modules d’Atelier est absent; son choix demeure restaurable au retour à l’Atelier.

## Mouvements

Aucun mouvement décoratif requis. Lecture et scrubbing suivent la vidéo; navigation de version met à jour image et statut; transitions de section et tiroir peuvent être immédiats ou animés très brièvement (120–160 ms, ease-out), avec réduction des mouvements inutiles si le système la signale. Ne pas retarder les commandes ni animer le marqueur au détriment de son instant exact.

## Vérification de l’image

La maquette a été relue face à la capture de build et au code de `Screen`, des barres de shell et de la destination binaire native actuelle. Les contenus fictifs sont étiquetés sur l’image. Elle ne prétend pas être une capture implémentée. La comparaison post-implémentation reste à effectuer à la même taille, avec au moins l’état vide et un état de revue.
