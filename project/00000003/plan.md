# Plan de production — dossier `00000003`

## Résultat visé

Créer pas à pas une vidéo guidant la réalisation d’une maison en forêt. Google Flow sert à fabriquer les images et clips; les clips apportés par l’utilisateur seront assemblés dans le projet CapCut lié, avec une nouvelle piste sans toucher aux pistes existantes.

- Catégorie confirmée : création IA · architecture / construction.
- Format de travail : vertical 9:16.
- Durée, public, destination, saison, architecture définitive et musique : à décider avec l’utilisateur.
- Proposition de premier essai : 9 clips de 8 secondes (72 secondes si les neuf sont retenus); la durée totale reste à confirmer et ce calcul n’est pas une validation de durée.
- Direction visuelle proposée : petite maison contemporaine en bois et verre dans une clairière naturelle, construction progressive, cadre stable. Elle peut être changée d’après les remarques de `users.md`.
- Prompts copiables : [Prompts.md](./Prompts.md), page d’entrée; suivre le [guide pas à pas](./Prompts/00-guide-de-parcours.md). Chaque fichier de [scène](./Prompts/Scenes/) contient 12 prompts image pour un clip de 8 secondes et son prompt vidéo de 8 secondes.

## Progression

| # | Étape | Critère de fin | État |
|---:|---|---|---|
| 1 | Créer le trio local ↔ Studio ↔ CapCut | Dossier `00000003`, titres identiques, identifiants relus, brouillon CapCut vide | **Terminée · 2026-09-24** |
| 2 | Préparer la catégorie, la continuité visuelle et le pack de prompts | Prompts d’images et de clips prêts; propositions séparées des faits confirmés | **Terminée · 2026-09-25** |
| 3 | Confirmer ou corriger les choix créatifs | Lire les remarques de l’utilisateur; confirmer la maison, les personnes, la forêt, la durée et la destination | **À faire · retour utilisateur** |
| 4 | Générer les images de référence dans Google Flow | Une image par étape, vérifier proportions, lieu, personnes et progression | **À faire** |
| 5 | Générer les 12 images de chaque scène | Chaque fichier de scène fournit 12 prompts image pour un clip de 8 secondes; pour les 9 clips prévus, cela fait 108 descriptions d’images. Les contrôler avant animation | **À faire** |
| 6 | Générer les clips dans Google Flow | Utiliser le prompt vidéo rangé dans chacun des 9 fichiers de scène; contrôler continuité et mouvement après chaque clip | **À faire** |
| 7 | Apporter les clips à CapCut | Importer les médias remis par l’utilisateur dans le projet CapCut lié | **À faire** |
| 8 | Réaliser le montage final dans CapCut | Nouvelle piste verticale 9:16; ne pas perturber les pistes déjà présentes | **À faire** |
| 9 | Contrôler puis valider l’export | Relecture complète de l’image, du son, des raccords, du cadrage et de la durée | **À faire** |

## Comment avancer avec l’agent

1. Avant une nouvelle passe, l’agent lit `users.md` et garde les mots et l’intention de l’utilisateur.
2. L’agent décrit la prochaine étape et ce qui reste à produire; il ne coche une étape qu’après vérification observable.
3. Traiter un fichier de scène à la fois : générer et vérifier ses 12 images, puis lancer le prompt vidéo de 8 secondes du même fichier. L’utilisateur apporte les résultats; l’agent vérifie les fichiers remis et met à jour le plan.
4. Les clips vont au projet CapCut lié; l’agent n’invente pas une liaison à partir d’un titre ressemblant.
5. Toute correction de direction est répercutée dans les prompts et le plan, sans réécrire ni déformer le texte de `users.md`.

## Règles de génération et de montage

- Le pack est écrit en anglais pour être collé dans Flow; les explications sont en français.
- Avant de lancer une génération, vérifier le quota gratuit affiché. Ne pas acheter de crédits, ne pas souscrire et ne pas saisir de carte. Si Flow exige un paiement, s’arrêter et le signaler.
- Commencer par une image maître; garder son décor et ses repères comme références pour toutes les étapes suivantes.
- Chaque clip de 8 secondes possède 12 prompts image distincts et un prompt vidéo associé. Ne pas confondre le nombre de scènes avec le nombre d’images : 9 clips = 9 fichiers, 108 prompts image et 9 prompts vidéo.
- Les 9 clips proposés correspondent à 72 secondes si les neuf clips de 8 secondes sont retenus; la durée finale reste à confirmer. L’ancienne règle de 120 images par minute est remplacée par le calcul de 12 images par clip de 8 secondes.
- Générer les clips image-vers-vidéo un par un, puis effectuer le montage final dans CapCut uniquement.
- Ne pas créer de texte ou logo dans les médias générés. Si l’utilisateur demande du texte, le produire et le relire séparément dans CapCut.
- Dernière mise à jour : 2026-09-25. Convention actualisée : 12 images par clip de 8 secondes.
