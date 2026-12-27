# Outils vidéo open source — projet YouTube et TikTok

Ce fichier rassemble l’analyse de la machine et les outils gratuits/open source utiles au projet. Le budget du projet est de **0 €** : ne pas dépendre d’abonnements ou de services payants.

> **Priorité actuelle du projet :** ce document conserve des recommandations historiques d’outils. Pour une production Track Content, utiliser exclusivement CapCut comme éditeur de montage; FFmpeg sert aux conversions et contrôles techniques. Les anciennes propositions d’éditeurs et d’installations ci-dessous ne sont pas des choix actifs. Suivre d’abord [`AGENTS.md`](../AGENTS.md) et [`docs/INDEX.md`](./INDEX.md).

> **État ciblé du 5 novembre 2026 :** OpenToonz 1.8.0 est installé depuis le manifeste Winget `DWANGO.OpenToonz`, qui pointe vers la release officielle OpenToonz sur GitHub. Son rôle actif est limité à l’animation 2D de personnages découpés depuis des illustrations; le parcours propriétaire est dans [memory 03](../memory/agents/03-video-capcut-medias.md) et [le guide vidéo](../tools/video-production/README.md#animation-2d-de-personnages-découpés-avec-opentoonz). Ce n’est pas un éditeur de montage et aucune action OpenToonz n’est encore enregistrée pour Desktop.

## 1. Capacité de la machine

- Ordinateur : HP ProBook 640 G5
- Système : Windows 11 Pro 64 bits
- Processeur : Intel Core i5-8365U, 4 cœurs / 8 threads
- Mémoire : environ 32 Go de RAM
- Carte graphique : Intel UHD Graphics 620 intégré, utilisant la mémoire système; le champ WMI `AdapterRAM` de 1 Gio ne mesure pas le budget total de mémoire graphique partagée
- Stockage visible à la nouvelle lecture : environ 84,51 Go libres sur C: et 50,96 Go libres sur F:
- Un SSD physique d’environ 954 Go est détecté ; vérifier son volume avant d’y stocker les rushs.

### Choix du moteur graphique — audit du 19 octobre 2026

Inventaire local relu dans cette session avec `Get-CimInstance` (`Win32_ComputerSystem`, `Win32_Processor`, `Win32_OperatingSystem`, `Win32_VideoController`, `Win32_DiskDrive`, `Win32_LogicalDisk`). Ce relevé décrit le matériel et les ressources disponibles, pas un benchmark de rendu.

| Élément relevé | Capacité et conséquence |
|---|---|
| HP ProBook 640 G5, Windows 11 Pro `10.0.26200` | Poste portable Windows; viser un pipeline GPU intégré compatible avec la WebView2 du logiciel |
| Intel Core i5-8365U, 4 cœurs / 8 processeurs logiques | CPU adapté à l’orchestration et aux compositions modérées; fréquence soutenue et performances sous charge non mesurées |
| 34 064 990 208 octets de RAM physique, soit 31,73 Gio (classe 32 Go) | Mémoire confortable pour les médias et caches; environ 15 Gio disponibles lors du premier relevé, valeur variable |
| Intel UHD Graphics 620, pilote `31.0.101.2140` | Seul GPU matériel relevé; les entrées `MS Idd Device` sont des adaptateurs d’affichage et ne prouvent pas un GPU de calcul supplémentaire. Les ressources GPU et CPU partagent la mémoire et la puissance du portable |
| Fanxiang S101 1 To et SKHynix 256 Go; carte SDXC distincte | Stockage physique identifié; ne pas déduire la correspondance disque/volume sans la relever |
| C: 84 510 892 032 octets libres; F: 50 960 949 248 | Environ 78,7 Gio et 47,5 Gio libres au relevé; réserver la place des sources et exports avant calcul |

**Choix retenu pour remplacer le dessin principal Canvas 2D : PixiJS 8 avec WebGL 2**, en conservant WebCodecs pour l’encodage. C’est un choix d’architecture adapté au motion design 2D et au GPU intégré, à qualifier dans l’application. La règle exécutoire et les conditions de migration appartiennent uniquement au [fichier 08](../memory/agents/08-remotion-hyperframes.md).

| Option comparée | Intérêt visuel et décision pour ce poste |
|---|---|
| Canvas 2D direct | Très adapté aux textes, tracés et illustrations simples. Peut produire une excellente image; ses API ne donnent pas directement un graphe de scène et des shaders personnalisés. Conserver les productions existantes comme références |
| **PixiJS 8 / WebGL 2** | Graphe de scène 2D, sprites, meshes, masques, filtres et traitements GPU. Meilleur compromis retenu pour enrichir les scènes sans imposer un moteur 3D à toutes les vidéos; les effets restent à dimensionner pour l’UHD 620 |
| PixiJS / WebGPU | Potentiel de calcul GPU moderne, mais le guide officiel consulté recommande encore WebGL en production et classe WebGPU expérimental. Aucun gain mesuré ici; ne pas en faire la base de cette migration |
| Three.js / WebGL 2 | Pertinent pour une vraie scène 3D avec caméra, géométrie et éclairage. Complément spécialisé possible; peu justifié comme remplacement universel des titres et infographies 2D |
| Rendu 3D lourd ou path tracing | Peut viser une autre esthétique, avec des temps de calcul potentiellement importants sur ce poste sans GPU dédié. Non retenu comme moteur principal de motion design |

Les avantages visuels recherchés sont les déformations, les révélations par masque, les particules et les filtres composés. Ils ne rendent pas automatiquement une vidéo plus belle : typographie, composition, rythme et direction artistique restent décisifs. Le filtrage, les textures trop grandes et les passes plein écran peuvent saturer l’UHD 620. Réutiliser les textures et limiter les zones filtrées avant d’augmenter les effets.

**Limites vérifiées :** `node native/track-content-desktop/agent-control.mjs status` a renvoyé `running:false`, sans session. La disponibilité effective de WebGL 2, le renderer ANGLE, les limites de textures, l’anticrénelage et le passage WebGL → WebCodecs n’ont donc pas été sondés dans la WebView2 intégrée. PixiJS n’apparaît pas dans `package.json` ou `pnpm-lock.yaml` au relevé. Aucun renderer GPU n’a été installé, aucun benchmark ou rendu comparatif n’a été exécuté. Ce choix ne constitue pas une preuve de gain de vitesse, de qualité, ou de capacité à rendre la livraison en temps réel.

Sources primaires consultées : [renderers PixiJS](https://pixijs.com/8.x/guides/components/renderers), [filtres et modes de fusion](https://pixijs.com/8.x/guides/components/filters), [conseils de performance](https://pixijs.com/8.x/guides/concepts/performance-tips), [Three.js WebGLRenderer](https://threejs.org/docs/pages/WebGLRenderer.html), [WebCodecs W3C](https://www.w3.org/TR/webcodecs/). Le classement ci-dessus est une appréciation d’adéquation au projet à partir de ces capacités et du matériel relevé, pas le résultat d’un essai comparatif.

### Logiciels déjà présents — inventaire historique, non réaudité ici

- Node.js 22.23.2
- pnpm 10.25.0 (gestionnaire autorisé pour ce projet)
- Python 3.14.0
- Git 2.55.0
- Docker 29.6.2
- Java 21
- Visual Studio Code 1.133.0

### Logiciels encore absents

- FFmpeg et FFprobe
- OBS Studio
- Blender
- Audacity
- Subtitle Edit
- yt-dlp

## 2. Ce que la machine peut faire

### Adapté

- Vidéos verticales 1080p pour TikTok et YouTube Shorts
- Montage vidéo simple ou moyen
- Animations 2D et graphiques éducatifs
- Vidéos sur les maths, le code et l’intelligence artificielle
- Animations créées avec du code
- Enregistrement d’écran
- Transcription et sous-titrage local
- Voix synthétique locale

### Possible avec précautions

- Montage 1080p avec des fichiers proxy
- Blender pour des scènes 3D simples
- Petits modèles d’intelligence artificielle fonctionnant sur le processeur
- Rendu d’animations longues, avec une durée de calcul plus importante

### À éviter pour le moment

- Génération locale de vidéos par intelligence artificielle
- Génération fréquente d’images avec de gros modèles
- Montage 4K complexe ou multicaméra
- Effets 3D lourds
- Modèles d’IA de grande taille

La limite principale est l’absence de carte graphique dédiée. La RAM est suffisante, mais l’Intel UHD 620 n’est pas adaptée aux gros modèles d’IA ou aux rendus 3D lourds.

## 3. Outils open source utiles

| Besoin | Outils | Utilité |
|---|---|---|
| Montage final Track Content | **CapCut Desktop** | Éditeur de montage utilisé par le projet; les brouillons existants restent la source de travail |
| Analyse et contrôle média | **FFmpeg**, FFprobe | Convertir les médias et contrôler codecs, résolution, cadence et pistes; jamais monter |
| Enregistrement d’écran | **OBS Studio** | Capturer l’écran, une webcam ou une présentation |
| Animation programmée | **Motion Canvas**, Manim Community | Créer des animations avec TypeScript ou Python |
| Composition graphique vidéo | **PixiJS / WebGL 2 + WebCodecs** (cible, intégration à qualifier) | Voir le [contrat moteur](../memory/agents/08-remotion-hyperframes.md); les sources HyperFrames et Canvas 2D restent des références de migration |
| Sous-titres | **Subtitle Edit** | Créer, corriger et synchroniser les sous-titres |
| Transcription locale | **whisper.cpp**, Vosk | Transformer la voix en texte sans abonnement |
| Classification audio | **inaSpeechSegmenter** | Classer localement les zones en parole, musique, bruit ou silence avant la confirmation Whisper ; utiliser un environnement Python 3.13 CPU |
| Voix synthétique | **Piper TTS**, eSpeak NG | Générer une narration locale ; vérifier la licence des voix |
| Nettoyage audio | **Audacity** | Enregistrer, nettoyer et améliorer la voix |
| Images et miniatures | **GIMP**, Krita | Retoucher les images et créer les miniatures YouTube |
| Graphisme vectoriel | **Inkscape** | Créer logos, pictogrammes et formes propres |
| Animation 2D | Glaxnimate, Synfig Studio | Créer des animations vectorielles |
| 3D et effets | Blender | Utiliser plus tard pour des scènes 3D simples |
| Musique | LMMS, Audacity | Composer ou modifier des éléments audio libres |
| Suivi de chaînes | FreshRSS, yt-dlp | Suivre les nouveautés et analyser des références autorisées |
| IA locale texte | llama.cpp | Tester de petits modèles locaux pour les idées et les scripts |
| IA locale image | ComfyUI | Expérimenter localement, mais trop lourd pour une production rapide sur cette machine |

## 3.1 Outils complémentaires recommandés

Ces outils complètent CapCut, FFmpeg ou Subtitle Edit. Ils servent surtout à accélérer les étapes répétitives du workflow.

| Besoin | Outil | Utilité et remarque pour cette machine |
|---|---|---|
| Découpe rapide | **LosslessCut** | Faire un premier tri, extraire des passages et fusionner des clips sans réencodage dans la plupart des cas ; cela économise du temps, de l’espace disque et évite une perte de qualité. |
| Suppression des silences | **Auto-Editor CLI** | Détecter les silences ou les passages immobiles en ligne de commande pour préparer une revue avant montage dans CapCut. |
| Classification parole/musique/bruit | **inaSpeechSegmenter** | Protéger la musique et l’ambiance avant la confirmation Whisper ; utiliser `.venv-ina-speech` avec Python 3.13 en mode CPU. |
| Détection des changements de scène | **PySceneDetect** | Repérer les coupes, produire une liste de timecodes et découper une longue vidéo avec FFmpeg ; adapté à un usage CPU ponctuel. |
| Inspection des fichiers | **MediaInfo** | Vérifier codec, résolution, fréquence d’images, débit, pistes audio et sous-titres avant un montage ou un export. |
| Traitement d’images par lots | **ImageMagick** | Redimensionner les images, créer plusieurs variantes de miniatures, convertir des formats et préparer des fonds pour les vidéos verticales. |
| Synchronisation des sous-titres | **FFsubsync** | Recaler automatiquement un fichier SRT sur la voix d’une vidéo ; fonctionne localement avec Python et FFmpeg. |
| Téléprompteur | **QPrompt** | Lire un script pendant l’enregistrement avec OBS ; logiciel local, léger et disponible pour Windows. |
| OCR de captures d’écran | **Tesseract OCR** | Extraire du texte depuis une capture d’écran, une diapositive ou une démonstration de code afin de préparer une narration ou des sous-titres. |
| Compositing et effets 2D | **Natron** | Réaliser du compositing par nœuds, du chroma key, du tracking et des effets avancés ; à garder pour plus tard car il peut être exigeant sur cette machine. |
| Pistes, sous-titres et chapitres | **MKVToolNix** | Ajouter, retirer ou inspecter des pistes audio, des sous-titres et des chapitres sans réencoder ; surtout utile pour les fichiers intermédiaires. |

### Priorité d’utilisation

- **À ajouter en premier** : LosslessCut, MediaInfo, PySceneDetect et FFsubsync.
- **À ajouter ensuite** : Auto-Editor CLI, ImageMagick et QPrompt, selon le type de vidéos produit.
- **À garder en option** : Natron, MKVToolNix et Tesseract OCR.

`inaSpeechSegmenter` est utilisé comme filtre parole/musique/bruit du nettoyeur
de paroles, avant `whisper.cpp`. Il ne remplace pas Whisper : une zone classée
comme parole doit encore être confirmée par le VAD et la transcription avant
d’être supprimée.

### Liens officiels

- LosslessCut : https://github.com/mifi/lossless-cut
- Auto-Editor : https://github.com/WyattBlue/auto-editor
- PySceneDetect : https://www.scenedetect.com/docs/latest/
- MediaInfo : https://mediaarea.net/MediaInfo
- ImageMagick : https://imagemagick.org/
- FFsubsync : https://github.com/smacke/ffsubsync
- QPrompt : https://qprompt.app/
- Tesseract OCR : https://github.com/tesseract-ocr/tesseract
- Natron : https://natrongithub.github.io/
- MKVToolNix : https://mkvtoolnix.download/

## 3.2 Autres outils utiles à ajouter

Ces outils restent gratuits et utilisables localement. Ils complètent le workflow sans nécessiter d'abonnement.

| Besoin | Outil | Utilité et remarque pour cette machine |
|---|---|---|
| Nettoyage et rangement du disque | **Czkawka** | Trouver les fichiers en double, les gros fichiers, les vidéos similaires, les fichiers temporaires et certains fichiers endommagés. Prioritaire avec l'espace libre limité ; vérifier chaque suppression manuellement. |
| Captures courtes et GIF | **ScreenToGif** | Capturer une zone de l'écran et monter rapidement une courte démonstration, un GIF ou une séquence image par image ; complémentaire d'OBS pour les tutoriels courts sous Windows. Licence Microsoft Public License (Ms-PL). |
| Annotation de l'écran | **gInk** | Dessiner ou surligner directement sur l'écran pendant une explication de mathématiques, de code ou d'une interface ; outil léger pour Windows. |
| Prévisualisation vidéo | **mpv** | Lire rapidement les exports, contrôler la fluidité et vérifier le positionnement des sous-titres avec une faible consommation de ressources ; son interface est volontairement minimaliste. |
| Compression et archivage | **7-Zip** | Compresser les scripts, ressources, projets et anciennes versions afin d'économiser de l'espace ; télécharger uniquement depuis le site officiel. |
| Scripts et idées de vidéos | **Joplin** | Organiser les scripts, idées, recherches et calendriers éditoriaux en Markdown, avec stockage local possible ; ne pas activer un service de synchronisation payant. |
| Animation 2D avancée | **OpenToonz** | Créer des animations 2D plus poussées ; à réserver aux projets qui en ont réellement besoin, car le logiciel est plus complexe que Glaxnimate ou Synfig Studio. |

### Priorité d'installation de ces ajouts

- **À ajouter en premier** : Czkawka, mpv, ScreenToGif et gInk.
- **À ajouter ensuite** : 7-Zip et Joplin.
- **À garder en option** : OpenToonz, uniquement pour les projets d'animation 2D plus ambitieux.

### Liens officiels des ajouts

- Czkawka : https://github.com/qarmin/czkawka
- ScreenToGif : https://github.com/NickeManarin/ScreenToGif
- gInk : https://github.com/geovens/gInk
- mpv : https://mpv.io/
- 7-Zip : https://www.7-zip.org/
- Joplin : https://joplinapp.org/
- OpenToonz : https://github.com/opentoonz/opentoonz

## 4. Workflow recommandé

1. Écrire le script et préparer la narration.
2. Lire le script avec QPrompt si une narration face caméra est nécessaire.
3. Enregistrer l’écran ou la caméra avec OBS Studio.
4. Faire un premier tri rapide avec LosslessCut et, si utile, supprimer les silences avec Auto-Editor CLI.
5. Créer les animations avec Motion Canvas ou Manim.
6. Utiliser FFmpeg pour générer les éléments vidéo et PySceneDetect pour repérer les scènes.
7. Pour le nettoyeur de paroles, classer l’audio avec inaSpeechSegmenter, confirmer les zones parlées avec Silero VAD + whisper.cpp, puis exporter les décisions dans une timeline OTIO.
8. Réaliser les coupes, le montage final et l’export MP4 dans CapCut.
9. Enregistrer ou nettoyer la voix avec Audacity.
10. Générer les sous-titres avec whisper.cpp, les recaler avec FFsubsync si nécessaire, puis les corriger dans Subtitle Edit.
11. Vérifier les caractéristiques du fichier avec MediaInfo avant l’export final.
12. Créer la miniature avec GIMP, Inkscape ou ImageMagick.
13. Publier manuellement sur YouTube et TikTok.

## 5. Ordre d'installation conseillé

1. 7-Zip
2. FFmpeg
3. MediaInfo
4. Czkawka
5. LosslessCut
6. mpv
7. CapCut Desktop (éditeur de montage du projet)
8. OBS Studio
9. ScreenToGif, pour les captures courtes ou les GIF
10. gInk, pour annoter l'écran pendant les tutoriels
11. Audacity
12. Subtitle Edit
13. whisper.cpp
14. inaSpeechSegmenter dans `.venv-ina-speech` avec Python 3.13 CPU
15. FFsubsync
16. PySceneDetect
17. ImageMagick
18. Joplin, pour organiser les scripts et les idées
19. QPrompt, si une narration avec lecture de script est prévue
20. Auto-Editor CLI, après validation sur de courtes vidéos
21. Motion Canvas
22. Manim Community
23. OpenToonz, uniquement si une animation 2D avancée est nécessaire

Natron, MKVToolNix et Tesseract OCR peuvent être installés plus tard uniquement si un besoin concret apparaît.

## 3.3 Recherche ciblée pour améliorer le nettoyeur de paroles

Une vérification des projets officiels confirme que les compléments suivants peuvent améliorer la qualité sans abonnement ni envoi des vidéos vers un service distant :

| Outil | Rôle dans le nettoyeur | Décision pour ce projet |
|---|---|---|
| **PySceneDetect** | Détecter les changements de plan et produire des timecodes afin d’éviter des raccords peu naturels après suppression d’une parole. | Disponible comme assistant du mode **Contrôle renforcé** ; traitement ponctuel sur CPU. |
| **MediaInfo** | Contrôler codec, résolution, fréquence, débit, durée et pistes avant l’analyse. | Disponible comme assistant du mode **Contrôle renforcé** ; FFmpeg reste le contrôle de secours. |
| **FFsubsync** | Recaler un fichier SRT/VTT sur la piste audio pour comparer les timecodes avec les segments reconnus. | Disponible pour les cas ambigus lorsqu’un fichier SRT/VTT de référence est fourni. |
| **Subtitle Edit** | Relire et corriger localement une transcription, voir la waveform et repérer des changements de plan. | À utiliser avant publication lorsque la timeline comporte des segments incertains. |
| **LosslessCut** | Faire une pré-découpe rapide sans réencodage quand le format le permet. | Choix déclaratif dans le mode renforcé : la pré-découpe reste manuelle pour préserver la rapidité et éviter un second réencodage. |
| **RNNoise** | Réduire certains bruits de fond avant une nouvelle analyse audio. | Secours uniquement pour les prises très bruyantes ; ne pas l’appliquer par défaut, car il peut modifier l’audio. |
| **inaSpeechSegmenter** | Classer les zones en parole, musique, bruit ou silence avant Whisper. | Filtre actif dès que `.venv-ina-speech` est installé avec Python 3.13 CPU ; les zones non parlées restent protégées. |

Sources officielles consultées : [PySceneDetect](https://www.scenedetect.com/docs/latest/), [MediaInfo](https://mediaarea.net/MediaInfo), [FFsubsync](https://github.com/smacke/ffsubsync), [Subtitle Edit](https://github.com/SubtitleEdit/subtitleedit), [LosslessCut](https://github.com/mifi/lossless-cut), [RNNoise](https://github.com/xiph/rnnoise) et [inaSpeechSegmenter](https://github.com/ina-foss/inaSpeechSegmenter). Dans l’interface, le moteur **inaSpeechSegmenter + whisper.cpp + Silero VAD + FFmpeg** protège les zones classées musique, bruit ou silence avant la suppression. Rien ne s’installe automatiquement et aucune vidéo ne quitte l’ordinateur.

Pour Manim, utiliser de préférence un environnement Python 3.12 séparé plutôt que Python 3.14, car certaines dépendances peuvent ne pas encore fonctionner correctement avec Python 3.14.

## 6. HyperFrames dans Track Content

HyperFrames produit les séquences HTML/CSS/GSAP et leurs aperçus. Les compositions du projet séparent les props, le markup, les styles et les animations; CapCut reste l’éditeur pour le montage final.

## 7. Règles du projet

- Ne souscrire à aucun abonnement.
- Ne pas acheter de logiciel.
- Privilégier les logiciels open source installés localement.
- Vérifier les licences des modèles, musiques, images et voix, car la licence du logiciel ne couvre pas forcément ses contenus.
- Ne pas republier les vidéos d’autres créateurs téléchargées avec yt-dlp sans autorisation.
- Utiliser des fichiers proxy et le format 1080p pour préserver les performances de la machine.
