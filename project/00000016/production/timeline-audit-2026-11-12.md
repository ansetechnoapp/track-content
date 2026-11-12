# Audit et preuve — composition Chevaline

Date : 2026-11-12
Projet : L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile
Project ID : projet-93c33ff9-7199-4c6b-9bac-4342b2502069
Composition : de77dfcf-61b8-49c2-9d62-4d0d590c64fd
Révision après correction : **82**

## Référence éditoriale auditée

Le contrôle porte sur l’Acte I, de 00:00 à 00:35, selon project/00000016/production/storyboard.md lignes 21–25.

| Plage | Carton enregistré après correction |
|---|---|
| 00:00–00:06 | 05/09/2012 · 15:54 / COMBE D'IRE, CHEVALINE |
| 00:06–00:14 | PARKING DU MARTINET / CUL-DE-SAC FORESTIER |
| 00:14–00:22 | 25 DOUILLES · 4 VICTIMES |
| 00:22–00:28 | ARME DU CRIME : LUGER P06 (1906) |
| 00:28–00:35 | 00:08:00 / CHEVALINE : L'AUTOPSIE DU DOSSIER |

Les cinq repères « Passages » ont les mêmes débuts et fins que les cartons. Les passages restent marqués « à revoir » là où la synchronisation éditoriale ou l’écoute doit encore être validée.

## Corrections enregistrées

- Recalage des cartons et des repères sur les plages du storyboard.
- Suppression des cinq clips « Votre texte » et du clip texte vide; aucun placeholder ne subsiste.
- Correction de « CUL-DE-SAC FORESTIÈRE » en « CUL-DE-SAC FORESTIER ».
- Remplacement de la dernière carte par le compteur et le titre prescrits dans le storyboard.
- Déplacement de la copie audio active de 00:12.333 à 00:00.000; suppression du clip de timeline explicitement marqué test d’audition. Les médias source, dont narration.mp3, sont conservés.

## Contrôles après édition

Lecture de l’état par editing-studio timeline show et validation par editing-studio text-audio check à la révision 82 :

- structurally_valid : **true**
- erreurs : **0**
- avertissements : **8**
- placeholders : **0**
- clip d’audition sur la timeline : **absent**
- copie audio active : **00:00.000–00:29.360**
- durée de la composition sur les médias présents : **00:35.000**
- clips image : **0**; clips vidéo : **0**

Les huit avertissements sont cinq minutages estimés à vérifier à l’écoute et trois passages liés aux cartons 1 à 3 dont l’état de synchronisation demande encore une revue. Le diagnostic ne signale plus de chevauchement estimé entre zones de texte.

## Écarts restant à décider

- project/00000016/Info.md décrit les voix autorisées Vivienne et Rémy; la composition utilise encore voicebooking-guy-partition-a.wav. Cette correction a conservé exactement le fichier et son empreinte SHA-256, sans changer l’identité de la voix.
- La piste A source reste muette; la copie active est sur une piste générique « Piste 4 ». Ne pas activer aussi la piste source, car elle contient le même audio au même timecode.
- Le storyboard décrit aussi des images et animations; la composition n’a actuellement aucun clip image ou vidéo. Le plan marque encore la préparation visuelle et le montage final comme inachevés.
- Le Desktop n’avait pas de session active pendant l’audit. Aucun rendu ou aperçu image après correction n’a été produit; la preuve ci-dessus porte sur les données persistées et les contrôles natifs.
## Recontrôle après régression de la révision 81

Une relecture a détecté quatre nouveaux clips « Votre texte » à 00:16.617, 00:19.617, 00:23.900 et 00:28.917. Ils ont réintroduit un avertissement de chevauchement estimé. Les quatre clips par défaut ont été supprimés sans ripple; aucune carte du storyboard n’a bougé.

Révision 82 : 0 placeholder, durée 00:35.000, 0 erreur structurelle. Les avertissements sont revenus à 8; aucun diagnostic de chevauchement ou de débordement de texte ne subsiste.

## Comparaison avant / après

| Élément | Audit initial, révision 68 | Après correction, révision 82 |
|---|---|---|
| Cartons visibles | Plages 00:00–00:35, dernier texte différent du storyboard | Plages conservées et texte final conforme au storyboard |
| Deuxième carton | « CUL-DE-SAC FORESTIÈRE » | « CUL-DE-SAC FORESTIER » |
| Cartons génériques | Aucun placeholder restant après les corrections précédentes | Toujours 0 |
| Voix active | Même WAV placé à 00:12.333–00:41.693 | Copie active déplacée à 00:00–00:29.360 |
| Prise de test | Présente à 00:32.920–00:39.112 | Clip retiré; fichier source conservé dans les médias |
| Durée calculée | 00:41.693 | 00:35.000 |

## Versionnement Git

Le dépôt était sur la branche main au début de cet audit, au commit a3e2d8e1 (trois commits locaux en avance sur github/main). Ce rapport est le seul fichier de cette contribution Git sur main. Il documente l’état persistant confirmé par la CLI, mais ne constitue pas un fichier d’import Studio. La composition reste dans le stockage local du Studio, hors du dépôt; le contrat CLI consulté expose lecture et édition, sans export/import complet de composition.
