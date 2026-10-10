# Prompts et préparation — dossier `00000009`

Projet : `Une minute pour commencer`  
Sujet : l’élan naît d’une action minuscule, avant même de se sentir prêt.

Durée visée : 60 secondes. Le brief impose l’ordre narration → audio → visuels.

## Prompt de rédaction de la narration — exécuté

> Écris en français une narration originale pour une vidéo de motivation intitulée « Une minute pour commencer », d’une durée parlée visée de 60 secondes. Thème : lorsqu’on attend de se sentir prêt, une action minuscule peut être le vrai début de l’élan. Ouvre par une phrase qui saisit l’attention, décris simplement l’hésitation, propose un geste concret que le spectateur peut commencer maintenant, puis termine par une invitation courte à lui consacrer une minute. Le ton est direct, humain et encourageant, sans culpabiliser, sans promesse magique et sans statistiques non sourcées. Utilise des phrases faciles à dire à voix haute et laisse de l’espace aux respirations. Retourne d’abord le texte seul; ajoute ensuite un minutage indicatif par passage. Ne propose pas encore de plans ni d’images.

Le texte et la voix complète ont ensuite été approuvés par l’utilisateur. Le script retenu est [narration-v1.txt](./production/narration-v1.txt); son rendu sonore est l’artefact vocal `2e358b50-8e04-42aa-8a69-9c8f3063f74f`.

## Recherche de médias libres

Le brief prévoit de rechercher des images et, si possible, des vidéos libres de droits après le texte et l’audio. Dans cette session, le connecteur Sites de recherche Pexels/Pixabay n’était pas exposé. Aucune recherche ou acquisition de média tiers n’est donc déclarée. Le storyboard final utilise des formes, tracés et textes animés créés directement dans Canvas; aucun générateur d’image ni d’image-vers-vidéo n’a été utilisé.

## Direction visuelle utilisée

> Créer une vidéo verticale 9:16 de 60 secondes, en motion design typographique original. Sur un fond bleu nuit, un point corail lumineux hésite puis trace un chemin continu. Transformer le chemin en trajectoire d’écriture, en anneau respirant autour de « 60 secondes », puis en seuil lumineux. Garder un mouvement visible dans toutes les scènes et tous les maintiens, avec une hiérarchie simple, des accents français lisibles, une typographie ivoire et corail et des transitions guidées par la narration. Pour la fin, laisser le point franchir le seuil, faire apparaître « Une minute », « Un geste », puis « Commence maintenant » et continuer l’animation jusqu’au dernier photogramme. N’ajouter ni stock vidéo, ni musique, ni sous-titres issus d’un minutage vocal incomplet.

Storyboard v1 mis en œuvre : [storyboard-v1.md](./production/storyboard-v1.md). Composition et manifeste v1 : `production/canvas-webcodecs/`. Master v1 historique : [vidéo](./production/canvas-webcodecs/renders/2d69cffb-82ab-4884-a090-a61b1998784e-final.mp4); il n’est plus présenté comme livrable validé.

## Continuité et finition

- Faire évoluer le même point et son tracé d’une scène à l’autre; garder une couche animée même lorsque le texte reste lisible.
- Caler les cartes sur les repères vocaux disponibles, sans transformer leurs 134 repères partiels en sous-titres pour 136 mots.
- Vérifier les transitions aux changements de passage, les accents, les espacements, les superpositions et l’animation de la conclusion.
- Format 9:16 provisoire : la destination et le canal restent à confirmer.
- Le MP4 v1 Canvas/WebCodecs est un master local historiquement importé dans une nouvelle piste du brouillon CapCut; il n’est pas le livrable final accepté. Aucun export natif depuis CapCut n’est consigné.

## Révision v2 terminée

Le retour utilisateur dans `users.md` indique que la v1 ne répond pas au besoin : l’image est principalement du texte et la narration parlée s’arrête vers 42,89 s alors que le conteneur vidéo dure 60 s. La narration v2 de 191 mots a ensuite été mesurée à 61,92 s et écartée. La version raccourcie de 185 mots a été approuvée; son audio Vivienne dure 59,64 s et son dernier repère se termine à 59,376 s.

- Texte initial v2 (191 mots, approuvé mais trop long à la synthèse) : [narration-v2-proposed.txt](./production/revision-v2/narration-v2-proposed.txt).
- Texte v2 raccourci de 185 mots approuvé : [narration-v2-shortened-proposed.txt](./production/revision-v2/narration-v2-shortened-proposed.txt). Audio complet Vivienne approuvé, MP3 de 59,64 s, avec 183 repères mot à mot sur 185; ne pas utiliser son SRT partiel.
- Storyboard avec personnes, pièce, carnet, respiration, calendrier et marche : [storyboard-v2-proposed.md](./production/revision-v2/storyboard-v2-proposed.md).
- Les scènes sont dessinées comme illustrations originales; elles ne sont pas des images ou vidéos réelles. Le précontrôle Sites Pexels/Pixabay est bloqué par les clés API absentes et par la bibliothèque Desktop non vérifiée (`runtime/node.exe` absent).
- Transitions calées sur les fins de paragraphes à 14,375 s, 27,746 s, 38,909 s et 49,755 s. Rendu final limité à 60,000 s; pas de longue plage muette.
- Master final contrôlé : [MP4 1080 × 1920](./production/canvas-webcodecs/renders/8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4). La planche visuelle finale est [ici](./production/revision-v2-final-contact-sheet.jpg); l’export est un rendu Canvas/WebCodecs local, pas un export natif CapCut.
