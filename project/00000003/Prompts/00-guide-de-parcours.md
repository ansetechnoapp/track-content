# Guide pas à pas — Google Flow

**Projet :** Maison dans la forêt  
**But :** préparer les images et clips dans Google Flow, puis remettre les clips à l’utilisateur pour le montage dans le projet CapCut lié.

## La règle à retenir

Un clip de **8 secondes = 12 prompts image + 1 prompt vidéo**. Chaque fichier de scène représente un seul clip et garde ensemble ses 12 images repères et le prompt vidéo associé.

Pour les 9 clips prévus :
- 9 fichiers de scène;
- 12 prompts image par fichier, soit **108 prompts image**;
- 1 prompt vidéo par fichier, soit **9 prompts vidéo**.

Les 12 images décrivent des moments successifs du même clip; elles ne représentent pas 12 clips différents. Chaque prompt image demande une seule image verticale, jamais une grille ou une planche-contact. Les repères vont du début du clip à son approche de fin; le prompt vidéo couvre toute la durée, jusqu’à 8 secondes.

Dans Flow, joindre les 12 images comme références ordonnées si l’interface l’accepte. Si l’outil ne propose qu’une image de départ et une image finale, utiliser FRAME-01 et FRAME-12; garder FRAME-02 à FRAME-11 comme étapes visuelles pour décrire la progression et respecter les options réellement disponibles.

## Avant de commencer

1. Lire Info.md, plan.md et users.md. Conserver les remarques de l’utilisateur dans ses propres mots.
2. Confirmer les décisions encore ouvertes, en particulier la maison, l’équipe, la durée totale et la destination. Les propositions visuelles ne sont pas des choix déjà approuvés.
3. Vérifier le quota gratuit affiché dans Google Flow. Ne rien acheter et ne saisir aucune carte. Arrêter si un paiement ou abonnement est demandé.

## Documents de préparation

1. [01-reference-visuelle.md](./01-reference-visuelle.md) — confirmer le décor, la maison, les personnages, la lumière et le cadrage.
2. [02-prompts-images.md](./02-prompts-images.md) — règle des 12 images pour chaque clip de 8 secondes.
3. [03-images-reperes.md](./03-images-reperes.md) — ordre et temps des 12 images dans chaque clip.
4. [04-prompts-videos.md](./04-prompts-videos.md) — index des neuf clips et liens vers leurs fichiers.
5. [05-controle-et-retours.md](./05-controle-et-retours.md) — contrôler les résultats et respecter les remarques de l’utilisateur.

## Les neuf fichiers de scène

| Clip | Scène | Fichier | Contenu |
|---:|---|---|---|
| 01 | Repérage du site | [scene-01-reperage-du-site.md](./Scenes/scene-01-reperage-du-site.md) | 12 images + 1 vidéo (8 s) |
| 02 | Fondations sur pieux | [scene-02-fondations-sur-pieux.md](./Scenes/scene-02-fondations-sur-pieux.md) | 12 images + 1 vidéo (8 s) |
| 03 | Plancher porteur | [scene-03-plancher-porteur.md](./Scenes/scene-03-plancher-porteur.md) | 12 images + 1 vidéo (8 s) |
| 04 | Ossature bois | [scene-04-ossature-bois.md](./Scenes/scene-04-ossature-bois.md) | 12 images + 1 vidéo (8 s) |
| 05 | Charpente et toiture | [scene-05-charpente-et-toiture.md](./Scenes/scene-05-charpente-et-toiture.md) | 12 images + 1 vidéo (8 s) |
| 06 | Fenêtres et enveloppe | [scene-06-fenetres-et-enveloppe.md](./Scenes/scene-06-fenetres-et-enveloppe.md) | 12 images + 1 vidéo (8 s) |
| 07 | Bardage, porte et deck | [scene-07-bardage-porte-et-deck.md](./Scenes/scene-07-bardage-porte-et-deck.md) | 12 images + 1 vidéo (8 s) |
| 08 | Finitions et intérieur visible | [scene-08-finitions-maison-habitee.md](./Scenes/scene-08-finitions-maison-habitee.md) | 12 images + 1 vidéo (8 s) |
| 09 | Révélation finale | [scene-09-revelation-finale.md](./Scenes/scene-09-revelation-finale.md) | 12 images + 1 vidéo (8 s) |

## Comment avancer dans une scène

1. Ouvrir un seul fichier dans Scenes/ et vérifier les 12 sections FRAME-01 à FRAME-12 ainsi qu’une section CLIP.
2. Générer les 12 images dans l’ordre. Elles illustrent chacune un instant de ce clip de 8 secondes.
3. Contrôler chaque image avant de continuer. Si elle change le décor, l’architecture ou l’action prévue, s’arrêter et demander à l’utilisateur de noter son retour dans users.md avec ses propres mots.
4. Quand les images conviennent, copier le prompt vidéo du même fichier. Suivre seulement les contrôles réellement proposés dans Flow.
5. Vérifier que le clip couvre 8 secondes et contrôler son mouvement avant d’ouvrir le fichier de scène suivant.

Format visé : vertical 9:16. La durée totale du projet reste à confirmer. Les clips validés sont apportés au projet CapCut lié; le montage final se fait dans CapCut sur une nouvelle piste.
