# Cas pratique — reconnaître le drapeau du Ghana

## Données du quiz

Cas métier de quiz court fondé sur le preset Ghana du catalogue natif `quiz_video::COUNTRIES` :

| Champ | Valeur à tester |
|---|---|
| Format | Vertical 9:16 |
| Modèle | Scanner national |
| Pays rapide | Ghana |
| Titre | Quiz drapeaux d’Afrique · Ghana |
| Accroche | Tu reconnais ce drapeau ? |
| Question | Quel pays correspond à ce drapeau ? |
| Réponse A | Ghana — correcte |
| Réponse B | Éthiopie |
| Réponse C | Sénégal |
| Explication | Le Ghana se reconnaît à ses bandes rouge, jaune et verte, avec une étoile noire. |
| Indice | Drapeau CSS du Ghana, sans image importée |
| Durée | 9 secondes |
| CTA initial du clip | Tu avais bon ? Commente A, B ou C |
| CTA utilisé dans l’essai portrait | Tu avais bon ? Commente ta réponse : A, B ou C. |
| Position de départ proposée | 00:08 |

Les intitulés, options et explication reprennent le preset Ghana déjà défini dans [`quiz_video.rs`](../../../native/track-content-desktop/src/quiz_video.rs). Le CTA est la valeur initiale propre au `QuizClip`.

## Parcours à vérifier dans Studio

1. Ouvrir un montage de test au format 9:16 et choisir **Quiz** dans le panneau gauche.
2. Déposer **Scanner national** sur la piste **Plans** à 00:08. Attendu : un seul clip Quiz de 9 secondes, jusqu’à 00:17.
3. Sélectionner le clip. Vérifier le pays Ghana, la question, les trois réponses et la sélection radio sur A.
4. Remplacer temporairement la réponse B par « Mali », rendre B correcte, puis la remettre à « Éthiopie » et rétablir A comme correcte. Sauvegarder, rouvrir l’inspecteur et confirmer que l’édition persiste.
5. Choisir brièvement Sénégal puis revenir à Ghana. Vérifier que le pays, le motif CSS, les options et l’explication suivent la sélection.
6. Régler la durée à 5 puis à 15 secondes et vérifier les bornes du clip. Le curseur UI ne permet pas de saisir une valeur hors plage; le clamp hors plage est couvert par le test Rust ciblé.
7. Modifier le CTA, vérifier qu’il reste propre au clip Quiz, puis rétablir « Tu avais bon ? Commente A, B ou C ».
8. Déplier le clip en calques. Vérifier les calques natifs liés et les états temporels; recharger la copie de test pour retrouver le clip Quiz atomique.
9. Scrubber le début, la révélation et la fin, puis lancer un export de test. Contrôler la présence du drapeau, l’ordre des réponses, la révélation de A et le CTA.

## État de l’essai dans la fenêtre Desktop — 15 novembre 2026

L’application native recompilée a été ouverte sur un profil local temporaire. Les interactions suivantes ont réellement été exécutées dans sa fenêtre :

1. Dans la composition verticale 9:16, ouvrir **Quiz**, déposer **Scanner national**, modifier le CTA dans l’inspecteur, ajouter un second gabarit depuis la galerie et choisir le preset Sénégal.
2. Déplacer ce second clip de 15,1 s à 17 s. Le premier essai a révélé que `TimelineEdit::Move` ne traitait pas `QuizClip`; le correctif permet maintenant le déplacement atomique et conserve durée, pays et options.
3. Dans une seconde composition 16:9 (1920 × 1080), déposer **Scanner national** depuis la galerie. L’ajout a été sauvegardé au premier temps image (66 667 µs) en révision 2; l’inspecteur affiche Ghana, la question, les trois réponses, la bonne réponse A et 9 s.
4. Faire défiler l’inspecteur pour vérifier le drapeau CSS, les couleurs, le CTA et la commande **Éclater en calques sur la timeline**.

Les captures live et les identifiants de montage sont consignés dans [`pratique-ghana/README.md`](./pratique-ghana/README.md) : galerie et inspecteur portrait, deuxième clip Sénégal, galerie 16:9, inspecteur paysage et dernier état de la fenêtre. Ce sont des captures egui de l’application ouverte, pas des maquettes diagnostiques.

Le profil Desktop et les projets de ce test sont temporaires et marqués locaux, bloqués et non vérifiés au registre. Aucune liaison CapCut ou référence de production n’a été modifiée. L’image d’indice optionnelle n’a pas été importée. Le défilement, les sélections, le drag/drop et les sauvegardes sont vérifiés; le scrubbing image par image, l’éclatement réel et l’export restent à valider.

Le panneau Aperçu indique que le runtime CEF 154 est absent du build, et HyperFrames CLI est également absent. Aucune image rendue, lecture de la séquence animée ou export MP4 n’est revendiqué. Les tests automatisés vérifient les contrats et la géométrie du layout 16:9; l’inspection visuelle du rendu final reste ouverte jusqu’à disponibilité d’un runtime.
