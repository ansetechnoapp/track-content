# Notes de production — dossier 00000008

Cette reprise produit les visuels en Canvas 2D par frame, avec TypeScript et WebCodecs. Les formes, écrans, icônes, textes et mascottes sont dessinés en vectoriel; aucun cadre de la vidéo source n’est intégré.

La source a été revue à chaque seconde de 0 à 57. Le détail est dans `production/source-review.md`. Les douze captures d’origine toutes les cinq secondes servent uniquement d’index de comparaison. La méthode ne fait ni génération directe d’une image ni génération de douze images par scène; l’utilisateur a précisé que cette règle cible principalement Google Flow.

Le rendu reprend la bande-son AAC de la vidéo source, l’encode en AAC pendant le muxage FFmpeg et conserve les frames H.264 encodées par WebCodecs. Le rapport vérifie dimensions, cadence, nombre d’images, audio, décodage complet et SHA-256.