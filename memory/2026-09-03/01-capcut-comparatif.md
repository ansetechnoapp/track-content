# 2026-09-03 — CapCut : automatisation du comparatif A ou B

> Compte rendu quotidien des erreurs rencontrées, des solutions confirmées et des contrôles à répéter.

## Contexte

- Projet CapCut : `Comparatif constructions A ou B`.
- Identifiant CapCut : `24575795-764A-4B46-BA20-93F91974D9A8`.
- Sources A/B : deux MP4 locaux référencés par leurs URL TikTok dans Track Content.
- Format validé : 1080×1920, 9:16, 30 fps.
- Durée observée dans la version actuelle : 61 secondes.
- Ancienne génération automatique conservée comme historique : 50,833 secondes.
- Audio : aucun fichier additionnel fourni ; les audios d’origine sont coupés.

## Montage de référence actuel

- 0–5 s : texte d’accroche seul, sans clip vidéo.
- 5–53 s : 16 blocs vidéo de 3 secondes, dans le cycle `vue partagée → A plein écran → vue partagée → B plein écran`.
- 53–57 s : révélation de l’estimation sur une piste texte.
- 57–61 s : appel à l’action sur la seconde piste texte.
- Sur chaque bloc, A et B avancent ensemble de 3 secondes dans leur propre chronologie, même quand une seule source est affichée en plein écran.
- La transformation split observée est proche de `scale x=1, y=0,5`, translation verticale `+0,5` pour A et `-0,5` pour B.

## Historique de migration

- Le parseur migre automatiquement l’ancien plan standard de 40 s et l’ancien profil automatique de 50,833 s vers ce rythme de 61 s.
- Les anciennes légendes sans accents sont reconnues ; une légende réellement personnalisée reste conservée.

## État validé

- Deux pistes vidéo actives : A en haut, B en bas sur les plans split ; une piste vidéo vide héritée du modèle est aussi présente dans le brouillon observé.
- Trois textes CapCut : accroche, révélation des estimations et appel à l’action.
- Taille reconnue par l’accueil CapCut : 32 795 430 octets, affichée environ `31.2M`.
- Miniature remplacée par une composition issue des deux vidéos, A au-dessus et B en dessous.
- Une seule timeline non vide, avec l’identifiant canonique `83099CD4-65B7-468a-BF08-5F52072AD1CC`.

## Erreurs et résolutions

### 1. Projet affiché `0.0B`

**Cause confirmée** : le générateur écrivait `draft_timeline_materials_size` sous la variante interne `draft_timeline_materials_size_`, alors que l’index de l’accueil CapCut attend la variante sans underscore.

**Résolution** : écrire les deux variantes avec la somme réelle des fichiers importés. Pour l’index Windows, conserver aussi `streaming_edit_draft_ready: true`.

### 2. Projet visible mais impossible à ouvrir

**Cause confirmée** : une nouvelle timeline recevait un identifiant aléatoire. CapCut créait donc une timeline canonique vide et ignorait la timeline générée.

**Résolution** : conserver l’identifiant `draft_content.id` fourni par le modèle local et écrire les fichiers dans `Timelines/<draft_content.id>`. Le `draft_id` du projet reste unique et indépendant.

### 3. Chemins MP4 trop longs ou non compatibles

**Cause confirmée** : les noms de fichiers téléchargés depuis TikTok sont très longs et peuvent contenir des caractères que CapCut gère mal dans ses métadonnées.

**Résolution** : copier automatiquement les sources vers `work/comparison-media/capcut-<id>/source-a.mp4` et `source-b.mp4`, écrire ces chemins courts dans CapCut et conserver les chemins originaux dans Track Content.

### 4. Accueil CapCut incomplet ou chemin ignoré

**Cause confirmée** : l’entrée ajoutée dans `root_meta_info.json` était minimale et ses références n’avaient pas exactement la forme attendue par CapCut Windows.

**Résolution** : partir d’une entrée complète d’un projet CapCut existant, conserver les métadonnées utiles, écrire `draft_json_file` et `draft_cover` avec le séparateur Windows attendu par l’index, puis marquer le brouillon comme prêt.

### 5. Ancien doublon difficile à distinguer

**Cause confirmée** : les essais précédents avaient laissé le projet `Comparatif-constructions-A-ou-B-1788443878902` à `0.0B` dans l’accueil.

**Résolution** : retirer son entrée de l’index et déplacer son dossier dans la corbeille interne CapCut. Ne jamais supprimer les vidéos originales.

### 6. Miniature inchangée

**Cause confirmée** : le modèle CapCut apportait sa propre image `draft_cover.jpg`, représentant une autre maison.

**Résolution** : générer automatiquement une couverture 1080×1920 à partir d’images représentatives des deux MP4, avec A en haut, B en bas et un séparateur visible. Cette étape doit être répétée pour chaque nouveau comparatif.

## Procédure obligatoire pour les prochains comparatifs

