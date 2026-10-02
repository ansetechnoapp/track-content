# Motion — contrat réel de l’export WebM web

## Observation

Lecture de `app/components/motion-studio.tsx`, fonction `exportWebM`, et des fonctions `drawExportFrame`, `drawHouseExportFrame`, `drawHouseVideoFrame`, le 2 octobre 2026. Aucun navigateur ni rendu n’a été lancé pour cet audit.

Le catalogue propose 53 séquences. Leur aperçu web possède des traitements distincts, mais l’export WebM n’utilise pas 53 renderers distincts : `drawExportFrame` dessine un titre, surtitre, sous-titre et arc communs pour 52 entrées. La clé `house-5s-pro` appelle un dessin dédié; une vidéo source fournit son fond uniquement dans la vue éditeur, avec une seconde fonction dédiée aux questions animées.

## Correction de compréhension

L’expression « 53 rendus spécialisés à porter » mélangeait la bibliothèque d’aperçus et l’export effectif. Le portage doit suivre séparément ces deux contrats. Recréer 53 exports nouveaux ne serait pas une preuve de parité avec l’export existant.

## Contrat à conserver pour l’implémentation

- WebM, 30 images/s; dimensions 720 × 1280, 1280 × 720 ou 720 × 720.
- Vue éditeur : une séquence sélectionnée, valeurs et durée courantes. Vue montage : ordre des clés, valeurs/durées des brouillons; chaque durée est bornée à 1,5–8 secondes.
- Les couleurs, police, mouvement, intensité, transparence et palette courants sont appliqués à toutes les entrées du montage par le code web; un changement vers des réglages distincts par scène serait une évolution à expliciter.
- Un fichier audio courant peut couvrir l’export. Le comportement web ignore les échecs audio; Desktop doit au minimum rendre cette erreur visible, sans prétendre qu’un audio demandé a été inclus.
- L’image importée n’est pas lue par ces trois fonctions d’export; le fond vidéo est réservé au cas Maison décrit ci-dessus. Ne pas confondre présence du média dans l’éditeur et utilisation dans le fichier produit.
- La marge MediaRecorder de 85 ms corrige la capture en temps réel du navigateur. Un renderer déterministe interne devra garantir le nombre d’images et la durée utile; cette marge n’est pas une durée créative à recopier aveuglément.

## Validation et limite

Audit de code seulement. Aucun exporter natif ajouté et aucun des 53 parcours déclaré complet. La CLI Motion actuelle exporte la configuration; les 123 templates Remotion sont un autre parcours. Le futur WebM doit rester dans le catalogue fermé, sous scheduler partagé, précontrôlé avant rendu et consultable depuis Desktop.
