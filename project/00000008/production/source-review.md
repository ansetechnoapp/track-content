# Revue visuelle de la référence

## Méthode et limites

La planche reference-contact-sheet.jpg échantillonne la vidéo entière toutes les cinq secondes, de 0 à 55 s. Les notes ci-dessous décrivent uniquement ces douze images. Elles ne prétendent pas expliquer les images intermédiaires, la manière dont la vidéo a été produite ou la durée exacte de chaque plan. La source est en 1280 × 720, 30 i/s, 57,733 s.

L’audio n’a pas encore été écouté ni comparé. Le bed ambient actuellement conservé dans le projet ne peut donc pas être présenté comme une correspondance sonore avec la référence.

## Observations directes

| Temps | Élément visible dans l’échantillon |
|---:|---|
| 0 s | Fond ivoire légèrement chaud. Champ de saisie blanc arrondi, placé au centre, contenant « hello »; ligne inférieure discrète, signe plus, libellé « Fable 5.1 » et bouton orange. |
| 5 s | Symbole radial orange seul, centré, sur le même fond clair. |
| 10 s | Capsule blanche horizontale et arrondie, centrée, sans texte apparent. |
| 15 s | Fenêtre blanche vide, centrée, coins arrondis et trois petits points de couleur en haut à gauche. |
| 20 s | Coche blanche dans un disque vert olive, centrée. |
| 25 s | Pointeur orange à gauche d’une capsule orange portant « Claude ». |
| 30 s | Fenêtre blanche vide, centrée, avec trois petits points en haut à gauche. |
| 35 s | Petit symbole radial orange au centre, relié par de fins traits à huit disques pastel contenant de petits pictogrammes. |
| 40 s | Petit personnage orange en pixels, avec yeux noirs, centré. |
| 45 s | Fond ivoire presque vide. |
| 50 s | Phrase serif noire centrée : « And they’ll solve remarkable problems. » |
| 55 s | Symbole radial orange suivi du wordmark noir « Claude », centrés ensemble. |

## Décisions de réalisation

Les sept compositions reprennent ces repères dans l’ordre, avec du mouvement discret entre les échantillons. Les éléments sont dessinés en HTML, CSS et SVG, puis animés par GSAP dans HyperFrames. Aucun cadre de la source n’est utilisé comme visuel dans la nouvelle vidéo. Aucune image fixe n’est générée; la planche est un outil d’analyse, pas une planche d’images de scène.

Les tailles, placements, interpolations entre les échantillons et sons sont des choix de reconstruction. Les captures ne permettent pas de déterminer les mouvements exacts, le minutage des transitions ni l’identité du bed audio. Le nom Claude, le texte du champ et la phrase finale sont lisibles dans la source; leur présence ici vise la comparaison visuelle demandée.
