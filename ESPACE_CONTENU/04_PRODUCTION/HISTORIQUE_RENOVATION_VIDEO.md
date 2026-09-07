# Historique — vidéo rénovation de la maison

Ce journal conserve les actions, les prompts, les résultats et les améliorations à tester. Il doit être complété après chaque génération ou modification importante, sans supprimer les anciennes entrées.

## Règle de suivi

Pour chaque nouvelle action, ajouter :

- date ;
- outil utilisé ;
- fichier ou image de référence ;
- prompt exact ;
- résultat obtenu ;
- défauts observés ;
- décision pour l’essai suivant.

## État de la séquence

| Étape | Action | État | Fichier projet |
|---:|---|---|---|
| 01 | Déblaiement devant la maison | Image de référence fournie par l’utilisateur | Image #1 d’origine |
| 02 | Retrait du lierre et nettoyage de la façade | Image de référence fournie par l’utilisateur | Image #2 d’origine |
| 03 | Réparation de la toiture | Image de référence fournie par l’utilisateur | Image #3 d’origine |
| 04 | Pose de l’encadrement de fenêtre en hauteur | Image de référence fournie par l’utilisateur | Image #4 d’origine |
| 05 | Pose des volets verts | Image de référence fournie par l’utilisateur | Image #5 d’origine |
| 06 | Pose d’une fenêtre au rez-de-chaussée | Image de référence fournie par l’utilisateur | Image #6 d’origine |
| 07 | Installation de la porte d’entrée | Terminée avec imagegen | [07_porte_entree.png](../generated_images/renovation_sequence_2026-08-29/07_porte_entree.png) |
| 08 | Réparation de la façade à la chaux | Terminée avec imagegen | [08_facade_chaux.png](../generated_images/renovation_sequence_2026-08-29/08_facade_chaux.png) |
| 09 | Rénovation intérieure et pose du parquet | Terminée avec imagegen | [09_interieur_parquet.png](../generated_images/renovation_sequence_2026-08-29/09_interieur_parquet.png) |
| 10 | Construction de l’escalier en pierre | Terminée avec imagegen | [10_escalier_pierre.png](../generated_images/renovation_sequence_2026-08-29/10_escalier_pierre.png) |
| 11 | Construction de la terrasse et aménagement du jardin | Terminée avec imagegen | [11_terrasse_jardin.png](../generated_images/renovation_sequence_2026-08-29/11_terrasse_jardin.png) |
| 12 | Révélation finale | Terminée avec imagegen | [12_revelation_finale.png](../generated_images/renovation_sequence_2026-08-29/12_revelation_finale.png) |

## Journal chronologique

### 2026-08-20 — Analyse de la référence

- **Référence :** vidéo TikTok fournie par l’utilisateur.
- **Constat :** format vertical, environ 61 secondes, progression visuelle par étapes, présence humaine et sensation de visite subjective.
- **Décision :** créer une maison et des images originales, sans réutiliser ni nettoyer la vidéo d’un autre créateur.
- **Leçon :** la continuité de la maison, des personnes et de la lumière est prioritaire pour éviter l’effet de suite d’images incohérentes.

### 2026-08-20 — Prototype local

- **Action :** assemblage d’images originales avec FFmpeg pour vérifier le rythme.
- **Résultat :** animatic exploitable, mais les zooms et transitions produisent un effet de diaporama.
- **Décision :** utiliser ensuite un outil image-vers-vidéo en ligne gratuit, puis réaliser le montage dans CapCut.

### 2026-08-29 — Première séquence d’images

- **Outil :** Qwen, utilisé par l’utilisateur avant l’atteinte de la limite quotidienne.
- **Résultat :** six images de travail montrant les étapes 01 à 06, avec deux ouvriers récurrents et la même maison près d’un ruisseau.
- **Défauts à surveiller :** variations possibles des visages, des vêtements, de la toiture et de la position des fenêtres entre les générations.
- **Décision :** conserver les images déjà obtenues comme références et ne plus dépendre de Qwen pour la suite.

### 2026-08-29 — Génération des étapes 07 à 12