1. Enregistrer l’URL de la plateforme pour chaque vidéo avant toute utilisation. Les URLs TikTok servent de clé de recherche pour détecter les réutilisations.
2. Enregistrer le chemin local original et vérifier que chaque MP4 existe et est lisible par FFmpeg.
3. Fermer complètement CapCut avant toute écriture du brouillon.
4. Choisir un modèle CapCut local 1080×1920 avec deux pistes et conserver son identifiant de timeline ainsi que sa structure `Timelines`.
5. Utiliser des chemins de travail courts ASCII pour les médias injectés, sans perdre la traçabilité des fichiers originaux.
6. Créer le projet avec les métadonnées complètes, les deux champs de taille, le statut prêt et une miniature dérivée des sources.
7. Vérifier avant relance : une seule timeline non vide, deux pistes vidéo, textes attendus, durée, format et chemins des médias existants.
8. Relancer CapCut avec le chemin exact du nouveau brouillon, confirmer l’ouverture du projet et effectuer seulement les retouches personnelles dans CapCut.

## Contrôles de sécurité

- Aucun outil payant ni carte bancaire.
- Aucun fichier original n’est déplacé ou supprimé.
- Une nouvelle génération doit créer un nouveau brouillon, sans écraser un projet existant.
- Les estimations de prix restent indicatives et doivent afficher région, hypothèses et niveau de confiance.
- Les droits de réutilisation des vidéos TikTok doivent être vérifiés avant publication.

## Validation réalisée

- Le brouillon a été ouvert dans CapCut Desktop.
- La structure locale contient une seule timeline canonique et huit fichiers de timeline.
- Le contenu contient deux pistes vidéo et une piste texte.
- La taille du projet est reconnue par l’index CapCut.
- La miniature vérifiée contient une image de la vidéo A au-dessus et une image de la vidéo B en dessous.
- Le navigateur affiche désormais le cycle de 3 secondes et la durée de 61 s après migration du projet existant ; le service local a aussi refusé l’écriture quand CapCut était ouvert.

## Audit senior et correction du 3 septembre 2026

- Audit du projet CapCut actuellement ouvert : il est bien en 61 s, 1080×1920 et 30 fps, mais sa timeline réelle reste l’ancien montage manuel (blocs 5–10, 10–23, 23–30, 30–37, 37–44, 44–45, 45–53), pas encore le cycle de 3 s demandé.
- Le plan Track Content affiche maintenant le cycle attendu : 0–5 s texte seul, puis 16 blocs de 3 s jusqu’à 53 s, puis révélation 53–57 s et appel à l’action 57–61 s.
- Défaut corrigé : un ancien enregistrement pouvait conserver `monté dans CapCut` et le chemin d’un brouillon après changement de timeline. Le parseur le remet en `brouillon` et efface l’association obsolète.
- Prévention ajoutée : les modifications du plan, des sources, des prix, de l’audio ou des paramètres CapCut invalident l’ancien résultat ; les nouveaux projets portent le profil `alternating-3s-v1`.
- Validation technique : typecheck, build, tests unitaires du comparateur et lint ciblé passent. La génération réelle reste bloquée tant que CapCut est ouvert ; le service refuse volontairement l’écriture concurrente.

## Preuve réelle dans CapCut

> Correction importante : cette première preuve concernait le montage
> `Alternance-3s-1788464246168`, mais elle n’était pas définitive pour
> l’accroche. Après fermeture de CapCut, la première piste active avait été
> ramenée à 0 s. Le montage avec une ancre invisible a ensuite été rejeté :
> il cachait une partie de la vidéo et ne reproduisait pas la méthode montrée
> par l’utilisateur.

- Nouveau brouillon créé : `Comparatif-constructions-A-ou-B---Alternance-3s-1788464246168`.
- Identifiant du brouillon : `40104DD0-9425-4CB8-99A2-8261B4B154E3`. Identifiant de timeline conservé : `83099CD4-65B7-468a-BF08-5F52072AD1CC`.
- CapCut Desktop a été lancé avec le chemin exact de ce nouveau dossier ; le projet existant n’a pas été écrasé.
- Contrôle du `draft_content.json` réel : 61 s, 1080×1920, 30 fps, 2 pistes vidéo, 2 pistes texte, aucune piste audio, 12 segments vidéo sur chaque piste (8 partagés + 4 plein écran pour la piste concernée), et trois textes aux intervalles 0–5, 53–57 et 57–61 s.
- Contrôle des transformations réelles : `A` partagé en haut avec `y=+0,5`, `B` partagé en bas avec `y=-0,5`, plein écran à `x=1,y=1`, audio des sources à volume zéro.
- Contrôle des médias : les 24 références vidéo générées pointent vers les deux MP4 de travail existants ; la miniature existe ; l’index CapCut contient la durée 61 s, les deux champs de taille à `32 795 430` octets et `streaming_edit_draft_ready=true`.
- Validation automatique du brouillon réel : `pass=true`, aucune anomalie détectée.

