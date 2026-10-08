# Mesure HyperFrames à 2 et 4 travailleurs

## Conclusion

Le rendu natif Track Content passe à un maximum de quatre travailleurs, dans la limite du budget CPU accordé par l’ordonnanceur. Sur la composition du projet `00000008`, ce réglage a ramené le temps total de **305,390 s à 278,613 s** (**26,777 s, soit 8,77 % de moins**). Les deux MP4 finaux sont **identiques octet pour octet** : SHA-256 `94c075483340d56c67d1a3f4152cf60ada1c2fd22ec887c7467d45c840957bf1`.

Ce résultat démontre un gain sur cette composition et cette machine, par rapport au réglage Track Content précédent à deux travailleurs. Il ne démontre pas que l’exemple YouTube produit la même vidéo en 8,5 secondes, ni que ce réglage bat tous les rendus HyperFrames ou Remotion.

## Protocole et machine

- Même composition inchangée : `project/00000008/production/hyperframes`, 57,733 s, 1 732 images, 1920 × 1080, 30 i/s, audio présent, qualité finale.
- Les deux runs sont passés par l’entrée protégée `hyperframes.render`, son précontrôle et le verrou partagé `heavy-render`. Le seul paramètre modifié est le nombre de travailleurs : 2 puis 4.
- Moteur HyperFrames 0.8.41 et Chrome Headless Shell livrés avec Track Content. Le rapport confirme la capture GPU matérielle et l’encodeur Intel Quick Sync `h264_qsv` en MP4 direct pour les deux runs.
- Machine : Intel Core i5-8365U, 4 cœurs physiques/8 processeurs logiques, Intel UHD Graphics 620, 32 Gio de mémoire totale.

| Réglage | Durée totale | Taille MP4 | SHA-256 |
|---|---:|---:|---|
| 2 travailleurs | 305,390 s | 2 286 354 octets | `94c075483340d56c67d1a3f4152cf60ada1c2fd22ec887c7467d45c840957bf1` |
| 4 travailleurs | 278,613 s | 2 286 354 octets | `94c075483340d56c67d1a3f4152cf60ada1c2fd22ec887c7467d45c840957bf1` |

FFprobe confirme pour le fichier identique : H.264, yuv420p, AAC, 1920 × 1080, 30/1 i/s, 1 732 images et 57,733333 s. Les MP4 et rapports d’essai sont conservés dans `C:\Users\kevin\.track-content\TrackContent\Desktop\artifacts\hyperframes\c665cc65f2735d4cc0d2ed0a`.

## Changement et validation

- Le runner autorise jusqu’à 4 travailleurs; l’ordonnanceur réserve 2 304 Mio et un maximum de 4 threads CPU sous le même verrou exclusif.
- La limite de threads s’adapte au plafond configuré de l’ordonnanceur et au nombre de processeurs de la machine. Les machines moins puissantes ne réclament pas 4 threads.
- `node --test tests/hyperframes-native-runner.test.mjs` passe à **10/10**. `node --check` passe sur les fichiers du runner et des ressources.
- Chaque réglage n’a été rendu qu’une fois : le gain est une mesure directe, pas une moyenne statistique. Confirmer sur d’autres compositions avant d’annoncer ce pourcentage comme gain général.
