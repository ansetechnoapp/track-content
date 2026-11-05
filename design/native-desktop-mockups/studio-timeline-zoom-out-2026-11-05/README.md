# Audit du dézoom des timelines — 5 novembre 2026

## Portée et état

Audit source des timelines de **Montage vidéo**, **Timeline**, **Texte & audio** et **Visuels du script**. Le zoom de Montage vidéo et de Timeline est partagé. Texte & audio possède son propre zoom local dans le code courant. Visuels du script possède une timeline indépendante et un zoom en pixels par seconde.

## Capture observée

- [Capture live de Texte & audio, 1920 × 1028](baseline/text-audio-1920x1028.png), prise depuis la session Desktop ouverte le 5 novembre 2026.
- Elle montre le projet **Expérience avec une bouteille Mirinda**, la composition **Exercice Texte et audio - Mirinda**, une durée de 22 min 26 s et une règle initialement visible jusqu’à environ 5 min 10 s. La fenêtre affichait un ancien binaire : le zoom Texte & audio actuellement défini dans le code n’y apparaît pas.
- [Aperçu des contrôles déclarés dans le code](proposal-text-audio-zoom.png) : superposition déterministe des boutons **− / +**, du curseur logarithmique et de **Tout ajuster** sur la capture. C’est une comparaison code/capture, pas une capture post-build.
- Le panneau Montage vidéo a été capturé avant le passage temporaire vers Texte & audio; la session a ensuite été remise sur Montage vidéo. Aucun clip n’a été modifié.

## Résultats de l’audit source

- **Montage vidéo** et **Timeline** : même viewport de composition; zoom minimum `0.1×`, ajustement à `1×`, règle prolongée au-delà de la composition et plage harmonisée avec le validateur Rust et le schéma JSON. Les intervalles de règle gardent au moins 76 px d’écart, avec repli adaptatif pour les fenêtres étroites.
- **Texte & audio** : zoom local déjà présent dans le code courant, de `0.1×` à une limite calculée, avec **Tout ajuster** à `1×`. Le facteur inférieur à `1×` prolonge aussi la règle au-delà de la durée. L’audit a corrigé les graduations fixes de 30 secondes qui se chevauchaient à faible zoom : elles suivent maintenant l’échelle en pixels par seconde, avec pas adaptatifs pour les durées très longues. Trois tests unitaires couvrent l’échelle et les repères.
- **Visuels du script** : l’ancien minimum fixe de `32 px/s` restreignait le dézoom des séquences longues. Le minimum est maintenant calculé pour afficher jusqu’à dix fois la durée dans la largeur utile. Sous l’échelle d’ajustement, la règle s’étend sur cette plage et adapte aussi ses grandes graduations.
- **Aperçu Web des segments parlés** : il occupe toute la durée sur la largeur disponible; c’est une visualisation en lecture seule, sans zoom ni défilement horizontal. Aucun plancher de dézoom comparable n’y existe.

## Validation et limites

- Tests unitaires ajoutés pour les bornes de dézoom, la règle et les intervalles adaptatifs lorsque l’échelle dépasse les listes de pas prédéfinies.
- La capture live n’incluait pas le binaire correspondant aux changements source; la validation post-build et le geste réel restent donc à faire.
- Le verrou partagé Cargo était détenu par un rendu pendant cet audit. Les tests Rust n’ont pas été exécutés.