## Correction définitive — piste du bas libérée

- Référence utilisateur confirmée : la piste vidéo basse doit être libérée au
  début ; le texte d’accroche reste seul de 0 à 5 s. Les anciennes générations
  et leurs dossiers restent conservés.
- Correction du script `tools/capcut-comparison-service.mjs` : suppression
  complète de l’ancre vidéo invisible ; création d’une piste vidéo réellement
  vide, puis placement des pistes A et B au-dessus, avec leurs premiers clips
  à 5 s.
- Nouveau brouillon séparé créé et ouvert dans CapCut :
  `Comparatif-constructions-A-ou-B---Piste-basse-li-1788466473026`.
- Contrôle du brouillon ouvert : 61 s, 3 pistes vidéo dont la première est
  vide, 12 clips A et 12 clips B, tous visibles et opaques ; aucun clip ne
  commence avant 5 s. Les textes sont à 0–5 s, 53–57 s et 57–61 s.
- Résultat attendu dans CapCut : l’accroche occupe seule les 5 premières
  secondes ; après cela la vue partagée, A plein écran, la vue partagée puis B
  plein écran alternent toutes les 3 secondes. Aucun ancien projet n’a été
  supprimé ni écrasé.
- Prévention ajoutée au plan `CAPCUT_TIMELINE_AUTOMATION.md`, au comparateur
  web et au Markdown généré : ne jamais utiliser un clip transparent, muet ou
  masqué pour réserver l’accroche.

## Audit strict du brouillon corrigé

- Contrôle automatique réussi sur le brouillon actuellement ouvert : durée de
  61 s, piste vidéo basse vide, deux pistes actives de 12 clips chacune, tous
  les clips visibles et opaques, aucun clip avant 5 s.
- Les débuts de blocs sont exactement `5, 8, 11, 14, 17, 20, 23, 26, 29,
  32, 35, 38, 41, 44, 47, 50` secondes ; les textes sont exactement `0–5`,
  `53–57` et `57–61` secondes ; l’entrée est présente dans l’index CapCut.
- CapCut étant encore ouvert après ce contrôle, la persistance après fermeture
  et réouverture reste le seul contrôle manuel à effectuer. Il doit être fait
  par l’utilisateur sans supprimer ni écraser les anciens brouillons.

## Motion design maison — micro-séquence de 5 secondes

### Contexte

- Le Motion Studio devait produire un travail de 5 secondes plus proche d’un motion graphics professionnel : texte animé, icône de maison, personnage en déplacement et timing exploitable dans CapCut.
- Références visuelles consultées le 3 septembre 2026 : `5 Effects In CapCut That Instantly Upgrade Your Edits!` et `You CAN Animate Like After Effect in CapCut`.

### Symptôme observé

- Le studio proposait des séquences génériques, mais aucune scène maison ne décrivait les battements de 5 secondes ni ne fournissait un prompt récupérable depuis l’interface.
- Le premier WebM exporté par `MediaRecorder` durait 4,807 s au contrôle FFprobe alors que l’interface affichait 5,0 s.

### Cause confirmée

- Le premier frame de `canvas.captureStream()` peut arriver après `MediaRecorder.start()`, ce qui raccourcit la durée utile de la capture.

### Résolution

- Ajout du preset `Maison · 5 s pro` dans `app/components/motion-studio.tsx`.
- La scène est découpée en cinq battements : accroche 00.0–00.8, maison 00.8–01.8, personnage 01.8–03.0, message 03.0–04.2 et sortie 04.2–05.0.
- Ajout d’une prévisualisation verticale avec trajectoire de la maison, arrivée du personnage, texte cinétique et export canvas correspondant.
- Ajout d’un prompt détaillé, visible, copiable et téléchargeable depuis la même interface.
- Ajout d’une marge de capture calibrée à 0,085 s dans `MediaRecorder` pour compenser le premier frame manquant.

### Prévention

- Contrôler la durée réelle des WebM avec FFprobe après tout changement de cadence d’export ; ne pas se fier à la seule durée affichée dans le studio.
- Garder le format de sortie du preset à 9:16, 720×1280 et 30 fps visés pour la prévisualisation mobile ; la conversion ou le montage final restent manuels dans CapCut.

### Validation

- Typecheck, lint ciblé et build validés après l’ajout du preset.
- Prévisualisation locale vérifiée sans erreur console : la maison apparaît d’abord, le personnage arrive ensuite et le message se révèle à mi-parcours.
- Export réellement créé dans `C:\Users\kevin\Downloads\motion-studio-house-5s-pro (3).webm` ; contrôle FFprobe : VP8, 720×1280, durée 4,962 s, résultat à moins de 40 ms de la cible de 5 s.

### Limites / risques

- Le WebM est généré localement dans le navigateur ; l’import et le montage final dans CapCut restent à contrôler manuellement.
- Les icônes maison/personnage sont des éléments de motion graphics originaux ; aucune image des vidéos YouTube de référence n’est réutilisée.
