# Spécification d'implémentation — Captures vidéo du projet & Revue par commentaires

## 1. Contexte & Problématique
Dans Track Content Desktop, l'écran **Studio de montage → Frame sélectionnée** (`EditingStudioView::FrameReview`) affiche actuellement la **Planche de conception** (`DesignBoard`), soumise à la règle stricte de 12 frames distinctes par scène (`REQUIRED_DESIGN_FRAMES_PER_SCENE = 12`).
L'utilisateur souhaite pouvoir analyser une vidéo liée au projet (sources importées ou rendus) en extrayant des captures à chaque seconde (1 fps) ou par détection intelligente de plans, afin d'exploiter la puissance du panneau **Commentaires** (`Point`, `Zone`, `Texte`, `Corriger`, `Refaire`, `Remarque`), tout en disposant d'un moyen simple et immédiat de vider ce cache de captures pour préserver l'espace disque.

## 2. Décision d'architecture UI/UX

### A. Commutateur de source dans le panneau central
Le panneau central (`board_inline_panel_ui`) reçoit un sélecteur d'onglet source en haut :
1. **`Planche de conception (12 frames)`** : conserve à 100 % le comportement existant (validation des 12 images par scène, approval pour l'animation).
2. **`Captures vidéo du projet (Revue)`** : active le mode de revue vidéo éphémère.

### B. Contrôles du mode Captures vidéo
- **Sélecteur de vidéo** : liste déroulante des vidéos de la composition active (`composition.video_clips` et assets vidéo) ainsi que des rendus du projet (`workspace.renders`).
- **Algorithme d'extraction** :
  - `Intelligent (anti-flou)` (défaut) : filtre FFmpeg `thumbnail` + détection de scène (`select='gt(scene,0.35)'`) pour capter l'image la plus nette de chaque seconde et éliminer les doublons immobiles.
  - `1 s fixe` : extraction rigide d'une image par seconde (`fps=1`).
- **Bouton `Extraire les frames`** : lance l'extraction en arrière-plan via `run_scheduled_media_command`.
- **Indicateur de stockage** : affiche le nombre de frames et la taille sur disque (ex. `84 frames · 5,8 Mo`).
- **Bouton `🧹 Vider les captures`** :
  - Purge immédiatement toutes les captures du cache éphémère qui ne comportent aucun commentaire.
  - Préserve les frames sur lesquelles un commentaire (`DesignComment`) a été ancré pour ne pas perdre les retours créatifs.

### C. Panneau Aperçu (Gauche)
- Affiche la frame sélectionnée en grand avec zoom (`+`, `-`, `Ajuster`, `100 %`) et pan.
- Boutons d'ajustement fin de timecode : `‹ −1 img` et `＋1 img ›` permettant de naviguer précisément autour de la seconde capturée.
- Support des ancrages spatiaux `Point` (réticule avec coordonnées normalisées `x, y`) et `Zone` (rectangle `x, y, w, h`).

### D. Panneau Commentaires (Droite)
- Réutilisation du modèle `DesignComment` et `DesignCommentDraft`.
- Classification : `Corriger`, `Refaire`, `Remarque`.
- Sauvegarde locale du brouillon en cours et publication du retour.

## 3. Stockage & Gestion du cache
- Les captures temporaires sont écrites dans :
  `%USERPROFILE%\.track-content\TrackContent\Desktop\cache\video-frames\<project_id>\<video_slug>\`
- Format des miniatures : JPEG/WebP ou PNG optimisés légers.
- Dès qu'un commentaire est validé sur une frame, son image exacte est copiée dans le dossier durable des preuves de révision.
- La purge nettoie le dossier de cache de la vidéo en un clic sans toucher au registre canonique `project/`.
