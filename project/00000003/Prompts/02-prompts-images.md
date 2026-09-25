# Règle des prompts image par scène

Chaque fichier du dossier Scenes/ représente **un seul clip de 8 secondes**. Il contient exactement **12 prompts image décrivant 12 instants de ce clip**, suivis du prompt vidéo de ce même clip.

Pour les 9 clips prévus dans ce projet :

- 9 fichiers de scène;
- 12 prompts image par fichier;
- **9 × 12 = 108 prompts image**;
- 1 prompt vidéo par fichier, donc **9 prompts vidéo**.

Les 12 images d’un fichier ne sont pas 12 clips. Ce sont des repères successifs de la même scène. Conserver les 12 prompts dans le fichier de leur clip et ne pas les remplacer par une liste globale ou une série de jalons séparée. Un prompt image correspond à une image verticale unique.

| Clip | Scène | Fichier de scène |
|---:|---|---|
| 01 | Repérage du site | [scene-01-reperage-du-site.md](./Scenes/scene-01-reperage-du-site.md) | 12 images + 1 prompt vidéo |
| 02 | Fondations sur pieux | [scene-02-fondations-sur-pieux.md](./Scenes/scene-02-fondations-sur-pieux.md) | 12 images + 1 prompt vidéo |
| 03 | Plancher porteur | [scene-03-plancher-porteur.md](./Scenes/scene-03-plancher-porteur.md) | 12 images + 1 prompt vidéo |
| 04 | Ossature bois | [scene-04-ossature-bois.md](./Scenes/scene-04-ossature-bois.md) | 12 images + 1 prompt vidéo |
| 05 | Charpente et toiture | [scene-05-charpente-et-toiture.md](./Scenes/scene-05-charpente-et-toiture.md) | 12 images + 1 prompt vidéo |
| 06 | Fenêtres et enveloppe | [scene-06-fenetres-et-enveloppe.md](./Scenes/scene-06-fenetres-et-enveloppe.md) | 12 images + 1 prompt vidéo |
| 07 | Bardage, porte et deck | [scene-07-bardage-porte-et-deck.md](./Scenes/scene-07-bardage-porte-et-deck.md) | 12 images + 1 prompt vidéo |
| 08 | Finitions et intérieur visible | [scene-08-finitions-maison-habitee.md](./Scenes/scene-08-finitions-maison-habitee.md) | 12 images + 1 prompt vidéo |
| 09 | Révélation finale | [scene-09-revelation-finale.md](./Scenes/scene-09-revelation-finale.md) | 12 images + 1 prompt vidéo |

L’ordre et les horodatages figurent dans [03-images-reperes.md](./03-images-reperes.md). Le prompt vidéo de 8 secondes et ses 12 images restent réunis dans le même fichier de scène.