- **Outil :** imagegen, sans abonnement ni dépense.
- **Méthode :** chaque image a été générée à partir de l’image précédente ou d’une référence proche, avec une progression unique par étape.
- **Verrou de continuité utilisé dans les prompts :** maison ancienne en forêt au bord d’un ruisseau ; femme avec casque jaune, veste beige, gants rouges et pantalon bleu ; homme avec casque orange, chemise à carreaux sombre, gants bleus et pantalon brun ; rendu photoréaliste vertical 9:16 ; lumière naturelle cohérente ; architecture conservée.
- **Progression des actions :** porte d’entrée → façade à la chaux → intérieur et parquet → escalier en pierre → terrasse et jardin → révélation finale.
- **Résultat :** les six images sont suffisamment cohérentes pour servir de base aux clips image-vers-vidéo.
- **Leçon :** la référence de l’image précédente améliore la continuité davantage qu’un prompt isolé.

### 2026-08-29 — Rangement des fichiers

- **Action :** copie des six générations dans `generated_images/renovation_sequence_2026-08-29`.
- **Résultat :** fichiers nommés de 07 à 12 pour faciliter l’import et le tri dans l’ordre.
- **Contrôle :** les six fichiers existent dans le projet et sont lisibles.

### 2026-08-30 — Préparation de l’étape image-vers-vidéo

- **Outil prévu :** Vibes, si l’accès gratuit reste disponible.
- **Règles :** ne saisir aucune carte bancaire, ne choisir aucune offre payante et arrêter si un paiement est demandé.
- **Objectif :** créer plusieurs clips courts à partir des images originales, avec un mouvement de caméra discret et une action humaine crédible.
- **Montage prévu :** CapCut uniquement, en vertical 9:16.
- **Statut :** à exécuter et documenter clip par clip.

### 2026-08-30 — Prompts vidéo préparés dans le projet

- **État du projet :** les 12 images sont réunies dans `generated_images/renovation_sequence_2026-08-29`.
- **Action :** préparation de 12 prompts vidéo, un par image clairement nommée, avec une seule action principale et un mouvement de caméra modéré.
- **Fichier de référence :** [PROMPTS_VIDEO_RENOVATION.md](./PROMPTS_VIDEO_RENOVATION.md).
- **Consignes communes :** préserver la maison, les deux ouvriers, leurs vêtements, les outils et les proportions ; éviter le morphing, le time-lapse, les changements instantanés, les personnes supplémentaires, les textes et les logos.
- **Décision :** choisir une scène par sa description visible, copier son prompt autonome, générer d’abord un clip test de 5 secondes, puis noter le résultat avant de poursuivre.
- **Statut :** aucun clip vidéo généré dans le projet à cette étape.

### 2026-08-30 — Registre intégré à l’interface du projet

- **Analyse de l’existant :** `Content Production Studio` possédait déjà un inspecteur d’assets avec aperçu, prompt éditable, statut, référence et copie manuelle.
- **Modification :** le registre existant a été complété au lieu de créer une seconde galerie. Il contient maintenant les 12 images dans l’ordre et un prompt vidéo autonome pour chacune.
- **Usage prévu :** dans le navigateur du projet, ouvrir `/v2`, choisir « Scènes + prompts », sélectionner la vignette décrite, vérifier l’aperçu, puis cliquer sur « Copier le prompt vidéo ».
- **Migration :** les anciens placeholders « prompt exact non enregistré » des assets 07 à 12 sont remplacés automatiquement par les prompts vidéo documentés.
- **Contrôle :** l’interface affiche `12/12 prompts documentés` et le contrôle TypeScript ainsi que le build passent sans erreur.

## Modèle pour les prochaines actions

### [AAAA-MM-JJ HH:MM] — [Nom de l’action]

- **Outil :**
- **Image de référence :**
- **Prompt exact :**
- **Paramètres visibles :** durée, format, modèle, résolution ou autres réglages.
- **Résultat :**
- **Note qualité :** /10
- **Problèmes :**
- **Amélioration pour le prochain essai :**
- **Fichier produit :**

## Améliorations à mesurer

1. Comparer la stabilité des visages, casques, vêtements et fenêtres entre deux images consécutives.
2. Vérifier que chaque clip anime une seule action principale et ne transforme pas la maison de manière instantanée.
3. Tester d’abord des mouvements modérés : travelling lent, léger rapprochement ou mouvement de caméra à hauteur humaine.
4. Éviter les prompts qui demandent plusieurs actions simultanées ou des changements de saison et de météo.
5. Noter les limites gratuites, filigranes, résolutions et erreurs de chaque outil avant de choisir celui qui servira à toute la séquence.
