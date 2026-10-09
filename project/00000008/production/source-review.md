# Revue visuelle de la vidéo source

## Méthode

La source fait 57,733 s, en 1280 × 720 à 30 i/s, avec H.264 et AAC stéréo 48 kHz. Pour mesurer le mouvement et les raccords, j’ai extrait 577 images à 10 images/s, de 0,0 à 57,6 s, puis construit des planches horodatées de trois secondes. Les repères ci-dessous décrivent les changements visibles à cette cadence; ils ne prétendent pas mesurer les sous-images entre deux échantillons.

Une revue antérieure à 1 image/s a servi à dresser le premier inventaire, mais elle est insuffisante pour régler les entrées, morphings et durées. Les cadres de la source restent des références de contrôle; aucun n’est utilisé comme image de sortie.

Whisper ne relève qu’une mention de musique entraînante; aucune parole compréhensible n’est transcrite. Ce n’est pas une écoute. La piste musicale reste une référence temporelle, et le contrôle perceptif avec son devra être consigné séparément.

## Repères mesurés à 10 images/s

| Temps indicatif | Mouvement observé |
|---:|---|
| 0,0–1,0 s | « hello » noir, large et centré, avec curseur clignotant; vers 1,0 s le texte se réduit et rejoint le champ de saisie. |
| 1,0–2,9 s | Le champ blanc s’ouvre et se stabilise; le texte, le bouton plus, le modèle Fable et le bouton d’envoi se complètent. |
| 3,0–4,6 s | Le champ se contracte en bouton orange centré; une bordure circulaire apparaît et s’élargit. |
| 4,6–7,7 s | La flèche sort vers le haut; un point devient le symbole radial, qui grandit puis respire dans un cercle fin. Il se réduit et rejoint le message suivant. |
| 7,8–8,6 s | Le texte « Hello! What shall we make? » se révèle caractère par caractère. |
| 8,6–9,4 s | Le message devient trois lignes, puis un cadre de graphique s’ouvre. |
| 9,4–11,2 s | Les barres se révèlent l’une après l’autre, la dernière orange; une courbe se trace ensuite. |
| 11,1–12,3 s | Le graphique se transforme en trois cartes Docs, Slides et Design; les cartes tiennent brièvement, puis se contractent. |
| 12,3–13,3 s | Les cartes deviennent une barre de recherche; « how do octopuses dream? » se saisit avant le raccord vers le réseau. |
| 13,2–14,4 s | Le réseau radial se construit par nœuds successifs, puis se contracte en point. |
| 14,4–15,7 s | Une onde orange à cinq barres pulse; elle se réduit à un point et devient le symbole dans un téléphone. |
| 16,2–17,7 s | Le téléphone tient, rapetisse et devient une fenêtre claire. Celle-ci s’assombrit en terminal. |
| 17,7–21,3 s | Le terminal Claude Code arrive; la commande s’écrit, la réflexion apparaît, puis le diff et « 45 passed ». Le terminal devient une liste de tâches cochées une à une. |
| 22,1–23,2 s | La liste se contracte en coche verte, puis en point orange. |
| 23,2–24,5 s | Le point forme une pieuvre pixel-art; le dessin se transforme en mascotte volumétrique. |
| 24,5–27,7 s | La mascotte se déplace et agite ses tentacules; un tracé de curseur apparaît, puis le pointeur et son étiquette Claude. |
| 27,7–29,5 s | Une page navigateur se construit; le cadre de sélection et le pointeur parcourent la page avant le raccord vers la feuille. |
| 29,5–31,1 s | La feuille de calcul apparaît; des valeurs s’écrivent, la sélection bouge et le graphique vert se développe. |
| 31,1–32,4 s | L’interface devient une présentation; le « +31% » se révèle dans la diapositive. |
| 32,4–34,4 s | La diapositive se vide en carte de discussion; le message de Maya se saisit, Claude répond et coche deux étapes. La carte devient un panneau saumon, puis un point. |
| 34,4–36,1 s | Le point ouvre un fragment JSON qui se complète, se contracte et devient le centre d’un réseau. |
| 36,1–37,7 s | Les nœuds pastel s’ajoutent et le réseau se rétracte. |
| 37,5–39,2 s | Le sélecteur Fable/Opus/Sonnet/Haiku apparaît; l’état sélectionné passe successivement d’une ligne à l’autre. |
| 39,2–40,2 s | Le sélecteur s’efface; un point forme une pieuvre, puis trois exemplaires s’alignent. |
| 40,2–42,4 s | Les mascottes se multiplient dans une grille dense; des coches vertes apparaissent en cascade. La grille se replie vers le centre. |
| 42,4–44,5 s | La mascotte se forme en petit pictogramme puis prend du volume et tourne sur place avec une ombre douce. |
| 44,5–47,8 s | Le pictogramme devient une icône carrée orange; des tirets radiaux multicolores s’ouvrent, s’agrandissent et s’effacent. |
| 48,0–50,9 s | « Give people a thinking partner. » apparaît, tient, puis s’efface. |
| 51,3–54,1 s | « And they’ll solve remarkable problems. » apparaît, tient, puis s’efface. |
| 54,5–57,7 s | Le symbole se dessine à gauche du wordmark Claude, qui apparaît et reste centré. |

## Faits utiles et limites

- Les chiffres visibles de la feuille de calcul s’additionnent aux totaux 6,247; 6,661; 7,415; 8,157.
- La source montre Fable 5.1 dans certains cadres, mais le brief du projet porte Fable 5.5; la nouvelle recréation suit le brief et affiche Fable 5.5.
- Les faits de terminal conservés sont v2.1.289, `~/acme/checkout`, 6:41 et « 45 passed ».
- Les visuels sont dessinés en Canvas 2D, frame par frame. Aucune image générée directement n’est intégrée et la convention « 12 images par scène » de Google Flow ne s’applique pas à ce flux.
